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
