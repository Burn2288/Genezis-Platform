//! One-shot polling never moves Telegram's offset. Inspect earlier calls only
//! when the same participant already received a confirmed reply in this group.
use super::*;

impl Once {
    // The operator identifies the previous successful bot reply. The only
    // intervening messages allowed are those of this specific FT setup.
    pub(crate) fn setup_row(&self, row: &Value, owner: u64) -> bool {
        let (Some(reply), Some(sender)) = (self.setup_reply_id, self.sender_uid) else { return false };
        if sender == 0 || sender == owner || reply <= 1 || reply > self.message_id.saturating_sub(4)
            || row.as_object().is_none_or(|o| o.len() != 2)
            || !row["update_id"].as_u64().is_some_and(|id| id > 0)
        { return false; }
        let m = &row["message"];
        let Some(id) = m["message_id"].as_i64() else { return false };
        if m["chat"]["id"].as_i64() != Some(self.target.chat_id) || m["chat"]["type"] != "supergroup"
            || m["from"]["is_bot"] != false || m.get("via_bot").is_some()
            || m.get("forward_origin").is_some() || m.get("sender_chat").is_some()
        { return false; }
        if id == reply + 3 {
            return m["from"]["id"].as_u64() == Some(sender) && m.get("text").is_none()
                && m["new_chat_members"].as_array().is_some_and(|v| v.len() == 1
                    && v[0]["id"].as_u64() == Some(sender) && v[0]["is_bot"] == false);
        }
        [reply - 1, reply + 1, reply + 2].contains(&id)
            && m["from"]["id"].as_u64() == Some(owner) && m["text"] == "/ftcheck"
            && m.get("new_chat_members").is_none()
    }

    fn check_setup(&self, commands: &CommandState, rows: &[&Value], current: &Value, owner: u64) -> Result<()> {
        let held = "FT_ONCE_OTHER_UPDATE";
        let reply = self.setup_reply_id.ok_or(held)?;
        let mut receipts = commands.deliveries.values().filter(|d| d.message_id == Some(reply)
            && commands.revisions.iter().any(|v| v.operation_id == d.revision_id
                && v.target == self.target && v.actor == self.actor && v.name == "/ftcheck"
                && v.version == 2 && v.op == Op::Enable && v.enabled));
        let receipt = receipts.next().ok_or(held)?;
        if receipts.next().is_some() || receipt.status != Phase::Success
            || !receipt.finished_at.is_some_and(|end| end >= receipt.started_at) { return Err(held); }
        let mut previous = (0, 0);
        for row in rows {
            let update = row["update_id"].as_u64().ok_or(held)?;
            let msg = row["message"]["message_id"].as_i64().ok_or(held)?;
            if !self.setup_row(row, owner) || update <= previous.0 || msg <= previous.1
                || update >= current["update_id"].as_u64().ok_or(held)?
                || (msg < reply && update != receipt.update_id)
                || (msg > reply && (update <= receipt.update_id
                    || commands.deliveries.contains_key(&format!("{}:{update}", self.target.bot_id))))
            { return Err(held); }
            previous = (update, msg);
        }
        Ok(())
    }

    pub(crate) fn earlier_call(&self, row: &Value, owner: u64) -> bool {
        let Some(id) = row["message"]["message_id"].as_i64() else { return false };
        self.sender_uid.is_some_and(|sender| sender > 0 && sender != owner)
            && id > 0 && id < self.message_id && self.matches_call(row, owner, id)
    }

    pub(super) fn check_history(
        &self, commands: &CommandState, rows: &[&Value], current: &Value, owner: u64,
    ) -> Result<()> {
        let prefix = rows.iter().take_while(|r| self.setup_row(r, owner)).count();
        if prefix > 0 {
            self.check_setup(commands, &rows[..prefix], rows.get(prefix).copied().unwrap_or(current), owner)?;
        }
        let rows = &rows[prefix..];
        if rows.is_empty() { return Ok(()); }
        let held = "FT_UPDATE_HELD";
        let latest = commands.latest(&self.target, "/ftcheck").ok_or(held)?;
        let current_id = current["update_id"].as_u64().ok_or(held)?;
        if latest.operation_id != self.revision || !matches!(latest.version, 4 | 5)
            || latest.actor != self.actor || rows.len() > 2 {
            return Err(held);
        }
        let mut previous = (0, 0, 2);
        for row in rows {
            let id = row["update_id"].as_u64().ok_or(held)?;
            let message = row["message"]["message_id"].as_i64().ok_or(held)?;
            if !self.earlier_call(row, owner) || id <= previous.0 || id >= current_id
                || message <= previous.1 {
                return Err(held);
            }
            let key = format!("{}:{id}", self.target.bot_id);
            let receipt = commands.deliveries.get(&key).ok_or(held)?;
            let rev = commands.revisions.iter().find(|r| r.operation_id == receipt.revision_id)
                .ok_or(held)?;
            if receipt.update_id != id || receipt.status != Phase::Success
                || !receipt.message_id.is_some_and(|reply| reply > 0)
                || !receipt.finished_at.is_some_and(|end| end >= receipt.started_at)
                || rev.target != self.target || rev.actor != self.actor || rev.name != "/ftcheck"
                || rev.op != Op::Save || !rev.enabled || !rev.buttons.is_empty()
                || rev.version <= previous.2 || rev.version >= latest.version {
                return Err(held);
            }
            previous = (id, message, rev.version);
        }
        Ok(())
    }
}

#[test]
fn ft_once_history_requires_same_sender_and_confirmed_earlier_revision() {
    let mut state = CommandState::default();
    let t = super::tests::target_fixture();
    let actor = "subj-tg-11";
    let change = |s: &mut CommandState, version, op| {
        s.change(t.clone(), actor, Request {
            op, project_id: t.project_id.clone(), resource_id: t.resource_id.clone(),
            binding_id: t.binding_id.clone(), name: Some("/ftcheck".into()),
            reply: (op == Op::Save).then(|| format!("answer {version}")),
            buttons: None, expected_version: Some(version),
        }, 10).unwrap();
    };
    change(&mut state, 0, Op::Save);
    change(&mut state, 1, Op::Enable);
    let call = |id, sender| json!({"update_id":id,"message":{"message_id":id,"text":"/ftcheck",
        "chat":{"id":t.chat_id,"type":"supergroup"},"from":{"id":sender,"is_bot":false}}});
    let old = call(3, 11);
    let initial = state.claim(&t, actor, "DemoBot", &old, 11).unwrap().unwrap();
    state.settle(&initial, Outcome::Success { message_id: 4 }, 12).unwrap();
    change(&mut state, 2, Op::Save);
    let mut probe = Once {
        target:t.clone(), actor:actor.into(), sender_uid:Some(22), setup_reply_id:Some(4),
        revision:state.latest(&t, "/ftcheck").unwrap().operation_id.clone(),
        message_id:8, issued:1, expires:20,
    };
    let join = json!({"update_id":7,"message":{"message_id":7,"chat":{"id":t.chat_id,"type":"supergroup"},
        "from":{"id":22,"is_bot":false},"new_chat_members":[{"id":22,"is_bot":false}]}});
    let current = call(8,22);
    assert_eq!(probe.check_history(&state, &[&old,&call(5,11),&call(6,11),&join], &current, 11), Ok(()));
    assert!(probe.check_history(&state, &[&call(5,33)], &current, 11).is_err());
    assert!(probe.check_history(&state, &[&call(6,11),&call(5,11)], &current, 11).is_err());
    probe.setup_reply_id = None;
    assert!(probe.check_history(&state, &[&old], &current, 11).is_err());
    state.deliveries.clear();
    let first = call(3, 22);
    let next = call(5, 22);
    let ticket = state.claim(&t, actor, "DemoBot", &first, 11).unwrap().unwrap();
    change(&mut state, 3, Op::Save);
    let grant = Once {
        target: t.clone(), actor: actor.into(), sender_uid: Some(22),
        revision: state.latest(&t, "/ftcheck").unwrap().operation_id.clone(),
        setup_reply_id: None, message_id: 5, issued: 1, expires: 20,
    };
    assert!(grant.check_history(&state, &[&first], &next, 11).is_err());
    state.settle(&ticket, Outcome::Success { message_id: 4 }, 12).unwrap();
    assert_eq!(grant.check_history(&state, &[&first], &next, 11), Ok(()));
    assert!(grant.check_history(&state, &[&call(3, 23)], &next, 11).is_err());
    assert!(grant.check_history(&state, &[&first, &first], &next, 11).is_err());
    state.deliveries.get_mut(&ticket.key).unwrap().status = Phase::Unknown;
    assert!(grant.check_history(&state, &[&first], &next, 11).is_err());
}
