//! Commit-gated effect adapters. Network calls occur only outside SQL.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum Scenario {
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
    }
    impl LiveDispatch {
        fn from_effect(effect: &crate::effect_outbox::model::Effect, now: i64) -> MfaResult<Self> {
            use crate::{effect_outbox::model::EffectIntent, rules::model::RuleAction};
            let duration = match &effect.intent {
                EffectIntent::AutomaticRule {
                    action:
                        RuleAction::Restrict {
                            duration_seconds, ..
                        },
                    ..
                } if effect.intent.validate() => *duration_seconds,
                // SyntheticModeration has no live semantics. Warn/review and
                // join decisions need their own canonical persisted intents.
                _ => return Err(MfaError::Denied),
            };
            // Telegram interprets <30 seconds as forever, not a short timeout.
            if duration < 30 {
                return Err(MfaError::InvalidInput);
            }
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
            })
        }
    }

    pub(crate) struct LiveExecutor {
        client: crate::core_ops::telegram_bot_api::TelegramBotApiClient,
        calls: Mutex<BTreeMap<String, u64>>,
    }
    impl LiveExecutor {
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
                let value = value.get("result").unwrap_or(value);
                value.get("id").and_then(serde_json::Value::as_u64) == Some(request.bot_id)
            });
            let outcome = if matches_bot
                && request
                    .until_date
                    .checked_sub(now_seconds())
                    .is_some_and(|remaining| remaining >= 30)
            {
                {
                    let mut calls = self
                        .calls
                        .lock()
                        .map_err(|_| MfaError::StorageUnavailable)?;
                    let count = calls.entry(work.identity.effect_id.clone()).or_default();
                    *count = count.checked_add(1).ok_or(MfaError::Conflict)?;
                }
                crate::core_ops::telegram_live_adapter::execute_and_reconcile_live_effect(
                    &self.client,
                    byob_token,
                    "restrict_chat_member",
                    request.chat_id,
                    Some(request.user_id),
                    None,
                    Some(&serde_json::json!({"can_send_messages": false})),
                    Some(request.until_date),
                )
                .executor_outcome()
            } else {
                // Only getMe was attempted; no effect request was sent.
                AdapterOutcome::TemporaryNonApplication
            };
            Ok(ExecutionReceipt {
                identity: work.identity,
                outcome,
                receipt_id,
            })
        }
    }
    /// No Deserialize/Clone or public constructor. Only this real adapter mints it.
    pub(crate) struct ExecutionReceipt {
        identity: DispatchIdentity,
        outcome: AdapterOutcome,
        receipt_id: String,
    }
    impl ExecutionReceipt {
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
                }),
            }
        }

        #[test]
        fn live_receipts_keep_confirmed_refused_and_unknown_distinct() {
            for (reply, outcome) in [
                (json!({"ok":true,"result":true}), AdapterOutcome::Confirmed),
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
        fn wrong_bot_or_expired_duration_never_sends_effect() {
            for (bot_id, now) in [(900002, 1_800_000_000), (900001, 1_800_000_100)] {
                let (client, server) =
                    mock_api(vec![("getMe", json!({"ok":true,"result":{"id":bot_id}}))]);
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

/// The selected fixture scenario comes from the actual saved source subject;
/// automatic warn/review/restrict keep their complete action/correlation in the
/// immutable digest. No target-user substitution or real provider enforcement.
pub(crate) fn scenario_for_intent(intent: &super::model::EffectIntent) -> Option<Scenario> {
    if !intent.validate() {
        return None;
    }
    scenario_for_user(intent.provider_user_id())
}
