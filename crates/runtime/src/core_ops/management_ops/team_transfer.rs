//! CR-12 team ownership. No grant writes or implicit authority from role labels.
use super::*;

pub(crate) const START: &str = "CR-12.owner.transfer.v1";
pub(crate) const ACCEPT: &str = "CR-12.owner.transfer.accept.v1";

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Transfer {
    pub id: String,
    pub tenant_id: String,
    pub source_owner_id: String,
    pub target_subject_id: String,
    pub source_ownership_epoch: u64,
    pub project_version: u64,
    pub intent_id: String,
    pub approval_id: String,
    pub expires_at_secs: i64,
    pub created_at_secs: i64,
    pub accepted_at_secs: Option<i64>,
    pub version: u64,
}

fn active(auth: &AuthorityState, project: &Project, subject: &str) -> bool {
    auth.memberships.values().any(|m| {
        m.project_id == project.id && m.subject_id == subject && m.status == Status::Active
    })
}

fn approved(a: &ApprovalRecord, p: &Project, target: &str, now: i64) -> bool {
    a.scope_kind == "TENANT"
        && a.tenant_id.as_ref() == Some(&p.id)
        && a.requester_subject_id == p.owner_subject_id
        && a.intent_command_id.as_deref() == Some(START)
        && a.intent_target_id.as_deref() == Some(target)
        && target != p.owner_subject_id
        && a.approver_subject_id.as_deref().is_some_and(|who| {
            is_valid_opaque_id(who) && who != target && who != p.owner_subject_id
        })
        && a.state == "APPROVED"
        && a.created_at_secs <= now
        && now < a.expires_at_secs
}

fn pending(t: &Transfer, p: &Project, now: i64) -> bool {
    t.tenant_id == p.id
        && t.source_owner_id == p.owner_subject_id
        && t.source_ownership_epoch == p.ownership_epoch
        && t.project_version == p.version
        && t.accepted_at_secs.is_none()
        && now < t.expires_at_secs
}

pub(super) fn view(
    auth: &AuthorityState,
    mgmt: &ManagementOpsState,
    actor: &ActorContext<'_>,
    tenant: &str,
) -> Option<Value> {
    let p = auth.projects.get(tenant)?;
    if p.status != ProjectStatus::Active || !active(auth, p, &p.owner_subject_id) {
        return None;
    }
    if let Some(t) = mgmt
        .team_transfers
        .values()
        .find(|t| pending(t, p, actor.now_secs))
    {
        if (actor.subject_id != p.owner_subject_id && actor.subject_id != t.target_subject_id)
            || !active(auth, p, &t.target_subject_id)
        {
            return None;
        }
        return Some(
            json!({"coordinator_available":false,"state":"PENDING_ACCEPTANCE","transfer_id":t.id,"version":t.version,
            "source_owner_id":t.source_owner_id,"target_subject_id":t.target_subject_id,
            "expires_at":format_utc_rfc3339(t.expires_at_secs)}),
        );
    }
    if actor.subject_id != p.owner_subject_id {
        return None;
    }
    let choices: Vec<_> = mgmt
        .approvals
        .values()
        .filter_map(|a| {
            let target = a.intent_target_id.as_deref()?;
            (approved(a, p, target, actor.now_secs) && active(auth, p, target)).then(|| {
                json!({"approval_id":a.approval_id,"target_subject_id":target,
                "expires_at":format_utc_rfc3339(a.expires_at_secs)})
            })
        })
        .collect();
    Some(
        json!({"coordinator_available":false,"state":"OWNER","source_owner_id":p.owner_subject_id,
        "version":p.version,"choices":choices}),
    )
}

#[cfg(test)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    request_id: String,
    idempotency_key: String,
    expected_version: u64,
    scope: WireScope,
    input: Input,
}

#[cfg(test)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    proof_id: String,
    recipient_selector: Option<String>,
    approval_id: Option<String>,
    transfer_id: Option<String>,
}

// D2 MOD-02 COORD-owner-transfer.v1 -> IP-owner-transfer.write.v1 is missing.
// Both commands require the same trusted transaction boundary. A returned Project
// cannot prove a locked owner CAS, epoch rotation and invalidation of old grants.
// Reject before consuming proofs or approvals, including at staging.
pub(crate) fn handle(command: &str) -> Result<ManagementOutcome, ManagementError> {
    match command {
        START | ACCEPT => Err(ManagementError::unavailable(
            "OWNER_TRANSFER_COORDINATOR_UNAVAILABLE",
        )),
        _ => Err(ManagementError::invalid_request("INVALID_OWNER_TRANSFER")),
    }
}

#[cfg(test)]
/// Gateway must authorize the exact command/intent against current authority.
/// For ACCEPT the finalizer must rotate ownership in the same transaction and
/// return the resulting authoritative project. No default or local role fallback.
fn simulate_with_finalizer(
    auth: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step: &mut StepUpState,
    actor: &ActorContext<'_>,
    command: &str,
    raw: &Value,
    finalize: impl FnOnce(&Transfer) -> Result<Project, ManagementError>,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let invalid = || ManagementError::invalid_request("INVALID_OWNER_TRANSFER");
    let denied = || ManagementError::forbidden("OWNER_TRANSFER_NOT_AUTHORIZED");
    let r: Request = serde_json::from_value(raw.clone()).map_err(|_| invalid())?;
    let (tenant, resource, _) = r.scope.require_tenant_scope()?;
    if !tenant.starts_with("ft-project-")
        || resource.is_some()
        || r.expected_version == 0
        || !is_valid_opaque_id(&r.request_id)
        || !is_valid_opaque_id(&r.idempotency_key)
        || actor.now_secs >= actor.session_expires_at_secs
    {
        return Err(invalid());
    }
    let p = auth
        .projects
        .get(&tenant)
        .filter(|p| p.status == ProjectStatus::Active)
        .ok_or_else(denied)?;
    let digest = sha256_domain_hex(IDEM_PAYLOAD_DOMAIN, raw.to_string().as_bytes());
    let outcome = |result: Value, mutated| ManagementOutcome {
        envelope: wrap_ok(&r.request_id, result, actor.correlation_id),
        mutated,
        upgrade_bootstrap_session: false,
    };
    if let Some(prev) =
        check_idempotency(mgmt, command, actor.subject_id, &r.idempotency_key, &digest)?
    {
        return Ok(outcome(prev, false));
    }
    if !active(auth, p, &p.owner_subject_id) || !active(auth, p, actor.subject_id) {
        return Err(denied());
    }
    let input = r.input;
    let target = match (
        command,
        &input.recipient_selector,
        &input.approval_id,
        &input.transfer_id,
    ) {
        (START, Some(target), Some(aid), None) if is_valid_opaque_id(aid) => target,
        (ACCEPT, None, None, Some(id)) => id,
        _ => return Err(invalid()),
    };
    if !is_valid_opaque_id(target) {
        return Err(invalid());
    }
    let refs = WireSecurityReferences {
        proof_id: Some(input.proof_id),
        approval_ids: input.approval_id.clone().map(|id| vec![id]),
        jit_id: None,
    };
    // A failed second check must leave both proof mirrors untouched.
    let mut next = mgmt.clone();
    let mut su = step.clone();
    let proof = consume_step_up_proof(
        &mut next,
        &mut su,
        Some(&refs),
        actor,
        "TENANT",
        Some(&tenant),
        command,
        Some(target),
        true,
    )?;
    if proof.resource_id.is_some()
        || proof.created_at_secs > actor.now_secs
        || proof.factor_receipt_id.is_empty()
    {
        return Err(denied());
    }
    let result = if command == START {
        if actor.subject_id != p.owner_subject_id || !active(auth, p, target) {
            return Err(denied());
        }
        if r.expected_version != p.version
            || mgmt
                .team_transfers
                .values()
                .any(|t| pending(t, p, actor.now_secs))
        {
            return Err(ManagementError::version_conflict("OWNER_TRANSFER_CONFLICT"));
        }
        let aid = consume_dual_approval(
            &mut next,
            &mut su,
            Some(&refs),
            actor,
            &proof,
            "TENANT",
            Some(&tenant),
            START,
            Some(target),
        )?;
        let approval = mgmt
            .approvals
            .get(&aid)
            .filter(|a| approved(a, p, target, actor.now_secs))
            .ok_or_else(denied)?;
        let id = fresh_id("ownership", next.next_seq());
        if next.team_transfers.contains_key(&id) {
            return Err(invalid());
        }
        next.team_transfers.insert(
            id.clone(),
            Transfer {
                id: id.clone(),
                tenant_id: tenant,
                source_owner_id: p.owner_subject_id.clone(),
                target_subject_id: target.clone(),
                source_ownership_epoch: p.ownership_epoch,
                project_version: p.version,
                intent_id: proof.intent_id,
                approval_id: aid,
                expires_at_secs: approval
                    .expires_at_secs
                    .min(actor.now_secs.saturating_add(900)),
                created_at_secs: actor.now_secs,
                accepted_at_secs: None,
                version: 1,
            },
        );
        json!({"transfer_id":id,"state":"PENDING_ACCEPTANCE","version":1})
    } else {
        let t = next
            .team_transfers
            .get_mut(target)
            .filter(|t| {
                pending(t, p, actor.now_secs)
                    && t.target_subject_id == actor.subject_id
                    && actor.subject_id != p.owner_subject_id
                    && t.version == r.expected_version
                    && proof.created_at_secs >= t.created_at_secs
            })
            .ok_or_else(denied)?;
        let a = mgmt.approvals.get(&t.approval_id).ok_or_else(denied)?;
        if a.state != "CONSUMED"
            || a.intent_id != t.intent_id
            || a.expires_at_secs <= actor.now_secs
        {
            return Err(denied());
        }
        let updated = finalize(t)?;
        if updated.id != tenant
            || updated.status != ProjectStatus::Active
            || updated.owner_subject_id != actor.subject_id
            || updated.version <= p.version
            || updated.ownership_epoch <= p.ownership_epoch
        {
            return Err(denied());
        }
        t.accepted_at_secs = Some(actor.now_secs);
        t.version += 1;
        json!({"transfer_id":target,"state":"COMPLETED","version":t.version,
            "ownership_epoch":updated.ownership_epoch})
    };
    store_idempotency(
        &mut next,
        command,
        actor.subject_id,
        &r.idempotency_key,
        digest,
        result.clone(),
    );
    *mgmt = next;
    *step = su;
    Ok(outcome(result, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn staged_transfer_requires_recipient_proof_and_committed_epoch() {
        let tenant = "ft-project-test";
        let mut auth = AuthorityState::default();
        let p = Project {
            id: tenant.into(),
            owner_subject_id: "owner".into(),
            ownership_epoch: 3,
            version: 5,
            status: ProjectStatus::Active,
        };
        auth.projects.insert(tenant.into(), p.clone());
        for who in ["owner", "recipient", "other"] {
            auth.memberships.insert(
                who.into(),
                Membership {
                    id: who.into(),
                    subject_id: who.into(),
                    project_id: tenant.into(),
                    role: if who == "owner" {
                        Role::Owner
                    } else {
                        Role::Member
                    },
                    epoch: 1,
                    version: 1,
                    status: Status::Active,
                },
            );
        }
        let mut m = ManagementOpsState::default();
        let mut su = StepUpState::default();
        let actor = |subject_id: &'static str| ActorContext {
            subject_id,
            session_id: subject_id,
            purpose: "PROJECT",
            now_secs: 10,
            session_expires_at_secs: 50,
            correlation_id: "corr",
        };
        let proof = |who: &str, command: &str, target: &str| StepUpProofRecord {
            reference_id: who.into(),
            subject_id: who.into(),
            session_id: who.into(),
            scope_kind: "TENANT".into(),
            tenant_id: Some(tenant.into()),
            resource_id: None,
            intent_id: who.into(),
            intent_command_id: Some(command.into()),
            intent_target_id: Some(target.into()),
            challenge_id: "challenge".into(),
            factor_receipt_id: "receipt".into(),
            state: "ACTIVE".into(),
            version: 1,
            created_at_secs: 10,
            expires_at_secs: 30,
            approval_id: (command == START).then(|| "aid".into()),
        };
        m.proofs
            .insert("owner".into(), proof("owner", START, "recipient"));
        m.approvals.insert(
            "aid".into(),
            ApprovalRecord {
                approval_id: "aid".into(),
                intent_id: "owner".into(),
                requester_subject_id: "owner".into(),
                approver_subject_id: Some("other".into()),
                scope_kind: "TENANT".into(),
                tenant_id: Some(tenant.into()),
                intent_command_id: Some(START.into()),
                intent_target_id: Some("recipient".into()),
                state: "APPROVED".into(),
                version: 1,
                created_at_secs: 9,
                expires_at_secs: 40,
            },
        );
        let mut req = json!({"scope":{"kind":"TENANT","tenant_id":tenant},"request_id":"req","idempotency_key":"key",
            "expected_version":5,"input":{"recipient_selector":"recipient","approval_id":"aid","proof_id":"owner"}});
        let before = m.clone();
        let projection = view(&auth, &m, &actor("owner"), tenant).unwrap();
        assert_eq!(projection["coordinator_available"], false);
        assert!(view(&auth, &m, &actor("other"), tenant).is_none());
        for command in [START, ACCEPT] {
            assert_eq!(
                handle(command).err(),
                Some(ManagementError::unavailable(
                    "OWNER_TRANSFER_COORDINATOR_UNAVAILABLE"
                ))
            );
        }
        assert_eq!(before, m);
        let out = simulate_with_finalizer(
            &auth,
            &mut m,
            &mut su,
            &actor("owner"),
            START,
            &req,
            |_| panic!(),
        )
        .unwrap();
        assert_eq!(out.envelope["result"]["state"], "PENDING_ACCEPTANCE");
        assert!(view(&auth, &m, &actor("other"), tenant).is_none());
        let id = out.envelope["result"]["transfer_id"].as_str().unwrap();
        req["expected_version"] = json!(1);
        for who in ["other", "recipient"] {
            m.proofs.insert(who.into(), proof(who, ACCEPT, id));
            req["input"] = json!({"transfer_id":id,"proof_id":who});
            let before = m.clone();
            assert!(
                simulate_with_finalizer(&auth, &mut m, &mut su, &actor(who), ACCEPT, &req, |_| {
                    assert_eq!(who, "recipient");
                    Ok(p.clone())
                })
                .is_err()
            );
            assert_eq!(before, m);
        }
        let out = simulate_with_finalizer(
            &auth,
            &mut m,
            &mut su,
            &actor("recipient"),
            ACCEPT,
            &req,
            |_| {
                Ok(Project {
                    owner_subject_id: "recipient".into(),
                    version: 6,
                    ownership_epoch: 4,
                    ..p.clone()
                })
            },
        )
        .unwrap();
        assert_eq!(out.envelope["result"]["ownership_epoch"], 4);
        assert!(
            !simulate_with_finalizer(
                &auth,
                &mut m,
                &mut su,
                &actor("recipient"),
                ACCEPT,
                &req,
                |_| panic!()
            )
            .unwrap()
            .mutated
        );
        assert!(auth.grants.is_empty());
    }
}
