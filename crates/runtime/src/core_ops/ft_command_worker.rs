// Child of event_inbox::shared so only sealed ingress constructs live batches.
// Run tick from a blocking worker runtime with a dedicated lease connection.
// Never expose provider, update, offset, receipt or credential inputs on HTTP.

use super::{
    CommittedLiveMembershipPoll, IngressCoordinates, LiveMembershipBatch, PendingLiveMembershipPoll,
};
use crate::{
    byob::{custody::PrivateCustody, rotation::ActiveCredentialExpectation},
    core_ops::{
        ft_access,
        ft_commands::{self, Outcome, Pending},
        telegram_bot_api::TelegramBotApiClient,
    },
    identity::store::IdentityUnitOfWork,
    mfa::{shared::VerifiedActor, store},
    postgres::PostgresConnection,
};
use serde_json::{Value, json};
use std::{future::Future, path::Path};

type Result<T> = std::result::Result<T, &'static str>;
type Auth = (IdentityUnitOfWork, VerifiedActor);
const EXPIRED: &str = "FT_RESTORED_CONTROL_EXPIRED";
const DENIED: &str = "FT_WORKER_DENIED";
const DB: &str = "FT_WORKER_STORAGE";
const REMOTE: &str = "FT_WORKER_PROVIDER";
const BUSY: &str = "FT_WORKER_BUSY";
const HELD: &str = "FT_UPDATE_HELD";

pub(crate) enum PollSource<'a> {
    Policy(ActiveCredentialExpectation, &'a str),
    Commands(ft_commands::GroupSelector<'a>),
    GroupWatch(ft_commands::GroupSelector<'a>),
    Once(ft_commands::GroupSelector<'a>, ft_commands::Once),
}

pub(crate) struct Context<'a> {
    pub(crate) root: &'a Path,
    pub(crate) environment: &'a str,
    pub(crate) external_effects_enabled: bool,
    pub(crate) vault: &'a PrivateCustody,
    pub(crate) client: &'a TelegramBotApiClient,
    pub(crate) provider: Option<&'a crate::byob::resources::LiveResourceProvider>,
    pub(crate) source: PollSource<'a>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Tick<T> {
    Empty,
    Ignored,
    DisabledProbe,
    Membership(T),
    Sent,
    Unknown,
    NoticeSent,
    NoticeUnknown,
}

impl LiveMembershipBatch {
    pub(crate) fn ft_event_at(&self) -> Option<i64> {
        self.transition.map(|t| t.at)
    }
}

pub(crate) fn empty(ticket: CommittedLiveMembershipPoll) -> LiveMembershipBatch {
    LiveMembershipBatch {
        transition: None,
        coordinates: ticket.coordinates,
        subject: ticket.subject,
        session: ticket.session,
        update: None,
    }
}

fn decimal(s: &str) -> Result<u64> {
    s.parse::<u64>()
        .ok()
        .filter(|v| *v > 0 && *v < 1u64 << 52 && v.to_string() == s)
        .ok_or(DENIED)
}

async fn owner_uid(uow: &mut IdentityUnitOfWork, actor: &VerifiedActor, bot: u64) -> Result<u64> {
    // Verify the current tenant owner's Telegram binding and exclude the
    // platform bot even if somebody presented its credential during intake.
    let subject = actor.subject_id().to_owned();
    let audience = actor.audience().to_owned();
    let ids: Vec<String> = uow
        .mfa_kernel()
        .run(move |conn| {
            Box::pin(async move {
                sqlx::query_scalar(
                "SELECT p.provider_subject FROM dev10_identity.provider_binding p
                 WHERE p.identity_id=$1 AND p.audience=$2 AND p.provider='TELEGRAM'
                 AND p.state='VERIFIED'
                 AND EXISTS (SELECT 1 FROM dev10_identity.telegram_application WHERE enabled)
                 AND NOT EXISTS (SELECT 1 FROM dev10_identity.telegram_application WHERE bot_id=$3)"
            )
            .bind(subject)
            .bind(audience)
            .bind(bot.to_string())
            .fetch_all(conn)
            .await
            })
        })
        .await
        .map_err(|_| DB)?;
    let [uid] = ids.as_slice() else {
        return Err(DENIED);
    };
    Ok(decimal(uid)?)
}

async fn prepare(
    ctx: &Context<'_>,
    (mut uow, actor): Auth,
    previous: Option<&IngressCoordinates>,
    consent: Option<PrivateMessage>,
    observation: Option<&Value>,
) -> Result<CommittedLiveMembershipPoll> {
    if ctx.environment != "pilot" || (!ctx.external_effects_enabled && !matches!(&ctx.source, PollSource::Once(..))) {
        return Err(DENIED);
    }
    let policy = ft_access::load(ctx.root, ctx.environment)
        .map_err(|e| e.code())?
        .ok_or(DENIED)?;
    let mut locked = store::lock(&mut uow, &actor).await.map_err(|_| DB)?;
    let clock = uow.db_utc().await.map_err(|_| DB)?;
    let state = &locked.state;
    if let PollSource::Once(group, grant) = &ctx.source {
        grant.check(state, *group, actor.subject_id(), clock.value().timestamp())?;
    }
    if previous.is_none() && ctx.external_effects_enabled {
        let resource = match &ctx.source {
            PollSource::Policy(_, r) => Some(*r),
            PollSource::GroupWatch(g) | PollSource::Commands(g) => Some(g.resource),
            PollSource::Once(..) => None,
        };
        if actor.tenant_id().zip(resource).is_some_and(|(project, resource)| {
            crate::core_ops::ft_projects::renewal_due(state, project, resource, clock.value().timestamp())
        }) {
            uow.rollback().await.map_err(|_| DB)?;
            return Err(EXPIRED);
        }
    }
    let (expected, resource) = match &ctx.source {
        PollSource::Policy(expected, resource) => (expected.clone(), *resource),
        PollSource::Commands(group) | PollSource::GroupWatch(group) | PollSource::Once(group, _) => (
            ft_commands::group_expectation(state, &actor, &mut uow, &clock, *group)
                .await
                .map_err(|_| DENIED)?,
            group.resource,
        ),
    };
    let ticket = PendingLiveMembershipPoll::prepare(
        &state.byob,
        &state.authority,
        ctx.vault,
        &actor,
        &uow,
        expected,
        resource,
        &clock,
    )
    .map_err(|_| DENIED)?;
    let pin = &ticket.coordinates;
    let bot = decimal(&pin.bot_id)?;
    let chat = pin.provider_chat_id.parse::<i64>().map_err(|_| DENIED)?;
    let resource = state
        .management_ops
        .resources
        .get(&pin.resource_id)
        .ok_or(DENIED)?;
    let binding = state.byob.bindings.get(&pin.binding_id).ok_or(DENIED)?;
    let now=clock.value().timestamp();
    if !crate::core_ops::ft_projects::external_allowed(state,&pin.project_id,&pin.resource_id,now,now)
        || previous.is_some_and(|old| old != pin)
        || binding.primary_resource_id != pin.resource_id
        || chat >= 0
        || chat.to_string() != pin.provider_chat_id
        || resource.resource_type != "GROUP"
        || resource.tenant_id != pin.project_id
        || resource.resource_id != pin.resource_id
        || resource.provider_chat_id.as_ref() != Some(&pin.provider_chat_id)
        || !matches!(resource.state.as_str(), "VERIFIED" | "ACTIVE")
        || state
            .byob
            .resources
            .records
            .values()
            .any(|r| r.target.bot_id == pin.bot_id && r.target.resource_id != pin.resource_id)
    {
        return Err(DENIED);
    }
    let uid = owner_uid(&mut uow, &actor, bot).await?;
    policy.authorize(uid).map_err(|_| DENIED)?;
    if let PollSource::Once(_, grant) = &ctx.source {
        if uid != grant.owner_uid()? {
            return Err(DENIED);
        }
    }
    if let (Some(_), Some(row)) = (previous, observation) {
        crate::core_ops::detectors::shields::observe(
            &mut locked.state, &pin.project_id, &pin.resource_id, chat, pin.binding_epoch, row, now,
        );
    }
    // Only the pre-ACK transaction sees consent. Its verified primary GROUP
    // must still match the poll that received this private message.
    if let Some(msg) = consent {
        if previous.is_none() {
            return Err(DENIED);
        }
        let now = clock.value().timestamp();
        if msg.sent_at <= now {
            match msg.command {
                PrivateCommand::Migration { join } => {
                    // Forward even delayed withdrawals. Only the migration domain
                    // can order this choice against the previous one.
                    crate::core_ops::migration::record_choice(
                        &mut locked.state,
                        pin,
                        msg.chat_id,
                        msg.update_id,
                        msg.sent_at,
                        now,
                        join,
                    );
                }
                PrivateCommand::MigrationNotice => return Err(DENIED),
                PrivateCommand::MigrationAck { bot_id, message_id, text } => {
                    if bot_id == bot && matches!(&ctx.source, PollSource::Commands(_) | PollSource::GroupWatch(_)) {
                        let _ = crate::core_ops::migration::notice::acknowledge(
                            &mut locked.state, &actor, pin, msg.chat_id, msg.update_id,
                            msg.sent_at, now, message_id, &text,
                        );
                    }
                }
                PrivateCommand::WarnOnce => {
                    let _ = crate::effect_outbox::creation::warning::remember(
                        &mut locked.state.effect_outbox,
                        pin,
                        msg.chat_id,
                        msg.update_id,
                        msg.sent_at,
                        now,
                    );
                }
            }
        }
    }
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| DB)?;
    let receipt = format!("ft-poll-{:032x}", u128::from_be_bytes(bytes));
    let (completion, _) = store::write(&mut uow, &actor, locked, "FT.commands.prepare.v1", receipt)
        .await
        .map_err(|_| DB)?;
    let commit = uow.commit_mfa(completion).await.map_err(|_| DB)?;
    ticket.release(&commit).map_err(|_| DENIED)
}

fn verified_bot(me: &Value, expected: u64) -> Result<&str> {
    if me["id"].as_u64() != Some(expected) || me["is_bot"] != true {
        return Err(DENIED);
    }
    me["username"]
        .as_str()
        .filter(|s| {
            (1..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
        .ok_or(DENIED)
}

fn params(offset: Option<i64>) -> Value {
    let mut p = json!({"limit":1,"timeout":0,"allowed_updates":["message","chat_member"]});
    if let Some(n) = offset {
        p["offset"] = json!(n);
    }
    p
}
#[derive(Debug, PartialEq, Eq)]
enum PrivateCommand {
    WarnOnce,
    MigrationNotice,
    MigrationAck { bot_id: u64, message_id: i64, text: String },
    Migration { join: bool },
}

#[derive(Debug, PartialEq, Eq)]
struct PrivateMessage {
    command: PrivateCommand,
    chat_id: i64,
    update_id: i64,
    sent_at: i64,
}

fn private_message(row: &Value) -> Option<PrivateMessage> {
    let update_id = next_offset(row).ok()? - 1;
    let m = row.get("message")?;
    let chat_id = m["chat"]["id"].as_i64()?;
    let sent_at = m["date"].as_i64()?;
    if row.as_object()?.len() != 2
        || m["chat"]["type"] != "private"
        || !(1..(1_i64 << 52)).contains(&chat_id)
        || m["from"]["id"].as_i64() != Some(chat_id)
        || m["from"]["is_bot"] != false
        || sent_at <= 0
        || !m["message_id"].as_i64().is_some_and(|id| id > 0)
        || m.as_object()?.keys().any(|k| {
            k.starts_with("forward_")
                || k.contains("business")
                || k.starts_with("via_")
                || matches!(
                    k.as_str(),
                    "sender_chat"
                        | "edit_date"
                        | "is_automatic_forward"
                        | "sender_guest_user"
                        | "guest_query_id"
                )
        })
    {
        return None;
    }
    let command = match m["text"].as_str()? {
        "/migration_notice" => PrivateCommand::MigrationNotice,
        "/migration_ack" => {
            let reply = m.get("reply_to_message")?;
            let bot_id = reply["from"]["id"].as_u64()?;
            let text = reply["text"].as_str()?;
            let message_id = confirmed_notice(reply, bot_id, chat_id, text)?;
            if message_id >= m["message_id"].as_i64()? || reply["date"].as_i64()? > sent_at
                || m.get("external_reply").is_some()
                || reply.as_object()?.keys().any(|key| key.starts_with("forward_")
                    || key.starts_with("via_") || key.contains("business")
                    || matches!(key.as_str(), "sender_chat" | "edit_date" | "is_automatic_forward" | "reply_to_message"))
            {
                return None;
            }
            PrivateCommand::MigrationAck { bot_id, message_id, text: text.to_owned() }
        }
        "/warn_once" => PrivateCommand::WarnOnce,
        "/migration_join" => PrivateCommand::Migration { join: true },
        "/migration_leave" => PrivateCommand::Migration { join: false },
        _ => return None,
    };
    Some(PrivateMessage {
        command,
        chat_id,
        update_id,
        sent_at,
    })
}

fn next_offset(update: &Value) -> Result<i64> {
    update["update_id"]
        .as_i64()
        .filter(|v| *v > 0 && *v <= i32::MAX as i64)
        .map(|v| v + 1)
        .ok_or(HELD)
}
#[derive(Debug, PartialEq, Eq)]
enum Route {
    Message,
    Member,
    Ignore,
}
fn poll_route(source: &PollSource<'_>, update: &Value, chat: i64) -> Result<Route> {
    // A foreign membership update must never be acknowledged as an ignored message.
    if let Some(member) = update.get("chat_member") {
        if matches!(source, PollSource::Commands(_)) || member["chat"]["id"].as_i64() != Some(chat) {
            return Err(HELD);
        }
    }
    route(update, chat)
}

fn route(update: &Value, chat: i64) -> Result<Route> {
    if update.as_object().is_none_or(|o| o.len() != 2) {
        return Err(HELD);
    }
    let (item, kind) = match (update.get("message"), update.get("chat_member")) {
        (Some(m), None) => (m, Route::Message),
        (None, Some(m)) => (m, Route::Member),
        _ => return Err(HELD),
    };
    let id = item["chat"]["id"]
        .as_i64()
        .filter(|n| *n != 0)
        .ok_or(HELD)?;
    if id != chat {
        return Ok(Route::Ignore);
    }
    if !matches!(item["chat"]["type"].as_str(), Some("group" | "supergroup")) {
        return Err(HELD);
    }
    if kind == Route::Message
        && (item.get("sender_chat").is_some()
            || item.get("via_bot").is_some()
            || item["from"]["is_bot"] != false)
    {
        return Ok(Route::Ignore);
    }
    Ok(kind)
}
fn confirmed(message: &Value, bot: u64, chat: i64, expected_reply: &str) -> Option<i64> {
    if message["chat"]["id"].as_i64() != Some(chat)
        || !matches!(
            message["chat"]["type"].as_str(),
            Some("group" | "supergroup")
        )
        || message["from"]["id"].as_u64() != Some(bot)
        || message["from"]["is_bot"] != true
        || !message["date"].as_i64().is_some_and(|d| d > 0)
        || message["text"].as_str() != Some(expected_reply)
    {
        return None;
    }
    message["message_id"].as_i64().filter(|v| *v > 0)
}
fn confirmed_notice(message: &Value, bot: u64, chat: i64, text: &str) -> Option<i64> {
    if chat <= 0
        || message["chat"]["type"] != "private"
        || message["chat"]["id"].as_i64() != Some(chat)
        || message["from"]["id"].as_u64() != Some(bot)
        || message["from"]["is_bot"] != true
        || !message["date"].as_i64().is_some_and(|d| d > 0)
        || message["text"].as_str() != Some(text)
    {
        return None;
    }
    message["message_id"].as_i64().filter(|v| *v > 0)
}

fn verify_group_admin(
    ctx: &Context<'_>,
    token: &str,
    bot: u64,
    username: &str,
    group: i64,
) -> Option<()> {
    let me = ctx.client.get_me(token).ok()?;
    if verified_bot(&me, bot).ok()? != username {
        return None;
    }
    let member = ctx.client.get_chat_member(token, group, bot).ok()?;
    if member["status"] != "administrator"
        || member["user"]["id"].as_u64() != Some(bot)
        || member["user"]["is_bot"] != true
    {
        return None;
    }
    Some(())
}

fn matches_ticket(t: &Pending, p: &IngressCoordinates) -> bool {
    t.bot_id == p.bot_id
        && t.chat_id.to_string() == p.provider_chat_id
        && t.project_id == p.project_id
        && t.resource_id == p.resource_id
        && t.binding_id == p.binding_id
        && t.binding_version == p.binding_version
        && t.binding_epoch == p.binding_epoch
        && t.credential_epoch == p.credential_epoch
}
fn send(
    ctx: &Context<'_>,
    fresh: &CommittedLiveMembershipPoll,
    t: &Pending,
    username: &str,
) -> Option<Outcome> {
    if !matches_ticket(t, &fresh.coordinates) {
        return None;
    }
    let bot = decimal(&t.bot_id).ok()?;
    fresh
        .credential
        .expose(|token| {
            verify_group_admin(ctx, token, bot, username, t.chat_id)?;
            if let PollSource::Once(_, permit) = &ctx.source {
                if !permit.valid() || t.reply_markup.is_some() { return None; }
            }
            if t.invocation.is_some() {
                if matches!(&ctx.source, PollSource::Once(..)) { return None; }
                return execute_builtin(ctx.client,token,t,bot);
            }
            let result = ctx
                .client
                .send_message(token, t.chat_id, &t.reply, t.reply_markup.as_ref())
                .ok()?;
            confirmed(&result, bot, t.chat_id, &t.reply).map(|message_id|Outcome::Success{message_id})
        })
        .ok()
        .flatten()
}

// This connection is dedicated, unpooled, and dropped on every exit including
// cancellation. No SQL transaction or MFA lock spans a Telegram call.
pub(crate) async fn lease(db: &mut PostgresConnection, bot: u64) -> Result<()> {
    let ok: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock($1::bigint)")
        .bind(-(bot as i64))
        .fetch_one(db.connection_mut().map_err(|_| DB)?)
        .await
        .map_err(|_| DB)?;
    if ok { Ok(()) } else { Err(BUSY) }
}

pub(crate) async fn tick<F, A, E, C, B, T>(
    ctx: Context<'_>,
    mut db: PostgresConnection,
    mut begin: F,
    consume: C,
) -> Result<Tick<T>>
where
    F: FnMut() -> A,
    A: Future<Output = std::result::Result<Auth, E>>,
    C: FnOnce(LiveMembershipBatch) -> B,
    B: Future<Output = std::result::Result<T, E>>,
{
    let ticket = match prepare(&ctx, begin().await.map_err(|_| DENIED)?, None, None, None).await {
        Err(EXPIRED) => {
            renew(&ctx, &mut begin).await?;
            prepare(&ctx, begin().await.map_err(|_| DENIED)?, None, None, None).await?
        }
        result => result?,
    };
    let pin = ticket.coordinates.clone();
    let bot = decimal(&pin.bot_id)?;
    let chat = pin.provider_chat_id.parse::<i64>().map_err(|_| DENIED)?;
    lease(&mut db, bot).await?;
    let once = match &ctx.source { PollSource::Once(_, grant) => Some(grant), _ => None };
    let (username, rows) = ticket
        .credential
        .expose(|token| -> Result<_> {
            let me = ctx.client.get_me(token).map_err(|_| REMOTE)?;
            let username = verified_bot(&me, bot)?.to_owned();
            let query = if once.is_some() { json!({"limit":100,"timeout":0}) } else { params(None) };
            let rows = ctx
                .client
                .call_method(token, "getUpdates", &query)
                .map_err(|_| REMOTE)?;
            Ok((username, rows))
        })
        .map_err(|_| DENIED)??;
    let head = rows.as_array().ok_or(HELD)?;
    let mut predecessors = Vec::new();
    let row = if let Some(grant) = once {
        let owner = grant.owner_uid()?;
        // Inspect only. Do not advance Telegram's offset over setup events.
        // Earlier calls are checked against durable receipts under the reserve lock.
        let mut found = None;
        for item in head {
            if grant.accepts(item, owner) { found = Some(item); break; }
            let member = &item["my_chat_member"];
            let msg = &item["message"];
            let own_change = member["chat"]["id"].as_i64()==Some(chat)
                && member["new_chat_member"]["user"]["id"].as_u64()==Some(bot)
                && member["from"]["id"].as_u64()==Some(owner);
            let own_join = msg["chat"]["id"].as_i64()==Some(chat) && msg["from"]["id"].as_u64()==Some(owner)
                && msg["new_chat_members"].as_array().is_some_and(|v| v.len()==1 && v[0]["id"].as_u64()==Some(bot));
            if own_change || own_join { continue; }
            if predecessors.len() >= 6 || !(grant.earlier_call(item, owner) || grant.setup_row(item, owner)) {
                return Err("FT_ONCE_OTHER_UPDATE");
            }
            predecessors.push(item);
        }
        found.ok_or("FT_ONCE_NOT_FOUND")?
    } else { match head.as_slice() {
        [] => return Ok(Tick::Empty),
        [one] => one,
        _ => return Err(HELD),
    }};
    let offset = next_offset(row)?;
    let mut result = match poll_route(&ctx.source, row, chat)? {
        Route::Ignore => Tick::Ignored,
        Route::Member => {
            // Validate and consume an old update without running membership automations.
            let (mut uow,actor)=begin().await.map_err(|_|DENIED)?;
            let locked=store::lock(&mut uow,&actor).await.map_err(|_|DB)?;
            let now=uow.db_utc().await.map_err(|_|DB)?.value().timestamp();
            let sent=row.pointer("/chat_member/date").and_then(Value::as_i64).unwrap_or(0);
            let current=crate::core_ops::ft_projects::external_allowed(
                &locked.state,&pin.project_id,&pin.resource_id, sent,now);
            uow.rollback().await.map_err(|_|DB)?;
            let update = crate::event_inbox::ingress::normalize_live_membership(&rows)
                .map_err(|_| HELD)?
                .ok_or(HELD)?;
            if !current { Tick::Ignored } else {
            let batch = LiveMembershipBatch {
                transition: super::live_transition(&rows),
                coordinates: pin.clone(),
                subject: ticket.subject,
                session: ticket.session,
                update: Some(update.clone()),
            };
            let outcome = consume(batch).await.map_err(|_| HELD)?;
            let (mut uow, actor) = begin().await.map_err(|_| DENIED)?;
            let locked = store::lock(&mut uow, &actor).await.map_err(|_| DB)?;
            let inbox = &locked.state.event_inbox;
            let saved = inbox
                .dedup
                .get(&pin.bot_id)
                .and_then(|m| m.get(&update.update_id()))
                .and_then(|key| inbox.records.get(key))
                .ok_or(HELD)?;
            if saved.coordinates != pin || saved.update != update || saved.quarantined {
                return Err(HELD);
            }
            uow.rollback().await.map_err(|_| DB)?;
            Tick::Membership(outcome)
            }
        }
        Route::Message => {
            let (uow, _) = begin().await.map_err(|_| DENIED)?;
            let (pending, disabled_probe) = ft_commands::reserve(
                uow,
                ctx.root,
                ctx.environment,
                &pin.binding_id,
                &pin.bot_id,
                &username,
                row,
                once,
                &predecessors,
            )
            .await?;
            if let Some(t) = pending {
                // Even a credential change after reservation consumes the
                // attempt. Never retry an ambiguous sendMessage.
                let delivery = match begin().await {
                    Ok(auth) => match prepare(&ctx, auth, Some(&pin), None, None).await {
                        Ok(current) => {
                            if t.invocation.is_some() && ft_commands::still_allowed(begin().await.map_err(|_|DENIED)?.0,&t).await.is_err() {
                                None
                            } else {send(&ctx, &current, &t, &username)}
                        },
                        Err(_) => None,
                    },
                    Err(_) => None,
                };
                let (uow, _) = begin().await.map_err(|_| DENIED)?;
                let success = delivery.is_some();
                let outcome = delivery.unwrap_or(Outcome::Unknown);
                ft_commands::finish(uow, &t, outcome).await?;
                if success {
                    Tick::Sent
                } else {
                    Tick::Unknown
                }
            } else if disabled_probe {
                Tick::DisabledProbe
            } else {
                Tick::Ignored
            }
        }
    };
    // No ACK in the one-shot mode. Durable command reservation prevents
    // redelivery without consuming unrelated Telegram updates.
    if once.is_some() { return Ok(result); }
    let consent = match private_message(row) {
        Some(PrivateMessage { command: PrivateCommand::MigrationAck { .. }, .. })
            if matches!(&ctx.source, PollSource::Policy(..)) => return Err(HELD),
        Some(msg) if msg.command == PrivateCommand::MigrationNotice => {
            // A policy poll must leave the request at the queue head for Commands.
            if !matches!(&ctx.source, PollSource::Commands(_) | PollSource::GroupWatch(_)) {
                return Err(HELD);
            }
            use crate::core_ops::migration::notice;
            let job = notice::reserve(
                begin().await.map_err(|_| DENIED)?,
                &pin,
                msg.chat_id,
                msg.update_id,
                msg.sent_at,
            )
            .await?;
            if let Some(ticket) = job {
                let fresh =
                    prepare(&ctx, begin().await.map_err(|_| DENIED)?, Some(&pin), None, None).await?;
                if notice::claim(begin().await.map_err(|_| DENIED)?, &ticket).await? {
                    // The durable claim consumes this attempt even if the response is lost.
                    let delivery = fresh
                        .credential
                        .expose(|token| {
                            if fresh.coordinates != pin || ticket.chat != msg.chat_id {
                                return None;
                            }
                            verify_group_admin(&ctx, token, bot, &username, chat)?;
                            let reply = ctx
                                .client
                                .send_message(token, ticket.chat, &ticket.text, None)
                                .ok()?;
                            confirmed_notice(&reply, bot, ticket.chat, &ticket.text)
                        })
                        .ok()
                        .flatten();
                    notice::finish(begin().await.map_err(|_| DENIED)?, &ticket, delivery).await?;
                    result = if delivery.is_some() {
                        Tick::NoticeSent
                    } else {
                        Tick::NoticeUnknown
                    };
                }
            }
            None
        }
        other => other,
    };
    // ACK exactly the observed head. Telegram confirms only IDs below offset.
    // Any next item returned here remains unconfirmed for the next tick.
    let current = prepare(
        &ctx,
        begin().await.map_err(|_| DENIED)?,
        Some(&pin),
        consent,
        Some(row),
    )
    .await?;
    lease(&mut db, bot).await?;
    current
        .credential
        .expose(|token| {
            ctx.client
                .call_method(token, "getUpdates", &params(Some(offset)))
        })
        .map_err(|_| DENIED)?
        .map_err(|_| REMOTE)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ft_migration_ack_needs_direct_reply_to_bot_in_same_chat() {
        let mut row = json!({"update_id":18,"message":{"message_id":9,"date":124,
            "chat":{"type":"private","id":42},"from":{"id":42,"is_bot":false},"text":"/migration_ack"}});
        assert!(private_message(&row).is_none());
        row["message"]["reply_to_message"] = json!({"message_id":7,"date":123,
            "chat":{"type":"private","id":42},"from":{"id":9,"is_bot":true},"text":"instructions"});
        assert_eq!(private_message(&row).unwrap().command, PrivateCommand::MigrationAck {
            bot_id: 9, message_id: 7, text: "instructions".into()
        });
        row["message"]["reply_to_message"]["chat"]["id"] = json!(43);
        assert!(private_message(&row).is_none());
    }
    #[test]
    fn ft_migration_notice_only_exact_private_request() {
        let mut row = json!({"update_id":17,"message":{"message_id":4,"date":123,
            "chat":{"type":"private","id":42},"from":{"id":42,"is_bot":false},"text":"/migration_notice"}});
        assert_eq!(
            private_message(&row).unwrap().command,
            PrivateCommand::MigrationNotice
        );
        for text in [
            "/migration_notice ",
            "/migration_notice@bot",
            "/migration_notice 42",
        ] {
            row["message"]["text"] = json!(text);
            assert_eq!(private_message(&row), None);
        }
        row["message"]["text"] = json!("/migration_notice");
        row["message"]["forward_origin"] = json!({});
        assert_eq!(private_message(&row), None);
    }

    #[test]
    fn ft_migration_notice_requires_matching_private_receipt() {
        let reply = json!({"message_id":7,"date":123,"chat":{"type":"private","id":42},
            "from":{"id":9,"is_bot":true},"text":"instructions"});
        let check = |v: &Value| confirmed_notice(v, 9, 42, "instructions");
        assert_eq!(check(&reply), Some(7));
        for (field, value) in [
            ("/message_id", json!(0)),
            ("/date", json!(0)),
            ("/chat/type", json!("group")),
            ("/chat/id", json!(43)),
            ("/from/id", json!(10)),
            ("/from/is_bot", json!(false)),
            ("/text", json!("other")),
        ] {
            let mut bad = reply.clone();
            *bad.pointer_mut(field).unwrap() = value;
            assert_eq!(check(&bad), None, "{field}");
        }
    }

    #[test]
    fn ft_migration_exact_direct_choices_only() {
        let mut row = json!({"update_id":19,"message":{"message_id":5,"date":1,
            "chat":{"type":"private","id":42},"from":{"id":42,"is_bot":false}}});
        for (text, join) in [("/migration_join", true), ("/migration_leave", false)] {
            row["message"]["text"] = json!(text);
            assert_eq!(
                private_message(&row),
                Some(PrivateMessage {
                    command: PrivateCommand::Migration { join },
                    chat_id: 42,
                    update_id: 19,
                    sent_at: 1,
                })
            );
            let mut forwarded = row.clone();
            forwarded["message"]["forward_origin"] = json!({});
            assert_eq!(private_message(&forwarded), None);
        }
        for text in [
            "/migration_join ",
            "/migration_leave@bot",
            "/migration_join /warn_once",
        ] {
            row["message"]["text"] = json!(text);
            assert_eq!(private_message(&row), None);
        }
    }

    #[test]
    fn ft2012_only_direct_private_warn_once() {
        let row = json!({"update_id":17,"message":{"message_id":4,"date":123,
            "chat":{"type":"private","id":42},"from":{"id":42,"is_bot":false},"text":"/warn_once"}});
        assert_eq!(
            private_message(&row),
            Some(PrivateMessage {
                command: PrivateCommand::WarnOnce,
                chat_id: 42,
                update_id: 17,
                sent_at: 123
            })
        );
        for field in [
            "forward_origin",
            "forward_date",
            "forward_from",
            "sender_chat",
            "via_bot",
            "edit_date",
            "business_connection_id",
            "sender_business_bot",
        ] {
            let mut bad = row.clone();
            bad["message"][field] = json!({});
            assert_eq!(private_message(&bad), None, "{field}");
        }
        for (path, value) in [
            ("/message/text", json!("/warn_once ")),
            ("/message/from/is_bot", json!(true)),
            ("/message/chat/type", json!("group")),
            ("/message/from/id", json!(43)),
            ("/message/chat/id", json!(0)),
            ("/message/date", json!(0)),
            ("/update_id", json!(-1)),
            ("/update_id", json!(u64::MAX)),
        ] {
            let mut bad = row.clone();
            *bad.pointer_mut(path).unwrap() = value;
            assert_eq!(private_message(&bad), None, "{path}");
        }
        for kind in ["edited_message", "business_message"] {
            let mut bad = json!({"update_id":17});
            bad[kind] = row["message"].clone();
            assert_eq!(private_message(&bad), None);
        }
    }

    #[test]
    fn command_poll_holds_membership_before_ack() {
        let source = PollSource::Commands(ft_commands::GroupSelector {
            project: "p",
            binding: "b",
            resource: "r",
        });
        let member = json!({"update_id":42,"chat_member":{"chat":{"id":-11,"type":"group"}}});
        assert_eq!(poll_route(&source, &member, -11), Err(HELD));
        assert_eq!(poll_route(&source, &member, -22), Err(HELD));
        let message = json!({"update_id":43,"message":{"chat":{"id":-11,"type":"group"},"from":{"is_bot":false}}});
        assert_eq!(poll_route(&source, &message, -11), Ok(Route::Message));
    }
    #[test]
    fn ft2012_group_watch_routes_only_selected_membership() {
        let group = ft_commands::GroupSelector { project: "p", binding: "b", resource: "r" };
        let policy = PollSource::Policy(ActiveCredentialExpectation {
            binding_id: "b".into(), custody_receipt_id: "receipt".into(),
            binding_epoch: 1, credential_epoch: 1,
        }, "r");
        let member = json!({"update_id":42,"chat_member":{"chat":{"id":-11,"type":"supergroup"}}});
        assert_eq!(poll_route(&PollSource::Commands(group), &member, -11), Err(HELD));
        for source in [PollSource::GroupWatch(group), policy] {
            assert_eq!(poll_route(&source, &member, -11), Ok(Route::Member));
            assert_eq!(poll_route(&source, &member, -22), Err(HELD));
        }
    }

    #[test]
    fn one_queue_two_types_and_exact_ack() {
        let first = params(None);
        assert!(first.get("offset").is_none());
        assert_eq!(first["allowed_updates"], json!(["message", "chat_member"]));
        assert_eq!(first["limit"], 1);
        let row = json!({"update_id":42,"chat_member":{"chat":{"id":-11,"type":"group"}}});
        assert_eq!(route(&row, -11), Ok(Route::Member));
        assert_eq!(params(Some(next_offset(&row).unwrap()))["offset"], 43);
        assert_eq!(next_offset(&json!({"update_id":-1})), Err(HELD));
        assert_eq!(next_offset(&json!({"update_id":u64::MAX})), Err(HELD));
    }
    #[test]
    fn never_route_foreign_or_automated_messages() {
        let mut row = json!({"update_id":9,"message":{"chat":{"id":-11,"type":"supergroup"},"from":{"is_bot":false},"text":"/test"}});
        assert_eq!(route(&row, -11), Ok(Route::Message));
        assert_eq!(route(&row, -22), Ok(Route::Ignore));
        row["message"]["from"]["is_bot"] = json!(true);
        assert_eq!(route(&row, -11), Ok(Route::Ignore));
        row["message"]["from"]["is_bot"] = json!(false);
        row["message"]["sender_chat"] = json!({"id":-11});
        assert_eq!(route(&row, -11), Ok(Route::Ignore));
        row["chat_member"] = json!({});
        assert_eq!(route(&row, -11), Err(HELD));
        assert_eq!(
            route(&json!({"update_id":1,"callback_query":{}}), -11),
            Err(HELD)
        );
    }
    #[test]
    fn ft2712_require_bot_identity_and_real_message() {
        let me = json!({"id":19,"is_bot":true,"username":"DemoBot"});
        assert_eq!(verified_bot(&me, 19), Ok("DemoBot"));
        assert_eq!(verified_bot(&me, 20), Err(DENIED));
        assert_eq!(
            verified_bot(&json!({"id":19,"is_bot":false,"username":"DemoBot"}), 19),
            Err(DENIED)
        );
        let mut m = json!({"chat":{"id":-11,"type":"group"},"message_id":9,"from":me,"date":7,"text":"reply"});
        assert_eq!(confirmed(&m, 19, -11, "reply"), Some(9));
        assert_eq!(confirmed(&m, 19, -22, "reply"), None);
        assert_eq!(confirmed(&m, 20, -11, "reply"), None);
        assert_eq!(confirmed(&json!(true), 19, -11, "reply"), None);
        assert_eq!(confirmed(&m, 19, -11, "different"), None);
        m["message_id"] = json!(0);
        assert_eq!(confirmed(&m, 19, -11, "reply"), None);
    }
}

// Only a previously confirmed, now expired restored primary may be probed.
// This path cannot poll updates or perform effects. The normal poll starts over.
async fn renew<F, A, E>(ctx: &Context<'_>, begin: &mut F) -> Result<()>
where
    F: FnMut() -> A,
    A: Future<Output = std::result::Result<Auth, E>>,
{
    use crate::byob::{rotation, service};
    use crate::core_ops::{ft_projects, management_ops};
    let provider = ctx.provider.ok_or(DENIED)?;
    if std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1") {
        return Err(DENIED);
    }
    let (mut uow, actor) = begin().await.map_err(|_| DENIED)?;
    let locked = store::lock(&mut uow, &actor).await.map_err(|_| DB)?;
    let clock = uow.db_utc().await.map_err(|_| DB)?;
    let now = clock.value().timestamp();
    let state = &locked.state;
    let project = actor.tenant_id().ok_or(DENIED)?;
    let (binding, resource) = match &ctx.source {
        PollSource::Policy(e, r) => (e.binding_id.as_str(), *r),
        PollSource::Commands(g) | PollSource::GroupWatch(g) if g.project == project => (g.binding, g.resource),
        _ => return Err(DENIED),
    };
    ft_projects::verify_personal(state, actor.subject_id(), project, actor.audience(), now)?;
    let b = state.byob.bindings.get(binding).ok_or(DENIED)?;
    let r = state.byob.resources.records.get(resource).ok_or(DENIED)?;
    let expected = ActiveCredentialExpectation {
        binding_id: binding.into(), custody_receipt_id: b.custody_receipt_id.clone(),
        binding_epoch: b.epoch, credential_epoch: b.credential_epoch,
    };
    if b.project_id != project || b.id != binding || b.primary_resource_id != resource
        || r.target.binding_id != binding || r.controller_subject_id != actor.subject_id()
        || !ft_projects::renewal_due(state, project, resource, now)
        || matches!(&ctx.source, PollSource::Policy(e, _) if e != &expected)
    {
        return Err(DENIED);
    }
    let uid = owner_uid(&mut uow, &actor, decimal(&b.bot_id)?).await?;
    ft_access::load(ctx.root, ctx.environment).map_err(|e| e.code())?.ok_or(DENIED)?
        .authorize(uid).map_err(|_| DENIED)?;
    let subject = uow.current_telegram_provider_subject(&actor, &clock).await.map_err(|_| DENIED)?;
    if uid.to_string() != r.provider_actor_id || subject.telegram_user_id(&actor, &uow, &clock).map_err(|_| DENIED)? != uid {
        return Err(DENIED);
    }
    let credential = rotation::prepare_live_credential(ctx.vault, &state.byob, &state.authority,
        &actor, &uow, &expected, &clock).map_err(|_| DENIED)?;
    let pending = service::prepare_live_control_current(state, &actor, &uow, &clock, provider,
        binding, resource, r.provider_chat_id.parse().map_err(|_| DENIED)?, credential, &subject)
        .map_err(|_| DENIED)?;
    let session = actor.session_id().to_owned();
    let versions = (state.byob.version, state.authority.version,
        state.management_ops.resources.get(resource).ok_or(DENIED)?.version);
    let receipt = || -> Result<String> {
        let mut bytes = [0u8; 16];
        getrandom::getrandom(&mut bytes).map_err(|_| DB)?;
        Ok(format!("ft-renew-{:032x}", u128::from_be_bytes(bytes)))
    };
    let (completion, _) = store::write(&mut uow, &actor, locked, "FT.control.prepare.v1", receipt()?)
        .await.map_err(|_| DB)?;
    let commit = uow.commit_mfa(completion).await.map_err(|_| DB)?;
    let observed = pending.release(&commit).map_err(|_| DENIED)?.observe(provider).map_err(|_| REMOTE)?;

    let (mut uow, current) = begin().await.map_err(|_| DENIED)?;
    let mut locked = store::lock(&mut uow, &current).await.map_err(|_| DB)?;
    let clock = uow.db_utc().await.map_err(|_| DB)?;
    if versions != (locked.state.byob.version, locked.state.authority.version,
        locked.state.management_ops.resources.get(resource).ok_or(DENIED)?.version)
        || current.session_id() != session || current.subject_id() != actor.subject_id()
        || current.tenant_id() != Some(project) || !ft_projects::renewal_due(&locked.state, project, resource, clock.value().timestamp())
    {
        return Err(DENIED);
    }
    crate::byob::binding::authorize_owner(&locked.state.authority, &current, &uow, project, clock.value())
        .map_err(|_| DENIED)?;
    management_ops::renew_primary(&mut locked.state, &current, &uow, &clock, provider, observed)
        .map_err(|_| DENIED)?;
    let (completion, _) = store::write(&mut uow, &current, locked, "FT.control.renew.v1", receipt()?)
        .await.map_err(|_| DB)?;
    uow.commit_mfa(completion).await.map_err(|_| DB)?;
    Ok(())
}

pub(crate) fn execute_builtin(
    client: &TelegramBotApiClient,
    token: &str,
    t: &Pending,
    bot: u64,
) -> Option<Outcome> {
    let i = t.invocation.as_ref()?;
    let chat = t.chat_id;
    let member = |id: u64| {
        let m = client.get_chat_member(token, chat, id).ok()?;
        (m["user"]["id"].as_u64() == Some(id) && m["user"]["is_bot"] == (id == bot)).then_some(m)
    };
    let me = member(bot)?;
    let sender = member(i.actor)?;
    if me["status"] != "administrator"
        || !matches!(
            sender["status"].as_str(),
            Some("member" | "administrator" | "creator")
        )
    {
        return None;
    }
    let n = i.name.as_str();
    let target = if i.user == i.actor {
        sender
    } else {
        member(i.user)?
    };
    let status = target["status"].as_str()?;
    let change = |method: &str, params: Value| {
        (client.call_method(token, method, &params).ok()? == true).then_some(Outcome::Applied)
    };
    let params = json!({"chat_id":chat,"message_id":i.message});
    let reply = match n {
        "ban" | "unban" | "kick" | "mute" | "unmute" => {
            if me["can_restrict_members"] != true {
                return None;
            }
            let mut body = json!({"chat_id":chat,"user_id":i.user});
            let method = match n {
                "ban" | "mute" if status == "member" => {
                    let now = i64::try_from(
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .ok()?
                            .as_secs(),
                    )
                    .ok()?;
                    let remaining = i.until?.checked_sub(now)?;
                    if !(45..=30 * 86400).contains(&remaining) {
                        return None;
                    }
                    body["until_date"] = json!(i.until?);
                    if n == "mute" {
                        body["permissions"] = json!({"can_send_messages":false});
                        "restrictChatMember"
                    } else {
                        "banChatMember"
                    }
                }
                "unban"
                    if status == "kicked" && target["until_date"].as_i64() == Some(i.until?) =>
                {
                    body["only_if_banned"] = json!(true);
                    "unbanChatMember"
                }
                "kick" if status == "member" => "unbanChatMember",
                "unmute"
                    if status == "restricted"
                        && target["can_send_messages"] == false
                        && target["until_date"].as_i64() == Some(i.until?) =>
                {
                    let group = client.get_chat(token, chat).ok()?;
                    if group["id"].as_i64() != Some(chat)
                        || group["permissions"]["can_send_messages"] != true
                    {
                        return None;
                    }
                    body["permissions"] = group["permissions"].clone();
                    body["use_independent_chat_permissions"] = json!(true);
                    "restrictChatMember"
                }
                _ => return None,
            };
            let accepted = change(method, body);
            let after = member(i.user)?;
            let confirmed = match n {
                "ban" => {
                    after["status"] == "kicked" && after["until_date"].as_i64() == Some(i.until?)
                }
                "mute" => {
                    after["status"] == "restricted"
                        && after["can_send_messages"] == false
                        && after["until_date"].as_i64() == Some(i.until?)
                }
                "unmute" => {
                    after["status"] == "member"
                        || after["status"] == "restricted" && after["can_send_messages"] == true
                }
                "unban" | "kick" => after["status"] == "left",
                _ => false,
            };
            return accepted.filter(|_| confirmed);
        }
        "del"
            if me["can_delete_messages"] == true
                && !matches!(status, "creator" | "administrator") =>
        {
            return change("deleteMessage", params);
        }
        "pin" | "unpin" if me["can_pin_messages"] == true => {
            return change(
                if n == "pin" {
                    "pinChatMessage"
                } else {
                    "unpinChatMessage"
                },
                params,
            );
        }
        "warn" | "unwarn" if matches!(status, "member" | "restricted") => {
            return Some(Outcome::Applied);
        }
        "report" => return Some(Outcome::Applied),
        "info" => format!(
            "Участник {} · {}",
            i.user,
            match status {
                "administrator" => "администратор",
                "creator" => "владелец",
                "member" => "в группе",
                "restricted" => "есть ограничения",
                "left" | "kicked" => "вне группы",
                _ => return None,
            }
        ),
        "stats" => format!(
            "Участников в группе: {}",
            client
                .call_method(token, "getChatMemberCount", &json!({"chat_id":chat}))
                .ok()?
                .as_u64()?
        ),
        "admins" => {
            let list = client
                .call_method(token, "getChatAdministrators", &json!({"chat_id":chat}))
                .ok()?;
            let mut ids = Vec::new();
            for row in list.as_array()? {
                if row["user"]["is_bot"] == false
                    && row["is_anonymous"] == false
                    && matches!(row["status"].as_str(), Some("creator" | "administrator"))
                {
                    ids.push(row["user"]["id"].as_u64()?.to_string());
                }
            }
            if ids.is_empty() {
                return None;
            }
            format!("Открытый список администрации: {}", ids.join(", "))
        }
        "warns" | "rules" | "help" => t.reply.clone(),
        _ => return None,
    };
    let result = client.send_message(token, chat, &reply, None).ok()?;
    confirmed(&result, bot, chat, &reply).map(|message_id| Outcome::Success { message_id })
}
