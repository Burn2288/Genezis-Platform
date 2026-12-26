//! Explicit local intent + Operation + queued Outbox are one aggregate mutation.
//! S4 commits this candidate with existing audit/receipt under the GLOBAL UOW.
pub(crate) mod warning;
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
        warning: None,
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

/// Read the operation only through the original authorized warning and its
/// persisted links. An operation status is never a provider delivery receipt.
pub(crate) fn warning_operation(
    state: &OutboxState,
    request: &CreateRequest,
    authority: &AuthoritySnapshot,
    link: &crate::rule_automation::model::OutboxLink,
) -> Option<OperationStatus> {
    let EffectIntent::AutomaticRule {
        action: crate::rules::model::RuleAction::Warn, attribution, ..
    } = &request.intent else { return None };
    let key = creation_key(request, authority).ok()?;
    let op = state.operations.get(&link.operation_id)?;
    let effect = state.effects.get(&link.effect_id)?;
    let action = state.actions.get(&link.action_id)?;
    if request.causation.is_none() || request.request_key != attribution.item_id
        || state.creation_keys.get(&key) != Some(&link.operation_id)
        || op.id != link.operation_id || op.action_id != link.action_id || op.effect_id != link.effect_id
        || effect.id != op.effect_id || effect.action_id != op.action_id || effect.operation_id != op.id
        || action.id != op.action_id || action.operation_id != op.id || action.effect_id != effect.id
        || effect.automation.as_ref() != Some(attribution) || &effect.authority != authority
        || effect.intent != request.intent || effect.causation != request.causation
        || effect.normalized_digest != link.normalized_digest || action.normalized_digest != link.normalized_digest
        || normalized_digest(request).ok()? != link.normalized_digest
    {
        return None;
    }
    Some(op.status)
}

#[cfg(test)]
pub(crate) mod tests {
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
    pub(crate) fn warning_fixture() -> (CreateRequest, AuthoritySnapshot, OutboxState, crate::rule_automation::model::OutboxLink) {
        let req = CreateRequest {
            request_key: "item".into(),
            intent: EffectIntent::AutomaticRule {
                provider_user_id: "10".into(),
                action: crate::rules::model::RuleAction::Warn,
                attribution: AutomationCorrelation {
                    root_id: "root".into(), evaluation_id: "eval".into(), plan_id: "plan".into(),
                    item_id: "item".into(), rule_id: "rule".into(), rule_version: "1e0".into(),
                    input_id: "input".into(), kill_epoch: 1,
                },
            },
            causation: Some(Causation { event_id: "event".into(), normalized_digest: "a".repeat(64) }),
        };
        let authority = snapshot(&req);
        let mut state = OutboxState::default();
        let ids = store_created(&mut state, &req, &authority, 100).unwrap();
        assert!(store_created(&mut state, &req, &authority, 101).unwrap().replayed);
        let link = crate::rule_automation::model::OutboxLink {
            action_id: ids.action_id, operation_id: ids.operation_id, effect_id: ids.effect_id,
            normalized_digest: normalized_digest(&req).unwrap(),
        };
        (req, authority, state, link)
    }

    #[test]
    fn ft2012_membership_warn_requires_fresh_matching_consent() {
        use crate::effect_outbox::runner::warning_blocker;
        for (chat, now, expected) in [
            (10, 101, None),
            (11, 101, Some("WARN_DELIVERY_INTENT_MISSING")),
            (10, 100 + 366 * 86400, Some("WARN_DELIVERY_INTENT_MISSING")),
        ] {
            let (req, authority, mut state, link) = warning_fixture();
            assert!(warning::remember(&mut state, &authority.coordinates, chat, 71, 100, 100));
            assert_eq!(warning_blocker(&state, &link.operation_id).unwrap(),
                Some("WARN_DELIVERY_INTENT_MISSING"));
            warning::try_membership_at(&mut state, &req, &authority, &link, "community", now);
            assert_eq!(warning_blocker(&state, &link.operation_id).unwrap(), expected,
                "chat={chat} now={now}");
            assert!(state.attempts.is_empty() && state.live_evidence.is_empty());
        }
    }

    #[test]
    fn ft2012_membership_warn_duplicate_update_cannot_refresh_consent() {
        let (_, authority, mut state, _) = warning_fixture();
        assert!(warning::remember(&mut state, &authority.coordinates, 10, 71, 100, 100));
        let original = state.clone();
        assert!(!warning::remember(&mut state, &authority.coordinates, 10, 71, 101, 101));
        assert_eq!(state, original);
    }

    #[test]
    fn ft2012_warning_links_one_scoped_operation_without_sending() {
        let (req, authority, state, link) = warning_fixture();
        let mut restored: OutboxState = serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        assert_eq!(restored.operations.len(), 1);
        assert_eq!(warning_operation(&restored, &req, &authority, &link), Some(OperationStatus::Queued));
        use crate::effect_outbox::runner::warning_blocker;
        let before = restored.clone();
        assert_eq!(warning_blocker(&restored, &link.operation_id).unwrap(),
            Some("WARN_DELIVERY_INTENT_MISSING"));
        assert_eq!(before, restored);
        assert!(warning_blocker(&restored, "missing").is_err());
        let (other, created) = queued_fixture();
        assert_eq!(warning_blocker(&other, &created.operation_id).unwrap(), None);
        let mut foreign = authority.clone();
        foreign.coordinates.resource_id = "other".into();
        assert_eq!(warning_operation(&restored, &req, &foreign, &link), None);
        restored.operations.get_mut(&link.operation_id).unwrap().status = OperationStatus::Unknown;
        assert_eq!(warning_operation(&restored, &req, &authority, &link), Some(OperationStatus::Unknown));
        assert_eq!(warning_blocker(&restored, &link.operation_id).unwrap(), None);
        restored.effects.get_mut(&link.effect_id).unwrap().automation = None;
        assert_eq!(warning_operation(&restored, &req, &authority, &link), None);
        assert!(restored.attempts.is_empty() && restored.live_evidence.is_empty());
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
