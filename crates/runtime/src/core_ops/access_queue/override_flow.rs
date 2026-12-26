//! DEV-30 Wave 2 (S5 ownership): `FC-ACCESS-OVERRIDE` — `CR-07.request.override.v1`
//! (Owner-only `request.override` capability, CAS `expected_version`, idempotency,
//! mandatory override reason, immutable prior decision history preservation, and
//! `entry_bridge` synchronization).
//!
//! Security & architectural invariants:
//! - Strictly fail-closed: rejects `BOOTSTRAP_RESTRICTED` sessions and enforces explicit
//!   role-free `AccessCapability::RequestOverride` (`403 FORBIDDEN` for Admins/Moderators
//!   lacking `request.override`, `404 NOT_FOUND` for foreign tenants).
//! - Requires non-empty trimmed `reason` (`1..=2048` chars, no HTML angle brackets or
//!   disallowed control chars) on every override.
//! - Enforces CAS `expected_version` (`409 VERSION_CONFLICT` with zero mutation) and
//!   decided-state preconditions (`APPROVED <-> DECLINED` only; rejects `PENDING`,
//!   `CANCELLED`, `EXPIRED`, and no-op same-decision overrides with `409 INVALID_STATE`).
//! - Appends an immutable `DecisionHistoryEntry` (`OwnerOverride`) preserving the entire
//!   prior decision trail without modifying or erasing existing entries.
//! - Uses caller-supplied UTC `ctx.now_secs` only; zero ambient clock calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).

use super::{
    AccessContext, AccessOutcome, AccessSecurityReferencesInput, AccessWireScope, append_history,
    authz, check_idempotency, ensure_not_bootstrap, entry_bridge, push_audit_event,
    record_commit_receipt, sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        AccessCapability, AccessDecision, AccessQueueError, AccessQueueState, DecisionActionKind,
        MAX_DECISION_REASON_LEN, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{entry::model::EntryControlState, onboarding::model::OnboardingState},
};
use serde::Deserialize;
use serde_json::{Value, json};

const CMD_REQUEST_OVERRIDE: &str = "CR-07.request.override.v1";

// ============================================================================
// Strict Frozen D2 Wire Input DTOs (`CR-07.request.override.v1.schema.json`)
// ============================================================================

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestOverrideEnvelope {
    request_id: String,
    scope: AccessWireScope,
    input: RequestOverrideInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    #[allow(dead_code)]
    security_references: Option<AccessSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestOverrideInput {
    request_id: String,
    decision: AccessDecision,
    reason: String,
}

// ============================================================================
// Validation Helpers
// ============================================================================

fn validate_override_reason(raw: &str) -> Result<String, AccessQueueError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AccessQueueError::invalid_request_field(
            "OVERRIDE_REASON_REQUIRED",
            "input.reason",
            "REQUIRED",
        ));
    }
    let char_count = trimmed.chars().count();
    if char_count > MAX_DECISION_REASON_LEN
        || trimmed.chars().any(|c| c.is_control() && c != '\n')
        || trimmed.contains('<')
        || trimmed.contains('>')
    {
        return Err(AccessQueueError::invalid_request_field(
            "OVERRIDE_REASON_INVALID",
            "input.reason",
            "FORMAT",
        ));
    }
    Ok(trimmed.to_owned())
}

// ============================================================================
// Public Contract Handler (`CR-07.request.override.v1`)
// ============================================================================

/// Handles `CR-07.request.override.v1` (`request.override` capability; strictly denied to
/// Admins/Moderators lacking `request.override`).
pub fn handle_request_override(
    authority: &AuthorityState,
    onboarding: &mut OnboardingState,
    entry: &mut EntryControlState,
    queue: &mut AccessQueueState,
    ctx: &AccessContext<'_>,
    req_val: &Value,
) -> Result<AccessOutcome, AccessQueueError> {
    ensure_not_bootstrap(ctx)?;

    let req: RequestOverrideEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| AccessQueueError::invalid_request("REQUEST_OVERRIDE_SCHEMA_INVALID"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(AccessQueueError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    if req.scope.kind.as_deref() != Some("TENANT") {
        return Err(AccessQueueError::invalid_request_field(
            "TENANT_SCOPE_REQUIRED",
            "scope.kind",
            "TENANT_REQUIRED",
        ));
    }
    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;

    if !is_valid_opaque_id(&req.input.request_id) {
        return Err(AccessQueueError::invalid_request_field(
            "TARGET_REQUEST_ID_INVALID",
            "input.request_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.idempotency_key) {
        return Err(AccessQueueError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }
    if req.expected_version < 1 {
        return Err(AccessQueueError::invalid_request_field(
            "EXPECTED_VERSION_INVALID",
            "expected_version",
            "MIN_1",
        ));
    }

    // Fail-closed role-free authorization & cross-tenant isolation:
    // foreign tenant -> 404 NOT_FOUND; Admin/Moderator/Applicant without `request.override` -> 403 FORBIDDEN.
    authz::require_access_capability(
        authority,
        queue,
        &tenant_id,
        ctx.subject_id,
        AccessCapability::RequestOverride,
        ctx.now_secs,
    )?;

    // Mandatory non-empty trimmed reason (1..=2048 chars) for every override.
    let clean_reason = validate_override_reason(&req.input.reason)?;

    // Pre-mutation idempotency check.
    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "scope_resource_id": scope_resource_id,
        "request_id": req.input.request_id,
        "decision": req.input.decision.as_str(),
        "reason": clean_reason,
        "expected_version": req.expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_REQUEST_OVERRIDE, &canonical_payload);
    if let Some(cached) = check_idempotency(
        queue,
        CMD_REQUEST_OVERRIDE,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha256,
    )? {
        return Ok(AccessOutcome::read_only(wrap_ok(
            &req.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    // Target lookup & tenant/resource scoping.
    let Some(existing_rec) = queue.requests.get(&req.input.request_id) else {
        return Err(AccessQueueError::not_found("ACCESS_REQUEST_NOT_FOUND"));
    };
    if existing_rec.tenant_id != tenant_id {
        return Err(AccessQueueError::not_found("ACCESS_REQUEST_TENANT_MISMATCH"));
    }
    if let Some(ref srid) = scope_resource_id {
        if existing_rec.resource_id != *srid {
            return Err(AccessQueueError::not_found(
                "ACCESS_REQUEST_RESOURCE_MISMATCH",
            ));
        }
    }

    if authz::is_ft_applicant(existing_rec, ctx.subject_id) {
        return Err(AccessQueueError::forbidden("FT_SELF_REVIEW_FORBIDDEN"));
    }

    // Optimistic concurrency check (zero mutation on stale version).
    if existing_rec.version != req.expected_version {
        return Err(AccessQueueError::version_conflict(
            "ACCESS_REQUEST_VERSION_CONFLICT",
        ));
    }

    // Override applies strictly to already-decided (`APPROVED` / `DECLINED`) requests
    // and must change the decision (`DECLINED -> APPROVED` or `APPROVED -> DECLINED`).
    if !existing_rec.state.is_decided() {
        return Err(AccessQueueError::invalid_state(
            "OVERRIDE_REQUIRES_DECIDED_STATE",
        ));
    }
    let new_state = req.input.decision.to_request_state();
    if existing_rec.state == new_state {
        return Err(AccessQueueError::invalid_state("OVERRIDE_SAME_DECISION"));
    }

    // Clone record before mutation so we can cleanly borrow `queue` mutably for `append_history`
    // while strictly preserving all prior `rec.history` entries untouched.
    let mut rec = existing_rec.clone();
    let from_state = rec.state;
    rec.version = rec.version.saturating_add(1);
    rec.state = new_state;
    rec.decision_reason = Some(clean_reason.clone());
    rec.decided_by = Some(ctx.subject_id.to_owned());
    rec.decided_at_secs = Some(ctx.now_secs);
    rec.updated_at_secs = ctx.now_secs;
    rec.overridden = true;

    let bridge = entry_bridge::sync_decision_with_entry(
        entry,
        onboarding,
        &rec,
        req.input.decision,
        true,
        ctx.subject_id,
        &clean_reason,
        ctx.correlation_id,
        ctx.now_secs,
    );
    rec.last_operation_id = Some(bridge.operation_id.clone());

    let role_label = authz::actor_role_label(authority, &tenant_id, ctx.subject_id);
    let _ = append_history(
        queue,
        &mut rec,
        DecisionActionKind::OwnerOverride,
        Some(from_state),
        new_state,
        ctx.subject_id,
        role_label,
        &clean_reason,
        Some(bridge.operation_id.clone()),
        ctx.now_secs,
    );

    let final_version = rec.version;
    let target_id = rec.id.clone();
    queue.requests.insert(target_id.clone(), rec);

    let _ = record_commit_receipt(
        queue,
        CMD_REQUEST_OVERRIDE,
        ctx,
        &tenant_id,
        &target_id,
        final_version,
    );
    let audit_outcome = match req.input.decision {
        AccessDecision::Approve => "OVERRIDE_APPROVE_OK",
        AccessDecision::Decline => "OVERRIDE_DECLINE_OK",
    };
    push_audit_event(
        queue,
        ctx,
        CMD_REQUEST_OVERRIDE,
        &tenant_id,
        &target_id,
        audit_outcome,
    );

    // Exact Frozen D2 `CR-07.request.override.v1.schema.json#/$defs/result` payload.
    let result = json!({
        "request_id": target_id,
        "version": final_version,
        "decision": req.input.decision.as_str(),
        "operation_id": bridge.operation_id,
    });

    store_idempotency(
        queue,
        CMD_REQUEST_OVERRIDE,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(AccessOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// Unit Tests (`FC-ACCESS-OVERRIDE` / `C06` & `C08`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        authority::model::{Membership, Role, Status},
        core_ops::{
            access_queue::model::{
                AccessRequestState, DEV30_SEED_TS_SECS, DecisionHistoryEntry,
                SEED_REQUEST_ALPHA_1, seed_dev30_fixtures,
            },
            entry::model::{DEV29_SEED_TS_SECS, ObservationPresence, seed_dev29_fixtures},
            management_ops::ManagementOpsState,
        },
    };

    fn test_ctx<'a>(subject_id: &'a str, now_secs: i64) -> AccessContext<'a> {
        AccessContext {
            subject_id,
            session_id: "sess-ovr-1",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-ovr-1",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn seeded_fixture() -> (
        AuthorityState,
        OnboardingState,
        EntryControlState,
        AccessQueueState,
    ) {
        let mut authority = AuthorityState::default();
        authority.memberships.insert(
            "mem-owner".to_owned(),
            Membership {
                id: "mem-owner".to_owned(),
                subject_id: "subj-dev25-owner".to_owned(),
                project_id: "proj-alpha".to_owned(),
                role: Role::Owner,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        authority.memberships.insert(
            "mem-admin".to_owned(),
            Membership {
                id: "mem-admin".to_owned(),
                subject_id: "subj-dev25-admin".to_owned(),
                project_id: "proj-alpha".to_owned(),
                role: Role::Admin,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        authority.memberships.insert(
            "mem-mod".to_owned(),
            Membership {
                id: "mem-mod".to_owned(),
                subject_id: "subj-dev25-mod".to_owned(),
                project_id: "proj-alpha".to_owned(),
                role: Role::Moderator,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );

        let mut mgmt = ManagementOpsState::default();
        let mut onboarding = OnboardingState::default();
        let mut entry = EntryControlState::default();
        seed_dev29_fixtures(&mut entry, &mut mgmt, &mut onboarding, DEV29_SEED_TS_SECS);

        let mut queue = AccessQueueState::default();
        seed_dev30_fixtures(&mut queue, &entry, DEV30_SEED_TS_SECS);
        (authority, onboarding, entry, queue)
    }

    /// Simulates a prior Admin `DECLINE` decision at version 2 on `SEED_REQUEST_ALPHA_1`.
    fn mark_alpha_declined_by_admin(queue: &mut AccessQueueState, now_secs: i64) {
        let seq = queue.next_seq();
        let hist = DecisionHistoryEntry {
            seq,
            version_after: 2,
            action: DecisionActionKind::InitialDecide,
            from_state: Some(AccessRequestState::Pending),
            to_state: AccessRequestState::Declined,
            actor_subject_id: "subj-dev25-admin".to_owned(),
            actor_role_label: "ADMIN".to_owned(),
            reason: "Missing portfolio link".to_owned(),
            operation_id: Some("op-prior-decline-1".to_owned()),
            created_at_secs: now_secs,
        };
        queue.history.push(hist.clone());
        let rec = queue.requests.get_mut(SEED_REQUEST_ALPHA_1).unwrap();
        rec.version = 2;
        rec.state = AccessRequestState::Declined;
        rec.decision_reason = Some("Missing portfolio link".to_owned());
        rec.decided_by = Some("subj-dev25-admin".to_owned());
        rec.decided_at_secs = Some(now_secs);
        rec.updated_at_secs = now_secs;
        rec.last_operation_id = Some("op-prior-decline-1".to_owned());
        rec.history.push(hist);
    }

    #[test]
    fn ft_applicant_cannot_decide_or_override_even_with_grants() {
        use crate::authority::model::{Project, ProjectStatus};
        use crate::core_ops::access_queue::decide::handle_request_decide;

        let (mut authority, mut onboarding, mut entry, mut queue) = seeded_fixture();
        let tenant = "ft-project-test";
        let now = DEV30_SEED_TS_SECS + 50;
        let owner = test_ctx("subj-dev25-owner", now);
        let admin = test_ctx("subj-dev25-admin", now);
        authority.projects.insert(tenant.into(), Project {
            id: tenant.into(), owner_subject_id: owner.subject_id.into(), ownership_epoch: 1,
            status: ProjectStatus::Active, version: 1,
        });
        for key in ["mem-owner", "mem-admin"] {
            authority.memberships.get_mut(key).unwrap().project_id = tenant.into();
        }
        queue.grant_capabilities(tenant, owner.subject_id,
            &["access.read", "access.self", "request.decide", "request.override"]);
        queue.grant_capabilities(tenant, admin.subject_id, &["access.read", "request.decide"]);
        let id = SEED_REQUEST_ALPHA_1;
        let record = queue.requests.get_mut(id).unwrap();
        record.tenant_id = tenant.into();
        record.subject_id = owner.subject_id.into();
        record.episode_id = None;
        record.submission_id = None;
        let actions = |q: &AccessQueueState, actor: &str| {
            authz::allowed_actions_for_request(&authority, q, &q.requests[id], actor, now)
        };
        assert!(authz::can_view_request_detail(&authority, &queue, &queue.requests[id], owner.subject_id, now));
        assert_eq!(actions(&queue, owner.subject_id), vec![authz::CMD_ACCESS_CANCEL]);
        assert!(actions(&queue, admin.subject_id).contains(&authz::CMD_REQUEST_DECIDE));
        let request = |version, decision: &str, key: &str| json!({
            "scope":{"kind":"TENANT","tenant_id":tenant}, "request_id":"req-ft",
            "input":{"request_id":id,"decision":decision,"reason":"Reviewed"},
            "expected_version":version, "idempotency_key":key
        });
        let snapshot = |o: &OnboardingState, e: &EntryControlState, q: &AccessQueueState| {
            serde_json::to_vec(&(o, e, q)).unwrap()
        };
        let before = snapshot(&onboarding, &entry, &queue);
        let err = handle_request_decide(&authority, &mut onboarding, &mut entry, &mut queue,
            &owner, &request(1, "APPROVE", "own")).unwrap_err();
        assert_eq!(err.status, 403);
        assert_eq!(err.detail_code, "FT_SELF_REVIEW_FORBIDDEN");
        assert_eq!(snapshot(&onboarding, &entry, &queue), before);

        assert!(handle_request_decide(&authority, &mut onboarding, &mut entry, &mut queue,
            &admin, &request(1, "DECLINE", "other")).unwrap().mutated);
        assert_eq!(queue.requests[id].state, AccessRequestState::Declined);
        assert!(!actions(&queue, owner.subject_id).contains(&authz::CMD_REQUEST_OVERRIDE));
        let before = snapshot(&onboarding, &entry, &queue);
        let err = handle_request_override(&authority, &mut onboarding, &mut entry, &mut queue,
            &owner, &request(2, "APPROVE", "override")).unwrap_err();
        assert_eq!(err.status, 403);
        assert_eq!(err.detail_code, "FT_SELF_REVIEW_FORBIDDEN");
        assert_eq!(snapshot(&onboarding, &entry, &queue), before);
    }

    #[test]
    fn owner_override_flips_declined_to_approved_and_back_preserving_full_immutable_history() {
        let (authority, mut onboarding, mut entry, mut queue) = seeded_fixture();
        mark_alpha_declined_by_admin(&mut queue, DEV30_SEED_TS_SECS + 10);

        let owner_ctx = test_ctx("subj-dev25-owner", DEV30_SEED_TS_SECS + 50);
        let req_approve = json!({
            "request_id": "req-ovr-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "request_id": SEED_REQUEST_ALPHA_1,
                "decision": "APPROVE",
                "reason": "Owner verified portfolio offline; approving entry.",
            },
            "idempotency_key": "idem-ovr-1",
            "expected_version": 2,
        });

        let out = handle_request_override(
            &authority,
            &mut onboarding,
            &mut entry,
            &mut queue,
            &owner_ctx,
            &req_approve,
        )
        .expect("owner override DECLINED -> APPROVED must succeed");

        assert!(out.mutated);
        let res = &out.envelope["result"];
        assert_eq!(res["request_id"], SEED_REQUEST_ALPHA_1);
        assert_eq!(res["version"], 3);
        assert_eq!(res["decision"], "APPROVE");
        let op1_id = res["operation_id"]
            .as_str()
            .expect("operation_id must be string")
            .to_owned();
        assert!(entry.operations.contains_key(&op1_id));
        assert_eq!(
            entry.operations[&op1_id].telegram_observation,
            ObservationPresence::Unknown
        );

        // Verify full history preserved + new OwnerOverride entry appended
        let rec_after_1 = &queue.requests[SEED_REQUEST_ALPHA_1];
        assert_eq!(rec_after_1.version, 3);
        assert_eq!(rec_after_1.state, AccessRequestState::Approved);
        assert!(rec_after_1.overridden);
        assert_eq!(rec_after_1.decided_by.as_deref(), Some("subj-dev25-owner"));
        assert_eq!(rec_after_1.last_operation_id.as_deref(), Some(op1_id.as_str()));
        assert_eq!(rec_after_1.history.len(), 3);
        assert_eq!(rec_after_1.history[0].action, DecisionActionKind::AutoEnqueue);
        assert_eq!(rec_after_1.history[1].action, DecisionActionKind::InitialDecide);
        assert_eq!(rec_after_1.history[1].actor_subject_id, "subj-dev25-admin");
        assert_eq!(rec_after_1.history[1].reason, "Missing portfolio link");
        assert_eq!(rec_after_1.history[2].action, DecisionActionKind::OwnerOverride);
        assert_eq!(rec_after_1.history[2].from_state, Some(AccessRequestState::Declined));
        assert_eq!(rec_after_1.history[2].to_state, AccessRequestState::Approved);
        assert_eq!(rec_after_1.history[2].actor_role_label, "OWNER");
        assert_eq!(rec_after_1.history[2].version_after, 3);
        assert_eq!(rec_after_1.history[2].operation_id.as_deref(), Some(op1_id.as_str()));

        // Flip back APPROVED -> DECLINED at expected_version = 3
        let owner_ctx_2 = test_ctx("subj-dev25-owner", DEV30_SEED_TS_SECS + 100);
        let req_decline = json!({
            "request_id": "req-ovr-2",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "request_id": SEED_REQUEST_ALPHA_1,
                "decision": "DECLINE",
                "reason": "Owner revoked approval after compliance re-check.",
            },
            "idempotency_key": "idem-ovr-2",
            "expected_version": 3,
        });
        let out2 = handle_request_override(
            &authority,
            &mut onboarding,
            &mut entry,
            &mut queue,
            &owner_ctx_2,
            &req_decline,
        )
        .expect("owner override APPROVED -> DECLINED must succeed");

        assert_eq!(out2.envelope["result"]["version"], 4);
        assert_eq!(out2.envelope["result"]["decision"], "DECLINE");
        let rec_after_2 = &queue.requests[SEED_REQUEST_ALPHA_1];
        assert_eq!(rec_after_2.state, AccessRequestState::Declined);
        assert_eq!(rec_after_2.history.len(), 4);
        assert_eq!(rec_after_2.history[3].from_state, Some(AccessRequestState::Approved));
        assert_eq!(rec_after_2.history[3].to_state, AccessRequestState::Declined);
        assert_eq!(queue.commit_receipts.len(), 2);
        assert_eq!(queue.audit_events.len(), 2);
    }

    #[test]
    fn admin_moderator_applicant_get_403_foreign_gets_404_and_bootstrap_rejected() {
        let (authority, mut onboarding, mut entry, mut queue) = seeded_fixture();
        mark_alpha_declined_by_admin(&mut queue, DEV30_SEED_TS_SECS + 10);

        let req = json!({
            "request_id": "req-ovr-auth",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "request_id": SEED_REQUEST_ALPHA_1,
                "decision": "APPROVE",
                "reason": "Attempted override",
            },
            "idempotency_key": "idem-ovr-auth",
            "expected_version": 2,
        });

        for subject in ["subj-dev25-admin", "subj-dev25-mod", "subj-dev25-applicant"] {
            let ctx = test_ctx(subject, DEV30_SEED_TS_SECS + 20);
            let err = handle_request_override(
                &authority,
                &mut onboarding,
                &mut entry,
                &mut queue,
                &ctx,
                &req,
            )
            .expect_err("non-override subject must fail closed");
            assert_eq!(err.status, 403, "subject {subject} must get 403");
            assert_eq!(err.code, "FORBIDDEN");
        }

        // Foreign tenant actor -> 404 NOT_FOUND (tenant isolation)
        let foreign_ctx = test_ctx("subj-dev25-foreign", DEV30_SEED_TS_SECS + 20);
        let foreign_err = handle_request_override(
            &authority,
            &mut onboarding,
            &mut entry,
            &mut queue,
            &foreign_ctx,
            &req,
        )
        .expect_err("foreign tenant must be isolated with 404");
        assert_eq!(foreign_err.status, 404);
        assert_eq!(foreign_err.code, "NOT_FOUND");

        // Bootstrap-restricted session -> 403 FORBIDDEN even for owner
        let mut boot_ctx = test_ctx("subj-dev25-owner", DEV30_SEED_TS_SECS + 20);
        boot_ctx.session_purpose = "BOOTSTRAP_RESTRICTED";
        let boot_err = handle_request_override(
            &authority,
            &mut onboarding,
            &mut entry,
            &mut queue,
            &boot_ctx,
            &req,
        )
        .expect_err("bootstrap session must be rejected");
        assert_eq!(boot_err.status, 403);
        assert_eq!(boot_err.detail_code, "BOOTSTRAP_SESSION_RESTRICTED");

        // Record remained completely unmutated
        assert_eq!(queue.requests[SEED_REQUEST_ALPHA_1].version, 2);
        assert!(!queue.requests[SEED_REQUEST_ALPHA_1].overridden);
    }

    #[test]
    fn override_rejects_blank_oversized_and_html_reasons_without_mutation() {
        let (authority, mut onboarding, mut entry, mut queue) = seeded_fixture();
        mark_alpha_declined_by_admin(&mut queue, DEV30_SEED_TS_SECS + 10);
        let owner_ctx = test_ctx("subj-dev25-owner", DEV30_SEED_TS_SECS + 20);

        let long_reason = "a".repeat(MAX_DECISION_REASON_LEN + 1);
        for (idx, bad_reason) in ["", "   ", "<script>x</script>", long_reason.as_str()]
            .iter()
            .enumerate()
        {
            let req = json!({
                "request_id": format!("req-bad-reason-{idx}"),
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "request_id": SEED_REQUEST_ALPHA_1,
                    "decision": "APPROVE",
                    "reason": bad_reason,
                },
                "idempotency_key": format!("idem-bad-reason-{idx}"),
                "expected_version": 2,
            });
            let err = handle_request_override(
                &authority,
                &mut onboarding,
                &mut entry,
                &mut queue,
                &owner_ctx,
                &req,
            )
            .expect_err("invalid override reason must be rejected");
            assert_eq!(err.status, 400);
            assert_eq!(err.code, "INVALID_REQUEST");
        }
        assert_eq!(queue.requests[SEED_REQUEST_ALPHA_1].version, 2);
    }

    #[test]
    fn override_rejects_pending_cancelled_expired_and_same_decision_noop() {
        let (authority, mut onboarding, mut entry, mut queue) = seeded_fixture();
        let owner_ctx = test_ctx("subj-dev25-owner", DEV30_SEED_TS_SECS + 20);

        // Pending request (version 1) cannot be overridden before initial decision
        let pending_err = handle_request_override(
            &authority,
            &mut onboarding,
            &mut entry,
            &mut queue,
            &owner_ctx,
            &json!({
                "request_id": "req-ovr-pending",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "request_id": SEED_REQUEST_ALPHA_1,
                    "decision": "APPROVE",
                    "reason": "Trying to override pending",
                },
                "idempotency_key": "idem-ovr-pending",
                "expected_version": 1,
            }),
        )
        .expect_err("pending request must return 409 INVALID_STATE");
        assert_eq!(pending_err.status, 409);
        assert_eq!(pending_err.detail_code, "OVERRIDE_REQUIRES_DECIDED_STATE");

        // Cancelled & Expired rejected
        for (state, key) in [
            (AccessRequestState::Cancelled, "cancelled"),
            (AccessRequestState::Expired, "expired"),
        ] {
            queue.requests.get_mut(SEED_REQUEST_ALPHA_1).unwrap().state = state;
            let err = handle_request_override(
                &authority,
                &mut onboarding,
                &mut entry,
                &mut queue,
                &owner_ctx,
                &json!({
                    "request_id": format!("req-ovr-{key}"),
                    "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                    "input": {
                        "request_id": SEED_REQUEST_ALPHA_1,
                        "decision": "APPROVE",
                        "reason": "Invalid state override",
                    },
                    "idempotency_key": format!("idem-ovr-{key}"),
                    "expected_version": 1,
                }),
            )
            .expect_err("non-decided state must be rejected");
            assert_eq!(err.status, 409);
            assert_eq!(err.detail_code, "OVERRIDE_REQUIRES_DECIDED_STATE");
        }

        // Same-decision no-op override (DECLINED -> DECLINE) rejected
        mark_alpha_declined_by_admin(&mut queue, DEV30_SEED_TS_SECS + 15);
        let noop_err = handle_request_override(
            &authority,
            &mut onboarding,
            &mut entry,
            &mut queue,
            &owner_ctx,
            &json!({
                "request_id": "req-ovr-noop",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "request_id": SEED_REQUEST_ALPHA_1,
                    "decision": "DECLINE",
                    "reason": "Same decision again",
                },
                "idempotency_key": "idem-ovr-noop",
                "expected_version": 2,
            }),
        )
        .expect_err("same-decision override must return INVALID_STATE");
        assert_eq!(noop_err.status, 409);
        assert_eq!(noop_err.detail_code, "OVERRIDE_SAME_DECISION");
    }

    #[test]
    fn override_enforces_cas_expected_version_and_idempotency_replay_vs_conflict() {
        let (authority, mut onboarding, mut entry, mut queue) = seeded_fixture();
        mark_alpha_declined_by_admin(&mut queue, DEV30_SEED_TS_SECS + 10);
        let owner_ctx = test_ctx("subj-dev25-owner", DEV30_SEED_TS_SECS + 30);

        // Stale CAS expected_version=1 when current version=2 -> 409 VERSION_CONFLICT
        let stale_err = handle_request_override(
            &authority,
            &mut onboarding,
            &mut entry,
            &mut queue,
            &owner_ctx,
            &json!({
                "request_id": "req-ovr-stale",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "request_id": SEED_REQUEST_ALPHA_1,
                    "decision": "APPROVE",
                    "reason": "Stale client attempt",
                },
                "idempotency_key": "idem-ovr-stale",
                "expected_version": 1,
            }),
        )
        .expect_err("stale expected_version must return 409 VERSION_CONFLICT");
        assert_eq!(stale_err.status, 409);
        assert_eq!(stale_err.code, "VERSION_CONFLICT");
        assert_eq!(queue.requests[SEED_REQUEST_ALPHA_1].version, 2);

        // Valid commit at expected_version=2
        let valid_req = json!({
            "request_id": "req-ovr-ok",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "request_id": SEED_REQUEST_ALPHA_1,
                "decision": "APPROVE",
                "reason": "Owner verified applicant",
            },
            "idempotency_key": "idem-ovr-ok",
            "expected_version": 2,
        });
        let first = handle_request_override(
            &authority,
            &mut onboarding,
            &mut entry,
            &mut queue,
            &owner_ctx,
            &valid_req,
        )
        .expect("valid override must succeed");
        assert!(first.mutated);
        let history_len = queue.requests[SEED_REQUEST_ALPHA_1].history.len();
        let ops_len = entry.operations.len();

        // Exact idempotent replay -> read_only cached response, zero duplicate history/ops
        let replay = handle_request_override(
            &authority,
            &mut onboarding,
            &mut entry,
            &mut queue,
            &owner_ctx,
            &valid_req,
        )
        .expect("idempotent replay must succeed");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"], first.envelope["result"]);
        assert_eq!(queue.requests[SEED_REQUEST_ALPHA_1].history.len(), history_len);
        assert_eq!(entry.operations.len(), ops_len);

        // Same idempotency_key with changed reason -> 409 IDEMPOTENCY_CONFLICT
        let mismatch = handle_request_override(
            &authority,
            &mut onboarding,
            &mut entry,
            &mut queue,
            &owner_ctx,
            &json!({
                "request_id": "req-ovr-mismatch",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "request_id": SEED_REQUEST_ALPHA_1,
                    "decision": "APPROVE",
                    "reason": "Different reason under same idempotency key",
                },
                "idempotency_key": "idem-ovr-ok",
                "expected_version": 2,
            }),
        )
        .expect_err("payload mismatch on same idempotency_key must fail");
        assert_eq!(mismatch.status, 409);
        assert_eq!(mismatch.code, "IDEMPOTENCY_CONFLICT");
    }

    #[test]
    fn override_rejects_unknown_fields_and_missing_tenant_scope_kind() {
        let (authority, mut onboarding, mut entry, mut queue) = seeded_fixture();
        mark_alpha_declined_by_admin(&mut queue, DEV30_SEED_TS_SECS + 10);
        let owner_ctx = test_ctx("subj-dev25-owner", DEV30_SEED_TS_SECS + 30);

        let extra_field = handle_request_override(
            &authority,
            &mut onboarding,
            &mut entry,
            &mut queue,
            &owner_ctx,
            &json!({
                "request_id": "req-extra",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "request_id": SEED_REQUEST_ALPHA_1,
                    "decision": "APPROVE",
                    "reason": "Valid reason",
                    "unexpected": true,
                },
                "idempotency_key": "idem-extra",
                "expected_version": 2,
            }),
        )
        .expect_err("unknown field must be rejected by deny_unknown_fields");
        assert_eq!(extra_field.status, 400);
        assert_eq!(extra_field.code, "INVALID_REQUEST");

        let missing_kind = handle_request_override(
            &authority,
            &mut onboarding,
            &mut entry,
            &mut queue,
            &owner_ctx,
            &json!({
                "request_id": "req-no-kind",
                "scope": { "tenant_id": "proj-alpha" },
                "input": {
                    "request_id": SEED_REQUEST_ALPHA_1,
                    "decision": "APPROVE",
                    "reason": "Valid reason",
                },
                "idempotency_key": "idem-no-kind",
                "expected_version": 2,
            }),
        )
        .expect_err("missing scope.kind must fail closed");
        assert_eq!(missing_kind.status, 400);
        assert_eq!(missing_kind.detail_code, "TENANT_SCOPE_REQUIRED");
    }
}
