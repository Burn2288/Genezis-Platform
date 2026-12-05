//! Server-authoritative TENANT / GLOBAL_OWNER scope resolution and privacy
//! read/export/mutation gates for DEV-22.
//! Never trusts client-supplied subject/tenant IDs, OP/JIT contexts, or ordinary
//! Role labels without an explicit active CapabilityGrant.
#![allow(dead_code)]

use super::{
    model::{
        CorrectionActionKind, ExternalPrivacyControlState, PrivacyError, PrivacyScope,
        PrivacyScopeInput, PrivacyState, RestoreBarrierStatus, SubmissionState,
        SyntheticGlobalProfile, SyntheticSubmission, WatermarkState,
    },
    register::{DataCategory, DataPurpose, DataRegister, RegisterUsage},
    store::validate_opaque_id,
};
use crate::{
    authority::{
        model::{
            Action, AuthorityState, CapabilityGrant, ProjectStatus, ResourceStatus, Role, Scope,
            Status,
        },
        policy::{expiry_contains, scope_contains},
    },
    command_dispatch::identity_session::SessionCurrentContext,
};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct VerifiedPrivacyActor {
    pub(crate) subject_id: String,
    pub(crate) session_id: String,
    pub(crate) session_epoch: i64,
    pub(crate) identity_epoch: i64,
    pub(crate) session_privacy_epoch: i64,
    pub(crate) session_scope_kind: String, // "TENANT" or "GLOBAL_OWNER"
    pub(crate) session_scope_id: String,
}

impl VerifiedPrivacyActor {
    pub(crate) fn from_session_ctx(ctx: &SessionCurrentContext) -> Self {
        let (identity_epoch, session_privacy_epoch, session_epoch) = ctx.current_epochs();
        Self {
            subject_id: ctx.actor_id().to_owned(),
            session_id: ctx.session_id().to_owned(),
            session_epoch,
            identity_epoch,
            session_privacy_epoch,
            session_scope_kind: ctx.scope_kind().to_owned(),
            session_scope_id: ctx.scope_id().to_owned(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn from_subject_session(
        subject_id: &str,
        session_id: &str,
        session_epoch: i64,
        identity_epoch: i64,
        session_privacy_epoch: i64,
        session_scope_kind: &str,
        session_scope_id: &str,
    ) -> Self {
        Self {
            subject_id: subject_id.to_owned(),
            session_id: session_id.to_owned(),
            session_epoch,
            identity_epoch,
            session_privacy_epoch,
            session_scope_kind: session_scope_kind.to_owned(),
            session_scope_id: session_scope_id.to_owned(),
        }
    }
}

fn map_register_err(err: &'static str) -> PrivacyError {
    match err {
        "scope_not_allowed" => PrivacyError::WrongRealm,
        _ => PrivacyError::PurposeDenied,
    }
}

fn check_register_usage(
    category: DataCategory,
    usage: RegisterUsage,
    scope: &PrivacyScope,
    purpose: DataPurpose,
) -> Result<(), PrivacyError> {
    DataRegister::check_usage(category, usage, scope.kind_str(), purpose)
        .map(|_| ())
        .map_err(map_register_err)
}

fn is_grant_chain_active(
    authority: &AuthorityState,
    grant: &CapabilityGrant,
    now: i64,
    ext: &ExternalPrivacyControlState,
) -> bool {
    let mut node = grant;
    let mut visited = BTreeSet::new();
    loop {
        if !visited.insert(node.id.as_str())
            || node.validate().is_err()
            || node.status != Status::Active
            || ext.revoked_grant_ids.contains(&node.id)
            || ext.revoked_subject_ids.contains(&node.subject_id)
            || node.expires_at.is_some_and(|exp| now >= exp)
        {
            return false;
        }
        let project_id = node.scope.project_id();
        let Some(project) = authority.projects.get(project_id) else {
            return false;
        };
        if project.status != ProjectStatus::Active
            || project.ownership_epoch == 0
            || project.version == 0
        {
            return false;
        }
        if let Some(resource_id) = node.scope.resource_id() {
            let Some(resource) = authority.resources.get(resource_id) else {
                return false;
            };
            if resource.project_id != project.id || resource.status != ResourceStatus::Active {
                return false;
            }
        }
        let Some(subject) = authority
            .membership(project_id, &node.subject_id)
            .filter(|m| m.status == Status::Active && m.epoch > 0 && m.version > 0)
        else {
            return false;
        };
        let Some(issuer) = authority
            .membership(project_id, &node.issuer_subject_id)
            .filter(|m| m.status == Status::Active && m.epoch > 0 && m.version > 0)
        else {
            return false;
        };
        if subject.epoch != node.subject_epoch
            || issuer.epoch != node.issuer_epoch
            || project.ownership_epoch != node.ownership_epoch
        {
            return false;
        }
        match &node.parent_grant_id {
            None => {
                return node.subject_id == project.owner_subject_id
                    && node.issuer_subject_id == project.owner_subject_id
                    && subject.role == Role::Owner;
            }
            Some(parent_id) => {
                let Some(parent) = authority.grants.get(parent_id) else {
                    return false;
                };
                if !parent.delegable
                    || node.issuer_subject_id != parent.subject_id
                    || !scope_contains(&parent.scope, &node.scope)
                    || !node.actions.is_subset(&parent.actions)
                    || !expiry_contains(parent.expires_at, node.expires_at)
                {
                    return false;
                }
                node = parent;
            }
        }
    }
}

pub(crate) fn resolve_scope(
    input: PrivacyScopeInput,
    actor: &VerifiedPrivacyActor,
) -> Result<PrivacyScope, PrivacyError> {
    if validate_opaque_id(&actor.subject_id).is_err()
        || validate_opaque_id(&actor.session_id).is_err()
    {
        return Err(PrivacyError::Unauthenticated);
    }
    if actor.session_scope_kind != "TENANT" && actor.session_scope_kind != "GLOBAL_OWNER" {
        return Err(PrivacyError::WrongRealm);
    }

    match input {
        PrivacyScopeInput::GlobalOwner {} => Ok(PrivacyScope::GlobalOwner {
            owner_subject_id: actor.subject_id.clone(),
        }),
        PrivacyScopeInput::Tenant { tenant_id } => {
            validate_opaque_id(&tenant_id)?;
            if actor.session_scope_kind != "TENANT" {
                return Err(PrivacyError::WrongRealm);
            }
            if actor.session_scope_id != tenant_id {
                return Err(PrivacyError::Forbidden);
            }
            Ok(PrivacyScope::Tenant { tenant_id })
        }
    }
}

pub(crate) fn ensure_authority_open(
    state: &PrivacyState,
    ext: &ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope: &PrivacyScope,
) -> Result<(), PrivacyError> {
    if state.restore_barrier.status != RestoreBarrierStatus::Normal {
        return Err(PrivacyError::RestoreLocked);
    }
    if state.restore_barrier.restore_generation == 0
        || ext.current_restore_generation != state.restore_barrier.restore_generation
    {
        return Err(PrivacyError::StaleGeneration);
    }
    if validate_opaque_id(&actor.subject_id).is_err()
        || validate_opaque_id(&actor.session_id).is_err()
    {
        return Err(PrivacyError::Unauthenticated);
    }
    if ext.revoked_session_ids.contains(&actor.session_id)
        || ext.revoked_subject_ids.contains(&actor.subject_id)
    {
        return Err(PrivacyError::Unauthenticated);
    }
    if actor.session_privacy_epoch < 0 {
        return Err(PrivacyError::StaleGeneration);
    }
    let min_epoch = ext
        .min_privacy_epoch_by_scope
        .get(&scope.scope_key())
        .copied()
        .unwrap_or(0);
    if (actor.session_privacy_epoch as u64) < min_epoch {
        return Err(PrivacyError::StaleGeneration);
    }
    if let PrivacyScope::Tenant { tenant_id } = scope {
        let purge_key = format!("{tenant_id}|{}", actor.subject_id);
        if state.tenant_purged_subjects.contains(&purge_key) {
            return Err(PrivacyError::Forbidden);
        }
    }
    Ok(())
}

pub(crate) fn has_explicit_grant(
    authority: &AuthorityState,
    subject_id: &str,
    tenant_id: &str,
    action: Action,
    now: i64,
    ext: &ExternalPrivacyControlState,
) -> bool {
    if subject_id.is_empty()
        || tenant_id.is_empty()
        || ext.revoked_subject_ids.contains(subject_id)
    {
        return false;
    }
    let Some(project) = authority.projects.get(tenant_id) else {
        return false;
    };
    if project.status != ProjectStatus::Active
        || project.ownership_epoch == 0
        || project.version == 0
    {
        return false;
    }
    let Some(member) = authority.membership(tenant_id, subject_id) else {
        return false;
    };
    if member.status != Status::Active || member.epoch == 0 || member.version == 0 {
        return false;
    }

    let target_scope = Scope::Project {
        project_id: tenant_id.to_owned(),
    };
    authority.grants.values().any(|grant| {
        grant.subject_id == subject_id
            && grant.actions.contains(&action)
            && scope_contains(&grant.scope, &target_scope)
            && is_grant_chain_active(authority, grant, now, ext)
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn authorize_submission_action(
    state: &PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope: &PrivacyScope,
    submission: &SyntheticSubmission,
    usage: RegisterUsage,
    now: i64,
) -> Result<(), PrivacyError> {
    ensure_authority_open(state, ext, actor, scope)?;
    check_register_usage(
        DataCategory::AnswerSubmission,
        usage,
        scope,
        DataPurpose::SubmissionProcessing,
    )?;

    let PrivacyScope::Tenant { tenant_id } = scope else {
        return Err(PrivacyError::WrongRealm);
    };
    if actor.session_scope_kind != "TENANT" || actor.session_scope_id != *tenant_id {
        return Err(PrivacyError::Forbidden);
    }
    if submission.tenant_id != *tenant_id {
        return Err(PrivacyError::Forbidden);
    }

    let is_owner = submission.owner_subject_id == actor.subject_id;
    let is_privacy_agent = has_explicit_grant(
        authority,
        &actor.subject_id,
        tenant_id,
        Action::SubmissionPrivacy,
        now,
        ext,
    );
    if !is_owner && !is_privacy_agent {
        return Err(PrivacyError::Forbidden);
    }

    if matches!(
        usage,
        RegisterUsage::Read | RegisterUsage::Correct | RegisterUsage::Export
    ) && matches!(
        submission.state,
        SubmissionState::DeletionPending | SubmissionState::Deleted
    ) {
        return Err(PrivacyError::InvalidState);
    }

    Ok(())
}

pub(crate) fn authorize_export_action(
    state: &PrivacyState,
    authority: &AuthorityState,
    ext: &ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope: &PrivacyScope,
    is_op_or_jit_context: bool,
    now: i64,
) -> Result<(), PrivacyError> {
    if is_op_or_jit_context {
        return Err(PrivacyError::Forbidden);
    }
    ensure_authority_open(state, ext, actor, scope)?;

    match scope {
        PrivacyScope::Tenant { tenant_id } => {
            if actor.session_scope_kind != "TENANT" || actor.session_scope_id != *tenant_id {
                return Err(PrivacyError::Forbidden);
            }
            check_register_usage(
                DataCategory::AnswerSubmission,
                RegisterUsage::Export,
                scope,
                DataPurpose::SubmissionProcessing,
            )?;
            let has_active_membership = authority
                .membership(tenant_id, &actor.subject_id)
                .is_some_and(|m| m.status == Status::Active && m.epoch > 0 && m.version > 0);
            if !has_active_membership
                || !has_explicit_grant(
                    authority,
                    &actor.subject_id,
                    tenant_id,
                    Action::DataExport,
                    now,
                    ext,
                )
            {
                return Err(PrivacyError::Forbidden);
            }
            Ok(())
        }
        PrivacyScope::GlobalOwner { owner_subject_id } => {
            validate_opaque_id(owner_subject_id)?;
            if actor.subject_id != *owner_subject_id {
                return Err(PrivacyError::Forbidden);
            }
            check_register_usage(
                DataCategory::Profile,
                RegisterUsage::Export,
                scope,
                DataPurpose::OptionalProfile,
            )?;
            Ok(())
        }
    }
}

pub(crate) fn authorize_global_profile_owner(
    state: &PrivacyState,
    ext: &ExternalPrivacyControlState,
    actor: &VerifiedPrivacyActor,
    scope: &PrivacyScope,
    profile: Option<&SyntheticGlobalProfile>,
) -> Result<(), PrivacyError> {
    ensure_authority_open(state, ext, actor, scope)?;
    let PrivacyScope::GlobalOwner { owner_subject_id } = scope else {
        return Err(PrivacyError::WrongRealm);
    };
    check_register_usage(
        DataCategory::Profile,
        RegisterUsage::Read,
        scope,
        DataPurpose::OptionalProfile,
    )?;
    if actor.subject_id != *owner_subject_id {
        return Err(PrivacyError::Forbidden);
    }
    if let Some(p) = profile {
        if p.owner_subject_id != actor.subject_id {
            return Err(PrivacyError::Forbidden);
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn enforce_read_gate(
    state: &PrivacyState,
    ext: &ExternalPrivacyControlState,
    category: DataCategory,
    purpose: DataPurpose,
    actor: &VerifiedPrivacyActor,
    scope: &PrivacyScope,
    target_id: &str,
    now: i64,
) -> Result<(), PrivacyError> {
    ensure_authority_open(state, ext, actor, scope)?;
    validate_opaque_id(target_id)?;
    check_register_usage(category, RegisterUsage::Read, scope, purpose)?;

    for wm in state.watermarks.values().chain(ext.watermarks.iter()) {
        if wm.scope == *scope && wm.target_id == target_id {
            if wm.state != WatermarkState::Confirmed {
                return Err(PrivacyError::QuorumIncomplete);
            }
            if matches!(
                wm.action,
                CorrectionActionKind::Delete
                    | CorrectionActionKind::TenantPurge
                    | CorrectionActionKind::GlobalProfileDelete
            ) {
                return Err(PrivacyError::InvalidState);
            }
        }
    }

    if category == DataCategory::AnswerSubmission {
        if let Some(sub) = state.submissions.get(target_id) {
            let purge_key = format!("{}|{}", sub.tenant_id, sub.owner_subject_id);
            if state.tenant_purged_subjects.contains(&purge_key) {
                return Err(PrivacyError::InvalidState);
            }
            if DataRegister::is_retention_expired(
                DataCategory::AnswerSubmission,
                sub.retention_anchor_at,
                now,
                ext.restore_horizon_ts,
            ) {
                return Err(PrivacyError::Expired);
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        authority::model::{Membership, Project},
        privacy::model::{GlobalProfileState, PrivacyWatermark},
    };

    fn base_ext() -> ExternalPrivacyControlState {
        ExternalPrivacyControlState {
            control_epoch: 1,
            current_restore_generation: 1,
            ..ExternalPrivacyControlState::default()
        }
    }

    fn tenant_actor(subject_id: &str, tenant_id: &str) -> VerifiedPrivacyActor {
        VerifiedPrivacyActor::from_subject_session(
            subject_id,
            "sess.1",
            1,
            1,
            1,
            "TENANT",
            tenant_id,
        )
    }

    fn base_authority() -> AuthorityState {
        let mut auth = AuthorityState::default();
        auth.projects.insert(
            "tenant.a".into(),
            Project {
                id: "tenant.a".into(),
                owner_subject_id: "subj.owner".into(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        auth.memberships.insert(
            "mem.owner".into(),
            Membership {
                id: "mem.owner".into(),
                subject_id: "subj.owner".into(),
                project_id: "tenant.a".into(),
                role: Role::Owner,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        auth.memberships.insert(
            "mem.admin".into(),
            Membership {
                id: "mem.admin".into(),
                subject_id: "subj.admin".into(),
                project_id: "tenant.a".into(),
                role: Role::Admin,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        auth.memberships.insert(
            "mem.member".into(),
            Membership {
                id: "mem.member".into(),
                subject_id: "subj.member".into(),
                project_id: "tenant.a".into(),
                role: Role::Member,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        auth.grants.insert(
            "grant.root".into(),
            CapabilityGrant {
                id: "grant.root".into(),
                subject_id: "subj.owner".into(),
                scope: Scope::Project {
                    project_id: "tenant.a".into(),
                },
                actions: [Action::DataExport, Action::SubmissionPrivacy]
                    .into_iter()
                    .collect(),
                delegable: true,
                issuer_subject_id: "subj.owner".into(),
                parent_grant_id: None,
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 1,
                status: Status::Active,
                expires_at: Some(2_000_000_000),
            },
        );
        auth.grants.insert(
            "grant.child".into(),
            CapabilityGrant {
                id: "grant.child".into(),
                subject_id: "subj.admin".into(),
                scope: Scope::Project {
                    project_id: "tenant.a".into(),
                },
                actions: [Action::SubmissionPrivacy].into_iter().collect(),
                delegable: false,
                issuer_subject_id: "subj.owner".into(),
                parent_grant_id: Some("grant.root".into()),
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 1,
                status: Status::Active,
                expires_at: Some(1_900_000_000),
            },
        );
        auth
    }

    #[test]
    fn scope_resolution_and_tenant_purge_isolation() {
        let actor = tenant_actor("subj.member", "tenant.a");
        assert_eq!(
            resolve_scope(
                PrivacyScopeInput::Tenant {
                    tenant_id: "tenant.a".into()
                },
                &actor
            ),
            Ok(PrivacyScope::Tenant {
                tenant_id: "tenant.a".into()
            })
        );
        assert_eq!(
            resolve_scope(
                PrivacyScopeInput::Tenant {
                    tenant_id: "tenant.b".into()
                },
                &actor
            ),
            Err(PrivacyError::Forbidden)
        );
        assert_eq!(
            resolve_scope(PrivacyScopeInput::GlobalOwner {}, &actor),
            Ok(PrivacyScope::GlobalOwner {
                owner_subject_id: "subj.member".into()
            })
        );

        let global_actor = VerifiedPrivacyActor::from_subject_session(
            "subj.member",
            "sess.g",
            1,
            1,
            1,
            "GLOBAL_OWNER",
            "subj.member",
        );
        assert_eq!(
            resolve_scope(
                PrivacyScopeInput::Tenant {
                    tenant_id: "tenant.a".into()
                },
                &global_actor
            ),
            Err(PrivacyError::WrongRealm)
        );

        let mut state = PrivacyState::default();
        let ext = base_ext();
        state
            .tenant_purged_subjects
            .insert("tenant.a|subj.member".into());
        assert_eq!(
            ensure_authority_open(
                &state,
                &ext,
                &actor,
                &PrivacyScope::Tenant {
                    tenant_id: "tenant.a".into()
                }
            ),
            Err(PrivacyError::Forbidden)
        );
        assert_eq!(
            ensure_authority_open(
                &state,
                &ext,
                &actor,
                &PrivacyScope::GlobalOwner {
                    owner_subject_id: "subj.member".into()
                }
            ),
            Ok(())
        );
    }

    #[test]
    fn explicit_grant_and_export_op_isolation() {
        let auth = base_authority();
        let mut ext = base_ext();
        let state = PrivacyState::default();
        let now = 1_700_000_000;
        let tenant_scope = PrivacyScope::Tenant {
            tenant_id: "tenant.a".into(),
        };

        // Owner with explicit grant -> allowed; Admin without DataExport grant -> denied.
        assert!(has_explicit_grant(
            &auth,
            "subj.owner",
            "tenant.a",
            Action::DataExport,
            now,
            &ext
        ));
        assert!(!has_explicit_grant(
            &auth,
            "subj.admin",
            "tenant.a",
            Action::DataExport,
            now,
            &ext
        ));
        assert!(has_explicit_grant(
            &auth,
            "subj.admin",
            "tenant.a",
            Action::SubmissionPrivacy,
            now,
            &ext
        ));

        let owner = tenant_actor("subj.owner", "tenant.a");
        let admin = tenant_actor("subj.admin", "tenant.a");
        assert_eq!(
            authorize_export_action(&state, &auth, &ext, &owner, &tenant_scope, false, now),
            Ok(())
        );
        assert_eq!(
            authorize_export_action(&state, &auth, &ext, &owner, &tenant_scope, true, now),
            Err(PrivacyError::Forbidden)
        );
        assert_eq!(
            authorize_export_action(&state, &auth, &ext, &admin, &tenant_scope, false, now),
            Err(PrivacyError::Forbidden)
        );

        // External revocation of parent grant kills child delegated grant immediately.
        ext.revoked_grant_ids.insert("grant.root".into());
        assert!(!has_explicit_grant(
            &auth,
            "subj.admin",
            "tenant.a",
            Action::SubmissionPrivacy,
            now,
            &ext
        ));
        assert_eq!(
            authorize_export_action(&state, &auth, &ext, &owner, &tenant_scope, false, now),
            Err(PrivacyError::Forbidden)
        );
    }

    #[test]
    fn submission_global_profile_and_read_gate_enforcement() {
        let auth = base_authority();
        let mut state = PrivacyState::default();
        let mut ext = base_ext();
        let now = 1_700_000_000;
        let tenant_scope = PrivacyScope::Tenant {
            tenant_id: "tenant.a".into(),
        };
        let member = tenant_actor("subj.member", "tenant.a");
        let admin = tenant_actor("subj.admin", "tenant.a");
        let sub = SyntheticSubmission {
            id: "sub.1".into(),
            tenant_id: "tenant.a".into(),
            owner_subject_id: "subj.member".into(),
            version: 1,
            choice_id: "opt.1".into(),
            answer_text: Some("hello".into()),
            state: SubmissionState::Current,
            created_at: now,
            updated_at: now,
            retention_anchor_at: now,
            internal_custody_note: Some("internal".into()),
        };

        assert_eq!(
            authorize_submission_action(
                &state,
                &auth,
                &ext,
                &member,
                &tenant_scope,
                &sub,
                RegisterUsage::Correct,
                now
            ),
            Ok(())
        );
        assert_eq!(
            authorize_submission_action(
                &state,
                &auth,
                &ext,
                &admin,
                &tenant_scope,
                &sub,
                RegisterUsage::Correct,
                now
            ),
            Ok(())
        );

        // Pending external watermark blocks reads immediately.
        ext.watermarks.push(PrivacyWatermark {
            id: "wm.1".into(),
            version: 1,
            scope: tenant_scope.clone(),
            target_kind: "submission".into(),
            target_id: "sub.1".into(),
            action: CorrectionActionKind::Delete,
            target_revision: 2,
            effective_at: now,
            state: WatermarkState::Pending,
            sealed: true,
            required_consumers: Vec::new(),
            manifest_digest: "0".repeat(64),
            created_at: now,
            updated_at: now,
            retention_until: now + 37 * 86_400,
        });
        assert_eq!(
            enforce_read_gate(
                &state,
                &ext,
                DataCategory::AnswerSubmission,
                DataPurpose::SubmissionProcessing,
                &member,
                &tenant_scope,
                "sub.1",
                now
            ),
            Err(PrivacyError::QuorumIncomplete)
        );

        // RestoreLocked denies before anything else.
        state.restore_barrier.status = RestoreBarrierStatus::RestoreLocked;
        assert_eq!(
            enforce_read_gate(
                &state,
                &ext,
                DataCategory::AnswerSubmission,
                DataPurpose::SubmissionProcessing,
                &member,
                &tenant_scope,
                "sub.1",
                now
            ),
            Err(PrivacyError::RestoreLocked)
        );
        state.restore_barrier.status = RestoreBarrierStatus::Normal;

        // Global profile owner gate.
        let prof = SyntheticGlobalProfile {
            profile_id: "prof.1".into(),
            owner_subject_id: "subj.member".into(),
            version: 1,
            display_name: Some("Member".into()),
            bio: None,
            context_ids: Vec::new(),
            state: GlobalProfileState::Published,
            privacy_epoch: 1,
            created_at: now,
            updated_at: now,
        };
        let global_scope = PrivacyScope::GlobalOwner {
            owner_subject_id: "subj.member".into(),
        };
        assert_eq!(
            authorize_global_profile_owner(&state, &ext, &member, &global_scope, Some(&prof)),
            Ok(())
        );
        assert_eq!(
            authorize_global_profile_owner(&state, &ext, &admin, &global_scope, Some(&prof)),
            Err(PrivacyError::Forbidden)
        );
    }
}
