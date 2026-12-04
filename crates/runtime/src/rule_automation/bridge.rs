//! Whole-plan bridge, never an evaluator/ledger replacement or an executor call.
//! Only this module creates CausalAdmission AFTER actual current S2 settlement.
use crate::{
    effect_outbox::model::AutomationCorrelation,
    identity::store::{IdentityUnitOfWork, UowBinding},
    mfa::shared::{MfaError, MfaResult},
};
/// Move-only transaction-local proof of the exact admitted persisted plan item.
/// No Deserialize, public constructor, UID authority or request confirmation flag.
pub(crate) struct CausalAdmission {
    correlation: AutomationCorrelation,
    binding: UowBinding,
}
impl CausalAdmission {
    pub(crate) fn ensure_for(
        &self,
        uow: &IdentityUnitOfWork,
        correlation: &AutomationCorrelation,
    ) -> MfaResult<()> {
        if !uow.matches_binding(&self.binding) || &self.correlation != correlation {
            return Err(MfaError::Denied);
        }
        Ok(())
    }
}

use crate::{
    effect_outbox::model::AuthoritySnapshot,
    event_inbox::shared::IngressCoordinates,
    identity::store::DbUtc,
    rules::{
        model::{RuleAction, RuleVersion},
        shared::SavedInput,
    },
};
/// Created only after actual saved source/rule/current PDP+BYOB+kill resolution.
/// S2 uses this exact context for E1, not raw request RootKey or subject flags.
pub(crate) struct VerifiedEvaluationSource {
    source: super::model::SourceProvenance,
    rule: super::model::RuleIdentity,
    input: SavedInput,
    authority: AuthoritySnapshot,
    kill_epoch: u64,
    binding: UowBinding,
}
impl VerifiedEvaluationSource {
    pub(crate) fn source(&self) -> &super::model::SourceProvenance {
        &self.source
    }
    pub(crate) fn rule(&self) -> &super::model::RuleIdentity {
        &self.rule
    }
    pub(crate) fn input(&self) -> &SavedInput {
        &self.input
    }
    pub(crate) fn authority(&self) -> &AuthoritySnapshot {
        &self.authority
    }
    pub(crate) fn kill_epoch(&self) -> u64 {
        self.kill_epoch
    }
    pub(crate) fn lease_owner(&self) -> &str {
        &self.authority.session_id
    }
    pub(crate) fn ensure_for(&self, uow: &IdentityUnitOfWork, clock: &DbUtc) -> MfaResult<()> {
        if !uow.matches_binding(&self.binding) || !uow.matches_binding(clock.binding()) {
            return Err(MfaError::Denied);
        }
        Ok(())
    }
}
/// S1 needs Evaluation.authority:AuthoritySnapshot from this actual E1 source,
/// preserving exact initiating Session/pinned grant for E2 and later Outbox send.
/// S2 reserve accepts &VerifiedEvaluationSource, reads its DATA getters after
/// ensure_for, and stores the snapshot; no second actor/permission engine.
/// MeasuredEvaluation is consumed by S2 settle after this bridge actually runs
/// DEV18 evaluator+Budget. It has NO public constructor/Deserialize/Clone.
pub(crate) struct MeasuredEvaluation {
    handle: super::ledger::ReservationHandle,
    actions: Vec<RuleAction>,
    matched: bool,
    actual_units: Option<u64>,
    stop_reason: Option<super::model::StopReason>,
}
impl MeasuredEvaluation {
    pub(crate) fn handle(&self) -> &super::ledger::ReservationHandle {
        &self.handle
    }
    pub(crate) fn actions(&self) -> &[RuleAction] {
        &self.actions
    }
    pub(crate) fn matched(&self) -> bool {
        self.matched
    }
    pub(crate) fn actual_units(&self) -> Option<u64> {
        self.actual_units
    }
    pub(crate) fn completion_proven(&self) -> bool {
        self.actual_units.is_some()
    }
    pub(crate) fn stop_reason(&self) -> Option<super::model::StopReason> {
        self.stop_reason
    }
    pub(crate) fn generated_event_units(&self) -> u64 {
        if self.matched && self.stop_reason.is_none() {
            1
        } else {
            0
        }
    }
}
