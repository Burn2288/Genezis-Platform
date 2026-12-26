//! Commit-gated effect adapters. Network calls occur only outside SQL.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum Scenario {
    Live,
    Confirmed,
    TemporaryThenConfirmed,
    Ambiguous,
}
pub(crate) fn scenario_for_user(id: &str) -> Option<Scenario> {
    match id {
        "170001" => Some(Scenario::Confirmed),
        "170002" => Some(Scenario::TemporaryThenConfirmed),
        "170003" => Some(Scenario::Ambiguous),
        _ => None,
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DispatchIdentity {
    pub(crate) effect_id: String,
    pub(crate) operation_id: String,
    pub(crate) intent_digest: String,
    pub(crate) attempt_id: String,
    pub(crate) fence: u64,
    pub(crate) attempt_number: u32,
    pub(crate) scenario: Scenario,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum AdapterOutcome {
    Confirmed,
    TemporaryNonApplication,
    AmbiguousPossibleExecution,
}
#[cfg(target_os = "linux")]
#[allow(dead_code)]
mod isolated {
    use super::*;
    use crate::{
        identity::store::{IdentityUnitOfWork, UowBinding},
        mfa::shared::{MfaError, MfaResult},
        postgres::unit_of_work::CommitReceipt,
    };
    use std::{collections::BTreeMap, sync::Mutex};

    fn fresh_adapter_receipt_id() -> MfaResult<String> {
        let mut bytes = [0u8; 16];
        getrandom::getrandom(&mut bytes).map_err(|_| MfaError::StorageUnavailable)?;
        Ok(format!(
            "dev17-adapter.{}",
            bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
        ))
    }
    /// Created by S2 ONLY while persisting SEND_STARTED after actual S3 guard.
    /// Not executable until matching kernel commit evidence releases it.
    pub(crate) struct PendingExecution {
        identity: DispatchIdentity,
        binding: UowBinding,
        live: Option<LiveDispatch>,
    }
    impl PendingExecution {
        pub(crate) fn new(identity: DispatchIdentity, uow: &IdentityUnitOfWork) -> Self {
            Self {
                identity,
                binding: uow.binding(),
                live: None,
            }
        }
        /// Attach the actual stored effect under the SAME current dispatch
        /// permit/UOW used by runner::start_send, before committing SEND_STARTED.
        /// No endpoint can supply an action/chat independently of that permit.
        pub(crate) fn for_live_effect(
            mut self,
            effect: &crate::effect_outbox::model::Effect,
            permit: &crate::effect_outbox::authorization::DispatchPermit<'_>,
            byob: &crate::byob::model::ByobState,
            uow: &IdentityUnitOfWork,
            clock: &crate::identity::store::DbUtc,
        ) -> MfaResult<Self> {
            if !uow.matches_binding(&self.binding)
                || self.identity.effect_id != effect.id
                || self.identity.operation_id != effect.operation_id
                || self.identity.intent_digest != effect.normalized_digest
                || self.identity.fence != effect.fence
            {
                return Err(MfaError::Denied);
            }
            permit
                .ensure_for(effect, uow, clock)
                .map_err(|_| MfaError::Denied)?;
            if matches!(
                &effect.intent,
                crate::effect_outbox::model::EffectIntent::Live {
                    action: crate::effect_outbox::model::LiveAction::ApproveJoinRequest
                        | crate::effect_outbox::model::LiveAction::DeclineJoinRequest,
                    ..
                }
            ) && !permit
                .snapshot()
                .grant
                .actions
                .contains(&crate::authority::model::Action::AccessManage)
            {
                return Err(MfaError::Denied);
            }
            let resource=byob.resources.records.get(&effect.authority.coordinates.resource_id).ok_or(MfaError::Denied)?;
            if effect.warning.is_some() {
                if !resource.rights.is_administrator || !resource.rights.can_restrict_members {
                    return Err(MfaError::Denied);
                }
            } else if !live_rights_allow(&effect.intent, &resource.rights) {
                return Err(MfaError::Denied);
            }
            self.live = Some(LiveDispatch::from_effect(
                effect,
                clock.value().timestamp(),
            )?);
            Ok(self)
        }
        pub(crate) fn release(self, commit: &CommitReceipt) -> MfaResult<CommittedExecution> {
            if !self.binding.matches_commit(commit) {
                return Err(MfaError::Denied);
            }
            Ok(CommittedExecution {
                identity: self.identity,
                live: self.live,
            })
        }
    }
    pub(crate) struct CommittedExecution {
        identity: DispatchIdentity,
        live: Option<LiveDispatch>,
    }
    /// Private immutable mapping of the stored intent. No arbitrary action
    /// selector, target, permissions or token can be attached after commit.
    struct LiveDispatch {
        bot_id: u64,
        chat_id: i64,
        user_id: u64,
        until_date: i64,
        action_kind: &'static str,
        message_id: Option<i64>,
        warning: Option<crate::effect_outbox::model::WarningDelivery>,
    }
    impl LiveDispatch {
        fn from_effect(effect: &crate::effect_outbox::model::Effect, now: i64) -> MfaResult<Self> {
            use crate::effect_outbox::model::LiveAction;
            use crate::{effect_outbox::model::EffectIntent, rules::model::RuleAction};
            if !effect.intent.validate() {
                return Err(MfaError::InvalidInput);
            }
            if effect.warning.as_ref().is_some_and(|w| !w.valid(effect, now)) {
                return Err(MfaError::Denied);
            }
            let (action_kind, duration, message_id) = match &effect.intent {
                EffectIntent::AutomaticRule { action: RuleAction::Warn, .. }
                    if effect.warning.is_some() => ("rule_warning", 0, None),
                EffectIntent::AutomaticRule {
                    action:
                        RuleAction::Restrict {
                            duration_seconds, ..
                        },
                    ..
                }
                | EffectIntent::Live {
                    action: LiveAction::RestrictChatMember { duration_seconds },
                    ..
                } if *duration_seconds >= 30 => ("restrict_chat_member", *duration_seconds, None),
                EffectIntent::Live { action: LiveAction::EntryMute { until, .. }, .. } => {
                    let seconds = until.checked_sub(now).filter(|n| (60..=2592000).contains(n))
                        .ok_or(MfaError::Denied)?;
                    ("entry_mute", seconds as u32, None)
                }
                EffectIntent::Live { action: LiveAction::EntryLiftRead { .. }, .. } =>
                    ("entry_lift_read", 0, None),
                EffectIntent::Live {
                    action: LiveAction::ApproveJoinRequest,
                    ..
                } => ("approve_join_request", 0, None),
                EffectIntent::Live {
                    action: LiveAction::DeclineJoinRequest,
                    ..
                } => ("decline_join_request", 0, None),
                EffectIntent::Live {
                    action: LiveAction::DeleteMessage { message_id },
                    ..
                } => ("delete_message", 0, Some(*message_id)),
                _ => return Err(MfaError::Denied),
            };
            let coordinates = &effect.authority.coordinates;
            let bot_id = coordinates
                .bot_id
                .parse::<u64>()
                .ok()
                .filter(|id| *id > 0)
                .ok_or(MfaError::InvalidInput)?;
            let user_id = effect
                .intent
                .provider_user_id()
                .parse::<u64>()
                .ok()
                .filter(|id| *id > 0)
                .ok_or(MfaError::InvalidInput)?;
            let chat_id = coordinates
                .provider_chat_id
                .parse::<i64>()
                .ok()
                .filter(|id| *id < 0)
                .ok_or(MfaError::InvalidInput)?;
            let until_date = now
                .checked_add(i64::from(duration))
                .ok_or(MfaError::InvalidInput)?;
            Ok(Self {
                bot_id,
                chat_id,
                user_id,
                until_date,
                action_kind,
                message_id,
                warning: effect.warning.clone(),
            })
        }
    }

    pub(crate) struct LiveExecutor {
        client: crate::core_ops::telegram_bot_api::TelegramBotApiClient,
        calls: Mutex<BTreeMap<String, u64>>,
    }
    impl LiveExecutor {
        /// Fixed server client; only sealed committed provider work supplies
        /// this caller's credential. No request URL/method/token selector.
        pub(crate) fn provider_client(&self)->&crate::core_ops::telegram_bot_api::TelegramBotApiClient {&self.client}
        pub(crate) fn new(client: crate::core_ops::telegram_bot_api::TelegramBotApiClient) -> Self {
            Self {
                client,
                calls: Mutex::new(BTreeMap::new()),
            }
        }
        pub(crate) fn calls(&self, effect_id: &str) -> u64 {
            self.calls
                .lock()
                .map(|calls| calls.get(effect_id).copied().unwrap_or(0))
                .unwrap_or(0)
        }
        // The only representable CR-08 write is a bounded mute of a plain
        // member. Never overwrite an existing administrator's restriction.
        fn entry_permissions(&self, req: &LiveDispatch, token: &str, now: &dyn Fn() -> i64,
                             effect_id: &str) -> MfaResult<AdapterOutcome> {
            use AdapterOutcome::{AmbiguousPossibleExecution as Unknown, Confirmed};
            use serde_json::json;
            let read = || {
                let reply = self.client.get_chat_member(token, req.chat_id, req.user_id).ok()?;
                let member = reply;
                (member["user"]["id"].as_u64() == Some(req.user_id))
                    .then_some(member)
            };
            let Some(before) = read() else { return Ok(Unknown) };
            if before["status"] != "member" {
                return Ok(Unknown);
            }
            if req.action_kind == "entry_lift_read" {
                // Neither the mask nor until_date identifies the last moderator.
                // Never clear an override here. Confirm only stable plain membership.
                return Ok(if read().is_some_and(|after| after["status"] == "member") {
                    Confirmed
                } else { Unknown });
            }
            if !req.until_date.checked_sub(now()).is_some_and(|s| (60..=2592000).contains(&s)) {
                return Ok(Unknown);
            }
            let fields = ["can_send_messages", "can_send_audios", "can_send_documents",
                "can_send_photos", "can_send_videos", "can_send_video_notes",
                "can_send_voice_notes", "can_send_polls", "can_send_other_messages",
                "can_add_web_page_previews"];
            let mut permissions = json!({});
            for field in fields { permissions[field] = json!(false); }
            {
                let mut calls = self.calls.lock().map_err(|_| MfaError::Conflict)?;
                let count = calls.entry(effect_id.to_owned()).or_default();
                *count = count.checked_add(1).ok_or(MfaError::Conflict)?;
            }
            let reply = self.client.restrict_chat_member(token, req.chat_id, req.user_id,
                &permissions, Some(req.until_date));
            if !reply.is_ok_and(|v| v == true) {
                return Ok(Unknown);
            }
            let Some(after) = read() else { return Ok(Unknown) };
            Ok(if after["status"] == "restricted" && after["is_member"] == true
                && after["until_date"].as_i64() == Some(req.until_date)
                && now() < req.until_date && fields.iter().all(|field| after[*field] == false) {
                Confirmed
            } else { Unknown })
        }
        /// Consume only matching committed work, outside SQL. Complete the
        /// returned receipt with runner::complete in the normal fresh UOW.
        /// Caller resolves THIS binding's active BYOB credential; never the
        /// platform bot credential. getMe also fails closed on a different bot.
        pub(crate) fn execute(
            &self,
            work: CommittedExecution,
            byob_token: &str,
            now_seconds: &dyn Fn() -> i64,
        ) -> MfaResult<ExecutionReceipt> {
            let request = work.live.ok_or(MfaError::Denied)?;
            // Allocate before any external call so entropy failure cannot lose
            // a possible send's outcome or encourage unsafe replay.
            let receipt_id = fresh_adapter_receipt_id()?;
            let bot = self.client.get_me(byob_token);
            let matches_bot = bot.as_ref().ok().is_some_and(|value| {
                // call_method already extracted the User. A nested result must
                // never override the identity of the responding bot.
                value["is_bot"] == true && value["id"].as_u64() == Some(request.bot_id)
            });
            let outcome = if matches_bot && matches!(request.action_kind, "entry_mute" | "entry_lift_read") {
                self.entry_permissions(&request, byob_token, now_seconds, &work.identity.effect_id)?
            } else if matches_bot
                && (request.action_kind != "restrict_chat_member"
                    || request
                        .until_date
                        .checked_sub(now_seconds())
                        .is_some_and(|remaining| remaining >= 30))
            {
                {
                    let mut calls = self
                        .calls
                        .lock()
                        .map_err(|_| MfaError::StorageUnavailable)?;
                    let count = calls.entry(work.identity.effect_id.clone()).or_default();
                    *count = count.checked_add(1).ok_or(MfaError::Conflict)?;
                }
                if let Some(w) = request.warning {
                    let now = now_seconds();
                    if now < w.admitted || now >= w.expires {
                        AdapterOutcome::TemporaryNonApplication
                    } else {
                        // TG-M08 returns Message, not the boolean moderation receipt.
                        match self.client.send_message(byob_token, w.chat, &w.text, None) {
                            Ok(message) if message["message_id"].as_i64().is_some_and(|id| id > 0)
                                && message["chat"]["id"].as_i64() == Some(w.chat)
                                && message["chat"]["type"] == "private" => AdapterOutcome::Confirmed,
                            _ => AdapterOutcome::AmbiguousPossibleExecution,
                        }
                    }
                } else {
                    let live =
                        crate::core_ops::telegram_live_adapter::execute_and_reconcile_live_effect(
                            &self.client,
                            byob_token,
                            request.action_kind,
                            request.chat_id,
                            Some(request.user_id),
                            request.message_id,
                            (request.action_kind == "restrict_chat_member")
                                .then_some(&serde_json::json!({"can_send_messages":false})),
                            (request.action_kind == "restrict_chat_member")
                                .then_some(request.until_date),
                        );
                    let classification = live.executor_outcome();
                    let acknowledged = live.telegram_response.as_ref().is_some_and(|value| {
                        value.as_bool() == Some(true)
                            || value.get("result").and_then(serde_json::Value::as_bool) == Some(true)
                    });
                    if classification == AdapterOutcome::Confirmed && !acknowledged {
                        AdapterOutcome::AmbiguousPossibleExecution
                    } else {
                        classification
                    }
                }
            } else {
                // Only getMe was attempted; no effect request was sent.
                AdapterOutcome::TemporaryNonApplication
            };
            Ok(ExecutionReceipt {
                identity: work.identity,
                outcome,
                receipt_id,
                live: true,
            })
        }
    }
    /// No Deserialize/Clone or public constructor. Only this real adapter mints it.
    pub(crate) struct ExecutionReceipt {
        identity: DispatchIdentity,
        outcome: AdapterOutcome,
        receipt_id: String,
        live: bool,
    }
    impl ExecutionReceipt {
        pub(crate) fn is_live(&self) -> bool {
            self.live
        }
        pub(crate) fn identity(&self) -> &DispatchIdentity {
            &self.identity
        }
        pub(crate) fn outcome(&self) -> AdapterOutcome {
            self.outcome
        }
        pub(crate) fn receipt_id(&self) -> &str {
            &self.receipt_id
        }
    }
    pub(crate) struct SyntheticExecutor {
        calls: Mutex<BTreeMap<String, u64>>,
    }
    impl SyntheticExecutor {
        pub(crate) fn fixture() -> Self {
            Self {
                calls: Mutex::new(BTreeMap::new()),
            }
        }
        pub(crate) fn execute(&self, work: CommittedExecution) -> MfaResult<ExecutionReceipt> {
            if work.live.is_some() {
                return Err(MfaError::Denied);
            }
            let mut calls = self.calls.lock().map_err(|_| MfaError::Denied)?;
            let n = calls.entry(work.identity.effect_id.clone()).or_default();
            *n = n.checked_add(1).ok_or(MfaError::Conflict)?;
            let outcome = match work.identity.scenario {
                Scenario::Live => return Err(MfaError::Denied),
                Scenario::Confirmed => AdapterOutcome::Confirmed,
                Scenario::TemporaryThenConfirmed if work.identity.attempt_number == 1 => {
                    AdapterOutcome::TemporaryNonApplication
                }
                Scenario::TemporaryThenConfirmed => AdapterOutcome::Confirmed,
                Scenario::Ambiguous => AdapterOutcome::AmbiguousPossibleExecution,
            };
            let receipt_id = fresh_adapter_receipt_id()?;
            Ok(ExecutionReceipt {
                identity: work.identity,
                outcome,
                receipt_id,
                live: false,
            })
        }
        pub(crate) fn calls(&self, effect_id: &str) -> u64 {
            self.calls
                .lock()
                .map(|m| m.get(effect_id).copied().unwrap_or(0))
                .unwrap_or(0)
        }
    }
    #[cfg(test)]
    mod live_tests {
        use super::*;
        use crate::byob::resources::live_tests::mock_api;
        #[test]
        fn ft2012_approved_warning() {
            use crate::effect_outbox::{creation::{tests::warning_fixture, warning::*}, runner::warning_blocker};
            let (req, auth, mut state, link) = warning_fixture();
            let approval = |private_chat| Approval {
                coordinates: auth.coordinates.clone(), digest: link.normalized_digest.clone(),
                community: "community".into(), private_chat, text: "Approved notice".into(), valid_until: 210,
            };
            assert!(admit_at(&mut state, &req, &auth, &link, approval(11), 110).is_err());
            assert!(warning_blocker(&state, &link.operation_id).unwrap().is_some());
            admit_at(&mut state, &req, &auth, &link, approval(10), 110).unwrap();
            assert_eq!(warning_blocker(&state, &link.operation_id).unwrap(), None);
            assert_eq!(state.warning_next.values().next(), Some(&86510));
            let effect = &state.effects[&link.effect_id];
            assert!(LiveDispatch::from_effect(effect, 210).is_err());
            for (chat, expected) in [(10, AdapterOutcome::Confirmed), (11, AdapterOutcome::AmbiguousPossibleExecution)] {
                let mut committed = work(false);
                committed.live = Some(LiveDispatch::from_effect(effect, 111).unwrap());
                let (client, server) = mock_api(vec![
                    ("getMe", json!({"ok":true,"result":{"id":900001,"is_bot":true}})),
                    ("sendMessage", json!({"ok":true,"result":{"message_id":5,"chat":{"id":chat,"type":"private"}}})),
                ]);
                let receipt = LiveExecutor::new(client).execute(committed, "isolated-mock-credential", &|| 112).unwrap();
                let requests = server.join().unwrap();
                assert_eq!(requests[1]["chat_id"], 10);
                assert_eq!(requests[1]["text"], "Approved notice");
                assert_eq!(receipt.outcome(), expected);
            }
        }
        use serde_json::json;

        // Domain fixture only: production CommittedExecution is obtainable only
        // via PendingExecution::release with the actual matching commit receipt.
        fn work(live: bool) -> CommittedExecution {
            CommittedExecution {
                identity: DispatchIdentity {
                    effect_id: "e".into(),
                    operation_id: "o".into(),
                    intent_digest: "digest".into(),
                    attempt_id: "a".into(),
                    fence: 7,
                    attempt_number: 1,
                    scenario: Scenario::Ambiguous,
                },
                live: live.then_some(LiveDispatch {
                    bot_id: 900001,
                    chat_id: -1001,
                    user_id: 42,
                    until_date: 1_800_000_120,
                    action_kind: "restrict_chat_member",
                    message_id: None,
                    warning: None,
                }),
            }
        }

        #[test]
        fn ft1937_committed_mute_and_lift_require_member_readback() {
            use AdapterOutcome::{Confirmed, AmbiguousPossibleExecution as Unknown};
            // No member lookup or mutation for a conflicting or non-bot identity.
            for user in [
                json!({"id":900002,"is_bot":true,"result":{"id":900001,"is_bot":true}}),
                json!({"id":900001,"is_bot":false}),
                json!({"id":900001}),
            ] {
                let (client, server) = mock_api(vec![("getMe", json!({"ok":true,"result":user}))]);
                let executor = LiveExecutor::new(client);
                let mut committed = work(true);
                committed.live.as_mut().unwrap().action_kind = "entry_mute";
                let receipt = executor.execute(committed, "isolated-mock-credential", &|| 1_800_000_000).unwrap();
                assert_eq!(receipt.outcome(), AdapterOutcome::TemporaryNonApplication);
                assert_eq!(executor.calls("e"), 0);
                assert_eq!(server.join().unwrap().len(), 1);
            }
            let member = json!({"ok":true,"result":{"user":{"id":42},"status":"member"}});
            for (kind, blocked, mismatch, expected) in [
                ("entry_mute", false, false, Confirmed),
                ("entry_mute", false, true, Unknown),
                ("entry_mute", true, false, Unknown),
                ("entry_lift_read", true, false, Unknown),
                ("entry_lift_read", false, false, Confirmed),
                ("entry_lift_read", false, true, Unknown),
            ] {
                let mut before = member.clone();
                if blocked { before["result"]["status"] = json!("restricted"); }
                let mut replies = vec![("getMe",json!({"ok":true,"result":{"id":900001,"is_bot":true}})),
                    ("getChatMember",before)];
                let repeat = kind == "entry_lift_read" && !blocked;
                if repeat {
                    let mut after = member.clone();
                    if mismatch { after["result"]["status"] = json!("restricted"); }
                    replies.push(("getChatMember", after));
                }
                let send = kind == "entry_mute" && !blocked;
                if send {
                    replies.push(("restrictChatMember",json!({"ok":true,"result":true})));
                    replies.push(("getChatMember",json!({"ok":true,"result":{
                        "user":{"id":42},"status":"restricted","is_member":true,"until_date":1800000120,
                        "can_send_messages":false,"can_send_audios":false,"can_send_documents":false,
                        "can_send_photos":mismatch,"can_send_videos":false,"can_send_video_notes":false,
                        "can_send_voice_notes":false,"can_send_polls":false,"can_send_other_messages":false,
                        "can_add_web_page_previews":false}})));
                }
                let (client, server) = mock_api(replies);
                let mut committed = work(true);
                committed.live.as_mut().unwrap().action_kind = kind;
                let executor = LiveExecutor::new(client);
                let receipt = executor.execute(committed, "isolated-mock-credential", &|| 1_800_000_000).unwrap();
                let requests = server.join().unwrap();
                assert_eq!(requests.len(), if send {4} else if repeat {3} else {2});
                for request in &requests[1..] {
                    assert_eq!(request["chat_id"], -1001);
                    assert_eq!(request["user_id"], 42);
                }
                assert_eq!(receipt.identity().attempt_id, "a");
                assert_eq!(receipt.identity().fence, 7);
                if send {
                    assert_eq!(requests[2]["until_date"], 1_800_000_120);
                    let permissions = requests[2]["permissions"].as_object().unwrap();
                    assert_eq!(permissions.len(), 10);
                    assert!(permissions.values().all(|v| v == false));
                    assert_eq!(permissions["can_send_messages"], false);
                }
                assert_eq!(executor.calls("e"), u64::from(send));
                assert_eq!(receipt.outcome(), expected);
            }
        }
        #[test]
        fn live_receipts_keep_confirmed_refused_and_unknown_distinct() {
            for (reply, outcome) in [
                (json!({"ok":true,"result":true}), AdapterOutcome::Confirmed),
                (json!({"ok":true,"result":false}), AdapterOutcome::AmbiguousPossibleExecution),
                (json!({"ok":true}), AdapterOutcome::AmbiguousPossibleExecution),
                (
                    json!({"ok":false,"error_code":403,"description":"mock refusal"}),
                    AdapterOutcome::TemporaryNonApplication,
                ),
                (
                    json!({"ok":false,"error_code":429,"description":"mock uncertainty"}),
                    AdapterOutcome::AmbiguousPossibleExecution,
                ),
            ] {
                let (client, server) = mock_api(vec![
                    (
                        "getMe",
                        json!({"ok":true,"result":{"id":900001,"is_bot":true}}),
                    ),
                    ("restrictChatMember", reply),
                ]);
                let receipt = LiveExecutor::new(client)
                    .execute(work(true), "isolated-mock-credential", &|| 1_800_000_000)
                    .unwrap();
                let requests = server.join().unwrap();
                assert_eq!(requests.len(), 2); // one effect call, no automatic resend
                assert_eq!(requests[1]["chat_id"], -1001);
                assert_eq!(requests[1]["user_id"], 42);
                assert_eq!(requests[1]["until_date"], 1_800_000_120);
                assert_eq!(requests[1]["permissions"]["can_send_messages"], false);
                assert_eq!(receipt.outcome(), outcome);
                assert_eq!(receipt.identity().fence, 7);
                assert_eq!(receipt.identity().attempt_id, "a");
            }
        }

        #[test]
        fn missing_invite_or_delete_right_never_authorizes_that_live_action(){
            use crate::effect_outbox::model::{EffectIntent,LiveAction};
            let rights=crate::byob::resources::BotRights{is_administrator:true,can_invite_users:false,can_restrict_members:true,can_delete_messages:false,can_post_messages:false};
            let join=EffectIntent::Live{provider_user_id:"42".into(),action:LiveAction::ApproveJoinRequest};
            let delete=EffectIntent::Live{provider_user_id:"42".into(),action:LiveAction::DeleteMessage{message_id:12}};
            let restrict=EffectIntent::Live{provider_user_id:"42".into(),action:LiveAction::RestrictChatMember{duration_seconds:300}};
            assert!(!live_rights_allow(&join,&rights));assert!(!live_rights_allow(&delete,&rights));assert!(live_rights_allow(&restrict,&rights));
        }

        #[test]
        fn canonical_join_and_delete_use_actual_adapter_acknowledgment() {
            for (action, method, message) in [
                ("approve_join_request", "approveChatJoinRequest", None),
                ("decline_join_request", "declineChatJoinRequest", None),
                ("delete_message", "deleteMessage", Some(12)),
            ] {
                let (client, server) = mock_api(vec![
                    (
                        "getMe",
                        json!({"ok":true,"result":{"id":900001,"is_bot":true}}),
                    ),
                    (method, json!({"ok":true,"result":true})),
                ]);
                let mut prepared = work(true);
                let live = prepared.live.as_mut().unwrap();
                live.action_kind = action;
                live.message_id = message;
                live.until_date = 0;
                let executor = LiveExecutor::new(client);
                let receipt = executor
                    .execute(prepared, "isolated-mock-credential", &|| 1_800_000_000)
                    .unwrap();
                assert!(receipt.is_live());
                assert_eq!(receipt.outcome(), AdapterOutcome::Confirmed);
                assert_eq!(executor.calls("e"), 1);
                let requests = server.join().unwrap();
                assert_eq!(requests.len(), 2);
                if let Some(message) = message {
                    assert_eq!(requests[1]["message_id"], message)
                } else {
                    assert_eq!(requests[1]["user_id"], 42)
                }
            }
        }

        #[test]
        fn wrong_bot_or_expired_duration_never_sends_effect() {
            for (bot_id, now) in [(900002, 1_800_000_000), (900001, 1_800_000_100)] {
                let (client, server) =
                    mock_api(vec![("getMe", json!({"ok":true,"result":{"id":bot_id,"is_bot":true}}))]);
                let receipt = LiveExecutor::new(client)
                    .execute(work(true), "isolated-mock-credential", &|| now)
                    .unwrap();
                assert_eq!(receipt.outcome(), AdapterOutcome::TemporaryNonApplication);
                assert_eq!(server.join().unwrap().len(), 1);
            }
            assert!(SyntheticExecutor::fixture().execute(work(true)).is_err());
        }
    }
}
#[cfg(target_os = "linux")]
pub(crate) use isolated::*;

pub(crate) fn live_rights_allow(intent:&super::model::EffectIntent,rights:&crate::byob::resources::BotRights)->bool {
    use super::model::{EffectIntent,LiveAction};
    if !rights.is_administrator{return false}
    match intent {
        EffectIntent::Live{action:LiveAction::ApproveJoinRequest|LiveAction::DeclineJoinRequest,..}=>rights.can_invite_users,
        EffectIntent::Live{action:LiveAction::DeleteMessage{..},..}=>rights.can_delete_messages,
        EffectIntent::Live{action:LiveAction::RestrictChatMember{..}|LiveAction::EntryMute{..}|LiveAction::EntryLiftRead{..},..}|EffectIntent::AutomaticRule{action:crate::rules::model::RuleAction::Restrict{..},..}=>rights.can_restrict_members,
        _=>false,
    }
}

/// The selected fixture scenario comes from the actual saved source subject;
/// automatic warn/review/restrict keep their complete action/correlation in the
/// immutable digest. No target-user substitution or real provider enforcement.
pub(crate) fn scenario_for_intent(intent: &super::model::EffectIntent) -> Option<Scenario> {
    if !intent.validate() {
        return None;
    }
    match intent {
        super::model::EffectIntent::Live { .. } => Some(Scenario::Live),
        super::model::EffectIntent::AutomaticRule { .. } => {
            scenario_for_user(intent.provider_user_id()).or(Some(Scenario::Live))
        }
        _ => scenario_for_user(intent.provider_user_id()),
    }
}
