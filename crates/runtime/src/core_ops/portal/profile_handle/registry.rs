//! CR-16 owner operations. Release receipts are private and survive restart.
//! No owner identifiers or link tokens are included in status or review rows.
use super::*;
use crate::core_ops::portal::{format_utc_rfc3339, model::PortalCommitReceipt};
use crate::{
    identity::{
        session::SessionScopeKind,
        store::{DbUtc, IdentityUnitOfWork},
    },
    mfa::{
        MfaState,
        shared::VerifiedActor,
        step_up::{ActorBinding, IntentBinding},
    },
    privacy::{model::PrivacyScope, store},
};

const WAIT: i64 = 30 * 86400;
fn denied() -> PortalError {
    PortalError::forbidden("HANDLE_ACCESS_DENIED")
}
fn invalid() -> PortalError {
    PortalError::invalid_request("INVALID_HANDLE_REQUEST")
}
fn stale() -> PortalError {
    PortalError::version_conflict("HANDLE_VERSION_CONFLICT")
}

/// Implemented by the server's current trusted reviewer registry, never request data.
/// The caller must check HANDLE_REISSUE scope, audience, expiry and revocation.
pub(crate) trait Reviewers {
    fn require_handle_reissue(
        &self,
        actor: &VerifiedActor,
        clock: &DbUtc,
    ) -> Result<(), PortalError>;
}

fn current(
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    request: &Value,
) -> Result<(), PortalError> {
    if actor.scope_kind() != SessionScopeKind::GlobalOwner
        || actor.global_owner_id() != Some(actor.subject_id())
        || actor.bootstrap_nomination_id().is_some()
        || !actor.matches_uow(uow)
        || !uow.matches_binding(clock.binding())
        || actor.purpose() != crate::identity::session::SessionPurpose::Standard
        || actor.ensure_current(clock.value()).is_err()
        || request["scope"] != json!({"kind":"GLOBAL_OWNER"})
    {
        return Err(denied());
    }
    Ok(())
}

fn released<'a>(p: &'a PortalState, h: &HandleRecord) -> Option<&'a PortalCommitReceipt> {
    p.commit_receipts.iter().rev().find(|r| {
        r.command_id == CMD_HANDLE_RELEASE
            && r.target_id == h.reservation_id
            && h.tenant_id.as_ref() == Some(&r.tenant_id)
            && (r.version == h.version || r.version.checked_add(1) == Some(h.version))
    })
}
fn eligible(r: &PortalCommitReceipt) -> Result<i64, PortalError> {
    r.recorded_at_secs.checked_add(WAIT).ok_or_else(stale)
}
fn pending(p: &PortalState, h: &HandleRecord, subject: &str, now: i64) -> bool {
    h.state == HandleState::Quarantined
        && h.owner_subject_id.is_none()
        && released(p, h).is_some_and(|r| {
            r.version == h.version
                && r.subject_id != subject
                && r.recorded_at_secs == h.updated_at_secs
                && eligible(r).is_ok_and(|t| now >= t)
        })
}
fn page(
    p: &PortalState,
    subject: &str,
    review: bool,
    now: i64,
    input: &Value,
) -> Result<Value, PortalError> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Page {
        limit: Option<usize>,
        cursor: Option<String>,
    }
    let page: Page = serde_json::from_value(input["page"].clone()).map_err(|_| invalid())?;
    let limit = page.limit.unwrap_or(25);
    if !(1..=100).contains(&limit) || page.cursor.as_ref().is_some_and(|s| !is_valid_opaque_id(s)) {
        return Err(invalid());
    }
    let mut items = Vec::new();
    let mut cursor = None;
    let mut skip = page.cursor.is_some();
    for h in p.handles.values() {
        let reserved = h.state == HandleState::Claimed;
        let release = if reserved { None } else { released(p, h) };
        if review {
            if !pending(p, h, subject, now) {
                continue;
            }
        } else if !h
            .owner_subject_id
            .as_deref()
            .or_else(|| release.map(|r| r.subject_id.as_str()))
            .is_some_and(|s| s == subject)
        {
            continue;
        }
        if skip {
            skip = page.cursor.as_ref() != Some(&h.reservation_id);
            continue;
        }
        if items.len() == limit {
            cursor = items.last().map(|v: &Value| v["reservation_id"].clone());
            break;
        }
        let state = match h.state {
            HandleState::Claimed => "RESERVED",
            HandleState::Quarantined => "COOLDOWN",
            HandleState::Available => "REISSUE_ELIGIBLE",
        };
        let decision = if h.state == HandleState::Available {
            "APPROVED"
        } else if release.is_some_and(|r| r.version != h.version) {
            "REJECTED"
        } else {
            "PENDING"
        };
        items.push(json!({"reservation_id":h.reservation_id,"normalized_handle":h.normalized_handle,"generation":h.generation,"version":h.version,
 "state":state,"review_state":decision,"eligible_at":release.map(eligible).transpose()?.map(format_utc_rfc3339)}));
    }
    if skip {
        return Err(stale());
    }
    Ok(json!({"view":input["view"],"items":items,"next_cursor":cursor}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    reservation_id: String,
    generation: u64,
    decision: String,
    reason_code: String,
}
fn review_target<'a>(
    p: &'a PortalState,
    subject: &str,
    now: i64,
    req: &Value,
) -> Result<(&'a HandleRecord, Review), PortalError> {
    let input: Review = serde_json::from_value(req["input"].clone()).map_err(|_| invalid())?;
    if !matches!(input.decision.as_str(), "APPROVE" | "REJECT")
        || !is_valid_opaque_id(&input.reason_code)
        || input.reason_code.len() > 64
        || !is_valid_opaque_id(&input.reservation_id)
    {
        return Err(invalid());
    }
    let h = p
        .handle_by_reservation_id(&input.reservation_id)
        .ok_or_else(denied)?;
    if !pending(p, h, subject, now) {
        return Err(denied());
    }
    if req["expected_version"] != h.version || input.generation != h.generation {
        return Err(stale());
    }
    Ok((h, input))
}

fn payload(request: &Value) -> Result<Value, PortalError> {
    let mut value = request.clone();
    let obj = value.as_object_mut().ok_or_else(invalid)?;
    obj.remove("security_references");
    if obj.len() != 5
        || !value["idempotency_key"]
            .as_str()
            .is_some_and(is_valid_opaque_id)
        || !value["request_id"].as_str().is_some_and(is_valid_opaque_id)
        || !value["expected_version"].as_u64().is_some_and(|n| n > 0)
        || value["scope"] != json!({"kind":"GLOBAL_OWNER"})
        || !value["input"].is_object()
    {
        return Err(invalid());
    }
    Ok(value)
}

/// CR-14 must call this same builder at confirmation and proof issuance.
pub(crate) fn review_intent(
    state: &MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    request: &Value,
    reviewers: &dyn Reviewers,
) -> Result<IntentBinding, PortalError> {
    current(actor, uow, clock, request)?;
    reviewers.require_handle_reissue(actor, clock)?;
    let (h, _) = review_target(
        &state.portal,
        actor.subject_id(),
        clock.value().timestamp(),
        request,
    )?;
    IntentBinding::new(
        ActorBinding::from_actor(actor).map_err(|_| denied())?,
        CMD_HANDLE_REISSUE_REVIEW,
        &h.reservation_id,
        h.version.to_string().parse().map_err(|_| stale())?,
        &serde_json::to_vec(&payload(request)?).map_err(|_| invalid())?,
    )
    .map_err(|_| denied())
}

fn release(
    state: &mut MfaState,
    ctx: &PortalContext<'_>,
    req: &Value,
) -> Result<Value, PortalError> {
    let input: HandleReleaseInput =
        serde_json::from_value(req["input"].clone()).map_err(|_| invalid())?;
    let raw = input.handle.trim_matches([' ', '\t', '\r', '\n']);
    if input.handle.len() > 128
        || !raw.is_ascii()
        || raw.trim() != raw
        || !raw.starts_with(|c: char| c.is_ascii_alphabetic())
    {
        return Err(invalid());
    }
    let key = normalize_global_handle(raw)?;
    let h = state
        .portal
        .handles
        .get_mut(&key)
        .filter(|h| {
            h.normalized_handle == key
                && h.owner_subject_id.as_deref() == Some(ctx.subject_id)
                && h.state == HandleState::Claimed
        })
        .ok_or_else(denied)?;
    if h.generation != input.generation || req["expected_version"] != h.version {
        return Err(stale());
    }
    let until = ctx.now_secs.checked_add(WAIT).ok_or_else(stale)?;
    h.version = h.version.checked_add(1).ok_or_else(stale)?;
    h.owner_subject_id = None;
    h.handle_link_token.clear();
    h.last_reissue_reason = None;
    h.state = HandleState::Quarantined;
    h.updated_at_secs = ctx.now_secs;
    let result = json!({"availability":"UNAVAILABLE","reservation_generation":h.generation,"reservation_id":h.reservation_id,
 "normalized_handle":key,"version":h.version,"state":"COOLDOWN","eligible_at":format_utc_rfc3339(until)});
    if let Some(profile) = state.portal.profiles.get_mut(ctx.subject_id) {
        profile.published_fields.retain(|s| s != "handle");
        profile.version = profile.version.checked_add(1).ok_or_else(stale)?;
        profile.generation = profile.generation.checked_add(1).ok_or_else(stale)?;
        profile.updated_at_secs = ctx.now_secs;
    }
    store::bump_scope_epoch(
        &mut state.privacy,
        &PrivacyScope::GlobalOwner {
            owner_subject_id: ctx.subject_id.into(),
        },
    );
    Ok(result)
}

fn decide(p: &mut PortalState, subject: &str, now: i64, req: &Value) -> Result<Value, PortalError> {
    let (record, input) = review_target(p, subject, now, req)?;
    let mut h = record.clone();
    let approve = input.decision == "APPROVE";
    if approve {
        h.generation = h.generation.checked_add(1).ok_or_else(stale)?;
        h.state = HandleState::Available;
    }
    h.version = h.version.checked_add(1).ok_or_else(stale)?;
    h.updated_at_secs = now;
    h.last_reissue_reason = Some(input.reason_code);
    let result = json!({"reservation_id":h.reservation_id,"generation":h.generation,"version":h.version,
 "review_state":if approve{"APPROVED"}else{"REJECTED"}});
    p.handles.insert(h.normalized_handle.clone(), h);
    Ok(result)
}

pub(crate) fn dispatch(
    state: &mut MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    command: &str,
    req: &Value,
    reviewers: Option<&dyn Reviewers>,
    receipt: &str,
) -> Result<PortalOutcome, PortalError> {
    current(actor, uow, clock, req)?;
    let subject = actor.subject_id();
    let now = clock.value().timestamp();
    let request_id = req["request_id"]
        .as_str()
        .filter(|v| is_valid_opaque_id(v))
        .ok_or_else(invalid)?;
    // Native profile approvals live in StepUpState, separate from management proofs.
    // The caller routes only handle review references to this read-only branch.
    if command == "CR-14.assurance.read.v1" {
        use crate::mfa::step_up::ApprovalStatus;
        let id = req["input"]["reference_id"].as_str()
            .filter(|v| is_valid_opaque_id(v)).ok_or_else(invalid)?;
        if req.as_object().map(|o| o.len()) != Some(3)
            || req["input"] != json!({"reference_id": id})
        {
            return Err(invalid());
        }
        reviewers.ok_or_else(denied)?.require_handle_reissue(actor, clock)?;
        let row = state.step_up.approvals.get(id).ok_or_else(denied)?;
        if row.intent.action != CMD_HANDLE_REISSUE_REVIEW
            || row.intent.actor != ActorBinding::from_actor(actor).map_err(|_| denied())?
        {
            return Err(denied());
        }
        let status = match row.state {
            ApprovalStatus::Pending | ApprovalStatus::Approved if row.expires_at <= clock.value() =>
                ApprovalStatus::Expired,
            other => other,
        };
        let version = match row.state {
            ApprovalStatus::Pending => 1,
            ApprovalStatus::Revoked if row.decided_at.is_some() => 3,
            _ => 2,
        };
        return Ok(PortalOutcome::read_only(wrap_ok(request_id, json!({
            "reference_id":id, "record_kind":"APPROVAL", "state":status,
            "version":version, "expires_at":row.expires_at
        }), receipt)));
    }
    if command == CMD_HANDLE_AVAILABILITY {
        let input = &req["input"];
        let review = match input["view"].as_str() {
            Some("OWN_STATUS") => false,
            Some("REVIEW_QUEUE") => true,
            _ => return Err(invalid()),
        };
        if req.as_object().map(|o| o.len()) != Some(3)
            || input.as_object().map(|o| o.len()) != Some(2)
        {
            return Err(invalid());
        }
        if review {
            reviewers
                .ok_or_else(denied)?
                .require_handle_reissue(actor, clock)?
        }
        return Ok(PortalOutcome::read_only(wrap_ok(
            request_id,
            page(&state.portal, subject, review, now, input)?,
            receipt,
        )));
    }
    let mut body = payload(req)?;
    let key = req["idempotency_key"].as_str().ok_or_else(invalid)?;
    body.as_object_mut().unwrap().remove("request_id");
    let digest = sha256_payload_hex(command, &body);
    let review = command == CMD_HANDLE_REISSUE_REVIEW;
    if review {
        reviewers
            .ok_or_else(denied)?
            .require_handle_reissue(actor, clock)?
    } else if command != CMD_HANDLE_RELEASE || req.get("security_references").is_some() {
        return Err(invalid());
    }
    if let Some(cached) = check_idempotency(&state.portal, command, subject, key, &digest)? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            request_id, cached, receipt,
        )));
    }
    let ctx = PortalContext {
        subject_id: subject,
        session_id: actor.session_id(),
        session_purpose: "STANDARD",
        session_expires_at_secs: actor.not_after().timestamp(),
        audience_bot_id: actor.audience(),
        locale: "ru",
        correlation_id: receipt,
        now_secs: now,
        idempotency_key: None,
        expected_version: None,
        security_references: None,
    };
    let result = if review {
        let intent = review_intent(state, actor, uow, clock, req, reviewers.ok_or_else(denied)?)?;
        let refs = &req["security_references"];
        let proof = refs["proof_id"].as_str().ok_or_else(denied)?;
        let approval = refs["approval_ids"][0].as_str().ok_or_else(denied)?;
        if *refs != json!({"proof_id":proof,"approval_ids":[approval]}) {
            return Err(denied());
        }
        let old = state
            .portal
            .handle_by_reservation_id(&intent.target_id)
            .and_then(|h| released(&state.portal, h))
            .ok_or_else(denied)?;
        let approver = state
            .step_up
            .approvals
            .get(approval)
            .and_then(|a| a.approver_subject_id.as_deref())
            .ok_or_else(denied)?;
        if approver == subject || approver == old.subject_id {
            return Err(denied());
        }
        state
            .step_up
            .consume_for_mutation(
                actor,
                &intent,
                &state.factors,
                Some(proof),
                Some(approval),
                receipt,
                clock.value(),
            )
            .map_err(|_| PortalError::step_up_required("HANDLE_REVIEW_PROOF_REQUIRED"))?;
        decide(&mut state.portal, subject, now, req)?
    } else {
        release(state, &ctx, req)?
    };
    let rid = result["reservation_id"].as_str().ok_or_else(invalid)?;
    let tenant = state
        .portal
        .handle_by_reservation_id(rid)
        .and_then(|h| h.tenant_id.clone())
        .ok_or_else(denied)?;
    record_commit_receipt(
        &mut state.portal,
        command,
        &ctx,
        &tenant,
        rid,
        result["version"].as_u64().ok_or_else(stale)?,
    );
    push_audit_entry(
        &mut state.portal,
        &ctx,
        &tenant,
        command,
        rid,
        "COMMITTED",
        false,
        "Handle registry state changed".into(),
    );
    state.portal.bump_version();
    store_idempotency(
        &mut state.portal,
        command,
        subject,
        key,
        digest,
        result.clone(),
        now,
    );
    Ok(PortalOutcome::mutated(wrap_ok(request_id, result, receipt)))
}

#[test]
fn handle_cooldown_requires_independent_review() {
    let mut state = MfaState::default();
    let tenant = "ft-project-x";
    let ctx = PortalContext {
        subject_id: "owner",
        session_id: "session",
        session_purpose: "STANDARD",
        session_expires_at_secs: 200,
        audience_bot_id: "aud",
        locale: "ru",
        correlation_id: "corr",
        now_secs: 100,
        idempotency_key: None,
        expected_version: None,
        security_references: None,
    };
    state.portal.handles.insert(
        "club".into(),
        HandleRecord {
            reservation_id: "r".into(),
            normalized_handle: "club".into(),
            owner_subject_id: Some("owner".into()),
            tenant_id: Some(tenant.into()),
            state: HandleState::Claimed,
            generation: 1,
            version: 1,
            handle_link_token: "old".into(),
            last_reissue_reason: None,
            updated_at_secs: 1,
        },
    );
    let body = json!({"input":{"handle":"Club","generation":1},"expected_version":1});
    let out = release(&mut state, &ctx, &body).unwrap();
    assert_eq!(out["state"], "COOLDOWN");
    assert!(release(&mut state, &ctx, &body).is_err());
    let p = &mut state.portal;
    record_commit_receipt(p, CMD_HANDLE_RELEASE, &ctx, tenant, "r", 2);
    let queue = json!({"view":"REVIEW_QUEUE","page":{"limit":1}});
    let at = 100 + WAIT;
    assert_eq!(
        page(p, "owner", true, at, &queue).unwrap()["items"],
        json!([])
    );
    assert_eq!(
        page(p, "staff", true, at - 1, &queue).unwrap()["items"],
        json!([])
    );
    let exposed = page(p, "staff", true, at, &queue).unwrap();
    assert_eq!(exposed["items"][0]["reservation_id"], "r");
    assert!(!exposed.to_string().contains("owner"));
    let mut req = json!({"input":{"reservation_id":"r","generation":1,"decision":"APPROVE","reason_code":"CHECKED"},"expected_version":2});
    assert!(decide(p, "owner", at, &req).is_err());
    assert!(decide(p, "staff", at - 1, &req).is_err());
    req["expected_version"] = json!(1);
    assert!(decide(p, "staff", at, &req).is_err());
    req["expected_version"] = json!(2);
    let mut rejected = p.clone();
    let mut no = req.clone();
    no["input"]["decision"] = json!("REJECT");
    assert_eq!(
        decide(&mut rejected, "staff", at, &no).unwrap()["review_state"],
        "REJECTED"
    );
    assert_eq!(rejected.handles["club"].state, HandleState::Quarantined);
    assert_eq!(decide(p, "staff", at, &req).unwrap()["generation"], 2);
    assert!(decide(p, "staff", at, &req).is_err());
    assert_eq!(p.handles["club"].state, HandleState::Available);
    assert!(p.handles["club"].owner_subject_id.is_none());
}
