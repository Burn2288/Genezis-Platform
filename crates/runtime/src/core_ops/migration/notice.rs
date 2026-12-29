//! A private, participant-initiated reply. A notice is neither a membership
//! observation nor proof that the participant read the message.
use super::{model::FtNotice, notice_target::target, sha256_payload_hex};
use crate::{
    event_inbox::shared::IngressCoordinates,
    identity::store::IdentityUnitOfWork,
    mfa::{MfaState, shared::VerifiedActor, store},
};
use serde_json::json;

type Auth = (IdentityUnitOfWork, VerifiedActor);
type Result<T> = std::result::Result<T, &'static str>;
const DB: &str = "FT_WORKER_STORAGE";
const DENIED: &str = "FT_WORKER_DENIED";

pub(crate) struct NoticeTicket {
    pub(crate) chat: i64,
    pub(crate) text: String,
    key: String,
    expected: FtNotice,
}

fn eligible(state: &MfaState, actor: &VerifiedActor, pin: &IngressCoordinates, chat: i64,
    update: i64, sent: i64, now: i64) -> Option<NoticeTicket> {
    let tenant = &pin.project_id;
    if state.authority.projects.get(tenant)?.owner_subject_id != actor.subject_id() {
        return None;
    }
    if !crate::core_ops::ft_projects::external_allowed(state,&pin.project_id,&pin.resource_id,sent,now) {return None}
    let (migration_id, subject_id, plan_version, text) = target(state, pin, chat, update, sent, now)?;
    let key = sha256_payload_hex("FT.migration.notice", &json!([tenant, migration_id, subject_id]));
    let expected = FtNotice {
        coordinates: pin.clone(), migration_id, subject_id, plan_version,
        update_id: update, sent_at: sent, reserved_at: now,
        attempted_at: None, confirmed_at: None, message_id: None,
        acknowledgement: None,
    };
    Some(NoticeTicket {chat, text, key, expected})
}

// Only the participant's reply is recorded. Cohort and entry decisions stay independent.
pub(crate) fn acknowledge(
    state: &mut MfaState, actor: &VerifiedActor, pin: &IngressCoordinates,
    chat: i64, update: i64, sent: i64, now: i64, message: i64, text: &str,
) -> Option<()> {
    let ticket = eligible(state, actor, pin, chat, update, sent, now)?;
    let jobs = &mut state.migration.ft_notices;
    if ticket.text != text || jobs.values().any(|other| {
        other.coordinates.bot_id == pin.bot_id && (other.update_id == update
            || other.acknowledgement.as_ref().is_some_and(|ack| ack.update_id == update))
    }) {
        return None;
    }
    record_reply(jobs.get_mut(&ticket.key)?, &ticket.expected, message)
}

fn record_reply(job: &mut FtNotice, reply: &FtNotice, message: i64) -> Option<()> {
    if job.coordinates != reply.coordinates || job.migration_id != reply.migration_id
        || job.subject_id != reply.subject_id || job.plan_version != reply.plan_version
        || job.acknowledgement.is_some() || job.update_id >= reply.update_id
        || message <= 0 || job.message_id != Some(message)
        || job.attempted_at? > job.confirmed_at? || job.confirmed_at? > reply.sent_at
    {
        return None;
    }
    job.acknowledgement = Some(super::model::FtAcknowledgement {
        update_id: reply.update_id, sent_at: reply.sent_at, recorded_at: reply.reserved_at,
    });
    Some(())
}

async fn save(mut uow: IdentityUnitOfWork, actor: VerifiedActor, locked: store::LockedMfa,
    op: &'static str) -> Result<()> {
    let mut nonce = [0; 16];
    getrandom::getrandom(&mut nonce).map_err(|_| DB)?;
    let receipt = format!("ft-notice-{:032x}", u128::from_be_bytes(nonce));
    let (done, _) = store::write(&mut uow, &actor, locked, op, receipt).await.map_err(|_| DB)?;
    uow.commit_mfa(done).await.map_err(|_| DB)?;
    Ok(())
}

pub(crate) async fn reserve((mut uow, actor): Auth, pin: &IngressCoordinates,
    chat: i64, update: i64, sent: i64) -> Result<Option<NoticeTicket>> {
    let mut locked = store::lock(&mut uow, &actor).await.map_err(|_| DB)?;
    let now = uow.db_utc().await.map_err(|_| DB)?.value().timestamp();
    let Some(ticket) = eligible(&locked.state, &actor, pin, chat, update, sent, now) else {
        uow.rollback().await.map_err(|_| DB)?;
        return Ok(None);
    };
    let jobs = &mut locked.state.migration.ft_notices;
    if let Some(old) = jobs.get(&ticket.key) {
        // Only a reservation that never crossed the send boundary can be resumed.
        if old.attempted_at.is_some() || old.message_id.is_some() || old.confirmed_at.is_some()
            || old.sent_at > sent || (old.sent_at == sent && old.update_id > update)
        {
            uow.rollback().await.map_err(|_| DB)?;
            return Ok(None);
        }
    }
    jobs.insert(ticket.key.clone(), ticket.expected.clone());
    save(uow, actor, locked, "FT.migration.notice.reserve.v1").await?;
    Ok(Some(ticket))
}

fn mark_attempt(job: &mut FtNotice, expected: &FtNotice, now: i64) -> bool {
    if job != expected || job.attempted_at.is_some() || now < job.reserved_at { return false; }
    job.attempted_at = Some(now);
    true
}

pub(crate) async fn claim((mut uow, actor): Auth, ticket: &NoticeTicket) -> Result<bool> {
    let mut locked = store::lock(&mut uow, &actor).await.map_err(|_| DB)?;
    let now = uow.db_utc().await.map_err(|_| DB)?.value().timestamp();
    let old = &ticket.expected;
    let current = eligible(&locked.state, &actor, &old.coordinates, ticket.chat, old.update_id, old.sent_at, now);
    if !current.is_some_and(|t| t.key == ticket.key && t.expected.plan_version == old.plan_version
        && t.text == ticket.text)
        || !locked.state.migration.ft_notices.get_mut(&ticket.key)
            .is_some_and(|job| mark_attempt(job, old, now))
    {
        uow.rollback().await.map_err(|_| DB)?;
        return Ok(false);
    }
    // A commit failure cannot leave the caller holding send authority.
    save(uow, actor, locked, "FT.migration.notice.attempt.v1").await?;
    Ok(true)
}

fn confirm(job: &mut FtNotice, original: &FtNotice, message: i64, now: i64) -> bool {
    let Some(attempt) = job.attempted_at else { return false };
    let mut claimed = original.clone();
    if !mark_attempt(&mut claimed, original, attempt) || job != &claimed
        || message <= 0 || now < attempt { return false; }
    job.confirmed_at = Some(now);
    job.message_id = Some(message);
    true
}

pub(crate) async fn finish((mut uow, actor): Auth, ticket: &NoticeTicket, message: Option<i64>) -> Result<()> {
    let Some(id) = message else {
        // An attempt with no receipt stays UNKNOWN even across restart or redelivery.
        return uow.rollback().await.map(|_| ()).map_err(|_| DB);
    };
    let mut locked = store::lock(&mut uow, &actor).await.map_err(|_| DB)?;
    let now = uow.db_utc().await.map_err(|_| DB)?.value().timestamp();
    let job = locked.state.migration.ft_notices.get_mut(&ticket.key).ok_or(DENIED)?;
    if !confirm(job, &ticket.expected, id, now) { return Err(DENIED); }
    save(uow, actor, locked, "FT.migration.notice.confirm.v1").await
}

#[test]
fn ft_migration_notice_is_single_use_even_without_a_receipt() {
    let original = FtNotice {
        coordinates: IngressCoordinates {
            bot_id:"1".into(), project_id:"ft-project-1".into(), binding_id:"b".into(),
            binding_version:1,binding_epoch:1,credential_epoch:1,custody_receipt_id:"custody".into(),
            resource_id:"r".into(),resource_version:1,provider_chat_id:"-1".into(),
        },
        migration_id:"p".into(), subject_id:"s".into(), plan_version:2,
        update_id:12, sent_at:11, reserved_at:14, attempted_at:None,
        confirmed_at:None, message_id:None,
        acknowledgement: None,
    };
    let mut job = original.clone();
    assert!(!confirm(&mut job, &original, 9, 15));
    assert!(mark_attempt(&mut job, &original, 15));
    assert!(!mark_attempt(&mut job, &original, 16));
    let mut other = original.clone();
    other.plan_version += 1;
    assert!(!confirm(&mut job, &other, 9, 16));
    assert!(!confirm(&mut job, &original, 0, 16));
    assert!(job.confirmed_at.is_none());
    assert!(confirm(&mut job, &original, 9, 16));
    assert!(!confirm(&mut job, &original, 10, 17));
    assert_eq!(job.message_id, Some(9));
    let mut reply = FtNotice { update_id: 13, sent_at: 17, reserved_at: 18, ..original };
    assert_eq!(record_reply(&mut job, &reply, 10), None);
    reply.plan_version += 1;
    assert_eq!(record_reply(&mut job, &reply, 9), None);
    reply.plan_version -= 1;
    assert_eq!(record_reply(&mut job, &reply, 9), Some(()));
    assert_eq!(record_reply(&mut job, &reply, 9), None);
}
