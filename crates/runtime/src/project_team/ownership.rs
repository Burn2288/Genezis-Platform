//! ST-068 domain step. No request decoder or standalone commit.
use super::model::{InvitationStatus, MemberStatus, ProjectStatus as TeamStatus};
use crate::{
    authority::{
        model::{Action, ProjectStatus, Role, Status},
        policy::current_grant,
    },
    core_ops::management_ops::ManagementOpsState,
    identity::{
        session::{SessionPurpose, SessionScopeKind},
        store::IdentityUnitOfWork,
    },
    mfa::{MfaState, shared::VerifiedActor, store::LockedMfa},
};
use std::collections::BTreeSet;

const INVALID: &str = "INVALID_STATE";
type Result<T> = std::result::Result<T, &'static str>;

/// Implement only on the consumed S2 acceptance, never on request data.
/// Recheck locked PENDING_ACCEPTANCE version/CAS, immutable recipient, current
/// approval and parent versions/issuer epochs, fresh S1 proof and readiness
/// against this actor, transaction and DB instant. No default verifier.
pub(crate) trait VerifiedAcceptance {
    fn verify(
        self,
        locked: &LockedMfa,
        uow: &IdentityUnitOfWork,
        actor: &VerifiedActor,
        now: i64,
    ) -> Result<TransferBinding>;
}

pub(crate) struct TransferBinding {
    pub project: String,
    pub source: String,
    pub recipient: String,
    pub ownership_epoch: u64,
    pub expires_at: i64,
}

pub(crate) struct OwnershipChange {
    pub ownership_epoch: u64,
    pub root_id: String,
    pub revoked_grants: BTreeSet<String>,
    pub revoked_invitations: BTreeSet<String>,
    pub affected_subjects: BTreeSet<String>,
    pub revoked_sessions: u64,
}

/// S2 must persist the locked aggregate, transfer CAS, navigation, event,
/// audit and receipt in this same UOW or roll back the entire operation.
pub(crate) async fn rotate_owner(
    locked: &mut LockedMfa,
    uow: &mut IdentityUnitOfWork,
    actor: &VerifiedActor,
    acceptance: impl VerifiedAcceptance,
) -> Result<OwnershipChange> {
    if !locked.matches_uow(uow)
        || !actor.matches_uow(uow)
        || actor.purpose() != SessionPurpose::Standard
        || actor.scope_kind() != SessionScopeKind::Tenant
    {
        return Err(INVALID);
    }
    let now = uow
        .db_utc()
        .await
        .map_err(|_| "STORAGE_UNAVAILABLE")?
        .value();
    actor.ensure_current(now).map_err(|_| INVALID)?;
    let binding = acceptance.verify(locked, uow, actor, now.timestamp())?;
    if actor.tenant_id() != Some(binding.project.as_str())
        || actor.subject_id() != binding.recipient
    {
        return Err(INVALID);
    }
    let mut random = [0; 16];
    getrandom::getrandom(&mut random).map_err(|_| "ENTROPY_UNAVAILABLE")?;
    let root_id = format!("ft-root-{:032x}", u128::from_be_bytes(random));
    let (candidate, mut change) = prepare(&locked.state, &binding, now.timestamp(), root_id)?;
    let subjects: Vec<_> = change.affected_subjects.iter().cloned().collect();
    change.revoked_sessions = uow
        .mfa_kernel()
        .run(move |conn| Box::pin(revoke_sessions(conn, binding.project, subjects)))
        .await
        .map_err(|_| "STORAGE_UNAVAILABLE")?;
    locked.state = candidate;
    Ok(change)
}

async fn revoke_sessions(
    conn: &mut sqlx::PgConnection,
    project: String,
    subjects: Vec<String>,
) -> sqlx::Result<u64> {
    sqlx::query(
        "UPDATE dev10_identity.session SET state='REVOKED', version=version+1,
            session_epoch=session_epoch+1, updated_at=clock_timestamp()
            WHERE tenant_id=$1 AND scope_kind='TENANT' AND subject_id=ANY($2)
            AND state='ACTIVE' AND purpose='STANDARD'",
    )
    .bind(project)
    .bind(subjects)
    .execute(conn)
    .await
    .map(|r| r.rows_affected())
}

fn next(n: u64) -> Result<u64> {
    n.checked_add(1).filter(|_| n > 0).ok_or(INVALID)
}

fn prepare(
    state: &MfaState,
    b: &TransferBinding,
    now: i64,
    root_id: String,
) -> Result<(MfaState, OwnershipChange)> {
    let id = &b.project;
    let a = &state.authority;
    a.validate().map_err(|_| INVALID)?;
    let project = a.projects.get(id).ok_or(INVALID)?;
    let team = state.project_team.projects.get(id).ok_or(INVALID)?;
    if now >= b.expires_at
        || b.source == b.recipient
        || project.status != ProjectStatus::Active
        || project.owner_subject_id != b.source
        || project.ownership_epoch != b.ownership_epoch
        || team.id != *id
        || team.status != TeamStatus::Active
        || team.owner_subject_id.as_ref() != Some(&b.source)
        || team.ownership_epoch != b.ownership_epoch
        || a.grants.contains_key(&root_id)
        || state
            .project_team
            .members
            .values()
            .any(|m| m.project_id == *id && m.role == Role::Owner && m.subject_id != b.source)
    {
        return Err(INVALID);
    }
    let mut roots = a.grants.values().filter(|g| {
        g.status == Status::Active && g.scope.project_id() == id && g.parent_grant_id.is_none()
    });
    let mut root = roots.next().ok_or(INVALID)?.clone();
    if roots.next().is_some()
        || root.scope.resource_id().is_some()
        || !root.delegable
        || root.expires_at.is_some()
        || !root.actions.contains(&Action::CapabilityDelegate)
    {
        return Err(INVALID);
    }
    current_grant(a, &root, now).map_err(|_| INVALID)?;
    let mut change = OwnershipChange {
        ownership_epoch: next(b.ownership_epoch)?,
        root_id,
        revoked_grants: BTreeSet::new(),
        revoked_invitations: BTreeSet::new(),
        affected_subjects: BTreeSet::from([b.source.clone(), b.recipient.clone()]),
        revoked_sessions: 0,
    };
    let mut candidate = state.clone();
    let auth = &mut candidate.authority;
    let pt = &mut candidate.project_team;
    let mg = &mut candidate.management_ops;
    // Policy requires a unique live owner root. Reject ambiguous lineage;
    // never bulk-delete permissions based on subject ID alone.
    for g in auth
        .grants
        .values_mut()
        .filter(|g| g.status == Status::Active && g.scope.project_id() == id)
    {
        current_grant(a, g, now).map_err(|_| INVALID)?;
        g.status = Status::Revoked;
        g.version = next(g.version)?;
        change.revoked_grants.insert(g.id.clone());
        change.affected_subjects.insert(g.subject_id.clone());
    }
    for (key, inv) in &mut pt.invitations {
        if inv.project_id != *id || inv.status != InvitationStatus::Invited {
            continue;
        }
        let parent = a.grants.get(&inv.parent_grant_id).ok_or(INVALID)?;
        if key != &inv.id
            || inv.scope.project_id() != id
            || inv.ownership_epoch != b.ownership_epoch
            || !change.revoked_grants.contains(&parent.id)
            || parent.subject_id != inv.issuer_subject_id
            || parent.subject_epoch != inv.issuer_epoch
            || inv.enrollment_admission_id.is_some()
        {
            return Err(INVALID);
        }
        if let Some(m) = mg.invitations.get_mut(key) {
            if m.id != *key
                || m.project_id != *id
                || m.state != "PENDING"
                || m.inviter_subject_id != inv.issuer_subject_id
                || m.recipient_subject_id != inv.recipient_subject_id
                || m.version != inv.version
            {
                return Err(INVALID);
            }
            m.state = "REVOKED".into();
            m.revoked_at_secs = Some(now);
            m.version = next(m.version)?;
        }
        inv.status = InvitationStatus::Revoked;
        inv.version = next(inv.version)?;
        change.revoked_invitations.insert(key.clone());
    }
    if mg
        .invitations
        .values()
        .any(|i| i.project_id == *id && i.state == "PENDING")
    {
        return Err(INVALID);
    }
    for subject in &change.affected_subjects {
        let key = ManagementOpsState::member_cap_key(id, subject);
        // Extra capabilities are untyped. Only retire metadata attributable
        // to accepted project invitations. Unknown provenance blocks rotation.
        if let Some(extra) = mg.member_capabilities.remove(&key) {
            if extra.iter().any(|cap| {
                !mg.invitations.values().any(|i| {
                    i.project_id == *id
                        && i.state == "ACCEPTED"
                        && i.recipient_subject_id == *subject
                        && i.resource_id.is_none()
                        && i.capabilities.contains(cap)
                        && pt.invitations.get(&i.id).is_some_and(|v| {
                            v.status == InvitationStatus::Accepted
                                && v.project_id == *id
                                && v.recipient_subject_id == *subject
                                && change.revoked_grants.contains(&v.parent_grant_id)
                        })
                })
            }) {
                return Err(INVALID);
            }
        }
    }
    for (subject, role) in [(&b.source, Role::Member), (&b.recipient, Role::Owner)] {
        let old = a.membership(id, subject).ok_or(INVALID)?;
        let m = auth.memberships.get_mut(&old.id).ok_or(INVALID)?;
        let t = pt.members.get_mut(&old.id).ok_or(INVALID)?;
        if m.status != Status::Active
            || t.status != MemberStatus::Active
            || t.id != old.id
            || t.project_id != *id
            || t.subject_id != *subject
            || t.role != old.role
            || t.epoch != old.epoch
            || state
                .project_team
                .members
                .values()
                .filter(|v| v.project_id == *id && v.subject_id == *subject)
                .count()
                != 1
        {
            return Err(INVALID);
        }
        m.role = role;
        t.role = role;
        m.epoch = next(m.epoch)?;
        t.epoch = m.epoch;
        m.version = next(m.version)?;
        t.version = next(t.version)?;
        if role == Role::Owner {
            root.subject_epoch = m.epoch;
            root.issuer_epoch = m.epoch;
        }
    }
    let p = auth.projects.get_mut(id).ok_or(INVALID)?;
    let t = pt.projects.get_mut(id).ok_or(INVALID)?;
    p.owner_subject_id = b.recipient.clone();
    t.owner_subject_id = Some(b.recipient.clone());
    p.ownership_epoch = change.ownership_epoch;
    t.ownership_epoch = change.ownership_epoch;
    p.version = next(p.version)?;
    t.version = next(t.version)?;
    auth.version = next(auth.version)?;
    pt.version = next(pt.version)?;
    root.id = change.root_id.clone();
    root.subject_id = b.recipient.clone();
    root.issuer_subject_id = b.recipient.clone();
    root.ownership_epoch = change.ownership_epoch;
    root.version = 1;
    auth.grants.insert(root.id.clone(), root);
    auth.validate().map_err(|_| INVALID)?;
    current_grant(auth, &auth.grants[&change.root_id], now).map_err(|_| INVALID)?;
    Ok((candidate, change))
}

#[test]
fn st068_rotates_only_bound_project() {
    use super::model::{InvitationRecord, MemberRecord, ProjectRecord};
    use crate::authority::model::{CapabilityGrant, Membership, Project, Scope};
    let mut s = MfaState::default();
    let project = "ft-project-one";
    let owner = "subject-old";
    let target = "subject-new";
    for id in [project, "ft-project-other"] {
        s.authority.projects.insert(
            id.into(),
            Project {
                id: id.into(),
                owner_subject_id: owner.into(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        for subject in [owner, target] {
            let key = format!("{id}-{subject}");
            let role = if subject == owner {
                Role::Owner
            } else {
                Role::Member
            };
            s.authority.memberships.insert(
                key.clone(),
                Membership {
                    id: key.clone(),
                    project_id: id.into(),
                    subject_id: subject.into(),
                    role,
                    epoch: 1,
                    version: 1,
                    status: Status::Active,
                },
            );
            s.project_team.members.insert(
                key.clone(),
                MemberRecord {
                    id: key,
                    project_id: id.into(),
                    subject_id: subject.into(),
                    role,
                    epoch: 1,
                    version: 1,
                    status: MemberStatus::Active,
                    source_invitation_id: None,
                    joined_at: 1,
                },
            );
        }
        let key = format!("root-{id}");
        s.authority.grants.insert(
            key.clone(),
            CapabilityGrant {
                id: key,
                subject_id: owner.into(),
                scope: Scope::Project {
                    project_id: id.into(),
                },
                actions: BTreeSet::from([Action::ProjectRead, Action::CapabilityDelegate]),
                delegable: true,
                issuer_subject_id: owner.into(),
                parent_grant_id: None,
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 1,
                status: Status::Active,
                expires_at: None,
            },
        );
    }
    s.project_team.projects.insert(
        project.into(),
        ProjectRecord {
            id: project.into(),
            name: "Example".into(),
            version: 2,
            status: TeamStatus::Active,
            candidate_owner_subject_id: owner.into(),
            bootstrap_session_id: "initial".into(),
            audience: "bot".into(),
            nomination_id: String::new(),
            nomination_expires_at: 0,
            owner_subject_id: Some(owner.into()),
            ownership_epoch: 1,
            created_at: 1,
            activated_at: Some(2),
        },
    );
    let mut child = s.authority.grants["root-ft-project-one"].clone();
    child.parent_grant_id = Some(child.id);
    child.id = "old-child".into();
    child.subject_id = target.into();
    s.project_team.invitations.insert(
        "pending".into(),
        InvitationRecord {
            id: "pending".into(),
            project_id: project.into(),
            issuer_subject_id: target.into(),
            recipient_subject_id: "another".into(),
            audience: "bot".into(),
            role: Role::Member,
            scope: child.scope.clone(),
            actions: child.actions.clone(),
            delegable: false,
            parent_grant_id: child.id.clone(),
            issuer_epoch: 1,
            ownership_epoch: 1,
            version: 1,
            expires_at: 90,
            status: InvitationStatus::Invited,
            enrollment_admission_id: None,
            accepted_at: None,
            membership_id: None,
        },
    );
    s.authority.grants.insert(child.id.clone(), child);
    let b = TransferBinding {
        project: project.into(),
        source: owner.into(),
        recipient: target.into(),
        ownership_epoch: 1,
        expires_at: 50,
    };
    assert!(prepare(&s, &b, 50, "new-root".into()).is_err());
    let (after, change) = prepare(&s, &b, 10, "new-root".into()).unwrap();
    assert_eq!(
        change.affected_subjects,
        BTreeSet::from([owner.into(), target.into()])
    );
    assert_eq!(after.authority.projects[project].ownership_epoch, 2);
    assert_eq!(
        after.project_team.projects[project]
            .owner_subject_id
            .as_deref(),
        Some(target)
    );
    assert_eq!(after.authority.grants["old-child"].status, Status::Revoked);
    assert_eq!(
        after.authority.grants["root-ft-project-one"].status,
        Status::Revoked
    );
    assert_eq!(
        after.project_team.invitations["pending"].status,
        InvitationStatus::Revoked
    );
    assert_eq!(
        after.authority.grants["root-ft-project-other"],
        s.authority.grants["root-ft-project-other"]
    );
    assert_eq!(after.authority.grants["new-root"].subject_id, target);
    assert!(prepare(&after, &b, 11, "replay".into()).is_err());
    s.project_team
        .members
        .get_mut("ft-project-one-subject-new")
        .unwrap()
        .version = u64::MAX;
    let before = serde_json::to_vec(&s).unwrap();
    assert!(prepare(&s, &b, 11, "new-root".into()).is_err());
    assert_eq!(serde_json::to_vec(&s).unwrap(), before);
}

/// Requires a fresh disposable local cluster initialized with -U st068.
/// The Dev10 schema and synthetic rows live only in that cluster.
#[tokio::test]
#[ignore = "requires ST068_PG_SOCKET pointing to a disposable Unix socket directory"]
async fn st068_postgres_revocation() -> sqlx::Result<()> {
    use sqlx::{
        Connection, PgConnection,
        postgres::{PgConnectOptions, PgSslMode},
    };
    let socket = std::env::var_os("ST068_PG_SOCKET").expect("disposable cluster socket");
    let options = PgConnectOptions::new_without_environment()
        .socket(socket)
        .username("st068")
        .database("postgres")
        .ssl_mode(PgSslMode::Disable);
    let mut writer = PgConnection::connect_with(&options).await?;
    let mut observer = PgConnection::connect_with(&options).await?;
    let mut setup = writer.begin().await?;
    sqlx::raw_sql(include_str!(
        "../../../../docs/development/DEV-10/migrations/001_isolated_identity_session.sql"
    ))
    .execute(&mut *setup)
    .await?;
    sqlx::raw_sql(
        "
        INSERT INTO dev10_identity.internal_identity
            (id, version, created_at, updated_at, state, identity_epoch)
        SELECT id, 1, now(), now(), 'ESTABLISHED', 1
        FROM (VALUES ('old'), ('new'), ('delegate'), ('unrelated')) AS subjects(id);

        INSERT INTO dev10_identity.session
            (id, version, created_at, updated_at, tenant_id, subject_id, audience,
             session_epoch, expires_at, state, scope_kind, global_owner_id, purpose,
             last_activity_at, hard_expires_at, inactivity_seconds, authority_class,
             access_token_hash, refresh_token_hash, credential_hash_key_version,
             refresh_generation, identity_epoch, binding_epoch, privacy_epoch,
             audience_source_kind, audience_binding_id)
        SELECT id, 7, now(), now(), tenant, subject, 'synthetic',
               11, now()+interval '1 hour', state,
               CASE WHEN tenant IS NULL THEN 'GLOBAL_OWNER' ELSE 'TENANT' END,
               CASE WHEN tenant IS NULL THEN subject END, 'STANDARD',
               now(), now()+interval '2 hours', 900, 'PRIVILEGED',
               'synthetic-access-'||id, 'synthetic-refresh-'||id, 1, 1, 1, 1, 1,
               'BOT_BINDING', 'synthetic-binding'
        FROM (VALUES
            ('a','one','old','ACTIVE'), ('b','one','new','ACTIVE'),
            ('c','one','delegate','ACTIVE'), ('d','two','old','ACTIVE'),
            ('e','one','unrelated','ACTIVE'), ('f','one','new','REVOKED'),
            ('g',NULL,'old','ACTIVE')
        ) AS sessions(id,tenant,subject,state);",
    )
    .execute(&mut *setup)
    .await?;
    setup.commit().await?;

    async fn snapshot(
        conn: &mut PgConnection,
    ) -> sqlx::Result<Vec<(String, String, i64, i64, String)>> {
        sqlx::query_as(
            "SELECT id, state, version, session_epoch, to_jsonb(s)::text
                        FROM dev10_identity.session s ORDER BY id",
        )
        .fetch_all(conn)
        .await
    }
    let before = snapshot(&mut observer).await?;
    assert_eq!(before.len(), 7);
    let subjects = || vec!["old".into(), "new".into(), "delegate".into()];
    for commit in [false, true] {
        let mut tx = writer.begin().await?;
        assert_eq!(revoke_sessions(&mut tx, "one".into(), subjects()).await?, 3);
        let staged = snapshot(&mut tx).await?;
        for (id, state, version, epoch, _) in &staged[..3] {
            assert_eq!(
                (state.as_str(), *version, *epoch),
                ("REVOKED", 8, 12),
                "{id}"
            );
        }
        assert_eq!(staged[3..], before[3..]);
        assert_eq!(snapshot(&mut observer).await?, before);
        assert_eq!(revoke_sessions(&mut tx, "one".into(), subjects()).await?, 0);
        if commit {
            tx.commit().await?;
            assert_eq!(snapshot(&mut observer).await?, staged);
        } else {
            tx.rollback().await?;
            assert_eq!(snapshot(&mut observer).await?, before);
        }
    }
    Ok(())
}
