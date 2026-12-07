//! DEV-29 Wave 2 (S6): `FC-ENTRY-FALLBACK` (`C05`) — Explicit bypass/degraded route
//! classification, single server-derived recovery action (`COMPLETE` | `REENTER` | `SUPPORT` |
//! `UNAVAILABLE`), channel reading vs linked discussion membership separation, and
//! `ENTRY_UNAVAILABLE` without silent access.
//!
//! Security & behavioral invariants:
//! - Strictly deterministic single server-derived `RecoveryAction` per route/state.
//! - NEVER grants silent auto-admission on bypass, degraded, or unavailable routes.
//! - Public broadcast channel reading (`channel_read_observed`) is strictly separated from
//!   linked discussion group membership (`discussion_member_observed`) and NEVER auto-admits
//!   or lifts restrictions in the linked discussion supergroup.
//! - Uses caller-supplied UTC `now_secs` only; zero ambient clock calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains).

use super::{
    EntryContext, EntryOutcome, EntrySecurityReferencesInput, EntryWireScope, check_idempotency,
    ensure_not_bootstrap, format_utc_rfc3339, fresh_id, push_audit_event, push_event,
    record_commit_receipt, sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        EntryAuditEvent, EntryCapability, EntryControlState, EntryEpisodeRecord, EntryError,
        EntryLocalDecision, EntryMode, EntryOperationRecord, EntryOperationState, GuardQueryState,
        ObservationPresence, RecoveryAction, ResourceEntryMeta, ResourceKind, RouteClassification,
        TriState, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::{Action, AuthorityState, Scope},
    core_ops::{
        home_projection::subject_has_action,
        onboarding::model::{OnboardingCapability, OnboardingState, has_capability},
    },
};
use serde::Deserialize;
use serde_json::{Value, json};

const ACTION_COMMAND_ID: &str = "CR-04.entry.action.v1";
const FALLBACK_INTENT: &str = "REQUEST_FALLBACK_RECOVERY";
const FALLBACK_AUDIT_CMD: &str = "dev29.entry.fallback_recovery.v1";

/// Deterministically computes the single server-derived `(EntryLocalDecision, RecoveryAction)`
/// for a given `(route, meta, policy_mode)`.
///
/// Guarantees:
/// - `RightsLost` (`!bot_is_admin || !can_invite_users`) -> `(EntryUnavailable, Support)`
/// - `ChannelReadOnly` -> `(EntryUnavailable, Unavailable)`
/// - `GuardQueryExpired` -> `(FallbackRequired, Reenter)`
/// - `DirectAdd` | `OldInviteLink` | `AnotherAdmin` | `MissingGuard` | `FlexibleDirect`:
///   - On `Channel` -> `(EntryUnavailable, Unavailable)`
///   - When `policy_mode == Flexible || meta.bot_is_admin` -> `(FallbackRequired, Complete)`
///   - Otherwise -> `(EntryUnavailable, Support)`
/// - NEVER returns `EntryLocalDecision::Approved` (zero silent auto-admission).
pub fn compute_single_recovery_action(
    route: RouteClassification,
    meta: &ResourceEntryMeta,
    policy_mode: EntryMode,
) -> (EntryLocalDecision, RecoveryAction) {
    if route == RouteClassification::RightsLost || !meta.bot_is_admin || !meta.can_invite_users {
        return (EntryLocalDecision::EntryUnavailable, RecoveryAction::Support);
    }

    match route {
        RouteClassification::RightsLost => {
            (EntryLocalDecision::EntryUnavailable, RecoveryAction::Support)
        }
        RouteClassification::ChannelReadOnly => (
            EntryLocalDecision::EntryUnavailable,
            RecoveryAction::Unavailable,
        ),
        RouteClassification::GuardQueryExpired => (
            EntryLocalDecision::FallbackRequired,
            RecoveryAction::Reenter,
        ),
        RouteClassification::DirectAdd
        | RouteClassification::OldInviteLink
        | RouteClassification::AnotherAdmin
        | RouteClassification::MissingGuard
        | RouteClassification::FlexibleDirect => {
            if meta.resource_kind == ResourceKind::Channel {
                (
                    EntryLocalDecision::EntryUnavailable,
                    RecoveryAction::Unavailable,
                )
            } else if policy_mode == EntryMode::Flexible || meta.bot_is_admin {
                (
                    EntryLocalDecision::FallbackRequired,
                    RecoveryAction::Complete,
                )
            } else {
                (EntryLocalDecision::EntryUnavailable, RecoveryAction::Support)
            }
        }
        RouteClassification::ManagedStrict => {
            if meta.resource_kind == ResourceKind::Channel {
                (
                    EntryLocalDecision::EntryUnavailable,
                    RecoveryAction::Unavailable,
                )
            } else if meta.guard_capable != TriState::True || meta.guard_assigned != TriState::True
            {
                (
                    EntryLocalDecision::FallbackRequired,
                    RecoveryAction::Complete,
                )
            } else {
                (EntryLocalDecision::Pending, RecoveryAction::Reenter)
            }
        }
    }
}

fn recovery_guidance_code(
    route: RouteClassification,
    decision: EntryLocalDecision,
    action: RecoveryAction,
) -> &'static str {
    match (decision, action, route) {
        (EntryLocalDecision::EntryUnavailable, RecoveryAction::Support, _) => {
            "ENTRY_UNAVAILABLE_CONTACT_SUPPORT"
        }
        (
            EntryLocalDecision::EntryUnavailable,
            RecoveryAction::Unavailable,
            RouteClassification::ChannelReadOnly,
        ) => "CHANNEL_READ_ONLY_NO_GROUP_ADMISSION",
        (EntryLocalDecision::EntryUnavailable, RecoveryAction::Unavailable, _) => {
            "ENTRY_ROUTE_UNAVAILABLE"
        }
        (EntryLocalDecision::FallbackRequired, RecoveryAction::Reenter, _) => {
            "GUARD_QUERY_EXPIRED_REENTER_MANAGED_ROUTE"
        }
        (EntryLocalDecision::FallbackRequired, RecoveryAction::Complete, _) => {
            "COMPLETE_ONBOARDING_FALLBACK"
        }
        _ => "FOLLOW_MANAGED_ENTRY_ROUTE",
    }
}

fn next_episode_generation(
    entry: &EntryControlState,
    tenant_id: &str,
    resource_id: &str,
    subject_id: &str,
) -> u64 {
    entry
        .episodes
        .values()
        .filter(|e| {
            e.tenant_id == tenant_id && e.resource_id == resource_id && e.subject_id == subject_id
        })
        .map(|e| e.entry_generation)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

fn find_reusable_episode_id(
    entry: &EntryControlState,
    tenant_id: &str,
    resource_id: &str,
    subject_id: &str,
) -> Option<String> {
    entry
        .latest_episode_for_subject(tenant_id, resource_id, subject_id)
        .filter(|e| {
            !matches!(
                e.local_decision,
                EntryLocalDecision::Approved | EntryLocalDecision::Declined
            )
        })
        .map(|e| e.episode_id.clone())
}

fn parse_route_source(raw: &str) -> Result<RouteClassification, EntryError> {
    match raw {
        "DIRECT_ADD" => Ok(RouteClassification::DirectAdd),
        "OLD_INVITE_LINK" => Ok(RouteClassification::OldInviteLink),
        "ANOTHER_ADMIN" => Ok(RouteClassification::AnotherAdmin),
        "FLEXIBLE_DIRECT" => Ok(RouteClassification::FlexibleDirect),
        _ => Err(EntryError::invalid_request_field(
            "INVALID_ROUTE_SOURCE",
            "route_source",
            "UNSUPPORTED",
        )),
    }
}

fn parse_observation_presence(raw: &str, field: &str) -> Result<ObservationPresence, EntryError> {
    match raw {
        "PRESENT" => Ok(ObservationPresence::Present),
        "ABSENT" => Ok(ObservationPresence::Absent),
        "UNKNOWN" => Ok(ObservationPresence::Unknown),
        _ => Err(EntryError::invalid_request_field(
            "INVALID_OBSERVATION_PRESENCE",
            field,
            "UNSUPPORTED",
        )),
    }
}

// ============================================================================
// 1. `CR-04.entry.action.v1` (`intent: "REQUEST_FALLBACK_RECOVERY"`)
// ============================================================================

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestFallbackRecoveryInput {
    intent: String,
    resource_id: String,
    #[serde(default)]
    episode_id: Option<String>,
    #[serde(default)]
    subject_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestFallbackRecoveryRequest {
    request_id: String,
    scope: EntryWireScope,
    input: RequestFallbackRecoveryInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default, rename = "security_references")]
    _security_references: Option<EntrySecurityReferencesInput>,
}

/// Handles `CR-04.entry.action.v1` (`intent: "REQUEST_FALLBACK_RECOVERY"`):
/// recomputes exact server `local_decision`, `route_classification`, and single
/// `recovery_action` (`COMPLETE` | `REENTER` | `SUPPORT` | `UNAVAILABLE`), reports
/// separated channel vs discussion status, and records an explicit recovery operation
/// without EVER issuing a silent access grant.
pub fn handle_request_fallback_recovery(
    authority: &AuthorityState,
    onboarding: &OnboardingState,
    entry: &mut EntryControlState,
    ctx: &EntryContext<'_>,
    req_val: &Value,
) -> Result<EntryOutcome, EntryError> {
    ensure_not_bootstrap(ctx)?;

    let req: RequestFallbackRecoveryRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| EntryError::invalid_request("FALLBACK_RECOVERY_REQUEST_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(EntryError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if req.input.intent != FALLBACK_INTENT {
        return Err(EntryError::invalid_request_field(
            "INVALID_ENTRY_ACTION_INTENT",
            "input.intent",
            "UNSUPPORTED",
        ));
    }
    if !is_valid_opaque_id(&req.input.resource_id) {
        return Err(EntryError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "input.resource_id",
            "FORMAT",
        ));
    }
    if let Some(ref ep_id) = req.input.episode_id {
        if !is_valid_opaque_id(ep_id) {
            return Err(EntryError::invalid_request_field(
                "EPISODE_ID_INVALID",
                "input.episode_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref sid) = req.input.subject_id {
        if !is_valid_opaque_id(sid) {
            return Err(EntryError::invalid_request_field(
                "SUBJECT_ID_INVALID",
                "input.subject_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref ikey) = req.idempotency_key {
        if !is_valid_opaque_id(ikey) {
            return Err(EntryError::invalid_request_field(
                "IDEMPOTENCY_KEY_INVALID",
                "idempotency_key",
                "FORMAT",
            ));
        }
    }
    if let Some(exp_ver) = req.expected_version {
        if exp_ver < 1 {
            return Err(EntryError::invalid_request_field(
                "EXPECTED_VERSION_INVALID",
                "expected_version",
                "RANGE",
            ));
        }
    }

    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;
    if let Some(ref srid) = scope_res_id {
        if srid != &req.input.resource_id {
            return Err(EntryError::not_found("RESOURCE_SCOPE_MISMATCH"));
        }
    }

    let meta = entry
        .resource_meta
        .get(&req.input.resource_id)
        .cloned()
        .ok_or(EntryError::not_found("RESOURCE_NOT_FOUND"))?;
    if meta.tenant_id != tenant_id {
        return Err(EntryError::not_found("RESOURCE_NOT_FOUND"));
    }

    let policy = entry.policies.get(&req.input.resource_id).cloned();
    let community_id = policy
        .as_ref()
        .map(|p| p.community_id.clone())
        .or_else(|| meta.community_id.clone())
        .unwrap_or_else(|| "comm-unknown".to_owned());

    let auth_scope = Scope::Resource {
        project_id: tenant_id.clone(),
        resource_id: req.input.resource_id.clone(),
    };
    let caller_is_operator = entry.has_entry_capability(
        &tenant_id,
        ctx.subject_id,
        EntryCapability::EntryManage,
    ) || entry.has_entry_capability(
        &tenant_id,
        ctx.subject_id,
        EntryCapability::ModerationRestrict,
    ) || subject_has_action(
        authority,
        ctx.subject_id,
        &auth_scope,
        Action::BindingManage,
        ctx.now_secs,
    );

    let target_subject_id = req
        .input
        .subject_id
        .clone()
        .unwrap_or_else(|| ctx.subject_id.to_owned());

    if target_subject_id != ctx.subject_id && !caller_is_operator {
        return Err(EntryError::forbidden("FALLBACK_RECOVERY_SUBJECT_FORBIDDEN"));
    }

    let caller_has_self_access = entry.has_entry_capability(
        &tenant_id,
        ctx.subject_id,
        EntryCapability::EntryRead,
    ) || has_capability(
        onboarding,
        ctx.subject_id,
        &tenant_id,
        &community_id,
        OnboardingCapability::OnboardingSelf,
    ) || has_capability(
        onboarding,
        ctx.subject_id,
        &tenant_id,
        &community_id,
        OnboardingCapability::HomeRead,
    );

    if !caller_is_operator && !caller_has_self_access {
        return Err(EntryError::forbidden("FALLBACK_RECOVERY_FORBIDDEN"));
    }

    // Check idempotency if caller supplied an idempotency_key.
    let idem_digest = req.idempotency_key.as_ref().map(|_| {
        sha256_payload_hex(
            ACTION_COMMAND_ID,
            &json!({
                "intent": FALLBACK_INTENT,
                "tenant_id": tenant_id,
                "resource_id": req.input.resource_id,
                "episode_id": req.input.episode_id,
                "subject_id": target_subject_id,
                "expected_version": req.expected_version,
            }),
        )
    });
    if let Some(ref ikey) = req.idempotency_key {
        if let Some(ref digest) = idem_digest {
            if let Some(stored) =
                check_idempotency(entry, ACTION_COMMAND_ID, ctx.subject_id, ikey, digest)?
            {
                return Ok(EntryOutcome::read_only(wrap_ok(
                    &req.request_id,
                    stored,
                    ctx.correlation_id,
                )));
            }
        }
    }

    let existing_episode = match req.input.episode_id.as_deref() {
        Some(ep_id) => {
            let ep = entry
                .episodes
                .get(ep_id)
                .cloned()
                .ok_or(EntryError::not_found("EPISODE_NOT_FOUND"))?;
            if ep.tenant_id != tenant_id || ep.resource_id != req.input.resource_id {
                return Err(EntryError::not_found("EPISODE_NOT_FOUND"));
            }
            if ep.subject_id != ctx.subject_id && !caller_is_operator {
                return Err(EntryError::forbidden("EPISODE_SUBJECT_FORBIDDEN"));
            }
            Some(ep)
        }
        None => entry
            .latest_episode_for_subject(&tenant_id, &req.input.resource_id, &target_subject_id)
            .cloned(),
    };

    let policy_mode = policy
        .as_ref()
        .map(|p| p.mode)
        .unwrap_or(EntryMode::Flexible);
    let policy_id = policy
        .as_ref()
        .map(|p| p.id.clone())
        .unwrap_or_else(|| format!("pol-{}", req.input.resource_id));
    let policy_revision = policy.as_ref().map(|p| p.policy_revision).unwrap_or(1);

    let effective_route = if !meta.bot_is_admin || !meta.can_invite_users {
        RouteClassification::RightsLost
    } else if meta.resource_kind == ResourceKind::Channel {
        RouteClassification::ChannelReadOnly
    } else if let Some(ref ep) = existing_episode {
        let guard_expired = entry
            .active_guard_query_for_episode(&ep.episode_id)
            .is_some_and(|q| {
                q.state == GuardQueryState::Expired || ctx.now_secs > q.query_expires_at_secs
            });
        if guard_expired {
            RouteClassification::GuardQueryExpired
        } else if policy_mode == EntryMode::Strict
            && ep.route_classification == RouteClassification::ManagedStrict
            && (meta.guard_capable != TriState::True || meta.guard_assigned != TriState::True)
        {
            RouteClassification::MissingGuard
        } else {
            ep.route_classification
        }
    } else if policy_mode == EntryMode::Strict
        && (meta.guard_capable != TriState::True || meta.guard_assigned != TriState::True)
    {
        RouteClassification::MissingGuard
    } else if policy_mode == EntryMode::Flexible {
        RouteClassification::FlexibleDirect
    } else {
        RouteClassification::ManagedStrict
    };

    let (local_decision, recovery_action) =
        compute_single_recovery_action(effective_route, &meta, policy_mode);
    let guidance_code = recovery_guidance_code(effective_route, local_decision, recovery_action);

    let effective_subject = existing_episode
        .as_ref()
        .map(|e| e.subject_id.clone())
        .unwrap_or_else(|| target_subject_id.clone());

    let latest_sub = onboarding.latest_submission_for_subject(&community_id, &effective_subject);
    let linked_sub_id = latest_sub.map(|s| s.submission_id.clone());
    let linked_sub_state = latest_sub.map(|s| s.state.as_str().to_owned());
    let linked_sub_ttl = latest_sub.map(|s| s.expires_at_secs);

    let (episode_id, telegram_obs, channel_read_obs, discussion_obs) =
        if let Some(ep) = existing_episode {
            let ep_id = ep.episode_id.clone();
            if let Some(ep_mut) = entry.episodes.get_mut(&ep_id) {
                ep_mut.route_classification = effective_route;
                ep_mut.local_decision = local_decision;
                ep_mut.recovery_action = Some(recovery_action);
                if ep_mut.submission_id.is_none() {
                    ep_mut.submission_id = linked_sub_id;
                    ep_mut.submission_state = linked_sub_state;
                    ep_mut.submission_ttl_expires_at_secs = linked_sub_ttl;
                }
                ep_mut.updated_at_secs = ctx.now_secs;
                (
                    ep_id,
                    ep_mut.telegram_observation,
                    ep_mut.channel_read_observed,
                    ep_mut.discussion_member_observed,
                )
            } else {
                return Err(EntryError::not_found("EPISODE_NOT_FOUND"));
            }
        } else {
            let ep_id = fresh_id(entry, "ep");
            let next_gen = next_episode_generation(
                entry,
                &tenant_id,
                &req.input.resource_id,
                &effective_subject,
            );
            let record = EntryEpisodeRecord {
                episode_id: ep_id.clone(),
                tenant_id: tenant_id.clone(),
                community_id: community_id.clone(),
                resource_id: req.input.resource_id.clone(),
                subject_id: effective_subject.clone(),
                entry_generation: next_gen,
                frozen_policy_id: policy_id,
                frozen_policy_revision: policy_revision,
                frozen_entry_mode: policy_mode,
                submission_id: linked_sub_id,
                submission_state: linked_sub_state,
                submission_ttl_expires_at_secs: linked_sub_ttl,
                local_decision,
                route_classification: effective_route,
                recovery_action: Some(recovery_action),
                telegram_observation: ObservationPresence::Unknown,
                channel_read_observed: false,
                discussion_member_observed: ObservationPresence::Unknown,
                created_at_secs: ctx.now_secs,
                updated_at_secs: ctx.now_secs,
            };
            entry.episodes.insert(ep_id.clone(), record);
            (
                ep_id,
                ObservationPresence::Unknown,
                false,
                ObservationPresence::Unknown,
            )
        };

    // Inspect linked discussion group separately if resource is a Channel.
    let linked_discussion_obs = if let Some(ref disc_id) = meta.linked_discussion_resource_id {
        entry
            .latest_episode_for_subject(&tenant_id, disc_id, &effective_subject)
            .map(|e| e.discussion_member_observed)
            .unwrap_or(discussion_obs)
    } else {
        discussion_obs
    };

    let operation_id = fresh_id(entry, "op-fb");
    let op = EntryOperationRecord {
        id: operation_id.clone(),
        version: 1,
        created_at_secs: ctx.now_secs,
        updated_at_secs: ctx.now_secs,
        tenant_id: tenant_id.clone(),
        resource_id: req.input.resource_id.clone(),
        actor_id: ctx.subject_id.to_owned(),
        intent_id: FALLBACK_INTENT.to_owned(),
        command_id: ACTION_COMMAND_ID.to_owned(),
        decision_version: policy_revision,
        binding_epoch: 1,
        proof_id: None,
        cause_root_id: Some(episode_id.clone()),
        deadline_secs: None,
        reason_code: Some(guidance_code.to_owned()),
        state: EntryOperationState::Confirmed,
        dispatched_at_secs: Some(ctx.now_secs),
        observed_at_secs: ctx.now_secs,
        telegram_observation: telegram_obs,
        local_decision_ref: Some(episode_id.clone()),
        summary: format!(
            "Fallback recovery resolved: route={}, decision={}, action={} (zero silent grant)",
            effective_route.as_str(),
            local_decision.as_str(),
            recovery_action.as_str()
        ),
    };
    entry.operations.insert(operation_id.clone(), op);

    let result_val = json!({
        "episode_id": episode_id,
        "resource_id": req.input.resource_id,
        "community_id": community_id,
        "subject_id": effective_subject,
        "route_classification": effective_route.as_str(),
        "local_decision": local_decision.as_str(),
        "recovery_action": recovery_action.as_str(),
        "guidance_code": guidance_code,
        "operation_id": operation_id,
        "observed_at": format_utc_rfc3339(ctx.now_secs),
        "telegram_observation": telegram_obs.as_str(),
        "channel_vs_discussion": {
            "resource_kind": meta.resource_kind.as_str(),
            "linked_discussion_resource_id": meta.linked_discussion_resource_id,
            "channel_read_observed": channel_read_obs,
            "discussion_member_observed": linked_discussion_obs.as_str(),
            "channel_read_implies_discussion_access": false,
        },
        "access_grant_issued": false,
    });

    if let Some(ref ikey) = req.idempotency_key {
        if let Some(digest) = idem_digest {
            store_idempotency(
                entry,
                ACTION_COMMAND_ID,
                ctx.subject_id,
                ikey,
                digest,
                result_val.clone(),
                ctx.now_secs,
            );
        }
    }
    record_commit_receipt(entry, ACTION_COMMAND_ID, ctx, &tenant_id, &episode_id, 1);
    push_audit_event(
        entry,
        ctx,
        FALLBACK_AUDIT_CMD,
        &tenant_id,
        &episode_id,
        recovery_action.as_str(),
    );
    push_event(
        entry,
        "CR-04.entry.fallback_recovery.v1",
        &tenant_id,
        &req.input.resource_id,
        &episode_id,
        ctx,
        result_val.clone(),
    );

    Ok(EntryOutcome::mutated(wrap_ok(
        &req.request_id,
        result_val,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 2. `POST /v2/testing/entry-event` (`kind: "CHAT_MEMBER_JOIN_DIRECT"`)
// ============================================================================

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TestingChatMemberJoinDirectPayload {
    #[serde(default, rename = "kind")]
    _kind: Option<String>,
    resource_id: String,
    community_id: String,
    subject_id: String,
    route_source: String,
    #[serde(default)]
    dm_available: Option<bool>,
    #[serde(default)]
    now_secs: Option<i64>,
}

/// Handles `POST /v2/testing/entry-event` (`kind: "CHAT_MEMBER_JOIN_DIRECT"`):
/// classifies direct/bypass joins (`DIRECT_ADD`, `OLD_INVITE_LINK`, `ANOTHER_ADMIN`,
/// `FLEXIBLE_DIRECT`), marks `STRICT` bypass resources degraded, records `Present`
/// Telegram observation, creates/updates `EntryEpisodeRecord` with frozen policy snapshot
/// and single `RecoveryAction`, and emits an operation & audit record without silent access.
pub fn handle_testing_chat_member_join_direct(
    entry: &mut EntryControlState,
    onboarding: &OnboardingState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    let req: TestingChatMemberJoinDirectPayload = serde_json::from_value(payload.clone())
        .map_err(|_| EntryError::invalid_request("INVALID_CHAT_MEMBER_JOIN_DIRECT_PAYLOAD"))?;

    if !is_valid_opaque_id(&req.resource_id) {
        return Err(EntryError::invalid_request_field(
            "RESOURCE_ID_INVALID",
            "resource_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.community_id) {
        return Err(EntryError::invalid_request_field(
            "COMMUNITY_ID_INVALID",
            "community_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.subject_id) {
        return Err(EntryError::invalid_request_field(
            "SUBJECT_ID_INVALID",
            "subject_id",
            "FORMAT",
        ));
    }

    let parsed_route = parse_route_source(&req.route_source)?;
    let effective_now = req.now_secs.unwrap_or(now_secs);
    let dm_available = req.dm_available.unwrap_or(true);

    let meta_snapshot = entry
        .resource_meta
        .get(&req.resource_id)
        .cloned()
        .ok_or(EntryError::not_found("RESOURCE_NOT_FOUND"))?;
    let tenant_id = meta_snapshot.tenant_id.clone();
    if let Some(ref meta_comm) = meta_snapshot.community_id {
        if meta_comm != &req.community_id {
            return Err(EntryError::not_found("RESOURCE_COMMUNITY_MISMATCH"));
        }
    }

    let policy = entry.policies.get(&req.resource_id).cloned();
    let policy_mode = policy
        .as_ref()
        .map(|p| p.mode)
        .unwrap_or(EntryMode::Flexible);
    let policy_id = policy
        .as_ref()
        .map(|p| p.id.clone())
        .unwrap_or_else(|| format!("pol-{}", req.resource_id));
    let policy_revision = policy.as_ref().map(|p| p.policy_revision).unwrap_or(1);

    let is_strict_bypass = policy_mode == EntryMode::Strict
        && matches!(
            parsed_route,
            RouteClassification::DirectAdd
                | RouteClassification::OldInviteLink
                | RouteClassification::AnotherAdmin
        );

    let (degraded_now, degraded_reason_now) = {
        let meta_mut = entry
            .resource_meta
            .get_mut(&req.resource_id)
            .ok_or(EntryError::not_found("RESOURCE_NOT_FOUND"))?;
        if is_strict_bypass {
            meta_mut.degraded = true;
            meta_mut.degraded_reason = Some(format!("STRICT_BYPASS_{}", parsed_route.as_str()));
        }
        (meta_mut.degraded, meta_mut.degraded_reason.clone())
    };

    let updated_meta = entry
        .resource_meta
        .get(&req.resource_id)
        .cloned()
        .ok_or(EntryError::not_found("RESOURCE_NOT_FOUND"))?;

    let effective_route = if !updated_meta.bot_is_admin || !updated_meta.can_invite_users {
        RouteClassification::RightsLost
    } else if updated_meta.resource_kind == ResourceKind::Channel {
        RouteClassification::ChannelReadOnly
    } else {
        parsed_route
    };

    let (local_decision, recovery_action) =
        compute_single_recovery_action(effective_route, &updated_meta, policy_mode);
    let guidance_code = recovery_guidance_code(effective_route, local_decision, recovery_action);

    let latest_sub = onboarding.latest_submission_for_subject(&req.community_id, &req.subject_id);
    let linked_sub_id = latest_sub.map(|s| s.submission_id.clone());
    let linked_sub_state = latest_sub.map(|s| s.state.as_str().to_owned());
    let linked_sub_ttl = latest_sub.map(|s| s.expires_at_secs);

    let episode_id = if let Some(existing_id) =
        find_reusable_episode_id(entry, &tenant_id, &req.resource_id, &req.subject_id)
    {
        if let Some(ep_mut) = entry.episodes.get_mut(&existing_id) {
            ep_mut.route_classification = effective_route;
            ep_mut.local_decision = local_decision;
            ep_mut.recovery_action = Some(recovery_action);
            ep_mut.telegram_observation = ObservationPresence::Present;
            if updated_meta.resource_kind == ResourceKind::DiscussionGroup {
                ep_mut.discussion_member_observed = ObservationPresence::Present;
            }
            if ep_mut.submission_id.is_none() {
                ep_mut.submission_id = linked_sub_id;
                ep_mut.submission_state = linked_sub_state;
                ep_mut.submission_ttl_expires_at_secs = linked_sub_ttl;
            }
            ep_mut.updated_at_secs = effective_now;
        }
        existing_id
    } else {
        let ep_id = fresh_id(entry, "ep");
        let next_gen = next_episode_generation(entry, &tenant_id, &req.resource_id, &req.subject_id);
        let disc_obs = if updated_meta.resource_kind == ResourceKind::DiscussionGroup {
            ObservationPresence::Present
        } else {
            ObservationPresence::Unknown
        };
        entry.episodes.insert(
            ep_id.clone(),
            EntryEpisodeRecord {
                episode_id: ep_id.clone(),
                tenant_id: tenant_id.clone(),
                community_id: req.community_id.clone(),
                resource_id: req.resource_id.clone(),
                subject_id: req.subject_id.clone(),
                entry_generation: next_gen,
                frozen_policy_id: policy_id,
                frozen_policy_revision: policy_revision,
                frozen_entry_mode: policy_mode,
                submission_id: linked_sub_id,
                submission_state: linked_sub_state,
                submission_ttl_expires_at_secs: linked_sub_ttl,
                local_decision,
                route_classification: effective_route,
                recovery_action: Some(recovery_action),
                telegram_observation: ObservationPresence::Present,
                channel_read_observed: false,
                discussion_member_observed: disc_obs,
                created_at_secs: effective_now,
                updated_at_secs: effective_now,
            },
        );
        ep_id
    };

    let operation_id = fresh_id(entry, "op-fb");
    entry.operations.insert(
        operation_id.clone(),
        EntryOperationRecord {
            id: operation_id.clone(),
            version: 1,
            created_at_secs: effective_now,
            updated_at_secs: effective_now,
            tenant_id: tenant_id.clone(),
            resource_id: req.resource_id.clone(),
            actor_id: "system:synthetic-telegram-adapter".to_owned(),
            intent_id: "CHAT_MEMBER_JOIN_DIRECT".to_owned(),
            command_id: "TG-OBS.chat_member.join_direct.v1".to_owned(),
            decision_version: policy_revision,
            binding_epoch: 1,
            proof_id: None,
            cause_root_id: Some(episode_id.clone()),
            deadline_secs: None,
            reason_code: Some(guidance_code.to_owned()),
            state: EntryOperationState::Confirmed,
            dispatched_at_secs: Some(effective_now),
            observed_at_secs: effective_now,
            telegram_observation: ObservationPresence::Present,
            local_decision_ref: Some(episode_id.clone()),
            summary: format!(
                "Direct/bypass join observed ({}); decision={}, recovery={}, dm_available={}, silent_access=false",
                effective_route.as_str(),
                local_decision.as_str(),
                recovery_action.as_str(),
                dm_available
            ),
        },
    );

    let audit_id = fresh_id(entry, "aud-entry");
    entry.audit_events.push(EntryAuditEvent {
        audit_id,
        command_id: "dev29.testing.chat_member_join_direct.v1".to_owned(),
        actor_subject_id: req.subject_id.clone(),
        tenant_id,
        target_id: episode_id.clone(),
        outcome: recovery_action.as_str().to_owned(),
        correlation_id: format!("synth-direct-{}", episode_id),
        recorded_at_secs: effective_now,
    });

    Ok(json!({
        "status": "RECORDED",
        "episode_id": episode_id,
        "resource_id": req.resource_id,
        "community_id": req.community_id,
        "subject_id": req.subject_id,
        "route_classification": effective_route.as_str(),
        "local_decision": local_decision.as_str(),
        "recovery_action": recovery_action.as_str(),
        "guidance_code": guidance_code,
        "telegram_observation": ObservationPresence::Present.as_str(),
        "degraded": degraded_now,
        "degraded_reason": degraded_reason_now,
        "dm_available": dm_available,
        "operation_id": operation_id,
        "observed_at": format_utc_rfc3339(effective_now),
        "silent_access_granted": false,
    }))
}

// ============================================================================
// 3. `POST /v2/testing/entry-event` (`kind: "CHANNEL_DISCUSSION_EVENT"`)
// ============================================================================

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TestingChannelDiscussionPayload {
    #[serde(default, rename = "kind")]
    _kind: Option<String>,
    channel_resource_id: String,
    discussion_resource_id: String,
    subject_id: String,
    channel_read_observed: bool,
    discussion_presence: String,
    #[serde(default)]
    now_secs: Option<i64>,
}

/// Handles `POST /v2/testing/entry-event` (`kind: "CHANNEL_DISCUSSION_EVENT"`):
/// strictly separates broadcast channel reading (`channel_read_observed`) from linked
/// discussion supergroup membership (`discussion_member_observed`). Reading a channel
/// NEVER auto-admits to the linked discussion group and NEVER alters discussion restrictions.
pub fn handle_testing_channel_discussion_event(
    entry: &mut EntryControlState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    let req: TestingChannelDiscussionPayload = serde_json::from_value(payload.clone())
        .map_err(|_| EntryError::invalid_request("INVALID_CHANNEL_DISCUSSION_PAYLOAD"))?;

    if !is_valid_opaque_id(&req.channel_resource_id) {
        return Err(EntryError::invalid_request_field(
            "CHANNEL_RESOURCE_ID_INVALID",
            "channel_resource_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.discussion_resource_id) {
        return Err(EntryError::invalid_request_field(
            "DISCUSSION_RESOURCE_ID_INVALID",
            "discussion_resource_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.subject_id) {
        return Err(EntryError::invalid_request_field(
            "SUBJECT_ID_INVALID",
            "subject_id",
            "FORMAT",
        ));
    }

    let disc_presence =
        parse_observation_presence(&req.discussion_presence, "discussion_presence")?;
    let effective_now = req.now_secs.unwrap_or(now_secs);

    let channel_meta = entry
        .resource_meta
        .get(&req.channel_resource_id)
        .cloned()
        .ok_or(EntryError::not_found("CHANNEL_RESOURCE_NOT_FOUND"))?;
    let discussion_meta = entry
        .resource_meta
        .get(&req.discussion_resource_id)
        .cloned()
        .ok_or(EntryError::not_found("DISCUSSION_RESOURCE_NOT_FOUND"))?;

    if channel_meta.resource_kind != ResourceKind::Channel {
        return Err(EntryError::invalid_request_field(
            "EXPECTED_CHANNEL_RESOURCE",
            "channel_resource_id",
            "INVALID_KIND",
        ));
    }
    if !matches!(
        discussion_meta.resource_kind,
        ResourceKind::DiscussionGroup | ResourceKind::Supergroup
    ) {
        return Err(EntryError::invalid_request_field(
            "EXPECTED_DISCUSSION_GROUP_RESOURCE",
            "discussion_resource_id",
            "INVALID_KIND",
        ));
    }
    if channel_meta.tenant_id != discussion_meta.tenant_id {
        return Err(EntryError::not_found("RESOURCE_TENANT_MISMATCH"));
    }
    if let Some(ref linked_id) = channel_meta.linked_discussion_resource_id {
        if linked_id != &req.discussion_resource_id {
            return Err(EntryError::invalid_request_field(
                "CHANNEL_DISCUSSION_LINK_MISMATCH",
                "discussion_resource_id",
                "LINK_MISMATCH",
            ));
        }
    }

    let tenant_id = channel_meta.tenant_id.clone();
    let channel_policy = entry.policies.get(&req.channel_resource_id).cloned();
    let discussion_policy = entry.policies.get(&req.discussion_resource_id).cloned();

    let ch_community_id = channel_policy
        .as_ref()
        .map(|p| p.community_id.clone())
        .or_else(|| channel_meta.community_id.clone())
        .unwrap_or_else(|| "comm-alpha".to_owned());
    let disc_community_id = discussion_policy
        .as_ref()
        .map(|p| p.community_id.clone())
        .or_else(|| discussion_meta.community_id.clone())
        .unwrap_or_else(|| ch_community_id.clone());

    let ch_mode = channel_policy
        .as_ref()
        .map(|p| p.mode)
        .unwrap_or(EntryMode::Flexible);
    let ch_pol_id = channel_policy
        .as_ref()
        .map(|p| p.id.clone())
        .unwrap_or_else(|| format!("pol-{}", req.channel_resource_id));
    let ch_pol_rev = channel_policy
        .as_ref()
        .map(|p| p.policy_revision)
        .unwrap_or(1);

    let (ch_decision, ch_recovery) = compute_single_recovery_action(
        RouteClassification::ChannelReadOnly,
        &channel_meta,
        ch_mode,
    );
    let ch_obs = if req.channel_read_observed {
        ObservationPresence::Present
    } else {
        ObservationPresence::Unknown
    };

    let channel_episode_id = if let Some(existing_id) =
        find_reusable_episode_id(entry, &tenant_id, &req.channel_resource_id, &req.subject_id)
    {
        if let Some(ep_mut) = entry.episodes.get_mut(&existing_id) {
            ep_mut.route_classification = RouteClassification::ChannelReadOnly;
            ep_mut.local_decision = ch_decision;
            ep_mut.recovery_action = Some(ch_recovery);
            ep_mut.telegram_observation = ch_obs;
            ep_mut.channel_read_observed = req.channel_read_observed;
            ep_mut.discussion_member_observed = disc_presence;
            ep_mut.updated_at_secs = effective_now;
        }
        existing_id
    } else {
        let ep_id = fresh_id(entry, "ep");
        let next_gen = next_episode_generation(
            entry,
            &tenant_id,
            &req.channel_resource_id,
            &req.subject_id,
        );
        entry.episodes.insert(
            ep_id.clone(),
            EntryEpisodeRecord {
                episode_id: ep_id.clone(),
                tenant_id: tenant_id.clone(),
                community_id: ch_community_id,
                resource_id: req.channel_resource_id.clone(),
                subject_id: req.subject_id.clone(),
                entry_generation: next_gen,
                frozen_policy_id: ch_pol_id,
                frozen_policy_revision: ch_pol_rev,
                frozen_entry_mode: ch_mode,
                submission_id: None,
                submission_state: None,
                submission_ttl_expires_at_secs: None,
                local_decision: ch_decision,
                route_classification: RouteClassification::ChannelReadOnly,
                recovery_action: Some(ch_recovery),
                telegram_observation: ch_obs,
                channel_read_observed: req.channel_read_observed,
                discussion_member_observed: disc_presence,
                created_at_secs: effective_now,
                updated_at_secs: effective_now,
            },
        );
        ep_id
    };

    // Linked discussion group stays strictly independent from channel reading.
    let disc_mode = discussion_policy
        .as_ref()
        .map(|p| p.mode)
        .unwrap_or(EntryMode::Flexible);
    let disc_pol_id = discussion_policy
        .as_ref()
        .map(|p| p.id.clone())
        .unwrap_or_else(|| format!("pol-{}", req.discussion_resource_id));
    let disc_pol_rev = discussion_policy
        .as_ref()
        .map(|p| p.policy_revision)
        .unwrap_or(1);

    let disc_route = if !discussion_meta.bot_is_admin || !discussion_meta.can_invite_users {
        RouteClassification::RightsLost
    } else {
        RouteClassification::FlexibleDirect
    };
    let (disc_decision, disc_recovery) =
        compute_single_recovery_action(disc_route, &discussion_meta, disc_mode);

    let discussion_episode_id = if let Some(existing_id) = find_reusable_episode_id(
        entry,
        &tenant_id,
        &req.discussion_resource_id,
        &req.subject_id,
    ) {
        if let Some(ep_mut) = entry.episodes.get_mut(&existing_id) {
            ep_mut.route_classification = disc_route;
            ep_mut.local_decision = disc_decision;
            ep_mut.recovery_action = Some(disc_recovery);
            ep_mut.telegram_observation = disc_presence;
            ep_mut.channel_read_observed = req.channel_read_observed;
            ep_mut.discussion_member_observed = disc_presence;
            ep_mut.updated_at_secs = effective_now;
        }
        existing_id
    } else {
        let ep_id = fresh_id(entry, "ep");
        let next_gen = next_episode_generation(
            entry,
            &tenant_id,
            &req.discussion_resource_id,
            &req.subject_id,
        );
        entry.episodes.insert(
            ep_id.clone(),
            EntryEpisodeRecord {
                episode_id: ep_id.clone(),
                tenant_id: tenant_id.clone(),
                community_id: disc_community_id,
                resource_id: req.discussion_resource_id.clone(),
                subject_id: req.subject_id.clone(),
                entry_generation: next_gen,
                frozen_policy_id: disc_pol_id,
                frozen_policy_revision: disc_pol_rev,
                frozen_entry_mode: disc_mode,
                submission_id: None,
                submission_state: None,
                submission_ttl_expires_at_secs: None,
                local_decision: disc_decision,
                route_classification: disc_route,
                recovery_action: Some(disc_recovery),
                telegram_observation: disc_presence,
                channel_read_observed: req.channel_read_observed,
                discussion_member_observed: disc_presence,
                created_at_secs: effective_now,
                updated_at_secs: effective_now,
            },
        );
        ep_id
    };

    let operation_id = fresh_id(entry, "op-fb");
    entry.operations.insert(
        operation_id.clone(),
        EntryOperationRecord {
            id: operation_id.clone(),
            version: 1,
            created_at_secs: effective_now,
            updated_at_secs: effective_now,
            tenant_id: tenant_id.clone(),
            resource_id: req.channel_resource_id.clone(),
            actor_id: "system:synthetic-telegram-adapter".to_owned(),
            intent_id: "CHANNEL_DISCUSSION_EVENT".to_owned(),
            command_id: "TG-OBS.channel_discussion.v1".to_owned(),
            decision_version: ch_pol_rev,
            binding_epoch: 1,
            proof_id: None,
            cause_root_id: Some(channel_episode_id.clone()),
            deadline_secs: None,
            reason_code: Some("CHANNEL_DISCUSSION_SEPARATED".to_owned()),
            state: EntryOperationState::Confirmed,
            dispatched_at_secs: Some(effective_now),
            observed_at_secs: effective_now,
            telegram_observation: disc_presence,
            local_decision_ref: Some(discussion_episode_id.clone()),
            summary: format!(
                "Channel read ({}) kept strictly separate from linked discussion presence ({}); zero discussion auto-admission",
                req.channel_read_observed,
                disc_presence.as_str()
            ),
        },
    );

    let audit_id = fresh_id(entry, "aud-entry");
    entry.audit_events.push(EntryAuditEvent {
        audit_id,
        command_id: "dev29.testing.channel_discussion_event.v1".to_owned(),
        actor_subject_id: req.subject_id.clone(),
        tenant_id,
        target_id: channel_episode_id.clone(),
        outcome: disc_presence.as_str().to_owned(),
        correlation_id: format!("synth-ch-disc-{}", channel_episode_id),
        recorded_at_secs: effective_now,
    });

    Ok(json!({
        "status": "RECORDED",
        "channel_resource_id": req.channel_resource_id,
        "discussion_resource_id": req.discussion_resource_id,
        "subject_id": req.subject_id,
        "channel_episode_id": channel_episode_id,
        "discussion_episode_id": discussion_episode_id,
        "channel_read_observed": req.channel_read_observed,
        "discussion_member_observed": disc_presence.as_str(),
        "channel_local_decision": ch_decision.as_str(),
        "channel_recovery_action": ch_recovery.as_str(),
        "discussion_local_decision": disc_decision.as_str(),
        "discussion_recovery_action": disc_recovery.as_str(),
        "discussion_auto_admitted": false,
        "operation_id": operation_id,
        "observed_at": format_utc_rfc3339(effective_now),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core_ops::{
            entry::model::{
                DEV29_SEED_TS_SECS, GuardQueryRecord, ModerationRestrictionRecord,
                RESOURCE_ALPHA_CHANNEL, RESOURCE_ALPHA_DISCUSSION, RESOURCE_ALPHA_PRIMARY,
                RestrictionCause, RestrictionDimensions, RestrictionState, seed_dev29_fixtures,
            },
            management_ops::ManagementOpsState,
            onboarding::model::ensure_synthetic_dev27_fixtures,
        },
        mfa::MfaState,
    };

    fn seeded() -> (AuthorityState, ManagementOpsState, OnboardingState, EntryControlState) {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        seed_dev29_fixtures(
            &mut mfa.entry,
            &mut mfa.management_ops,
            &mut mfa.onboarding,
            DEV29_SEED_TS_SECS,
        );
        (mfa.authority, mfa.management_ops, mfa.onboarding, mfa.entry)
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> EntryContext<'static> {
        EntryContext {
            subject_id,
            session_id: "sess-fb-test",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-fb-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn single_recovery_action_resolver_covers_all_routes_without_silent_admission() {
        let (_, _, _, entry) = seeded();
        let healthy = &entry.resource_meta[RESOURCE_ALPHA_PRIMARY];

        // Rights lost -> EntryUnavailable + Support
        let mut lost = healthy.clone();
        lost.can_invite_users = false;
        assert_eq!(
            compute_single_recovery_action(RouteClassification::DirectAdd, &lost, EntryMode::Strict),
            (EntryLocalDecision::EntryUnavailable, RecoveryAction::Support)
        );
        assert_eq!(
            compute_single_recovery_action(
                RouteClassification::RightsLost,
                healthy,
                EntryMode::Flexible
            ),
            (EntryLocalDecision::EntryUnavailable, RecoveryAction::Support)
        );

        // ChannelReadOnly -> EntryUnavailable + Unavailable
        let ch = &entry.resource_meta[RESOURCE_ALPHA_CHANNEL];
        assert_eq!(
            compute_single_recovery_action(
                RouteClassification::ChannelReadOnly,
                ch,
                EntryMode::Flexible
            ),
            (
                EntryLocalDecision::EntryUnavailable,
                RecoveryAction::Unavailable
            )
        );

        // GuardQueryExpired -> FallbackRequired + Reenter
        assert_eq!(
            compute_single_recovery_action(
                RouteClassification::GuardQueryExpired,
                healthy,
                EntryMode::Strict
            ),
            (
                EntryLocalDecision::FallbackRequired,
                RecoveryAction::Reenter
            )
        );

        // Bypass / MissingGuard / FlexibleDirect on healthy group -> FallbackRequired + Complete
        for route in [
            RouteClassification::DirectAdd,
            RouteClassification::OldInviteLink,
            RouteClassification::AnotherAdmin,
            RouteClassification::MissingGuard,
            RouteClassification::FlexibleDirect,
        ] {
            let (dec, act) = compute_single_recovery_action(route, healthy, EntryMode::Strict);
            assert_eq!(dec, EntryLocalDecision::FallbackRequired);
            assert_eq!(act, RecoveryAction::Complete);
            assert_ne!(dec, EntryLocalDecision::Approved);
        }
    }

    #[test]
    fn direct_bypass_in_strict_mode_marks_degraded_and_produces_complete_without_silent_grant() {
        let (authority, _mgmt, onboarding, mut entry) = seeded();
        let now = DEV29_SEED_TS_SECS + 120;

        let payload = json!({
            "kind": "CHAT_MEMBER_JOIN_DIRECT",
            "resource_id": RESOURCE_ALPHA_PRIMARY,
            "community_id": "comm-alpha",
            "subject_id": "subj-dev25-applicant",
            "route_source": "DIRECT_ADD",
            "dm_available": false
        });
        let res = handle_testing_chat_member_join_direct(&mut entry, &onboarding, &payload, now)
            .expect("direct join event succeeds");

        assert_eq!(res["route_classification"], "DIRECT_ADD");
        assert_eq!(res["local_decision"], "FALLBACK_REQUIRED");
        assert_eq!(res["recovery_action"], "COMPLETE");
        assert_eq!(res["telegram_observation"], "PRESENT");
        assert_eq!(res["degraded"], true);
        assert_eq!(res["silent_access_granted"], false);
        assert!(entry.resource_meta[RESOURCE_ALPHA_PRIMARY].degraded);

        let ep_id = res["episode_id"].as_str().expect("episode_id");
        let ep = &entry.episodes[ep_id];
        assert_eq!(ep.frozen_entry_mode, EntryMode::Strict);
        assert_eq!(ep.local_decision, EntryLocalDecision::FallbackRequired);
        assert_eq!(ep.recovery_action, Some(RecoveryAction::Complete));

        // Now lose bot rights -> REQUEST_FALLBACK_RECOVERY recomputes ENTRY_UNAVAILABLE + SUPPORT
        entry
            .resource_meta
            .get_mut(RESOURCE_ALPHA_PRIMARY)
            .expect("meta")
            .bot_is_admin = false;

        let ctx = make_ctx("subj-dev25-applicant", now + 30);
        let req = json!({
            "request_id": "req-fb-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "idempotency_key": "idem-fb-1",
            "expected_version": 1,
            "input": {
                "intent": "REQUEST_FALLBACK_RECOVERY",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "episode_id": ep_id
            }
        });
        let out =
            handle_request_fallback_recovery(&authority, &onboarding, &mut entry, &ctx, &req)
                .expect("fallback recovery succeeds");
        assert!(out.mutated);
        assert_eq!(out.envelope["result"]["route_classification"], "RIGHTS_LOST");
        assert_eq!(out.envelope["result"]["local_decision"], "ENTRY_UNAVAILABLE");
        assert_eq!(out.envelope["result"]["recovery_action"], "SUPPORT");
        assert_eq!(out.envelope["result"]["access_grant_issued"], false);

        // Idempotent replay returns same result read-only
        let replay =
            handle_request_fallback_recovery(&authority, &onboarding, &mut entry, &ctx, &req)
                .expect("idempotent replay succeeds");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"], out.envelope["result"]);
    }

    #[test]
    fn channel_read_stays_strictly_separate_from_linked_discussion_membership_and_restrictions() {
        let (authority, _mgmt, onboarding, mut entry) = seeded();
        let now = DEV29_SEED_TS_SECS + 200;

        // Seed an independent restriction on the linked discussion group
        entry.restrictions.insert(
            "restr-disc-1".to_owned(),
            ModerationRestrictionRecord {
                id: "restr-disc-1".to_owned(),
                version: 1,
                created_at_secs: now - 10,
                updated_at_secs: now - 10,
                tenant_id: "proj-alpha".to_owned(),
                subject_id: "subj-dev25-applicant".to_owned(),
                resource_id: RESOURCE_ALPHA_DISCUSSION.to_owned(),
                rule_version_id: None,
                cause: RestrictionCause::Manual,
                reason_class: "MANUAL".to_owned(),
                reason: "Discussion restriction".to_owned(),
                dimensions: RestrictionDimensions {
                    send_messages: false,
                    send_media: false,
                    join: false,
                },
                expires_at_secs: None,
                state: RestrictionState::InForce,
                apply_operation_id: "op-seed-1".to_owned(),
                lift_operation_id: None,
            },
        );

        let payload = json!({
            "kind": "CHANNEL_DISCUSSION_EVENT",
            "channel_resource_id": RESOURCE_ALPHA_CHANNEL,
            "discussion_resource_id": RESOURCE_ALPHA_DISCUSSION,
            "subject_id": "subj-dev25-applicant",
            "channel_read_observed": true,
            "discussion_presence": "ABSENT"
        });
        let res = handle_testing_channel_discussion_event(&mut entry, &payload, now)
            .expect("channel discussion event succeeds");

        assert_eq!(res["channel_read_observed"], true);
        assert_eq!(res["discussion_member_observed"], "ABSENT");
        assert_eq!(res["channel_local_decision"], "ENTRY_UNAVAILABLE");
        assert_eq!(res["channel_recovery_action"], "UNAVAILABLE");
        assert_eq!(res["discussion_local_decision"], "FALLBACK_REQUIRED");
        assert_eq!(res["discussion_recovery_action"], "COMPLETE");
        assert_eq!(res["discussion_auto_admitted"], false);

        // Existing discussion restriction remains IN_FORCE untouched
        assert_eq!(
            entry.restrictions["restr-disc-1"].state,
            RestrictionState::InForce
        );

        // REQUEST_FALLBACK_RECOVERY on the channel reports separated channel vs discussion status
        let ctx = make_ctx("subj-dev25-applicant", now + 15);
        let req = json!({
            "request_id": "req-fb-ch",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "REQUEST_FALLBACK_RECOVERY",
                "resource_id": RESOURCE_ALPHA_CHANNEL
            }
        });
        let out =
            handle_request_fallback_recovery(&authority, &onboarding, &mut entry, &ctx, &req)
                .expect("channel recovery returns UNAVAILABLE guidance");
        assert_eq!(out.envelope["result"]["local_decision"], "ENTRY_UNAVAILABLE");
        assert_eq!(out.envelope["result"]["recovery_action"], "UNAVAILABLE");
        assert_eq!(
            out.envelope["result"]["channel_vs_discussion"]["channel_read_observed"],
            true
        );
        assert_eq!(
            out.envelope["result"]["channel_vs_discussion"]["discussion_member_observed"],
            "ABSENT"
        );
        assert_eq!(
            out.envelope["result"]["channel_vs_discussion"]
                ["channel_read_implies_discussion_access"],
            false
        );
    }

    #[test]
    fn expired_guard_query_resolves_reenter_and_cross_tenant_or_unauthorized_rejected() {
        let (authority, _mgmt, onboarding, mut entry) = seeded();
        let now = DEV29_SEED_TS_SECS + 500;

        entry.episodes.insert(
            "ep-gq-1".to_owned(),
            EntryEpisodeRecord {
                episode_id: "ep-gq-1".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: "subj-dev25-applicant".to_owned(),
                entry_generation: 1,
                frozen_policy_id: "pol-alpha-1".to_owned(),
                frozen_policy_revision: 1,
                frozen_entry_mode: EntryMode::Strict,
                submission_id: None,
                submission_state: None,
                submission_ttl_expires_at_secs: None,
                local_decision: EntryLocalDecision::Pending,
                route_classification: RouteClassification::ManagedStrict,
                recovery_action: None,
                telegram_observation: ObservationPresence::Unknown,
                channel_read_observed: false,
                discussion_member_observed: ObservationPresence::Unknown,
                created_at_secs: now - 400,
                updated_at_secs: now - 400,
            },
        );
        entry.guard_queries.insert(
            "gq-exp-1".to_owned(),
            GuardQueryRecord {
                query_id: "gq-exp-1".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: "subj-dev25-applicant".to_owned(),
                episode_id: "ep-gq-1".to_owned(),
                entry_generation: 1,
                state: GuardQueryState::Expired,
                created_at_secs: now - 400,
                webapp_deadline_secs: now - 390,
                query_expires_at_secs: now - 100,
                answered_at_secs: None,
                answer_action: None,
                operation_id: None,
            },
        );

        let ctx = make_ctx("subj-dev25-applicant", now);
        let req = json!({
            "request_id": "req-fb-gq",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "intent": "REQUEST_FALLBACK_RECOVERY",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "episode_id": "ep-gq-1"
            }
        });
        let out =
            handle_request_fallback_recovery(&authority, &onboarding, &mut entry, &ctx, &req)
                .expect("expired guard query resolves REENTER");
        assert_eq!(
            out.envelope["result"]["route_classification"],
            "GUARD_QUERY_EXPIRED"
        );
        assert_eq!(
            out.envelope["result"]["local_decision"],
            "FALLBACK_REQUIRED"
        );
        assert_eq!(out.envelope["result"]["recovery_action"], "REENTER");

        // Cross-tenant probe rejected with 404
        let cross_req = json!({
            "request_id": "req-fb-cross",
            "scope": { "kind": "TENANT", "tenant_id": "proj-beta" },
            "input": {
                "intent": "REQUEST_FALLBACK_RECOVERY",
                "resource_id": RESOURCE_ALPHA_PRIMARY
            }
        });
        let err_cross = handle_request_fallback_recovery(
            &authority,
            &onboarding,
            &mut entry,
            &make_ctx("subj-dev25-foreign", now),
            &cross_req,
        )
        .expect_err("cross-tenant probe must fail 404");
        assert_eq!(err_cross.status, 404);
    }
}
