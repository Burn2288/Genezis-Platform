//! Fixed group commands. Reuse the owner's revision CAS, target epochs and durable update fence.
use super::*;
const NAMES: &[&str] = &[
    "ban", "unban", "mute", "unmute", "warn", "unwarn", "warns", "kick", "del", "info", "rules",
    "help", "report", "admins", "stats", "pin", "unpin",
];
fn key(name: &str) -> String {
    format!("builtin:{name}")
}
fn builtin(name: &str) -> Option<&str> {
    name.strip_prefix("builtin:").filter(|n| NAMES.contains(n))
}
fn ranked(n: &str) -> bool {
    matches!(
        n,
        "warn" | "del" | "mute" | "unmute" | "kick" | "ban" | "unban"
    )
}

pub(crate) fn moderation_enabled(state: &MfaState, project: &str, command: &str) -> bool {
    if !ranked(command) || crate::core_ops::ft_projects::is_archived(state, project) {
        return false;
    }
    let mut active = state
        .byob
        .bindings
        .values()
        .filter(|b| b.project_id == project && b.status == BindingStatus::Active);
    let Some(b) = active.next() else { return false };
    if active.next().is_some() {
        return false;
    }
    state
        .ft_commands
        .revisions
        .iter()
        .rev()
        .find(|r| {
            let t = &r.target;
            r.name == key(command)
                && t.project_id == project
                && t.binding_id == b.id
                && t.bot_id == b.bot_id
                && t.resource_id == b.primary_resource_id
                && t.binding_version == b.version
                && t.binding_epoch == b.epoch
                && t.credential_epoch == b.credential_epoch
                && t.ownership_epoch == b.ownership_epoch
        })
        .is_some_and(|r| {
            r.enabled
                && state.authority.projects.get(project).is_some_and(|p| {
                    p.owner_subject_id == r.actor && p.status == ProjectStatus::Active
                })
        })
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Invocation {
    pub(crate) name: String,
    pub(crate) actor: u64,
    pub(crate) user: u64,
    pub(crate) message: i64,
    pub(crate) seconds: Option<i64>,
    pub(crate) created: i64,
    #[serde(default)]
    pub(crate) until: Option<i64>,
}
impl CommandState {
    pub(super) fn configure(&mut self, t: Target, actor: &str, q: Request, now: i64) -> Result<()> {
        let name = q.name.as_deref().and_then(builtin).ok_or(INVALID)?;
        let id = key(name);
        let old = self.latest(&t, &id);
        let enabled = q.op == Op::Enable;
        let version = old.map_or(0, |r| r.version);
        if !matches!(q.op, Op::Enable | Op::Disable)
            || q.buttons.is_some()
            || q.expected_version != Some(version)
            || enabled == old.is_some_and(|r| r.enabled)
            || self
                .latest(&t, &format!("/{name}"))
                .is_some_and(|r| r.op != Op::Delete)
            || old.is_some_and(|r| r.actor != actor)
        {
            return Err(CONFLICT);
        }
        let reply = match (name, enabled, q.reply) {
            ("rules", true, Some(text))
                if !text.trim().is_empty()
                    && text.chars().count() <= 1024
                    && !text.contains('\0') =>
            {
                text
            }
            ("rules", true, _) => return Err(INVALID),
            (_, _, None) => old.map(|r| r.reply.clone()).unwrap_or_default(),
            _ => return Err(INVALID),
        };
        self.revisions.push(Revision {
            target: t,
            actor: actor.into(),
            at: now,
            operation_id: fresh("ft-catalog")?,
            op: q.op,
            name: id,
            buttons: vec![],
            reply,
            enabled,
            version: version.checked_add(1).ok_or(CONFLICT)?,
        });
        Ok(())
    }
    pub(super) fn catalog(&self, t: &Target) -> Value {
        let names: BTreeMap<_, _> = self
            .revisions
            .iter()
            .filter(|r| r.target == *t && builtin(&r.name).is_some())
            .map(|r| (&r.operation_id, &r.name))
            .collect();
        let mut last = BTreeMap::new();
        let mut reports = vec![];
        for d in self.deliveries.values() {
            let Some(name) = names.get(&d.revision_id) else {
                continue;
            };
            let entry = last.entry(*name).or_insert(d);
            if (entry.started_at, entry.update_id) < (d.started_at, d.update_id) {
                *entry = d
            }
            if d.status == Phase::Success && **name == "builtin:report" {
                if let Some(i) = &d.invocation {
                    reports.push((d.started_at, i.message));
                }
            }
        }
        reports.sort_unstable_by(|a, b| b.cmp(a));
        reports.truncate(20);
        let rows:Vec<_>=NAMES.iter().map(|name|{
            let id=key(name);
            let r=self.latest(t,&id);
            json!({"name":name,"enabled":r.is_some_and(|v|v.enabled),"version":r.map_or(0,|v|v.version),
                "rules":r.map(|v|&v.reply),"last":last.get(&id).map(|d|json!({"at":d.started_at,"status":d.status})),
                "custom":self.latest(t,&format!("/{name}")).is_some_and(|v|v.op!=Op::Delete)})
        }).collect();
        json!({"items":rows,"reports":reports})
    }
    fn count(&self, t: &Target, user: u64) -> i64 {
        let ids: std::collections::BTreeSet<_> = self
            .revisions
            .iter()
            .filter(|r| r.target == *t)
            .map(|r| &r.operation_id)
            .collect();
        self.deliveries
            .values()
            .filter(|d| d.status == Phase::Success && ids.contains(&d.revision_id))
            .filter_map(|d| d.invocation.as_ref())
            .filter(|i| i.user == user)
            .map(|i| match i.name.as_str() {
                "warn" => 1,
                "unwarn" => -1,
                _ => 0,
            })
            .sum()
    }
}

fn parse(m: &Value, chat: i64, username: &str, now: i64) -> Option<Invocation> {
    let text = m["text"].as_str()?;
    let mut parts = text.split_whitespace();
    let token = parts.next()?.strip_prefix('/')?;
    let name = match token.split_once('@') {
        Some((n, u)) if !username.is_empty() && u.eq_ignore_ascii_case(username) => n,
        Some(_) => return None,
        None => token,
    };
    let created = m["date"].as_i64()?;
    if !NAMES.contains(&name)
        || !text.starts_with('/')
        || !(0..120).contains(&now.checked_sub(created)?)
        || m["chat"]["id"].as_i64() != Some(chat)
        || !matches!(m["chat"]["type"].as_str(), Some("group" | "supergroup"))
        || [
            "sender_chat",
            "via_bot",
            "forward_origin",
            "edit_date",
            "is_automatic_forward",
        ]
        .iter()
        .any(|k| m.get(k).is_some())
        || m["from"]["is_bot"] != false
        || m["message_id"].as_i64()? <= 0
    {
        return None;
    }
    let actor = m["from"]["id"].as_u64().filter(|v| *v > 0)?;
    let seconds = if name == "mute" {
        if m["chat"]["type"] != "supergroup" {
            return None;
        }
        let minutes = parts.next().unwrap_or("10").parse::<i64>().ok()?;
        if !(1..=1440).contains(&minutes) {
            return None;
        }
        Some(minutes * 60)
    } else if name == "ban" {
        let minutes = parts.next().unwrap_or("1440").parse::<i64>().ok()?;
        if !(1..=43200).contains(&minutes) {
            return None;
        }
        Some(minutes * 60)
    } else {
        None
    };
    if parts.next().is_some() {
        return None;
    }
    let (user, message) = match m.get("reply_to_message") {
        Some(r)
            if ranked(name)
                || matches!(
                    name,
                    "report" | "unwarn" | "pin" | "unpin" | "info" | "warns"
                ) =>
        {
            if r["chat"]["id"].as_i64() != Some(chat)
                || r["from"]["is_bot"] != false
                || r.get("sender_chat").is_some()
            {
                return None;
            }
            (
                r["from"]["id"].as_u64().filter(|v| *v > 0)?,
                r["message_id"].as_i64().filter(|v| *v > 0)?,
            )
        }
        _ if ranked(name) || matches!(name, "report" | "unwarn" | "pin" | "unpin") => return None,
        _ => (actor, m["message_id"].as_i64()?),
    };
    if actor == user && (ranked(name) || matches!(name, "report" | "unwarn")) {
        return None;
    }
    Some(Invocation {
        name: name.into(),
        actor,
        user,
        message,
        seconds,
        created,
        until: None,
    })
}

pub(super) fn permits(s: &MfaState, t: &Target, i: &Invocation, now: i64) -> bool {
    let n = i.name.as_str();
    let actor = crate::core_ops::telegram_auth::telegram_subject_id(i.actor);
    let user = crate::core_ops::telegram_auth::telegram_subject_id(i.user);
    let project = &t.project_id;
    let Some(owner) = s
        .authority
        .projects
        .get(project)
        .map(|p| &p.owner_subject_id)
    else {
        return false;
    };
    if !s
        .ft_commands
        .latest(t, &key(n))
        .is_some_and(|r| r.enabled && r.actor == *owner && r.at <= i.created)
        || !crate::core_ops::ft_projects::external_allowed(
            s,
            project,
            &t.resource_id,
            i.created,
            now,
        )
        || !(0..120).contains(&now.saturating_sub(i.created))
    {
        return false;
    }
    if matches!(n, "info" | "rules" | "help" | "report" | "stats")
        || n == "warns" && i.actor == i.user
    {
        return true;
    }
    let Some(member) = s.authority.membership(project, &actor) else {
        return false;
    };
    let scope = Scope::Resource {
        project_id: project.clone(),
        resource_id: t.resource_id.clone(),
    };
    if member.status != Status::Active
        || policy::authorize_member(
            &s.authority,
            &actor,
            member.role,
            Action::ModerationRestrict,
            &scope,
            now,
        )
        .is_err()
    {
        return false;
    }
    if matches!(n, "ban" | "unban" | "kick" | "mute" | "unmute") {
        use crate::core_ops::moderation::{
            effective::evaluate_effective_subject, model::EffectiveState,
        };
        let current = evaluate_effective_subject(
            &s.entry,
            &s.moderation,
            project,
            &t.resource_id,
            &user,
            now,
        );
        if current.effective_state != EffectiveState::Unrestricted || current.raise_rights_deferred
        {
            return false;
        }
    }
    if ranked(n) {
        return user != *owner
            && moderation_enabled(s, project, n)
            && crate::core_ops::moderation::ranks::allows(
                s,
                project,
                &t.resource_id,
                &actor,
                &user,
                n,
                i.seconds,
                now,
            );
    }
    actor == *owner
}

pub(super) fn claim(
    s: &mut MfaState,
    t: &Target,
    username: &str,
    update: &Value,
    now: i64,
) -> Result<Option<Pending>> {
    let Some(mut i) = parse(&update["message"], t.chat_id, username, now) else {
        return Ok(None);
    };
    let id = update["update_id"].as_u64().ok_or(INVALID)?;
    let k = format!("{}:{id}", t.bot_id);
    let n = i.name.as_str();
    if s.ft_commands.deliveries.contains_key(&k) || !permits(s, t, &i, now) {
        return Ok(None);
    }
    let cmds = &mut s.ft_commands;
    // Match an inverse operation only to our last confirmed sanction in this binding.
    // A finite expiry also lets us compare the provider state before lifting it.
    i.until = match n {
        "mute" | "ban" => Some(now.checked_add(i.seconds.ok_or(INVALID)?).ok_or(INVALID)?),
        "unmute" | "unban" => {
            let apply = if n == "unmute" { "mute" } else { "ban" };
            let previous = cmds
                .deliveries
                .values()
                .filter(|d| {
                    d.invocation
                        .as_ref()
                        .is_some_and(|x| x.user == i.user && (x.name == apply || x.name == n))
                        && cmds
                            .revisions
                            .iter()
                            .any(|r| r.operation_id == d.revision_id && r.target == *t)
                })
                .max_by_key(|d| (d.started_at, d.update_id));
            let Some(expiry) = previous
                .filter(|d| d.status == Phase::Success)
                .and_then(|d| d.invocation.as_ref())
                .filter(|x| x.name == apply)
                .and_then(|x| x.until)
                .filter(|e| *e > now)
            else {
                return Ok(None);
            };
            Some(expiry)
        }
        _ => None,
    };
    let v = cmds.latest(t, &key(n)).ok_or(DENIED)?;
    let reply = match n {
        "rules" => v.reply.clone(),
        "help" => format!(
            "Команды группы: {}",
            NAMES
                .iter()
                .filter(|name| cmds.latest(t, &key(name)).is_some_and(|r| r.enabled))
                .map(|n| format!("/{n}"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        "warns" => format!("Предупреждений: {}", cmds.count(t, i.user)),
        "unwarn" if cmds.count(t, i.user) <= 0 => return Ok(None),
        _ => String::new(),
    };
    let operation_id = fresh("ft-native")?;
    let ticket = Pending {
        invocation: Some(i.clone()),
        bot_id: t.bot_id.clone(),
        chat_id: t.chat_id,
        reply,
        reply_markup: None,
        binding_id: t.binding_id.clone(),
        binding_version: t.binding_version,
        binding_epoch: t.binding_epoch,
        credential_epoch: t.credential_epoch,
        resource_id: t.resource_id.clone(),
        project_id: t.project_id.clone(),
        key: k.clone(),
        operation_id: operation_id.clone(),
    };
    let delivery = Delivery {
        invocation: Some(i),
        operation_id,
        revision_id: v.operation_id.clone(),
        update_id: id,
        started_at: now,
        finished_at: None,
        status: Phase::Pending,
        message_id: None,
    };
    cmds.deliveries.insert(k, delivery);
    Ok(Some(ticket))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_reply_is_direct_fresh_and_scoped() {
        let mut m = json!({"message_id":5,"date":30,"chat":{"id":-1,"type":"supergroup"},"from":{"id":42,"is_bot":false},"text":"/mute@groupBot 15","reply_to_message":{"message_id":4,"chat":{"id":-1},"from":{"id":33,"is_bot":false}}});
        let i = parse(&m, -1, "groupbot", 31).unwrap();
        assert_eq!((i.user, i.message, i.seconds), (33, 4, Some(900)));
        assert!(parse(&m, -1, "other", 31).is_none());
        assert!(parse(&m, -1, "groupbot", 150).is_none());
        m["text"] = json!("/ban");
        assert_eq!(parse(&m, -1, "groupbot", 31).unwrap().seconds, Some(86400));
        m["text"] = json!("/ban 43201");
        assert!(parse(&m, -1, "groupbot", 31).is_none());
        m["text"] = json!("/ban 15");
        m["reply_to_message"]["chat"]["id"] = json!(-2);
        assert!(parse(&m, -1, "groupbot", 31).is_none());
        m["text"] = json!("/ban 42");
        assert!(parse(&m, -1, "groupbot", 31).is_none());
        m["text"] = json!("/stats");
        m["sender_chat"] = json!({});
        assert!(parse(&m, -1, "groupbot", 31).is_none());
    }
    #[test]
    fn catalog_default_off_cas_and_reload() {
        let mut c = CommandState::default();
        let t = super::super::tests::target_fixture();
        let q = |name: &str| Request {
            project_id: t.project_id.clone(),
            resource_id: t.resource_id.clone(),
            binding_id: t.binding_id.clone(),
            name: Some(key(name)),
            expected_version: Some(0),
            op: Op::Enable,
            buttons: None,
            reply: None,
        };
        assert!(
            c.catalog(&t)["items"]
                .as_array()
                .unwrap()
                .iter()
                .all(|v| v["enabled"] == false)
        );
        assert!(c.change(t.clone(), "owner", q("slowmode"), 1).is_err());
        assert!(c.change(t.clone(), "owner", q("rules"), 1).is_err());
        c.change(t.clone(), "owner", q("help"), 1).unwrap();
        assert!(c.change(t.clone(), "owner", q("help"), 2).is_err());
        let saved: CommandState = serde_json::from_value(json!(c)).unwrap();
        assert!(
            saved.catalog(&t)["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v["name"] == "help" && v["enabled"] == true)
        );
        assert_eq!(saved.view(&t)["commands"], json!([]));
    }
}

#[test]
fn catalog_loopback_pin_requires_live_right_and_true_receipt() {
    use crate::byob::resources::live_tests::mock_api;
    use crate::event_inbox::shared::ft_command_worker::execute_builtin;
    for (right, ok) in [(false, false), (true, false), (true, true)] {
        let mut replies = vec![
            (
                "getChatMember",
                json!({"ok":true,"result":{"user":{"id":123,"is_bot":true},"status":"administrator","can_pin_messages":right}}),
            ),
            (
                "getChatMember",
                json!({"ok":true,"result":{"user":{"id":42,"is_bot":false},"status":"creator"}}),
            ),
            (
                "getChatMember",
                json!({"ok":true,"result":{"user":{"id":33,"is_bot":false},"status":"member"}}),
            ),
        ];
        if right {
            replies.push(("pinChatMessage", json!({"ok":true,"result":ok})))
        }
        let (client, server) = mock_api(replies);
        let ticket = Pending {
            invocation: Some(Invocation {
                name: "pin".into(),
                actor: 42,
                user: 33,
                message: 8,
                seconds: None,
                created: 30,
                until: None,
            }),
            bot_id: "123".into(),
            chat_id: -100,
            reply: String::new(),
            reply_markup: None,
            binding_id: "b".into(),
            binding_version: 2,
            binding_epoch: 1,
            credential_epoch: 1,
            resource_id: "r".into(),
            project_id: "p".into(),
            key: "k".into(),
            operation_id: "op".into(),
        };
        let result = execute_builtin(&client, "isolated-mock-credential", &ticket, 123);
        assert_eq!(matches!(result, Some(Outcome::Applied)), ok);
        let sent = server.join().unwrap();
        if right {
            assert_eq!(sent[3], json!({"chat_id":-100,"message_id":8}))
        }
    }
}

#[test]
fn catalog_unban_preserves_foreign_sanction_and_requires_readback() {
    use crate::byob::resources::live_tests::mock_api;
    use crate::event_inbox::shared::ft_command_worker::execute_builtin;
    for (expiry, after, success) in [
        (200, "left", false),
        (100, "kicked", false),
        (100, "left", true),
    ] {
        let mut replies = vec![
            (
                "getChatMember",
                json!({"ok":true,"result":{"user":{"id":123,"is_bot":true},"status":"administrator","can_restrict_members":true}}),
            ),
            (
                "getChatMember",
                json!({"ok":true,"result":{"user":{"id":42,"is_bot":false},"status":"creator"}}),
            ),
            (
                "getChatMember",
                json!({"ok":true,"result":{"user":{"id":33,"is_bot":false},"status":"kicked","until_date":expiry}}),
            ),
        ];
        if expiry == 100 {
            replies.push(("unbanChatMember", json!({"ok":true,"result":true})));
            replies.push((
                "getChatMember",
                json!({"ok":true,"result":{"user":{"id":33,"is_bot":false},"status":after}}),
            ));
        }
        let (client, server) = mock_api(replies);
        let ticket = Pending {
            invocation: Some(Invocation {
                name: "unban".into(),
                actor: 42,
                user: 33,
                message: 8,
                seconds: None,
                created: 30,
                until: Some(100),
            }),
            bot_id: "123".into(),
            chat_id: -100,
            reply: String::new(),
            reply_markup: None,
            binding_id: "b".into(),
            binding_version: 2,
            binding_epoch: 1,
            credential_epoch: 1,
            resource_id: "r".into(),
            project_id: "p".into(),
            key: "k".into(),
            operation_id: "op".into(),
        };
        let result = execute_builtin(&client, "isolated-mock-credential", &ticket, 123);
        assert_eq!(matches!(result, Some(Outcome::Applied)), success);
        let sent = server.join().unwrap();
        if expiry == 100 {
            assert_eq!(
                sent[3],
                json!({"chat_id":-100,"user_id":33,"only_if_banned":true})
            )
        }
    }
}
