//! Explicit local intent + Operation + queued Outbox are one aggregate mutation.
//! S4 commits this candidate with existing audit/receipt under the GLOBAL UOW.
use super::model::*;
use crate::mfa::shared::{MfaError, MfaResult};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub(crate) const MAX_CREATE_BYTES: usize = 4096;
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CreateRequest {
    pub(crate) request_key: String,
    pub(crate) intent: EffectIntent,
    pub(crate) causation: Option<Causation>,
}
impl CreateRequest {
    pub(crate) fn validate(&self) -> MfaResult<()> {
        if self.request_key.is_empty()
            || self.request_key.len() > 128
            || !self
                .request_key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            || !self.intent.validate()
        {
            return Err(MfaError::InvalidInput);
        }
        if let Some(cause) = &self.causation {
            if cause.event_id.is_empty()
                || cause.event_id.len() > 128
                || cause.event_id.chars().any(char::is_control)
                || cause.normalized_digest.len() != 64
                || !cause
                    .normalized_digest
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return Err(MfaError::InvalidInput);
            }
        }
        Ok(())
    }
}
pub(crate) fn parse_request(bytes: &[u8]) -> MfaResult<CreateRequest> {
    if bytes.is_empty() || bytes.len() > MAX_CREATE_BYTES {
        return Err(MfaError::InvalidInput);
    }
    let request: CreateRequest =
        serde_json::from_slice(bytes).map_err(|_| MfaError::InvalidInput)?;
    request.validate()?;
    Ok(request)
}
/// Server canonical action is fixed; serialized tuple has unambiguous framing.
/// The snapshot is original immutable DATA, not a replacement policy decision.
pub(crate) fn normalized_digest(
    request: &CreateRequest,
    authority: &AuthoritySnapshot,
) -> MfaResult<String> {
    request.validate()?;
    let bytes = serde_json::to_vec(&(
        "moderation.restrict",
        &request.intent,
        authority,
        &request.causation,
    ))
    .map_err(|_| MfaError::InvalidInput)?;
    Ok(Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}
fn creation_key(request: &CreateRequest, authority: &AuthoritySnapshot) -> MfaResult<String> {
    serde_json::to_string(&(
        "TENANT",
        &authority.coordinates.project_id,
        &authority.subject_id,
        "moderation.restrict",
        1u8,
        &authority.coordinates.resource_id,
        &request.request_key,
    ))
    .map_err(|_| MfaError::InvalidInput)
}
fn fresh_id(kind: &str) -> MfaResult<String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| MfaError::StorageUnavailable)?;
    Ok(format!(
        "dev17.{kind}.{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}
// Deliberately private until entered via S3's real sealed CreationPermit. Saved
// AuthoritySnapshot or a caller `verified` flag must never invoke this mutation.
fn store_created(
    state: &mut OutboxState,
    request: &CreateRequest,
    authority: &AuthoritySnapshot,
    now: i64,
) -> MfaResult<CreationResult> {
    let digest = normalized_digest(request, authority)?;
    let key = creation_key(request, authority)?;
    if let Some(operation_id) = state.creation_keys.get(&key) {
        let operation = state
            .operations
            .get(operation_id)
            .ok_or(MfaError::Conflict)?;
        let effect = state
            .effects
            .get(&operation.effect_id)
            .ok_or(MfaError::Conflict)?;
        let action = state
            .actions
            .get(&operation.action_id)
            .ok_or(MfaError::Conflict)?;
        if operation.id != *operation_id
            || effect.operation_id != *operation_id
            || action.operation_id != *operation_id
            || effect.action_id != action.id
            || action.effect_id != effect.id
            || effect.normalized_digest != digest
            || action.normalized_digest != digest
        {
            return Err(MfaError::Conflict);
        }
        return Ok(CreationResult {
            action_id: action.id.clone(),
            operation_id: operation.id.clone(),
            effect_id: effect.id.clone(),
            replayed: true,
        });
    }
    let action_id = fresh_id("action")?;
    let operation_id = fresh_id("operation")?;
    let effect_id = fresh_id("effect")?;
    if state.actions.contains_key(&action_id)
        || state.operations.contains_key(&operation_id)
        || state.effects.contains_key(&effect_id)
    {
        return Err(MfaError::Conflict);
    }
    let action = LocalAction {
        id: action_id.clone(),
        operation_id: operation_id.clone(),
        effect_id: effect_id.clone(),
        normalized_digest: digest.clone(),
        created_at: now,
    };
    let operation = Operation {
        id: operation_id.clone(),
        action_id: action_id.clone(),
        effect_id: effect_id.clone(),
        status: OperationStatus::Queued,
        version: 1,
        created_at: now,
        updated_at: now,
    };
    let effect = Effect {
        id: effect_id.clone(),
        operation_id: operation_id.clone(),
        action_id: action_id.clone(),
        intent: request.intent.clone(),
        normalized_digest: digest,
        authority: authority.clone(),
        causation: request.causation.clone(),
        fence: 0,
        lease_until: None,
        next_attempt_at: now,
        attempt_ids: Vec::new(),
    };
    // All fallible preparation precedes mutation; all four maps share one UOW.
    state.actions.insert(action_id.clone(), action);
    state.operations.insert(operation_id.clone(), operation);
    state.effects.insert(effect_id.clone(), effect);
    state.creation_keys.insert(key, operation_id.clone());
    Ok(CreationResult {
        action_id,
        operation_id,
        effect_id,
        replayed: false,
    })
}
