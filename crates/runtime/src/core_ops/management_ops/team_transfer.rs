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
    auth.membership(&project.id, subject).is_some_and(|m| {
        m.status == Status::Active
            && m.epoch > 0
            && m.version > 0
            && (m.role == Role::Owner) == (subject == project.owner_subject_id)
    })
}

fn approval_matches(a: &ApprovalRecord, p: &Project, target: &str, now: i64) -> bool {
    a.scope_kind == "TENANT"
        && a.version > 0
        && is_valid_opaque_id(&a.intent_id)
        && is_valid_opaque_id(&a.approval_id)
        && a.tenant_id.as_ref() == Some(&p.id)
        && a.requester_subject_id == p.owner_subject_id
        && a.intent_command_id.as_deref() == Some(START)
        && a.intent_target_id.as_deref() == Some(target)
        && target != p.owner_subject_id
        && a.approver_subject_id.as_deref().is_some_and(|who| {
            is_valid_opaque_id(who) && who != target && who != p.owner_subject_id
        })
        && a.created_at_secs <= now
        && now < a.expires_at_secs
}

fn pending(t: &Transfer, p: &Project, now: i64) -> bool {
    t.tenant_id == p.id
        && t.source_owner_id == p.owner_subject_id
        && t.source_ownership_epoch == p.ownership_epoch
        && t.project_version == p.version
        && t.version == 1
        && t.created_at_secs <= now
        && t.expires_at_secs <= t.created_at_secs.saturating_add(900)
        && t.source_owner_id != t.target_subject_id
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
    if p.id != tenant
        || p.version == 0
        || p.ownership_epoch == 0
        || actor.now_secs >= actor.session_expires_at_secs
        || p.status != ProjectStatus::Active
        || !active(auth, p, &p.owner_subject_id)
    {
        return None;
    }
    let mut candidates = mgmt
        .team_transfers
        .iter()
        .filter(|(_, t)| pending(t, p, actor.now_secs));
    if let Some((id, t)) = candidates.next() {
        if candidates.next().is_some() || id != &t.id || !is_valid_opaque_id(id) {
            return None;
        }
        let approval = mgmt.approvals.get(&t.approval_id)?;
        if approval.state != "CONSUMED"
            || approval.approval_id != t.approval_id
            || approval.intent_id != t.intent_id
            || t.expires_at_secs > approval.expires_at_secs
            || approval.created_at_secs > t.created_at_secs
            || !approval_matches(approval, p, &t.target_subject_id, actor.now_secs)
        {
            return None;
        }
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
        .iter()
        .filter_map(|(id, a)| {
            let target = a.intent_target_id.as_deref()?;
            (id == &a.approval_id
                && a.state == "APPROVED"
                && approval_matches(a, p, target, actor.now_secs)
                && active(auth, p, target))
            .then(|| {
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

// Read-only entry point for the locked native UOW. There is no MOD-02
// COORD-owner-transfer.v1 / IP-owner-transfer.write.v1 in this runtime.
// Neither an owner label nor an approved projection authorizes a write.
// TX-14 must consume fresh proof, compare-and-swap ownership, invalidate the
// previous grant chain and advance its watermark in the same commit.
pub(crate) fn handle(
    state: &crate::mfa::MfaState,
    actor: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork,
    clock: &crate::identity::store::DbUtc,
    command: &str,
) -> Result<ManagementOutcome, ManagementError> {
    let denied = || ManagementError::forbidden("OWNER_TRANSFER_NOT_AUTHORIZED");
    if !matches!(command, START | ACCEPT)
        || !actor.matches_uow(uow)
        || !uow.matches_binding(clock.binding())
        || actor.purpose() != crate::identity::session::SessionPurpose::Standard
        || actor.scope_kind() != crate::identity::session::SessionScopeKind::Tenant
        || actor.bootstrap_nomination_id().is_some()
    {
        return Err(denied());
    }
    live_error(actor.ensure_current(clock.value()))?;
    let tenant = actor
        .tenant_id()
        .filter(|id| id.starts_with("ft-project-"))
        .ok_or_else(denied)?;
    let team = state.project_team.projects.get(tenant).ok_or_else(denied)?;
    let p = state.authority.projects.get(tenant).ok_or_else(denied)?;
    if team.id != tenant
        || team.status != PtProjectStatus::Active
        || team.audience != actor.audience()
        || team.owner_subject_id.as_ref() != Some(&p.owner_subject_id)
        || team.ownership_epoch != p.ownership_epoch
    {
        return Err(denied());
    }
    let ctx = ActorContext {
        subject_id: actor.subject_id(),
        session_id: actor.session_id(),
        purpose: "STANDARD",
        now_secs: clock.value().timestamp(),
        session_expires_at_secs: actor.not_after().timestamp(),
        correlation_id: "owner-transfer",
    };
    let current = view(&state.authority, &state.management_ops, &ctx, tenant).ok_or_else(denied)?;
    if (command == START && current["state"] != "OWNER")
        || (command == ACCEPT && current["target_subject_id"] != actor.subject_id())
    {
        return Err(denied());
    }
    Err(ManagementError::unavailable(
        "OWNER_TRANSFER_COORDINATOR_UNAVAILABLE",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transfer_preflight_rejects_stale_epoch_and_self_review() {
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

        let actor = |subject_id: &'static str| ActorContext {
            subject_id,
            session_id: subject_id,
            purpose: "PROJECT",
            now_secs: 10,
            session_expires_at_secs: 50,
            correlation_id: "corr",
        };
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
        assert!(server_requires_dual_approval(START));
        let read = |m: &ManagementOpsState, who| view(&auth, m, &actor(who), tenant);
        assert_eq!(
            read(&m, "owner").unwrap()["choices"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        m.approvals.get_mut("aid").unwrap().approver_subject_id = Some("recipient".into());
        assert_eq!(read(&m, "owner").unwrap()["choices"], json!([]));
        let a = m.approvals.get_mut("aid").unwrap();
        a.approver_subject_id = Some("other".into());
        a.state = "CONSUMED".into();
        m.team_transfers.insert(
            "move".into(),
            Transfer {
                id: "move".into(),
                tenant_id: tenant.into(),
                source_owner_id: "owner".into(),
                target_subject_id: "recipient".into(),
                source_ownership_epoch: 3,
                project_version: 5,
                intent_id: "owner".into(),
                approval_id: "aid".into(),
                created_at_secs: 10,
                expires_at_secs: 40,
                accepted_at_secs: None,
                version: 1,
            },
        );
        let before = m.clone();
        let row = read(&m, "recipient").unwrap();
        assert_eq!(row["state"], "PENDING_ACCEPTANCE");
        assert_eq!(row["coordinator_available"], false);
        assert!(read(&m, "other").is_none());
        assert_eq!(before, m);
        m.team_transfers
            .get_mut("move")
            .unwrap()
            .source_ownership_epoch = 2;
        assert!(read(&m, "recipient").is_none());
        assert_eq!(auth.projects[tenant], p);
    }
}
