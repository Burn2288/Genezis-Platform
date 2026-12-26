//! DEV-30 Wave 2 (S4 ownership): `FC-ACCESS-DECIDE` (`C04` & `C05`) —
//! `CR-07.request.decide.v1` (`APPROVE` | `DECLINE` on `PENDING` access requests
//! with role-free `request.decide` capability enforcement, CAS `expected_version`,
//! pre-mutation idempotency, mandatory decline reason, atomic `entry_bridge` sync,
//! and immutable `DecisionHistoryEntry` append).
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
//! - Role-free authorization via `authz::require_access_capability(..., RequestDecide)`
//!   with `404 NOT_FOUND` foreign-tenant isolation and `403 FORBIDDEN` capability denial.
//! - Zero partial state writes on any validation, authz, CAS, or state failure.
//! - Uses caller-supplied UTC `ctx.now_secs` only; zero ambient clock calls, zero let-chains,
//!   zero reserved Rust 2024 `gen` identifiers.

use super::{
    AccessContext, AccessOutcome, AccessSecurityReferencesInput, AccessWireScope, append_history,
    authz, check_idempotency, ensure_not_bootstrap, entry_bridge, push_audit_event,
    record_commit_receipt, sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        AccessCapability, AccessDecision, AccessQueueError, AccessQueueState, AccessRequestState,
        DecisionActionKind, MAX_DECISION_REASON_LEN, is_valid_opaque_id,
    },
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{entry::model::EntryControlState, onboarding::model::OnboardingState},
};
use serde::Deserialize;
use serde_json::{Value, json};

const CMD_REQUEST_DECIDE: &str = "CR-07.request.decide.v1";
const AUDIT_OP_REQUEST_DECIDE: &str = "dev30.request.decide.v1";
const DEFAULT_APPROVE_REASON: &str = "Approved by reviewer";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestDecideInput {
    request_id: String,
    decision: AccessDecision,
    reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestDecideRequest {
    request_id: String,
    scope: AccessWireScope,
    input: RequestDecideInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<AccessSecurityReferencesInput>,
}

fn validate_and_normalize_reason(
    raw: &str,
    decision: AccessDecision,
) -> Result<String, AccessQueueError> {
    if raw.contains('<')
        || raw.contains('>')
        || raw.chars().any(|c| c.is_control() && c != '\n')
    {
        return Err(AccessQueueError::invalid_request_field(
            "REASON_FORBIDDEN_CHARS",
            "input.reason",
            "FORMAT",
        ));
    }
    let trimmed = raw.trim();
    if trimmed.chars().count() > MAX_DECISION_REASON_LEN {
        return Err(AccessQueueError::invalid_request_field(
            "REASON_TOO_LONG",
            "input.reason",
            "RANGE",
        ));
    }
    if trimmed.is_empty() {
        return match decision {
            AccessDecision::Decline => Err(AccessQueueError::invalid_request_field(
                "DECLINE_REASON_REQUIRED",
                "input.reason",
                "REQUIRED",
            )),
            AccessDecision::Approve => Ok(DEFAULT_APPROVE_REASON.to_owned()),
        };
    }
    Ok(trimmed.to_owned())
}

/// Handles `CR-07.request.decide.v1` (`request.decide` capability).
pub fn handle_request_decide(
    authority: &AuthorityState,
    onboarding: &mut OnboardingState,
    entry: &mut EntryControlState,
    queue: &mut AccessQueueState,
    ctx: &AccessContext<'_>,
    req_val: &Value,
) -> Result<AccessOutcome, AccessQueueError> {
    ensure_not_bootstrap(ctx)?;

    let req: RequestDecideRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| AccessQueueError::invalid_request("INVALID_REQUEST_DECIDE_PAYLOAD"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(AccessQueueError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    if req.scope.kind.as_deref() != Some("TENANT") {
        return Err(AccessQueueError::invalid_request_field(
            "TENANT_SCOPE_REQUIRED",
            "scope.kind",
            "REQUIRED",
        ));
    }
    let (tenant_id, scope_res_id) = req.scope.require_tenant_scope()?;

    if !is_valid_opaque_id(&req.idempotency_key) {
        return Err(AccessQueueError::invalid_request_field(
            "INVALID_IDEMPOTENCY_KEY",
            "idempotency_key",
            "FORMAT",
        ));
    }
    if req.expected_version < 1 {
        return Err(AccessQueueError::invalid_request_field(
            "INVALID_EXPECTED_VERSION",
            "expected_version",
            "RANGE",
        ));
    }
    if !is_valid_opaque_id(&req.input.request_id) {
        return Err(AccessQueueError::invalid_request_field(
            "INVALID_TARGET_REQUEST_ID",
            "input.request_id",
            "FORMAT",
        ));
    }
    let _security_refs = &req.security_references;

    let clean_reason = validate_and_normalize_reason(&req.input.reason, req.input.decision)?;

    // Role-free capability + foreign-tenant isolation check (`404` foreign / `403` forbidden).
    authz::require_access_capability(
        authority,
        queue,
        &tenant_id,
        ctx.subject_id,
        AccessCapability::RequestDecide,
        ctx.now_secs,
    )?;

    // Pre-mutation idempotency check.
    let payload_sha = sha256_payload_hex(
        CMD_REQUEST_DECIDE,
        &json!({
            "tenant_id": tenant_id,
            "scope_resource_id": scope_res_id,
            "target_request_id": req.input.request_id,
            "decision": req.input.decision.as_str(),
            "reason": clean_reason,
            "expected_version": req.expected_version,
        }),
    );
    if let Some(prev) = check_idempotency(
        queue,
        CMD_REQUEST_DECIDE,
        ctx.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(AccessOutcome::read_only(wrap_ok(
            &req.request_id,
            prev,
            ctx.correlation_id,
        )));
    }

    // Look up target access request and verify tenant/resource ownership before any mutation.
    let Some(existing) = queue.requests.get(&req.input.request_id).cloned() else {
        return Err(AccessQueueError::not_found("ACCESS_REQUEST_NOT_FOUND"));
    };
    if existing.tenant_id != tenant_id {
        return Err(AccessQueueError::not_found("ACCESS_REQUEST_NOT_FOUND"));
    }
    if let Some(ref srid) = scope_res_id {
        if srid != &existing.resource_id {
            return Err(AccessQueueError::not_found("ACCESS_REQUEST_NOT_FOUND"));
        }
    }

    if authz::is_ft_applicant(&existing, ctx.subject_id) {
        return Err(AccessQueueError::forbidden("FT_SELF_REVIEW_FORBIDDEN"));
    }

    // Enforce optimistic concurrency CAS first so stale UIs receive `409 VERSION_CONFLICT`
    // and reload cleanly, then enforce `PENDING` state (`409 INVALID_STATE` if already decided).
    if existing.version != req.expected_version {
        return Err(AccessQueueError::version_conflict(
            "ACCESS_REQUEST_VERSION_CONFLICT",
        ));
    }
    if existing.state != AccessRequestState::Pending {
        return Err(AccessQueueError::invalid_state("REQUEST_NOT_PENDING"));
    }

    let from_state = existing.state;
    let new_state = req.input.decision.to_request_state();
    let new_version = existing.version.saturating_add(1);

    let mut updated_rec = existing;
    updated_rec.version = new_version;
    updated_rec.state = new_state;
    updated_rec.decision_reason = Some(clean_reason.clone());
    updated_rec.decided_by = Some(ctx.subject_id.to_owned());
    updated_rec.decided_at_secs = Some(ctx.now_secs);
    updated_rec.updated_at_secs = ctx.now_secs;

    // Synchronize committed local decision with Entry Control & Onboarding inside this UOW.
    let bridge = entry_bridge::sync_decision_with_entry(
        entry,
        onboarding,
        &updated_rec,
        req.input.decision,
        false,
        ctx.subject_id,
        &clean_reason,
        ctx.correlation_id,
        ctx.now_secs,
    );
    updated_rec.last_operation_id = Some(bridge.operation_id.clone());

    let role_label = authz::actor_role_label(authority, &tenant_id, ctx.subject_id);
    append_history(
        queue,
        &mut updated_rec,
        DecisionActionKind::InitialDecide,
        Some(from_state),
        new_state,
        ctx.subject_id,
        role_label,
        &clean_reason,
        Some(bridge.operation_id.clone()),
        ctx.now_secs,
    );

    let target_id = updated_rec.id.clone();
    queue.requests.insert(target_id.clone(), updated_rec);

    // Exact closed Frozen D2 `CR-07.request.decide.v1.schema.json` result envelope.
    let result = json!({
        "request_id": target_id,
        "version": new_version,
        "decision": req.input.decision.as_str(),
        "operation_id": bridge.operation_id,
    });

    store_idempotency(
        queue,
        CMD_REQUEST_DECIDE,
        ctx.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
        ctx.now_secs,
    );
    let _receipt = record_commit_receipt(
        queue,
        CMD_REQUEST_DECIDE,
        ctx,
        &tenant_id,
        &target_id,
        new_version,
    );
    push_audit_event(
        queue,
        ctx,
        AUDIT_OP_REQUEST_DECIDE,
        &tenant_id,
        &target_id,
        new_state.as_str(),
    );

    Ok(AccessOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::{
        access_queue::model::{
            DEV30_SEED_TS_SECS, SEED_REQUEST_ALPHA_1, SEED_REQUEST_BETA_1, seed_dev30_fixtures,
        },
        entry::model::ObservationPresence,
    };

    fn seeded() -> (
        AuthorityState,
        OnboardingState,
        EntryControlState,
        AccessQueueState,
    ) {
        let authority = AuthorityState::default();
        let onboarding = OnboardingState::default();
        let entry = EntryControlState::default();
        let mut queue = AccessQueueState::default();
        seed_dev30_fixtures(&mut queue, &entry, DEV30_SEED_TS_SECS);
        (authority, onboarding, entry, queue)
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> AccessContext<'static> {
        AccessContext {
            subject_id,
            session_id: "sess-decide-1",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-decide-test",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn decide_req(
        tenant_id: &str,
        target_request_id: &str,
        decision: &str,
        reason: &str,
        idem: &str,
        expected_version: u64,
    ) -> Value {
        json!({
            "request_id": format!("req-decide-{idem}"),
            "scope": {
                "kind": "TENANT",
                "tenant_id": tenant_id,
            },
            "input": {
                "request_id": target_request_id,
                "decision": decision,
                "reason": reason,
            },
            "idempotency_key": idem,
            "expected_version": expected_version,
        })
    }

    #[test]
    fn approve_pending_request_commits_v2_history_bridge_and_idempotent_replay() {
        let (auth, mut onb, mut entry, mut queue) = seeded();
        let now = DEV30_SEED_TS_SECS + 120;
        let mod_ctx = make_ctx("subj-dev25-mod", now);

        let req = decide_req(
            "proj-alpha",
            SEED_REQUEST_ALPHA_1,
            "APPROVE",
            "  ",
            "idem-approve-1",
            1,
        );
        let out = handle_request_decide(&auth, &mut onb, &mut entry, &mut queue, &mod_ctx, &req)
            .expect("moderator with request.decide can approve pending request");
        assert!(out.mutated);
        let res = &out.envelope["result"];
        assert_eq!(res["request_id"], SEED_REQUEST_ALPHA_1);
        assert_eq!(res["version"], 2);
        assert_eq!(res["decision"], "APPROVE");
        let op_id = res["operation_id"]
            .as_str()
            .expect("operation_id must be present")
            .to_owned();
        assert!(!op_id.is_empty());

        // Verify persisted request state, normalized reason, immutable history, and linked op.
        let rec = &queue.requests[SEED_REQUEST_ALPHA_1];
        assert_eq!(rec.version, 2);
        assert_eq!(rec.state, AccessRequestState::Approved);
        assert_eq!(
            rec.decision_reason.as_deref(),
            Some(DEFAULT_APPROVE_REASON)
        );
        assert_eq!(rec.decided_by.as_deref(), Some("subj-dev25-mod"));
        assert_eq!(rec.decided_at_secs, Some(now));
        assert_eq!(rec.last_operation_id.as_deref(), Some(op_id.as_str()));
        assert!(!rec.overridden);
        assert_eq!(rec.history.len(), 2);
        assert_eq!(rec.history[0].action, DecisionActionKind::AutoEnqueue);
        assert_eq!(rec.history[1].action, DecisionActionKind::InitialDecide);
        assert_eq!(rec.history[1].from_state, Some(AccessRequestState::Pending));
        assert_eq!(rec.history[1].to_state, AccessRequestState::Approved);
        assert_eq!(rec.history[1].version_after, 2);
        assert_eq!(rec.history[1].operation_id.as_deref(), Some(op_id.as_str()));
        assert_eq!(queue.commit_receipts.len(), 1);
        assert_eq!(queue.audit_events.len(), 1);

        let linked_op = entry
            .operations
            .get(&op_id)
            .expect("entry bridge must record linked operation");
        assert_ne!(linked_op.telegram_observation, ObservationPresence::Present);

        // Idempotent replay returns exact receipt read-only without duplicating history or ops.
        let replay =
            handle_request_decide(&auth, &mut onb, &mut entry, &mut queue, &mod_ctx, &req)
                .expect("idempotent replay must succeed");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"], *res);
        assert_eq!(queue.requests[SEED_REQUEST_ALPHA_1].history.len(), 2);
        assert_eq!(entry.operations.len(), 1);

        // Same idempotency key with different payload -> 409 IDEMPOTENCY_CONFLICT.
        let conflict_req = decide_req(
            "proj-alpha",
            SEED_REQUEST_ALPHA_1,
            "DECLINE",
            "Changed mind",
            "idem-approve-1",
            1,
        );
        let conflict = handle_request_decide(
            &auth,
            &mut onb,
            &mut entry,
            &mut queue,
            &mod_ctx,
            &conflict_req,
        )
        .expect_err("payload mismatch must conflict");
        assert_eq!(conflict.status, 409);
        assert_eq!(conflict.code, "IDEMPOTENCY_CONFLICT");
    }

    #[test]
    fn decline_requires_non_empty_reason_and_commits_cleanly() {
        let (auth, mut onb, mut entry, mut queue) = seeded();
        let now = DEV30_SEED_TS_SECS + 200;
        let admin_ctx = make_ctx("subj-dev25-admin", now);

        // Blank reason on DECLINE -> 400 INVALID_REQUEST with zero mutation.
        let blank_err = handle_request_decide(
            &auth,
            &mut onb,
            &mut entry,
            &mut queue,
            &admin_ctx,
            &decide_req(
                "proj-alpha",
                SEED_REQUEST_ALPHA_1,
                "DECLINE",
                "   \n  ",
                "idem-decline-blank",
                1,
            ),
        )
        .expect_err("blank decline reason must fail");
        assert_eq!(blank_err.status, 400);
        assert_eq!(blank_err.code, "INVALID_REQUEST");
        assert_eq!(blank_err.detail_code, "DECLINE_REASON_REQUIRED");
        assert_eq!(queue.requests[SEED_REQUEST_ALPHA_1].version, 1);
        assert_eq!(
            queue.requests[SEED_REQUEST_ALPHA_1].state,
            AccessRequestState::Pending
        );
        assert!(entry.operations.is_empty());

        // Non-empty reason on DECLINE -> commits v2 DECLINED cleanly.
        let out = handle_request_decide(
            &auth,
            &mut onb,
            &mut entry,
            &mut queue,
            &admin_ctx,
            &decide_req(
                "proj-alpha",
                SEED_REQUEST_ALPHA_1,
                "DECLINE",
                "  Incomplete onboarding answers  ",
                "idem-decline-ok",
                1,
            ),
        )
        .expect("decline with non-empty reason must succeed");
        assert!(out.mutated);
        let res = &out.envelope["result"];
        assert_eq!(res["request_id"], SEED_REQUEST_ALPHA_1);
        assert_eq!(res["version"], 2);
        assert_eq!(res["decision"], "DECLINE");
        let rec = &queue.requests[SEED_REQUEST_ALPHA_1];
        assert_eq!(rec.state, AccessRequestState::Declined);
        assert_eq!(
            rec.decision_reason.as_deref(),
            Some("Incomplete onboarding answers")
        );
        assert_eq!(rec.decided_by.as_deref(), Some("subj-dev25-admin"));
        assert_eq!(rec.history.len(), 2);
        assert_eq!(rec.history[1].to_state, AccessRequestState::Declined);
    }

    #[test]
    fn cas_already_decided_unauthorized_bootstrap_and_foreign_tenant_fail_closed() {
        let (auth, mut onb, mut entry, mut queue) = seeded();
        let now = DEV30_SEED_TS_SECS + 300;

        // 1. Bootstrap session rejected 403 FORBIDDEN.
        let mut boot_ctx = make_ctx("subj-dev25-owner", now);
        boot_ctx.session_purpose = "BOOTSTRAP_RESTRICTED";
        let boot_err = handle_request_decide(
            &auth,
            &mut onb,
            &mut entry,
            &mut queue,
            &boot_ctx,
            &decide_req(
                "proj-alpha",
                SEED_REQUEST_ALPHA_1,
                "APPROVE",
                "Bootstrap attempt",
                "idem-boot-1",
                1,
            ),
        )
        .expect_err("bootstrap session must fail");
        assert_eq!(boot_err.status, 403);
        assert_eq!(boot_err.detail_code, "BOOTSTRAP_SESSION_RESTRICTED");

        // 2. Applicant lacking `request.decide` rejected 403 FORBIDDEN.
        let app_ctx = make_ctx("subj-dev25-applicant", now);
        let forb_err = handle_request_decide(
            &auth,
            &mut onb,
            &mut entry,
            &mut queue,
            &app_ctx,
            &decide_req(
                "proj-alpha",
                SEED_REQUEST_ALPHA_1,
                "APPROVE",
                "Self approve attempt",
                "idem-forb-1",
                1,
            ),
        )
        .expect_err("applicant cannot decide requests");
        assert_eq!(forb_err.status, 403);
        assert_eq!(forb_err.code, "FORBIDDEN");

        // 3. Foreign owner isolated from proj-alpha -> 404 NOT_FOUND.
        let foreign_ctx = make_ctx("subj-dev25-foreign", now);
        let foreign_err = handle_request_decide(
            &auth,
            &mut onb,
            &mut entry,
            &mut queue,
            &foreign_ctx,
            &decide_req(
                "proj-alpha",
                SEED_REQUEST_ALPHA_1,
                "APPROVE",
                "Cross-tenant attempt",
                "idem-foreign-1",
                1,
            ),
        )
        .expect_err("foreign tenant must be isolated with 404");
        assert_eq!(foreign_err.status, 404);
        assert_eq!(foreign_err.code, "NOT_FOUND");

        // 4. Cross-tenant target request ID inside proj-alpha -> 404 NOT_FOUND.
        let owner_ctx = make_ctx("subj-dev25-owner", now);
        let cross_rec_err = handle_request_decide(
            &auth,
            &mut onb,
            &mut entry,
            &mut queue,
            &owner_ctx,
            &decide_req(
                "proj-alpha",
                SEED_REQUEST_BETA_1,
                "APPROVE",
                "Cross-tenant record",
                "idem-cross-rec",
                1,
            ),
        )
        .expect_err("beta record must not be visible in proj-alpha");
        assert_eq!(cross_rec_err.status, 404);

        // 5. Stale expected_version on PENDING v1 -> 409 VERSION_CONFLICT.
        let cas_err = handle_request_decide(
            &auth,
            &mut onb,
            &mut entry,
            &mut queue,
            &owner_ctx,
            &decide_req(
                "proj-alpha",
                SEED_REQUEST_ALPHA_1,
                "APPROVE",
                "Stale version",
                "idem-cas-1",
                9,
            ),
        )
        .expect_err("stale expected_version must conflict");
        assert_eq!(cas_err.status, 409);
        assert_eq!(cas_err.code, "VERSION_CONFLICT");
        assert_eq!(queue.requests[SEED_REQUEST_ALPHA_1].version, 1);
        assert!(entry.operations.is_empty());

        // 6. Decide v1 -> v2, then concurrent stale v1 -> 409 VERSION_CONFLICT,
        //    and re-decide at current v2 -> 409 INVALID_STATE (must use override instead).
        let ok = handle_request_decide(
            &auth,
            &mut onb,
            &mut entry,
            &mut queue,
            &owner_ctx,
            &decide_req(
                "proj-alpha",
                SEED_REQUEST_ALPHA_1,
                "APPROVE",
                "Verified applicant",
                "idem-ok-1",
                1,
            ),
        )
        .expect("initial approve succeeds");
        assert_eq!(ok.envelope["result"]["version"], 2);

        let stale_after = handle_request_decide(
            &auth,
            &mut onb,
            &mut entry,
            &mut queue,
            &owner_ctx,
            &decide_req(
                "proj-alpha",
                SEED_REQUEST_ALPHA_1,
                "DECLINE",
                "Stale concurrent reviewer",
                "idem-stale-after",
                1,
            ),
        )
        .expect_err("stale version after decide must return VERSION_CONFLICT");
        assert_eq!(stale_after.status, 409);
        assert_eq!(stale_after.code, "VERSION_CONFLICT");

        let already_err = handle_request_decide(
            &auth,
            &mut onb,
            &mut entry,
            &mut queue,
            &owner_ctx,
            &decide_req(
                "proj-alpha",
                SEED_REQUEST_ALPHA_1,
                "DECLINE",
                "Attempt second decide",
                "idem-already-2",
                2,
            ),
        )
        .expect_err("already decided request must fail with INVALID_STATE");
        assert_eq!(already_err.status, 409);
        assert_eq!(already_err.code, "INVALID_STATE");
        assert_eq!(already_err.detail_code, "REQUEST_NOT_PENDING");
        assert_eq!(queue.requests[SEED_REQUEST_ALPHA_1].version, 2);
        assert_eq!(queue.requests[SEED_REQUEST_ALPHA_1].history.len(), 2);
    }
}
