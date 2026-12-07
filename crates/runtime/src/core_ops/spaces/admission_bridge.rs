//! DEV-31 Wave 2 (S8 ownership): Admission bridge between DEV-30 Decision Queue
//! (`CR-06` auto-approve / `CR-07.request.decide.v1` / `CR-07.request.override.v1` `APPROVE`)
//! and DEV-31 starter-space grants (`PinnedStarterGrantSummary` + `AccessGrantRecord`s), plus
//! `CR-04.onboarding.projection.v1` (`SELF`) Row 3 (`AccessGrant`) enrichment while keeping
//! `TelegramMembershipObservation` strictly independent.
//!
//! Security & domain invariants:
//! - Immutable approval-time policy pinning: once `SpacesState::pinned_admissions` records a
//!   subject's pinned `InitialSpacePolicy` revision for `(tenant_id, community_id, subject_id)`,
//!   later policy revisions or duplicate approval hooks NEVER overwrite or re-pin it.
//! - `FORUM_TOPIC` and `navigation_only` resources NEVER receive `AccessGrantRecord`s.
//! - Active `MANUAL` / `SPAM` / `ABUSE` moderation sanctions in `EntryControlState` fail closed:
//!   no starter or additional grants are issued, and sanctions are NEVER lifted.
//! - `observe_resource_presence` reads strictly from `EntryControlState` and NEVER fabricates
//!   `"PRESENT"` from local `GRANTED` or `APPROVED` state.
//! - `attach_grants_to_self_projection` enriches `SELF` projections (both `{ "result": ... }`
//!   and flat objects) without deleting existing keys or overwriting `telegram_observation` /
//!   `membership_observation`.
//! - Uses caller-supplied UTC `now_secs` only; Rust 1.85.0 (edition 2024) clean (zero
//!   let-chains, zero reserved `gen` identifiers, zero ambient wall-clock calls).

use super::{
    format_utc_rfc3339, fresh_id,
    model::{
        AccessGrantRecord, PinnedStarterGrantSummary, PolicyRevisionState, SpaceGrantState,
        SpaceKind, SpacesAuditEvent, SpacesState, is_valid_opaque_id,
    },
};
use crate::core_ops::{
    access_queue::model::{
        AccessQueueState, AccessRequestKind, AccessRequestRecord, AccessRequestState,
    },
    entry::model::{
        EntryAuditEvent, EntryControlState, EntryOperationRecord, EntryOperationState,
        ObservationPresence, ResourceKind, RestrictionCause, RestrictionState,
    },
};
use serde_json::{Map, Value, json};
use std::{cmp::Reverse, collections::BTreeSet};

const CMD_GRANT_GRANT: &str = "CR-08.grant.grant.v1";
const DEFAULT_BRIDGE_ACTOR: &str = "system:admission_bridge";
const DEFAULT_BRIDGE_CORRELATION: &str = "corr-spaces-admission-bridge";

// ============================================================================
// Authoritative Telegram Presence Observation (`EntryControlState` only)
// ============================================================================

fn observe_presence_enum(
    entry: &EntryControlState,
    tenant_id: &str,
    resource_id: &str,
    subject_id: &str,
) -> (ObservationPresence, Option<i64>) {
    if tenant_id.is_empty() || resource_id.is_empty() || subject_id.is_empty() {
        return (ObservationPresence::Unknown, None);
    }
    let Some(ep) = entry.latest_episode_for_subject(tenant_id, resource_id, subject_id) else {
        return (ObservationPresence::Unknown, None);
    };
    if ep.telegram_observation != ObservationPresence::Unknown {
        return (ep.telegram_observation, Some(ep.updated_at_secs));
    }
    if let Some(meta) = entry.resource_meta.get(resource_id) {
        if meta.tenant_id == tenant_id
            && meta.resource_kind == ResourceKind::DiscussionGroup
            && ep.discussion_member_observed != ObservationPresence::Unknown
        {
            return (ep.discussion_member_observed, Some(ep.updated_at_secs));
        }
    }
    (ObservationPresence::Unknown, None)
}

/// Reads the authoritative Telegram membership observation strictly from `EntryControlState`
/// (NEVER inferring `"PRESENT"` solely from a local `GRANTED` or `APPROVED` record).
pub fn observe_resource_presence(
    entry: &EntryControlState,
    tenant_id: &str,
    resource_id: &str,
    subject_id: &str,
) -> &'static str {
    let (presence, _) = observe_presence_enum(entry, tenant_id, resource_id, subject_id);
    presence.as_str()
}

// ============================================================================
// Internal Extraction & Guard Helpers
// ============================================================================

fn non_empty_str<'a>(val: Option<&'a Value>) -> Option<&'a str> {
    let raw = val.and_then(Value::as_str)?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn find_field_in_sources<'a>(sources: &[&'a Value], key: &str) -> Option<&'a str> {
    for src in sources {
        if let Some(s) = non_empty_str(src.get(key)) {
            return Some(s);
        }
    }
    None
}

fn is_approval_token(token: &str) -> bool {
    token.eq_ignore_ascii_case("APPROVE") || token.eq_ignore_ascii_case("APPROVED")
}

fn has_active_blocking_sanction(
    entry: &EntryControlState,
    tenant_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> bool {
    entry.restrictions.values().any(|r| {
        if r.tenant_id != tenant_id || r.subject_id != subject_id {
            return false;
        }
        if r.state != RestrictionState::InForce {
            return false;
        }
        if !matches!(
            r.cause,
            RestrictionCause::Manual | RestrictionCause::Spam | RestrictionCause::Abuse
        ) {
            return false;
        }
        r.expires_at_secs.is_none_or(|exp| exp > now_secs)
    })
}

fn active_grant_for_resource<'a>(
    spaces: &'a SpacesState,
    tenant_id: &str,
    resource_id: &str,
    subject_id: &str,
) -> Option<&'a AccessGrantRecord> {
    spaces.grants.values().find(|g| {
        g.tenant_id == tenant_id
            && g.resource_id == resource_id
            && g.subject_id == subject_id
            && g.state == SpaceGrantState::Granted
    })
}

fn is_grantable_resource(spaces: &SpacesState, tenant_id: &str, resource_id: &str) -> bool {
    let Some(res) = spaces.resources.get(resource_id) else {
        return false;
    };
    if res.tenant_id != tenant_id {
        return false;
    }
    if res.navigation_only || res.kind == SpaceKind::ForumTopic || res.kind.is_navigation_only() {
        return false;
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn record_grant_operation(
    entry: &mut EntryControlState,
    tenant_id: &str,
    resource_id: &str,
    actor_id: &str,
    grant_id: &str,
    source_request_id: &str,
    reason_code: &str,
    summary: String,
    obs_presence: ObservationPresence,
    correlation_id: &str,
    now_secs: i64,
) -> String {
    let op_seq = entry.next_seq();
    let op_id = format!("op-space-grant-{op_seq}");
    entry.operations.insert(
        op_id.clone(),
        EntryOperationRecord {
            id: op_id.clone(),
            version: 1,
            created_at_secs: now_secs,
            updated_at_secs: now_secs,
            tenant_id: tenant_id.to_owned(),
            resource_id: resource_id.to_owned(),
            actor_id: actor_id.to_owned(),
            intent_id: format!("intent-space-grant-{grant_id}"),
            command_id: CMD_GRANT_GRANT.to_owned(),
            decision_version: 1,
            binding_epoch: 1,
            proof_id: None,
            cause_root_id: Some(source_request_id.to_owned()),
            deadline_secs: None,
            reason_code: Some(reason_code.to_owned()),
            state: EntryOperationState::Queued,
            dispatched_at_secs: None,
            observed_at_secs: now_secs,
            telegram_observation: obs_presence,
            local_decision_ref: Some(grant_id.to_owned()),
            summary,
        },
    );

    let audit_seq = entry.next_seq();
    entry.audit_events.push(EntryAuditEvent {
        audit_id: format!("aud-entry-{audit_seq}"),
        command_id: CMD_GRANT_GRANT.to_owned(),
        actor_subject_id: actor_id.to_owned(),
        tenant_id: tenant_id.to_owned(),
        target_id: grant_id.to_owned(),
        outcome: "GRANT_OPERATION_QUEUED".to_owned(),
        correlation_id: correlation_id.to_owned(),
        recorded_at_secs: now_secs,
    });

    op_id
}

struct ParsedApprovalContext {
    tenant_id: String,
    community_id: String,
    subject_id: String,
    access_request_id: String,
    request_kind: AccessRequestKind,
    target_resource_id: Option<String>,
    decided_by: String,
    correlation_id: String,
}

fn parse_approval_context(
    spaces: &SpacesState,
    access_queue: &AccessQueueState,
    decision_envelope: &Value,
    now_secs: i64,
) -> Option<ParsedApprovalContext> {
    let result_val = decision_envelope.get("result");
    let primary = match result_val {
        Some(v) if v.is_object() => v,
        _ => decision_envelope,
    };

    let mut sources: Vec<&Value> = Vec::with_capacity(5);
    sources.push(primary);
    if let Some(req_sub) = primary.get("request") {
        if req_sub.is_object() {
            sources.push(req_sub);
        }
    }
    if let Some(dec_sub) = primary.get("decision") {
        if dec_sub.is_object() {
            sources.push(dec_sub);
        }
    }
    if result_val.is_some() {
        sources.push(decision_envelope);
    }
    if let Some(req_top) = decision_envelope.get("request") {
        if req_top.is_object() {
            sources.push(req_top);
        }
    }

    // Determine whether this envelope represents an approval.
    let explicit_decision_or_state = find_field_in_sources(&sources, "decision")
        .or_else(|| find_field_in_sources(&sources, "state"));
    if let Some(token) = explicit_decision_or_state {
        if !is_approval_token(token) {
            return None;
        }
    }

    // Resolve `access_request_id`: prefer `result.access_request_id` / `result.request_id`
    // over the outer command envelope's `request_id`.
    let envelope_req_id = non_empty_str(primary.get("access_request_id"))
        .or_else(|| {
            primary
                .get("request")
                .and_then(|r| non_empty_str(r.get("access_request_id")).or_else(|| non_empty_str(r.get("id"))))
        })
        .or_else(|| non_empty_str(primary.get("request_id")))
        .or_else(|| non_empty_str(primary.get("id")))
        .or_else(|| non_empty_str(decision_envelope.get("access_request_id")))
        .or_else(|| {
            if result_val.is_none() {
                non_empty_str(decision_envelope.get("request_id"))
            } else {
                None
            }
        });

    let queued_rec: Option<&AccessRequestRecord> =
        envelope_req_id.and_then(|rid| access_queue.requests.get(rid));

    if explicit_decision_or_state.is_none() {
        let rec = queued_rec?;
        if rec.state != AccessRequestState::Approved {
            return None;
        }
    }

    let tenant_id = queued_rec
        .map(|r| r.tenant_id.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| find_field_in_sources(&sources, "tenant_id"))
        .or_else(|| {
            decision_envelope
                .get("scope")
                .and_then(|s| non_empty_str(s.get("tenant_id")))
        })?
        .to_owned();

    let subject_id = queued_rec
        .map(|r| r.subject_id.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| find_field_in_sources(&sources, "subject_id"))?
        .to_owned();

    let target_resource_id = queued_rec
        .map(|r| r.resource_id.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| find_field_in_sources(&sources, "resource_id"))
        .or_else(|| {
            decision_envelope
                .get("scope")
                .and_then(|s| non_empty_str(s.get("resource_id")))
        })
        .map(str::to_owned);

    let community_id = queued_rec
        .map(|r| r.community_id.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| find_field_in_sources(&sources, "community_id"))
        .or_else(|| {
            target_resource_id.as_deref().and_then(|rid| {
                spaces
                    .resources
                    .get(rid)
                    .filter(|r| r.tenant_id == tenant_id)
                    .map(|r| r.community_id.as_str())
            })
        })
        .or_else(|| {
            spaces
                .policies
                .values()
                .find(|p| p.tenant_id == tenant_id && p.state == PolicyRevisionState::Published)
                .map(|p| p.community_id.as_str())
        })?
        .to_owned();

    let request_kind = match queued_rec {
        Some(r) => r.kind,
        None => match find_field_in_sources(&sources, "kind") {
            Some(k) if k.eq_ignore_ascii_case("ADDITIONAL") => AccessRequestKind::Additional,
            _ => AccessRequestKind::Join,
        },
    };

    let decided_by = queued_rec
        .and_then(|r| r.decided_by.as_deref())
        .filter(|s| !s.is_empty())
        .or_else(|| find_field_in_sources(&sources, "decided_by"))
        .or_else(|| find_field_in_sources(&sources, "actor_subject_id"))
        .or_else(|| find_field_in_sources(&sources, "actor_id"))
        .unwrap_or(DEFAULT_BRIDGE_ACTOR)
        .to_owned();

    let access_request_id = queued_rec
        .map(|r| r.id.clone())
        .or_else(|| envelope_req_id.map(str::to_owned))
        .unwrap_or_else(|| format!("areq-bridge-{now_secs}"));

    let correlation_id = non_empty_str(decision_envelope.get("correlation_id"))
        .filter(|c| is_valid_opaque_id(c))
        .unwrap_or(DEFAULT_BRIDGE_CORRELATION)
        .to_owned();

    Some(ParsedApprovalContext {
        tenant_id,
        community_id,
        subject_id,
        access_request_id,
        request_kind,
        target_resource_id,
        decided_by,
        correlation_id,
    })
}

// ============================================================================
// 1. Approval Hook (`CR-06` auto-approve / `CR-07` decide & override `APPROVE`)
// ============================================================================

/// Hook invoked atomically inside `browser_session.rs::handle_access_queue_contract`
/// right after `CR-07.request.decide.v1` or `CR-07.request.override.v1` commits `APPROVE`,
/// BEFORE `mfa_store::write_op` + `commit_mfa`.
///
/// Issues starter-space `AccessGrantRecord`s pinned to the active `InitialSpacePolicy`
/// revision (or an additional-space grant when `kind == ADDITIONAL`) and records an immutable
/// `PinnedStarterGrantSummary` without faking confirmed Telegram membership or lifting
/// independent `MANUAL`/`SPAM`/`ABUSE` sanctions.
/// Returns the list of newly issued `grant_id`s.
pub fn issue_starter_grants_on_approval(
    spaces: &mut SpacesState,
    entry: &mut EntryControlState,
    access_queue: &AccessQueueState,
    decision_envelope: &Value,
    now_secs: i64,
) -> Vec<String> {
    let Some(parsed) = parse_approval_context(spaces, access_queue, decision_envelope, now_secs)
    else {
        return Vec::new();
    };

    // Fail-closed guard: active MANUAL / SPAM / ABUSE sanctions block grant issuance
    // and are NEVER lifted by approval or grant creation.
    if has_active_blocking_sanction(entry, &parsed.tenant_id, &parsed.subject_id, now_secs) {
        return Vec::new();
    }

    // Additional space access request: issue grant for the single requested resource only
    // (leaving starter policy pin untouched).
    if parsed.request_kind == AccessRequestKind::Additional {
        let Some(ref target_rid) = parsed.target_resource_id else {
            return Vec::new();
        };
        if !is_grantable_resource(spaces, &parsed.tenant_id, target_rid) {
            return Vec::new();
        }
        if active_grant_for_resource(spaces, &parsed.tenant_id, target_rid, &parsed.subject_id)
            .is_some()
        {
            return Vec::new();
        }

        let grant_id = fresh_id(spaces, "grant-add");
        let (obs_presence, observed_at_secs) =
            observe_presence_enum(entry, &parsed.tenant_id, target_rid, &parsed.subject_id);
        let op_id = record_grant_operation(
            entry,
            &parsed.tenant_id,
            target_rid,
            &parsed.decided_by,
            &grant_id,
            &parsed.access_request_id,
            "ADDITIONAL_GRANT_APPROVED",
            format!(
                "Additional space grant issued on approval of {}",
                parsed.access_request_id
            ),
            obs_presence,
            &parsed.correlation_id,
            now_secs,
        );

        spaces.grants.insert(
            grant_id.clone(),
            AccessGrantRecord {
                grant_id: grant_id.clone(),
                version: 1,
                tenant_id: parsed.tenant_id.clone(),
                community_id: parsed.community_id.clone(),
                resource_id: target_rid.clone(),
                subject_id: parsed.subject_id.clone(),
                state: SpaceGrantState::Granted,
                reason: format!(
                    "Approved additional space access request {}",
                    parsed.access_request_id
                ),
                source_policy_id: None,
                source_policy_revision: None,
                source_request_id: Some(parsed.access_request_id.clone()),
                last_operation_id: Some(op_id),
                observation_state: obs_presence.as_str().to_owned(),
                observed_at_secs,
                granted_by: parsed.decided_by.clone(),
                created_at_secs: now_secs,
                updated_at_secs: now_secs,
            },
        );

        let audit_id = fresh_id(spaces, "aud-spaces");
        spaces.audit_events.push(SpacesAuditEvent {
            audit_id,
            command_id: CMD_GRANT_GRANT.to_owned(),
            actor_subject_id: parsed.decided_by,
            tenant_id: parsed.tenant_id,
            target_id: grant_id.clone(),
            outcome: "ADDITIONAL_GRANT_ISSUED".to_owned(),
            correlation_id: parsed.correlation_id,
            recorded_at_secs: now_secs,
        });

        return vec![grant_id];
    }

    // Join admission approval: immutable approval-time policy pinning.
    let pin_key = SpacesState::subject_community_key(
        &parsed.tenant_id,
        &parsed.community_id,
        &parsed.subject_id,
    );
    if spaces.pinned_admissions.contains_key(&pin_key) {
        // NEVER overwrite or re-pin an already pinned admission to a newer policy revision.
        return Vec::new();
    }

    let Some((policy_id, policy_revision, initial_space_ids)) = spaces
        .current_policy(&parsed.community_id)
        .filter(|p| {
            p.state == PolicyRevisionState::Published
                && p.tenant_id == parsed.tenant_id
                && p.community_id == parsed.community_id
        })
        .map(|p| {
            (
                p.policy_id.clone(),
                p.policy_revision,
                p.initial_space_ids.clone(),
            )
        })
    else {
        return Vec::new();
    };

    let mut seen_resources: BTreeSet<String> = BTreeSet::new();
    let mut granted_resource_ids: Vec<String> = Vec::new();
    let mut pinned_grant_ids: Vec<String> = Vec::new();
    let mut newly_issued_grant_ids: Vec<String> = Vec::new();

    for resource_id in initial_space_ids {
        if !seen_resources.insert(resource_id.clone()) {
            continue;
        }
        if !is_grantable_resource(spaces, &parsed.tenant_id, &resource_id) {
            continue;
        }

        if let Some(existing) = active_grant_for_resource(
            spaces,
            &parsed.tenant_id,
            &resource_id,
            &parsed.subject_id,
        ) {
            granted_resource_ids.push(resource_id);
            pinned_grant_ids.push(existing.grant_id.clone());
            continue;
        }

        let grant_id = fresh_id(spaces, "grant-starter");
        let (obs_presence, observed_at_secs) =
            observe_presence_enum(entry, &parsed.tenant_id, &resource_id, &parsed.subject_id);
        let op_id = record_grant_operation(
            entry,
            &parsed.tenant_id,
            &resource_id,
            &parsed.decided_by,
            &grant_id,
            &parsed.access_request_id,
            "STARTER_GRANT_PINNED",
            format!(
                "Starter space grant issued on approval (policy={} rev={})",
                policy_id, policy_revision
            ),
            obs_presence,
            &parsed.correlation_id,
            now_secs,
        );

        spaces.grants.insert(
            grant_id.clone(),
            AccessGrantRecord {
                grant_id: grant_id.clone(),
                version: 1,
                tenant_id: parsed.tenant_id.clone(),
                community_id: parsed.community_id.clone(),
                resource_id: resource_id.clone(),
                subject_id: parsed.subject_id.clone(),
                state: SpaceGrantState::Granted,
                reason: format!(
                    "Pinned starter grant from InitialSpacePolicy {} rev {}",
                    policy_id, policy_revision
                ),
                source_policy_id: Some(policy_id.clone()),
                source_policy_revision: Some(policy_revision),
                source_request_id: Some(parsed.access_request_id.clone()),
                last_operation_id: Some(op_id),
                observation_state: obs_presence.as_str().to_owned(),
                observed_at_secs,
                granted_by: parsed.decided_by.clone(),
                created_at_secs: now_secs,
                updated_at_secs: now_secs,
            },
        );

        let audit_id = fresh_id(spaces, "aud-spaces");
        spaces.audit_events.push(SpacesAuditEvent {
            audit_id,
            command_id: CMD_GRANT_GRANT.to_owned(),
            actor_subject_id: parsed.decided_by.clone(),
            tenant_id: parsed.tenant_id.clone(),
            target_id: grant_id.clone(),
            outcome: "STARTER_GRANT_ISSUED".to_owned(),
            correlation_id: parsed.correlation_id.clone(),
            recorded_at_secs: now_secs,
        });

        granted_resource_ids.push(resource_id);
        pinned_grant_ids.push(grant_id.clone());
        newly_issued_grant_ids.push(grant_id);
    }

    spaces.pinned_admissions.insert(
        pin_key,
        PinnedStarterGrantSummary {
            tenant_id: parsed.tenant_id,
            community_id: parsed.community_id,
            subject_id: parsed.subject_id,
            access_request_id: parsed.access_request_id,
            policy_id,
            policy_revision,
            granted_resource_ids,
            grant_ids: pinned_grant_ids,
            pinned_at_secs: now_secs,
        },
    );

    newly_issued_grant_ids
}

// ============================================================================
// 2. `CR-04.onboarding.projection.v1` (`SELF`) Row 3 Grant Enrichment Hook
// ============================================================================

fn grant_state_sort_rank(state: SpaceGrantState) -> u8 {
    match state {
        SpaceGrantState::Granted => 0,
        SpaceGrantState::Revoked => 1,
        SpaceGrantState::Expired => 2,
    }
}

fn resolve_projection_scope(
    spaces: &SpacesState,
    subject_id: &str,
    req_val: &Value,
    target_obj: &Map<String, Value>,
    outer_val: &Value,
) -> (String, String) {
    let self_obj = target_obj.get("self").and_then(Value::as_object);

    let tenant_id = non_empty_str(req_val.get("scope").and_then(|s| s.get("tenant_id")))
        .or_else(|| non_empty_str(req_val.get("input").and_then(|i| i.get("tenant_id"))))
        .or_else(|| non_empty_str(req_val.get("tenant_id")))
        .or_else(|| non_empty_str(target_obj.get("tenant_id")))
        .or_else(|| self_obj.and_then(|s| non_empty_str(s.get("tenant_id"))))
        .or_else(|| non_empty_str(outer_val.get("tenant_id")))
        .unwrap_or("proj-alpha")
        .to_owned();

    let community_id = non_empty_str(req_val.get("input").and_then(|i| i.get("community_id")))
        .or_else(|| non_empty_str(req_val.get("scope").and_then(|s| s.get("community_id"))))
        .or_else(|| non_empty_str(req_val.get("community_id")))
        .or_else(|| non_empty_str(target_obj.get("community_id")))
        .or_else(|| self_obj.and_then(|s| non_empty_str(s.get("community_id"))))
        .or_else(|| non_empty_str(outer_val.get("community_id")))
        .or_else(|| {
            spaces
                .pinned_admissions
                .values()
                .find(|p| p.tenant_id == tenant_id && p.subject_id == subject_id)
                .map(|p| p.community_id.as_str())
        })
        .or_else(|| {
            spaces
                .grants
                .values()
                .find(|g| g.tenant_id == tenant_id && g.subject_id == subject_id)
                .map(|g| g.community_id.as_str())
        })
        .unwrap_or(if tenant_id == "proj-beta" {
            "comm-beta"
        } else {
            "comm-alpha"
        })
        .to_owned();

    (tenant_id, community_id)
}

/// Hook invoked inside `browser_session.rs::handle_onboarding_contract` right after
/// `CR-04.onboarding.projection.v1` (`SELF`) succeeds (and after DEV-30 decision enrichment)
/// to attach live granted starter/additional spaces alongside `grant_state` for
/// `OnboardingStatusView` Row 3 (`AccessGrant`) without altering `telegram_observation` or
/// `membership_observation`.
///
/// Supports both wrapped `{ "result": { ... } }` envelopes and flat `Value` objects.
pub fn attach_grants_to_self_projection(
    spaces: &SpacesState,
    entry: &EntryControlState,
    subject_id: &str,
    req_val: &Value,
    projection_envelope: &mut Value,
) {
    if subject_id.is_empty() {
        return;
    }

    let has_result_obj = projection_envelope
        .get("result")
        .and_then(Value::as_object)
        .is_some();

    let (tenant_id, community_id) = {
        let target_ref = if has_result_obj {
            projection_envelope
                .get("result")
                .and_then(Value::as_object)
        } else {
            projection_envelope.as_object()
        };
        let Some(target_obj) = target_ref else {
            return;
        };
        if let Some(view) = target_obj.get("view").and_then(Value::as_str) {
            if view != "SELF" {
                return;
            }
        }
        resolve_projection_scope(spaces, subject_id, req_val, target_obj, projection_envelope)
    };

    let mut subject_grants: Vec<&AccessGrantRecord> = spaces
        .grants
        .values()
        .filter(|g| g.tenant_id == tenant_id && g.subject_id == subject_id)
        .collect();
    subject_grants.sort_by(|a, b| {
        (
            grant_state_sort_rank(a.state),
            Reverse(a.updated_at_secs),
            a.grant_id.as_str(),
        )
            .cmp(&(
                grant_state_sort_rank(b.state),
                Reverse(b.updated_at_secs),
                b.grant_id.as_str(),
            ))
    });

    let mut active_grants_count: usize = 0;
    let mut revoked_grants_count: usize = 0;
    let mut expired_grants_count: usize = 0;

    let mut access_grants_json: Vec<Value> = Vec::with_capacity(subject_grants.len());
    for g in subject_grants {
        match g.state {
            SpaceGrantState::Granted => active_grants_count += 1,
            SpaceGrantState::Revoked => revoked_grants_count += 1,
            SpaceGrantState::Expired => expired_grants_count += 1,
        }

        let res_opt = spaces
            .resources
            .get(&g.resource_id)
            .filter(|r| r.tenant_id == tenant_id);
        let resource_name = res_opt
            .map(|r| r.name.as_str())
            .unwrap_or(g.resource_id.as_str());
        let kind = res_opt.map(|r| r.kind.as_str()).unwrap_or("PRIVATE_CHAT");
        let live_observation =
            observe_resource_presence(entry, &g.tenant_id, &g.resource_id, &g.subject_id);

        access_grants_json.push(json!({
            "grant_id": g.grant_id,
            "version": g.version,
            "resource_id": g.resource_id,
            "resource_name": resource_name,
            "kind": kind,
            "state": g.state.as_str(),
            "reason": g.reason,
            "source_policy_id": g.source_policy_id,
            "source_policy_revision": g.source_policy_revision,
            "source_request_id": g.source_request_id,
            "last_operation_id": g.last_operation_id,
            "observation_state": live_observation,
            "updated_at_secs": g.updated_at_secs,
            "updated_at": format_utc_rfc3339(g.updated_at_secs),
        }));
    }

    let pin_key = SpacesState::subject_community_key(&tenant_id, &community_id, subject_id);
    let pin_opt = spaces.pinned_admissions.get(&pin_key);

    let starter_policy_pin_json = match pin_opt {
        Some(pin) => json!({
            "policy_id": pin.policy_id,
            "policy_revision": pin.policy_revision,
            "access_request_id": pin.access_request_id,
            "granted_resource_ids": pin.granted_resource_ids,
            "grant_ids": pin.grant_ids,
            "pinned_at_secs": pin.pinned_at_secs,
            "pinned_at": format_utc_rfc3339(pin.pinned_at_secs),
        }),
        None => Value::Null,
    };

    let active_policy = spaces
        .current_policy(&community_id)
        .filter(|p| p.tenant_id == tenant_id && p.state == PolicyRevisionState::Published);

    let (summary_policy_id, summary_policy_revision, starter_count) = match active_policy {
        Some(pol) => (
            Value::String(pol.policy_id.clone()),
            json!(pol.policy_revision),
            pol.initial_space_ids.len(),
        ),
        None => match pin_opt {
            Some(pin) => (
                Value::String(pin.policy_id.clone()),
                json!(pin.policy_revision),
                pin.granted_resource_ids.len(),
            ),
            None => (Value::Null, Value::Null, 0usize),
        },
    };

    let initial_spaces_summary_json = json!({
        "policy_id": summary_policy_id,
        "policy_revision": summary_policy_revision,
        "starter_count": starter_count,
        "active_grants_count": active_grants_count,
        "revoked_grants_count": revoked_grants_count,
        "expired_grants_count": expired_grants_count,
    });

    let derived_grant_state: Option<&'static str> = if active_grants_count > 0 {
        Some("GRANTED")
    } else if revoked_grants_count > 0 {
        Some("REVOKED")
    } else if expired_grants_count > 0 {
        Some("EXPIRED")
    } else {
        None
    };

    let access_grants_val = Value::Array(access_grants_json);

    let target_obj_mut = if has_result_obj {
        projection_envelope
            .get_mut("result")
            .and_then(Value::as_object_mut)
    } else {
        projection_envelope.as_object_mut()
    };

    let Some(target_obj) = target_obj_mut else {
        return;
    };

    target_obj.insert("access_grants".to_owned(), access_grants_val.clone());
    target_obj.insert(
        "starter_policy_pin".to_owned(),
        starter_policy_pin_json.clone(),
    );
    target_obj.insert(
        "initial_spaces_summary".to_owned(),
        initial_spaces_summary_json.clone(),
    );

    if let Some(gs) = derived_grant_state {
        if target_obj.contains_key("grant_state") {
            target_obj.insert("grant_state".to_owned(), Value::String(gs.to_owned()));
        }
    }

    // Mirror onto nested `self` object if present, strictly preserving `telegram_observation`
    // and `membership_observation`.
    if let Some(self_obj) = target_obj.get_mut("self").and_then(Value::as_object_mut) {
        self_obj.insert("access_grants".to_owned(), access_grants_val);
        self_obj.insert("starter_policy_pin".to_owned(), starter_policy_pin_json);
        self_obj.insert(
            "initial_spaces_summary".to_owned(),
            initial_spaces_summary_json,
        );
        if let Some(gs) = derived_grant_state {
            self_obj.insert("grant_state".to_owned(), Value::String(gs.to_owned()));
        }
    }
}

// ============================================================================
// Unit Tests (`FC-SPACE-STARTER` / `FC-SPACE-RESOURCE-GUARD` / `SELF` Row 3)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::{
        entry::model::{
            EntryEpisodeRecord, EntryLocalDecision, EntryMode, ModerationRestrictionRecord,
            RESOURCE_ALPHA_PRIMARY, RestrictionDimensions, RouteClassification,
        },
        spaces::model::{
            DEV31_SEED_TS_SECS, InitialSpacePolicyRecord, POLICY_ALPHA_V1, RESOURCE_ALPHA_APP,
            RESOURCE_ALPHA_NEWS, RESOURCE_ALPHA_TOPIC, RESOURCE_ALPHA_VIP, seed_dev31_fixtures,
        },
    };

    const NOW: i64 = DEV31_SEED_TS_SECS + 500;
    const OWNER_ID: &str = "subj-dev25-owner";
    const APPLICANT_ID: &str = "subj-dev25-applicant";

    fn seeded_spaces() -> SpacesState {
        let mut spaces = SpacesState::default();
        seed_dev31_fixtures(&mut spaces, DEV31_SEED_TS_SECS);
        spaces
    }

    fn make_approved_join_request(
        request_id: &str,
        subject_id: &str,
        state: AccessRequestState,
    ) -> AccessRequestRecord {
        AccessRequestRecord {
            id: request_id.to_owned(),
            version: 2,
            created_at_secs: NOW - 100,
            updated_at_secs: NOW,
            tenant_id: "proj-alpha".to_owned(),
            community_id: "comm-alpha".to_owned(),
            subject_id: subject_id.to_owned(),
            resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
            kind: AccessRequestKind::Join,
            decision_reason: Some("Welcome".to_owned()),
            state,
            submission_id: Some("sub-alpha-1".to_owned()),
            episode_id: None,
            entry_mode: Some("STRICT".to_owned()),
            guard_query_id: None,
            last_operation_id: Some("op-access-1".to_owned()),
            decided_by: Some(OWNER_ID.to_owned()),
            decided_at_secs: Some(NOW),
            overridden: false,
            applicant_label: "Applicant".to_owned(),
            source_summary: None,
            history: Vec::new(),
        }
    }

    #[test]
    fn approve_pins_rev1_starter_grants_and_rev2_does_not_mutate_rev1_pin() {
        let mut spaces = seeded_spaces();
        let mut entry = EntryControlState::default();
        let mut queue = AccessQueueState::default();

        queue.requests.insert(
            "areq-join-1".to_owned(),
            make_approved_join_request("areq-join-1", APPLICANT_ID, AccessRequestState::Approved),
        );

        let approve_envelope = json!({
            "request_id": "req-decide-1",
            "result": {
                "request_id": "areq-join-1",
                "version": 2,
                "decision": "APPROVE",
                "operation_id": "op-access-1"
            },
            "correlation_id": "corr-approve-1"
        });

        let issued = issue_starter_grants_on_approval(
            &mut spaces,
            &mut entry,
            &queue,
            &approve_envelope,
            NOW,
        );
        assert_eq!(issued.len(), 2, "rev 1 has 2 grantable starter spaces");

        let pin_key = SpacesState::subject_community_key("proj-alpha", "comm-alpha", APPLICANT_ID);
        let pin = spaces
            .pinned_admissions
            .get(&pin_key)
            .expect("pinned admission recorded");
        assert_eq!(pin.policy_id, POLICY_ALPHA_V1);
        assert_eq!(pin.policy_revision, 1);
        assert_eq!(
            pin.granted_resource_ids,
            vec![RESOURCE_ALPHA_APP.to_owned(), RESOURCE_ALPHA_NEWS.to_owned()]
        );
        assert_eq!(pin.grant_ids, issued);

        for gid in &issued {
            let g = spaces.grants.get(gid).expect("grant persisted");
            assert_eq!(g.state, SpaceGrantState::Granted);
            assert_eq!(g.source_policy_id.as_deref(), Some(POLICY_ALPHA_V1));
            assert_eq!(g.source_policy_revision, Some(1));
            assert_eq!(g.source_request_id.as_deref(), Some("areq-join-1"));
            assert_eq!(
                g.observation_state, "UNKNOWN",
                "local approval must NEVER fabricate PRESENT observation"
            );
            assert!(g.observed_at_secs.is_none());
            let op_id = g.last_operation_id.as_deref().expect("linked operation id");
            let op = entry.operations.get(op_id).expect("operation persisted");
            assert_eq!(op.state, EntryOperationState::Queued);
            assert_eq!(op.telegram_observation, ObservationPresence::Unknown);
        }

        // Publish rev 2 pointing to RESOURCE_ALPHA_VIP and supersede rev 1.
        if let Some(p1) = spaces.policies.get_mut(POLICY_ALPHA_V1) {
            p1.state = PolicyRevisionState::Superseded;
            p1.superseded_at_secs = Some(NOW + 10);
        }
        spaces.policies.insert(
            "pol-init-alpha-v2".to_owned(),
            InitialSpacePolicyRecord {
                policy_id: "pol-init-alpha-v2".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                policy_revision: 2,
                version: 1,
                state: PolicyRevisionState::Published,
                initial_space_ids: vec![RESOURCE_ALPHA_VIP.to_owned()],
                published_by: OWNER_ID.to_owned(),
                created_at_secs: NOW + 10,
                updated_at_secs: NOW + 10,
                superseded_at_secs: None,
            },
        );
        spaces
            .current_policy_by_community
            .insert("comm-alpha".to_owned(), "pol-init-alpha-v2".to_owned());

        // Calling the hook again for the already-pinned subject must NOT overwrite rev 1 pin
        // and must NOT issue rev 2's RESOURCE_ALPHA_VIP.
        let second_call = issue_starter_grants_on_approval(
            &mut spaces,
            &mut entry,
            &queue,
            &approve_envelope,
            NOW + 20,
        );
        assert!(second_call.is_empty());

        let pin_after = spaces
            .pinned_admissions
            .get(&pin_key)
            .expect("rev 1 pin preserved");
        assert_eq!(pin_after.policy_id, POLICY_ALPHA_V1);
        assert_eq!(pin_after.policy_revision, 1);
        assert_eq!(
            pin_after.granted_resource_ids,
            vec![RESOURCE_ALPHA_APP.to_owned(), RESOURCE_ALPHA_NEWS.to_owned()]
        );
        assert!(
            spaces
                .latest_grant_for("proj-alpha", RESOURCE_ALPHA_VIP, APPLICANT_ID)
                .is_none(),
            "rev 1 pinned entrant must not receive rev 2 starter space"
        );
    }

    #[test]
    fn decline_produces_zero_grants_and_forum_topic_never_gets_grant() {
        let mut spaces = seeded_spaces();
        let mut entry = EntryControlState::default();
        let mut queue = AccessQueueState::default();

        // 1. DECLINE produces 0 grants and no pin.
        queue.requests.insert(
            "areq-decline-1".to_owned(),
            make_approved_join_request("areq-decline-1", APPLICANT_ID, AccessRequestState::Declined),
        );
        let decline_envelope = json!({
            "request_id": "req-decide-2",
            "result": {
                "request_id": "areq-decline-1",
                "version": 2,
                "decision": "DECLINE",
                "operation_id": "op-access-2"
            },
            "correlation_id": "corr-decline-1"
        });
        let declined_grants = issue_starter_grants_on_approval(
            &mut spaces,
            &mut entry,
            &queue,
            &decline_envelope,
            NOW,
        );
        assert!(declined_grants.is_empty());
        let pin_key = SpacesState::subject_community_key("proj-alpha", "comm-alpha", APPLICANT_ID);
        assert!(!spaces.pinned_admissions.contains_key(&pin_key));

        // 2. Inject FORUM_TOPIC into policy initial_space_ids -> must NEVER receive a grant.
        if let Some(pol) = spaces.policies.get_mut(POLICY_ALPHA_V1) {
            pol.initial_space_ids.push(RESOURCE_ALPHA_TOPIC.to_owned());
        }
        let approve_flat = json!({
            "decision": "APPROVE",
            "tenant_id": "proj-alpha",
            "community_id": "comm-alpha",
            "subject_id": APPLICANT_ID,
            "access_request_id": "areq-topic-guard-1",
            "decided_by": OWNER_ID
        });
        let issued = issue_starter_grants_on_approval(
            &mut spaces,
            &mut entry,
            &queue,
            &approve_flat,
            NOW + 5,
        );
        assert_eq!(issued.len(), 2, "only non-topic starter spaces granted");
        assert!(
            spaces
                .grants
                .values()
                .all(|g| g.resource_id != RESOURCE_ALPHA_TOPIC),
            "FORUM_TOPIC must NEVER receive an AccessGrantRecord"
        );
        let pin = spaces.pinned_admissions.get(&pin_key).expect("pin exists");
        assert!(!pin.granted_resource_ids.contains(&RESOURCE_ALPHA_TOPIC.to_owned()));

        // 3. Direct ADDITIONAL request targeting FORUM_TOPIC also gets 0 grants.
        let topic_additional = json!({
            "decision": "APPROVE",
            "tenant_id": "proj-alpha",
            "community_id": "comm-alpha",
            "subject_id": APPLICANT_ID,
            "resource_id": RESOURCE_ALPHA_TOPIC,
            "kind": "ADDITIONAL",
            "access_request_id": "areq-topic-add-1",
            "decided_by": OWNER_ID
        });
        let topic_add_grants = issue_starter_grants_on_approval(
            &mut spaces,
            &mut entry,
            &queue,
            &topic_additional,
            NOW + 10,
        );
        assert!(topic_add_grants.is_empty());
    }

    #[test]
    fn active_manual_sanction_blocks_starter_grants_and_is_not_lifted() {
        let mut spaces = seeded_spaces();
        let mut entry = EntryControlState::default();
        let queue = AccessQueueState::default();

        entry.restrictions.insert(
            "rest-manual-1".to_owned(),
            ModerationRestrictionRecord {
                id: "rest-manual-1".to_owned(),
                version: 1,
                created_at_secs: NOW - 50,
                updated_at_secs: NOW - 50,
                tenant_id: "proj-alpha".to_owned(),
                subject_id: APPLICANT_ID.to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                rule_version_id: None,
                cause: RestrictionCause::Manual,
                reason_class: "MODERATION".to_owned(),
                reason: "Active manual sanction".to_owned(),
                dimensions: RestrictionDimensions {
                    send_messages: true,
                    send_media: true,
                    join: true,
                },
                expires_at_secs: Some(NOW + 3_600),
                state: RestrictionState::InForce,
                apply_operation_id: "op-rest-1".to_owned(),
                lift_operation_id: None,
            },
        );

        let approve_flat = json!({
            "state": "APPROVED",
            "tenant_id": "proj-alpha",
            "community_id": "comm-alpha",
            "subject_id": APPLICANT_ID,
            "access_request_id": "areq-sanctioned-1",
            "decided_by": OWNER_ID
        });
        let issued = issue_starter_grants_on_approval(
            &mut spaces,
            &mut entry,
            &queue,
            &approve_flat,
            NOW,
        );
        assert!(issued.is_empty(), "active sanction must block starter grants");
        assert_eq!(
            entry.restrictions["rest-manual-1"].state,
            RestrictionState::InForce,
            "active MANUAL sanction must never be lifted"
        );
    }

    #[test]
    fn self_projection_includes_grants_pin_states_and_honest_presence_without_altering_observation()
    {
        let mut spaces = seeded_spaces();
        let mut entry = EntryControlState::default();
        let queue = AccessQueueState::default();

        // Issue starter grants (GRANTED on res-alpha-app and res-alpha-news).
        let approve_flat = json!({
            "decision": "APPROVE",
            "tenant_id": "proj-alpha",
            "community_id": "comm-alpha",
            "subject_id": APPLICANT_ID,
            "access_request_id": "areq-self-1",
            "decided_by": OWNER_ID
        });
        let issued = issue_starter_grants_on_approval(
            &mut spaces,
            &mut entry,
            &queue,
            &approve_flat,
            NOW,
        );
        assert_eq!(issued.len(), 2);

        // Add a REVOKED grant and an EXPIRED grant for the same subject in proj-alpha.
        spaces.grants.insert(
            "grant-revoked-1".to_owned(),
            AccessGrantRecord {
                grant_id: "grant-revoked-1".to_owned(),
                version: 2,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_VIP.to_owned(),
                subject_id: APPLICANT_ID.to_owned(),
                state: SpaceGrantState::Revoked,
                reason: "Revoked after trial".to_owned(),
                source_policy_id: None,
                source_policy_revision: None,
                source_request_id: None,
                last_operation_id: None,
                observation_state: "UNKNOWN".to_owned(),
                observed_at_secs: None,
                granted_by: OWNER_ID.to_owned(),
                created_at_secs: NOW - 10,
                updated_at_secs: NOW + 1,
            },
        );
        spaces.grants.insert(
            "grant-expired-1".to_owned(),
            AccessGrantRecord {
                grant_id: "grant-expired-1".to_owned(),
                version: 2,
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                subject_id: APPLICANT_ID.to_owned(),
                state: SpaceGrantState::Expired,
                reason: "Expired access window".to_owned(),
                source_policy_id: None,
                source_policy_revision: None,
                source_request_id: None,
                last_operation_id: None,
                observation_state: "UNKNOWN".to_owned(),
                observed_at_secs: None,
                granted_by: OWNER_ID.to_owned(),
                created_at_secs: NOW - 20,
                updated_at_secs: NOW + 2,
            },
        );

        // Without any EntryEpisodeRecord, observe_resource_presence MUST return "UNKNOWN".
        assert_eq!(
            observe_resource_presence(&entry, "proj-alpha", RESOURCE_ALPHA_APP, APPLICANT_ID),
            "UNKNOWN"
        );

        // Add a confirmed PRESENT episode ONLY for RESOURCE_ALPHA_APP.
        entry.episodes.insert(
            "ep-present-1".to_owned(),
            EntryEpisodeRecord {
                episode_id: "ep-present-1".to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                resource_id: RESOURCE_ALPHA_APP.to_owned(),
                subject_id: APPLICANT_ID.to_owned(),
                entry_generation: 1,
                frozen_policy_id: "pol-entry-1".to_owned(),
                frozen_policy_revision: 1,
                frozen_entry_mode: EntryMode::Strict,
                submission_id: None,
                submission_state: None,
                submission_ttl_expires_at_secs: None,
                local_decision: EntryLocalDecision::Approved,
                route_classification: RouteClassification::ManagedStrict,
                recovery_action: None,
                telegram_observation: ObservationPresence::Present,
                channel_read_observed: false,
                discussion_member_observed: ObservationPresence::Unknown,
                created_at_secs: NOW,
                updated_at_secs: NOW + 5,
            },
        );
        assert_eq!(
            observe_resource_presence(&entry, "proj-alpha", RESOURCE_ALPHA_APP, APPLICANT_ID),
            "PRESENT"
        );
        assert_eq!(
            observe_resource_presence(&entry, "proj-alpha", RESOURCE_ALPHA_NEWS, APPLICANT_ID),
            "UNKNOWN"
        );

        let req_val = json!({
            "request_id": "req-proj-self-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "community_id": "comm-alpha", "view": "SELF" }
        });

        let mut wrapped_env = json!({
            "request_id": "req-proj-self-1",
            "result": {
                "view": "SELF",
                "self": {
                    "submission_id": "sub-alpha-1",
                    "state": "SUBMITTED",
                    "grant_state": "NONE",
                    "decision_state": "APPROVED",
                    "membership_observation": "UNKNOWN",
                    "telegram_observation": "UNKNOWN"
                },
                "editor": null
            },
            "correlation_id": "corr-proj-1"
        });

        attach_grants_to_self_projection(
            &spaces,
            &entry,
            APPLICANT_ID,
            &req_val,
            &mut wrapped_env,
        );

        let res = &wrapped_env["result"];
        let self_val = &res["self"];

        // Existing observation keys remain untouched.
        assert_eq!(self_val["membership_observation"], "UNKNOWN");
        assert_eq!(self_val["telegram_observation"], "UNKNOWN");
        assert_eq!(self_val["grant_state"], "GRANTED");

        let grants_arr = res["access_grants"]
            .as_array()
            .expect("access_grants array on result");
        assert_eq!(grants_arr.len(), 4);
        assert_eq!(
            self_val["access_grants"]
                .as_array()
                .expect("mirrored on self")
                .len(),
            4
        );

        let states: BTreeSet<&str> = grants_arr
            .iter()
            .filter_map(|g| g["state"].as_str())
            .collect();
        assert!(states.contains("GRANTED"));
        assert!(states.contains("REVOKED"));
        assert!(states.contains("EXPIRED"));

        let app_grant = grants_arr
            .iter()
            .find(|g| g["resource_id"] == RESOURCE_ALPHA_APP)
            .expect("app grant");
        assert_eq!(app_grant["observation_state"], "PRESENT");
        let news_grant = grants_arr
            .iter()
            .find(|g| g["resource_id"] == RESOURCE_ALPHA_NEWS)
            .expect("news grant");
        assert_eq!(news_grant["observation_state"], "UNKNOWN");

        assert_eq!(res["starter_policy_pin"]["policy_id"], POLICY_ALPHA_V1);
        assert_eq!(res["starter_policy_pin"]["policy_revision"], 1);
        assert_eq!(res["initial_spaces_summary"]["active_grants_count"], 2);
        assert_eq!(res["initial_spaces_summary"]["revoked_grants_count"], 1);
        assert_eq!(res["initial_spaces_summary"]["expired_grants_count"], 1);
        assert_eq!(res["initial_spaces_summary"]["starter_count"], 2);

        // Flat projection envelope also works and EDITOR view is untouched.
        let mut flat_env = json!({
            "view": "SELF",
            "tenant_id": "proj-alpha",
            "community_id": "comm-alpha",
            "grant_state": "NONE",
            "membership_observation": "UNKNOWN"
        });
        attach_grants_to_self_projection(&spaces, &entry, APPLICANT_ID, &json!({}), &mut flat_env);
        assert_eq!(flat_env["grant_state"], "GRANTED");
        assert_eq!(flat_env["membership_observation"], "UNKNOWN");
        assert_eq!(flat_env["access_grants"].as_array().unwrap().len(), 4);
        assert_eq!(flat_env["starter_policy_pin"]["policy_revision"], 1);

        let mut editor_env = json!({
            "result": {
                "view": "EDITOR",
                "self": null,
                "editor": { "community_id": "comm-alpha" }
            }
        });
        attach_grants_to_self_projection(
            &spaces,
            &entry,
            APPLICANT_ID,
            &req_val,
            &mut editor_env,
        );
        assert!(editor_env["result"].get("access_grants").is_none());
    }
}
