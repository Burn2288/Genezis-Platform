//! CR-14 recovery adapter. Caller locks MfaState in this UOW, commits state,
//! notifications and audit together, and rolls everything back on any error.
use super::*;
use crate::{
    identity::{
        session::{SessionPurpose, SessionScopeKind},
        store::{DbUtc, IdentityUnitOfWork},
    },
    mfa::{
        MfaState,
        shared::{MfaError as Error, MfaResult, VerifiedActor},
        step_up::{ActorBinding, IntentBinding},
        store,
    },
};
use serde_json::{Value, json};

const START: &str = "CR-14.assurance.recovery.start.v1";
const READ: &str = "CR-14.assurance.recovery.authorization.read.v1";
const DECIDE: &str = "CR-14.assurance.recovery.decide.v1";

/// Only the server can implement this port. Receipt consumption locks a verified,
/// unexpired, single-use provider record for this exact actor/audience/case.
/// Reviewer checks must resolve current registry, epochs and session on every call.
pub(crate) trait RecoveryTrust {
    fn consume_receipt(
        &self,
        uow: &mut IdentityUnitOfWork,
        actor: &VerifiedActor,
        case: &str,
        receipt: &str,
        clock: &DbUtc,
    ) -> MfaResult<DateTime<Utc>>;
    fn require_reviewer(
        &self,
        uow: &IdentityUnitOfWork,
        subject: &str,
        audience: &str,
        case: &str,
        clock: &DbUtc,
    ) -> MfaResult<()>;
    /// Stage private claimant notification (including the selector on approval)
    /// in the transaction. Never deliver anything before commit.
    fn notify(
        &self,
        uow: &mut IdentityUnitOfWork,
        case: &RecoveryCase,
        authorization: Option<&str>,
    ) -> MfaResult<()>;
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct History {
    deadlines: BTreeMap<String, DateTime<Utc>>,
    decisions: BTreeMap<String, Vec<String>>,
    receipts: BTreeMap<String, (String, Value)>,
}

impl std::fmt::Debug for History {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RecoveryHistory([redacted])")
    }
}

fn id(v: &Value) -> MfaResult<&str> {
    v.as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 128 && !s.chars().any(char::is_control))
        .ok_or(Error::InvalidInput)
}
fn check(
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    req: &Value,
) -> MfaResult<()> {
    if !actor.matches_uow(uow)
        || !uow.matches_binding(clock.binding())
        || actor.purpose() != SessionPurpose::Standard
        || actor.scope_kind() != SessionScopeKind::GlobalOwner
        || actor.global_owner_id() != Some(actor.subject_id())
        || actor.bootstrap_nomination_id().is_some()
        || req["scope"] != json!({"kind":"GLOBAL_OWNER"})
    {
        return Err(Error::Denied);
    }
    actor.ensure_current(clock.value())?;
    id(&req["request_id"])?;
    Ok(())
}

fn mutation(req: &Value) -> MfaResult<Value> {
    let mut payload = req.clone();
    let map = payload.as_object_mut().ok_or(Error::InvalidInput)?;
    map.remove("security_references");
    if map.len() != 5 || !payload["expected_version"].as_u64().is_some_and(|v| v > 0) {
        return Err(Error::InvalidInput);
    }
    id(&payload["idempotency_key"])?;
    Ok(payload)
}
fn decision(req: &Value) -> MfaResult<(&str, bool, &str)> {
    let i = &req["input"];
    if i.as_object().map(|o| o.len()) != Some(3) {
        return Err(Error::InvalidInput);
    }
    let approve = match i["decision"].as_str() {
        Some("APPROVE") => true,
        Some("REJECT") => false,
        _ => return Err(Error::InvalidInput),
    };
    Ok((id(&i["recovery_id"])?, approve, id(&i["reason_code"])?))
}

fn pending<'a>(
    state: &'a RecoveryState,
    case_id: &str,
    reviewer: &str,
    audience: &str,
    version: u64,
    now: DateTime<Utc>,
) -> MfaResult<&'a RecoveryCase> {
    let case = state.cases.get(case_id).ok_or(Error::NotFound)?;
    if case.id != case_id
        || case.audience != audience
        || case.subject == reviewer
        || case.reviewers.iter().any(|r| r == reviewer)
    {
        return Err(Error::Denied);
    }
    if case.state != RecoveryCaseState::PendingReview
        || case.reviewers.len() >= 2
        || version != case.reviewers.len() as u64 + 1
    {
        return Err(Error::Conflict);
    }
    if state
        .workflow
        .deadlines
        .get(case_id)
        .is_none_or(|d| *d <= now)
    {
        return Err(Error::Expired);
    }
    Ok(case)
}

/// Use for both CR-14 assurance confirmation and consumption; the browser
/// cannot choose the subject, payload digest, target version or audience.
pub(crate) fn decision_intent(
    state: &MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    trust: &dyn RecoveryTrust,
    req: &Value,
) -> MfaResult<IntentBinding> {
    check(actor, uow, clock, req)?;
    let payload = mutation(req)?;
    let (case_id, _, _) = decision(req)?;
    trust.require_reviewer(uow, actor.subject_id(), actor.audience(), case_id, clock)?;
    let version = payload["expected_version"]
        .as_u64()
        .ok_or(Error::InvalidInput)?;
    let case = pending(
        &state.recovery,
        case_id,
        actor.subject_id(),
        actor.audience(),
        version,
        clock.value(),
    )?;
    for prior in &case.reviewers {
        trust.require_reviewer(uow, prior, actor.audience(), case_id, clock)?
    }
    IntentBinding::new(
        ActorBinding::from_actor(actor)?,
        DECIDE,
        case_id,
        version
            .to_string()
            .parse()
            .map_err(|_| Error::InvalidInput)?,
        &serde_json::to_vec(&payload).map_err(|_| Error::InvalidInput)?,
    )
}

fn read(
    state: &RecoveryState,
    subject: &str,
    audience: &str,
    key: &str,
    now: DateTime<Utc>,
) -> MfaResult<Value> {
    let a = state
        .authorizations
        .get(key)
        .filter(|a| a.id == key && a.subject == subject && a.audience == audience)
        .ok_or(Error::NotFound)?;
    let case = state
        .cases
        .get(&a.case_id)
        .filter(|c| {
            c.id == a.case_id
                && c.subject == subject
                && c.audience == audience
                && c.reviewers.len() == 2
                && c.reviewers[0] != c.reviewers[1]
                && !c.reviewers.contains(&c.subject)
        })
        .ok_or(Error::NotFound)?;
    let status = match a.state {
        RecoveryAuthorizationState::Issued if now >= a.expires_at => "EXPIRED",
        RecoveryAuthorizationState::Issued if case.state == RecoveryCaseState::Approved => "ISSUED",
        RecoveryAuthorizationState::Consumed => "CONSUMED",
        RecoveryAuthorizationState::Expired => "EXPIRED",
        RecoveryAuthorizationState::Revoked => "REVOKED",
        _ => return Err(Error::Denied),
    };
    Ok(
        json!({"recovery_authorization_id":key,"state":status,"version":if status=="ISSUED"{1}else{2},"expires_at":a.expires_at.to_rfc3339_opts(chrono::SecondsFormat::Secs,true),"enrollment_id":a.enrollment_id}),
    )
}

pub(crate) struct Outcome {
    pub(crate) envelope: Value,
    pub(crate) mutated: bool,
}

pub(crate) async fn dispatch(
    state: &mut MfaState,
    actor: &VerifiedActor,
    uow: &mut IdentityUnitOfWork,
    clock: &DbUtc,
    trust: &dyn RecoveryTrust,
    command: &str,
    req: &Value,
    receipt: &str,
) -> MfaResult<Outcome> {
    check(actor, uow, clock, req)?;
    let now = clock.value();
    let subject = actor.subject_id();
    let audience = actor.audience();
    let input = &req["input"];
    let reply = |result: Value, mutated| Outcome {
        envelope: json!({"request_id":req["request_id"],"result":result,"correlation_id":receipt}),
        mutated,
    };
    if command == READ {
        let key = id(&input["recovery_authorization_id"])?;
        if req.as_object().map(|o| o.len()) != Some(3)
            || input.as_object().map(|o| o.len()) != Some(1)
        {
            return Err(Error::InvalidInput);
        }
        return Ok(reply(
            read(&state.recovery, subject, audience, key, now)?,
            false,
        ));
    }
    if !matches!(command, START | DECIDE) {
        return Err(Error::InvalidInput);
    }
    let mut payload = mutation(req)?;
    let key = serde_json::to_string(&(subject, audience, command, id(&req["idempotency_key"])?))
        .map_err(|_| Error::InvalidInput)?;
    payload
        .as_object_mut()
        .ok_or(Error::InvalidInput)?
        .remove("request_id");
    let digest = crate::privacy::store::sha256_hex(
        &serde_json::to_vec(&payload).map_err(|_| Error::InvalidInput)?,
    );
    if command == DECIDE {
        trust.require_reviewer(uow, subject, audience, decision(req)?.0, clock)?
    }
    if let Some((prev, result)) = state.recovery.workflow.receipts.get(&key) {
        if prev != &digest {
            return Err(Error::Conflict);
        }
        return Ok(reply(result.clone(), false));
    }
    let (case_id, result) = if command == START {
        if req.get("security_references").is_some()
            || req["expected_version"] != 1
            || input.as_object().map(|o| o.len()) != Some(2)
        {
            return Err(Error::InvalidInput);
        }
        let case_id = id(&input["case_id"])?;
        let proof = id(&input["recovery_receipt_id"])?;
        let until = trust.consume_receipt(uow, actor, case_id, proof, clock)?;
        if until <= now {
            return Err(Error::Expired);
        }
        let recovery = &mut state.recovery;
        // Expired pending cases must not block a fresh independent provider receipt.
        for old in recovery
            .cases
            .values_mut()
            .filter(|c| c.subject == subject && c.audience == audience)
        {
            let expired = match old.state {
                RecoveryCaseState::PendingReview => recovery
                    .workflow
                    .deadlines
                    .get(&old.id)
                    .is_some_and(|t| *t <= now),
                RecoveryCaseState::Approved => recovery.authorizations.values().any(|a| {
                    a.case_id == old.id
                        && (a.expires_at <= now || a.state == RecoveryAuthorizationState::Revoked)
                }),
                _ => false,
            };
            if expired {
                old.state = RecoveryCaseState::Closed
            }
        }
        recovery
            .start(
                case_id.into(),
                subject.into(),
                audience.into(),
                proof.into(),
            )
            .map_err(|_| Error::Conflict)?;
        recovery.workflow.deadlines.insert(case_id.into(), until);
        (
            case_id,
            json!({"reference_id":case_id,"state":"PENDING_REVIEW","version":1,"expires_at":until.to_rfc3339_opts(chrono::SecondsFormat::Secs,true)}),
        )
    } else {
        let (case_id, approve, reason) = decision(req)?;
        let intent = decision_intent(state, actor, uow, clock, trust, req)?;
        let refs = &req["security_references"];
        let proof = id(&refs["proof_id"])?;
        let approval = id(&refs["approval_ids"][0])?;
        if *refs != json!({"proof_id":proof,"approval_ids":[approval]}) {
            return Err(Error::Denied);
        }
        let case = &state.recovery.cases[case_id];
        let approver = state
            .step_up
            .approvals
            .get(approval)
            .and_then(|a| a.approver_subject_id.as_deref())
            .ok_or(Error::Denied)?;
        if approver == subject || approver == case.subject {
            return Err(Error::Denied);
        }
        state.step_up.consume_for_mutation(
            actor,
            &intent,
            &state.factors,
            Some(proof),
            Some(approval),
            receipt,
            now,
        )?;
        let reviewer = RecoveryReviewer::verified(subject.into(), audience.into());
        let plan = state
            .recovery
            .review(case_id, &reviewer, approve)
            .map_err(|_| Error::Denied)?;
        state
            .recovery
            .workflow
            .decisions
            .entry(case_id.into())
            .or_default()
            .push(reason.into());
        let authorization = if let Some(plan) = plan {
            state.factors.revoke_subject(&plan.subject);
            state.step_up.revoke_subject(&plan.subject);
            store::revoke_sessions(uow, &plan.subject, &plan.audience).await?;
            let auth = crate::privacy::store::fresh_id("recovery")
                .map_err(|_| Error::StorageUnavailable)?;
            state
                .recovery
                .issue_after_revocation(
                    plan,
                    auth.clone(),
                    now,
                    now.checked_add_signed(Duration::seconds(300))
                        .ok_or(Error::Expired)?,
                )
                .map_err(|_| Error::Conflict)?;
            Some(auth)
        } else {
            None
        };
        let case = &state.recovery.cases[case_id];
        let label = match case.state {
            RecoveryCaseState::Approved => "APPROVED",
            RecoveryCaseState::Rejected => "REJECTED",
            RecoveryCaseState::PendingReview => "PENDING_REVIEW",
            _ => return Err(Error::Conflict),
        };
        (
            case_id,
            json!({"recovery_id":case_id,"version":case.reviewers.len()+1,"review_count":case.reviewers.len(),"state":label,"recovery_authorization_id":authorization}),
        )
    };
    trust.notify(
        uow,
        &state.recovery.cases[case_id],
        result["recovery_authorization_id"].as_str(),
    )?;
    state
        .recovery
        .workflow
        .receipts
        .insert(key, (digest, result.clone()));
    Ok(reply(result, true))
}

#[test]
fn recovery_owner_result_and_review_fences() {
    let mut state = RecoveryState::default();
    let now = DateTime::from_timestamp(1700000000, 0).unwrap();
    let until = now + Duration::seconds(300);
    state
        .start(
            "case".into(),
            "owner".into(),
            "aud".into(),
            "verified".into(),
        )
        .unwrap();
    state.workflow.deadlines.insert("case".into(), until);
    assert!(pending(&state, "case", "owner", "aud", 1, now).is_err());
    assert!(pending(&state, "case", "first", "aud", 1, until).is_err());
    assert!(decision(&json!({"input":{"recovery_id":"case","decision":"APPROVE","reason_code":"ok","subject":"other"}})).is_err());
    assert!(
        state
            .review(
                "case",
                &RecoveryReviewer::verified("first".into(), "aud".into()),
                true
            )
            .unwrap()
            .is_none()
    );
    assert!(pending(&state, "case", "first", "aud", 2, now).is_err());
    assert!(pending(&state, "case", "second", "aud", 1, now).is_err());
    assert!(state.authorizations.is_empty());
    let plan = state
        .review(
            "case",
            &RecoveryReviewer::verified("second".into(), "aud".into()),
            true,
        )
        .unwrap()
        .unwrap();
    state
        .issue_after_revocation(plan, "auth".into(), now, until)
        .unwrap();
    assert!(read(&state, "other", "aud", "auth", now).is_err());
    assert!(read(&state, "owner", "other", "auth", now).is_err());
    assert_eq!(
        read(&state, "owner", "aud", "auth", now).unwrap()["state"],
        "ISSUED"
    );
    assert_eq!(
        read(&state, "owner", "aud", "auth", until).unwrap()["state"],
        "EXPIRED"
    );
    state
        .consume_for_enrollment("auth", "owner", "aud", "enroll".into(), now)
        .unwrap();
    assert_eq!(
        read(&state, "owner", "aud", "auth", now).unwrap()["state"],
        "CONSUMED"
    );
}
