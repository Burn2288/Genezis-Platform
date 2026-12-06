//! Finite synthetic adapter; no SQL, token or Telegram/network operations.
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
    }
    impl PendingExecution {
        pub(crate) fn new(identity: DispatchIdentity, uow: &IdentityUnitOfWork) -> Self {
            Self {
                identity,
                binding: uow.binding(),
            }
        }
        pub(crate) fn release(self, commit: &CommitReceipt) -> MfaResult<CommittedExecution> {
            if !self.binding.matches_commit(commit) {
                return Err(MfaError::Denied);
            }
            Ok(CommittedExecution {
                identity: self.identity,
            })
        }
    }
    pub(crate) struct CommittedExecution {
        identity: DispatchIdentity,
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
