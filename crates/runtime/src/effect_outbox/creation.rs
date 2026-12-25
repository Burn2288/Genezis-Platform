//! Explicit local intent + Operation + queued Outbox are one aggregate mutation.
//! S4 commits this candidate with existing audit/receipt under the GLOBAL UOW.
use super::{authorization::CreationPermit, model::*};
use crate::mfa::shared::{MfaError, MfaResult};
use crate::{
    event_inbox::model::InboxState,
    identity::store::{DbUtc, IdentityUnitOfWork},
};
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
    if request.intent.automation().is_some() || matches!(&request.intent,
        EffectIntent::Live { action: LiveAction::EntryMute { .. } | LiveAction::EntryLiftRead { .. }, .. }) {
        return Err(MfaError::Denied);
    }
    Ok(request)
}
/// Server canonical action is fixed; serialized tuple has unambiguous framing.
/// The snapshot is original immutable DATA, not a replacement policy decision.
pub(crate) fn normalized_digest(request: &CreateRequest) -> MfaResult<String> {
    request.validate()?;
    let bytes = serde_json::to_vec(&(
        request.intent.semantic_kind(),
        &request.intent,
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
        request.intent.semantic_kind(),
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
/// S4 calls under the existing locked aggregate and commits all local writes
/// with mandatory audit/receipt. No executor runs here or before that commit.
pub(crate) fn create(
    state: &mut OutboxState,
    inbox: &InboxState,
    request: &CreateRequest,
    permit: &CreationPermit<'_>,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> MfaResult<CreationResult> {
    permit
        .ensure_current(uow, clock)
        .map_err(|_| MfaError::Denied)?;
    let authority = permit.snapshot();
    if permit.normalized_digest() != normalized_digest(request)?
        || permit.intent() != &request.intent
        || permit.causation() != request.causation.as_ref()
    {
        return Err(MfaError::Conflict);
    }
    if let Some(cause) = &request.causation {
        let event = inbox.records.get(&cause.event_id).ok_or(MfaError::Denied)?;
        if event.quarantined
            || event.normalized_digest != cause.normalized_digest
            || event.coordinates != authority.coordinates
        {
            return Err(MfaError::Denied);
        }
    }
    store_created(state, request, authority, clock.value().timestamp())
}
// Private data transition; production callers enter only through sealed create.
fn store_created(
    state: &mut OutboxState,
    request: &CreateRequest,
    authority: &AuthoritySnapshot,
    now: i64,
) -> MfaResult<CreationResult> {
    let digest = normalized_digest(request)?;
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
            || effect.authority != *authority
            || effect.intent != request.intent
            || effect.causation != request.causation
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
        kind: LocalActionKind::SyntheticModerationRequested,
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
        automation: request.intent.automation().cloned(),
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

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::{
        authority::model::{Action, Scope},
        event_inbox::shared::IngressCoordinates,
    };
    fn request() -> CreateRequest {
        CreateRequest {
            request_key: "explicit-1".into(),
            intent: EffectIntent::SyntheticModeration {
                provider_user_id: "10".into(),
            },
            causation: None,
        }
    }
    fn snapshot(_: &CreateRequest) -> AuthoritySnapshot {
        use crate::authority::model::{CapabilityGrant, Status};
        AuthoritySnapshot {
            subject_id: "actor".into(),
            session_id: "session".into(),
            audience: "fixture".into(),
            session_epoch: 1,
            identity_epoch: 1,
            privacy_epoch: 1,
            session_binding_epoch: None,
            grant: CapabilityGrant {
                id: "exact-child".into(),
                subject_id: "actor".into(),
                scope: Scope::Resource {
                    project_id: "project".into(),
                    resource_id: "resource".into(),
                },
                actions: [Action::ModerationRestrict].into_iter().collect(),
                delegable: false,
                issuer_subject_id: "actor".into(),
                parent_grant_id: Some("root".into()),
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 1,
                status: Status::Active,
                expires_at: None,
            },
            coordinates: IngressCoordinates {
                bot_id: "900001".into(),
                project_id: "project".into(),
                binding_id: "binding".into(),
                binding_version: 1,
                binding_epoch: 1,
                credential_epoch: 1,
                custody_receipt_id: "receipt-reference".into(),
                resource_id: "resource".into(),
                resource_version: 1,
                provider_chat_id: "-42".into(),
            },
        }
    }
    pub(in crate::effect_outbox) fn queued_fixture() -> (OutboxState, CreationResult) {
        let request = request();
        let mut state = OutboxState::default();
        let result = store_created(&mut state, &request, &snapshot(&request), 100).unwrap();
        (state, result)
    }
    #[test]
    fn bounded_normalization_and_closed_request() {
        let a = parse_request(br#"{"request_key":"explicit-1","intent":{"kind":"SYNTHETIC_MODERATION","provider_user_id":"10"},"causation":null}"#).unwrap();
        let b = parse_request(br#"{ "causation":null, "intent":{"provider_user_id":"10", "kind":"SYNTHETIC_MODERATION"}, "request_key":"explicit-1" }"#).unwrap();
        assert_eq!(
            normalized_digest(&a).unwrap(),
            normalized_digest(&b).unwrap()
        );
        assert!(parse_request(&vec![b' '; MAX_CREATE_BYTES + 1]).is_err());
        assert!(
            parse_request(br#"{"request_key":"k","intent":{"kind":"SEND_TEXT","text":"raw"}}"#)
                .is_err()
        );
        assert!(parse_request(br#"{"request_key":"k","request_key":"k2","intent":{"kind":"SYNTHETIC_MODERATION","provider_user_id":"10"}}"#).is_err());
    }
    #[test]
    fn creation_replay_retains_identity_and_conflict_changes_nothing() {
        let request = request();
        let authority = snapshot(&request);
        let mut state = OutboxState::default();
        let first = store_created(&mut state, &request, &authority, 100).unwrap();
        let mut restored: OutboxState =
            serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        let replay = store_created(&mut restored, &request, &authority, 200).unwrap();
        assert!(replay.replayed);
        assert_eq!(replay.operation_id, first.operation_id);
        assert_eq!(replay.effect_id, first.effect_id);
        assert_eq!(replay.action_id, first.action_id);
        assert_eq!(state, restored);
        let mut changed = request.clone();
        changed.intent = EffectIntent::SyntheticModeration {
            provider_user_id: "11".into(),
        };
        assert_eq!(
            store_created(&mut restored, &changed, &authority, 201),
            Err(MfaError::Conflict)
        );
        assert_eq!(state, restored);
        let mut new_source = authority.clone();
        new_source.grant.id = "other-root".into();
        assert_eq!(
            store_created(&mut restored, &request, &new_source, 202),
            Err(MfaError::Conflict)
        );
        assert_eq!(state, restored);
        assert_eq!(restored.actions.len(), 1);
        assert_eq!(
            restored.operations[&first.operation_id].status,
            OperationStatus::Queued
        );
        assert_eq!(
            restored.actions[&first.action_id].kind,
            LocalActionKind::SyntheticModerationRequested
        );
        assert!(restored.attempts.is_empty());
    }
}
