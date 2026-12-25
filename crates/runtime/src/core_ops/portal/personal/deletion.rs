//! Global owner route. The caller locks the aggregate and external privacy
//! journal, persists the deletion barrier before responding, and rolls back on error.
use super::*;
use crate::privacy::{
    authority::{VerifiedPrivacyActor, ensure_authority_open},
    correction,
    model::{
        CorrectionActionKind, CorrectionJobStatus as Status, ExternalPrivacyControlState,
        GlobalProfileState as ProfileState, PrivacyError, PrivacyScope, SyntheticGlobalProfile,
        WatermarkState,
    },
    quorum, store,
};

pub(crate) const DELETE: &str = "CR-15.profile.delete.v1";
pub(crate) const READ: &str = "CR-15.profile.deletion.read.v1";

fn unavailable() -> PortalError {
    PortalError::unavailable("PROFILE_DELETION_UNAVAILABLE")
}
fn privacy_error(e: PrivacyError) -> PortalError {
    match e {
        PrivacyError::VersionConflict => PortalError::version_conflict("EXPECTED_VERSION_MISMATCH"),
        PrivacyError::IdempotencyConflict => {
            PortalError::idempotency_conflict("PROFILE_DELETE_CONFLICT")
        }
        PrivacyError::Unauthenticated | PrivacyError::Forbidden | PrivacyError::WrongRealm => {
            denied()
        }
        PrivacyError::InvalidRequest => PortalError::invalid_request("INVALID_PROFILE_DELETE"),
        _ => unavailable(),
    }
}

/// ROOT supplies an exclusive guard for the configured external journal.
/// Keep it through the MFA commit; a failed commit requires reconciliation,
/// never rolling back a durable external deletion barrier.
pub(crate) trait LockedJournal {
    fn storage_root(&self) -> &std::path::Path;
}

pub(crate) fn dispatch(
    command: &str,
    state: &mut MfaState,
    journal: &mut dyn LockedJournal,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    req: &Value,
    ctx: &PortalContext<'_>,
) -> Result<PortalOutcome, PortalError> {
    if !actor.matches_uow(uow)
        || !uow.matches_binding(clock.binding())
        || actor.ensure_current(clock.value()).is_err()
        || actor.purpose() != SessionPurpose::Standard
        || actor.scope_kind() != SessionScopeKind::GlobalOwner
        || actor.global_owner_id() != Some(actor.subject_id())
        || actor.bootstrap_nomination_id().is_some()
    {
        return Err(denied());
    }
    let epochs = actor.epochs();
    let epoch = |s: String| s.parse::<i64>().map_err(|_| denied());
    let owner = VerifiedPrivacyActor::from_subject_session(
        actor.subject_id(),
        actor.session_id(),
        epoch(epochs.session.to_string())?,
        epoch(epochs.identity.to_string())?,
        epoch(epochs.privacy.to_string())?,
        "GLOBAL_OWNER",
        actor.subject_id(),
    );
    let root = journal.storage_root();
    if !root.is_absolute()
        || root.parent().is_none()
        || root.canonicalize().map_err(|_| unavailable())? != root
    {
        return Err(unavailable());
    }
    let original = store::ExternalControlStore::load_strict(root).map_err(privacy_error)?;
    let mut ext = original.clone();
    let outcome = execute(
        command,
        state,
        &mut ext,
        &owner,
        req,
        clock.value().timestamp(),
        ctx,
    )?;
    if outcome.mutated {
        if command != DELETE
            || original == ext
            || store::ExternalControlStore::load_strict(root).map_err(privacy_error)? != original
        {
            return Err(unavailable());
        }
        store::ExternalControlStore::save(root, &ext).map_err(privacy_error)?;
        if store::ExternalControlStore::load_strict(root).map_err(privacy_error)? != ext {
            return Err(unavailable());
        }
    }
    Ok(outcome)
}

pub(super) fn operation<'a>(state: &'a MfaState, subject: &str, profile: &str) -> Option<&'a str> {
    state
        .privacy
        .correction_jobs
        .values()
        .find(|j| {
            j.owner_subject_id == subject
                && j.scope.global_owner_id() == Some(subject)
                && j.target_id == profile
                && j.action == CorrectionActionKind::GlobalProfileDelete
        })
        .map(|j| j.correction_id.as_str())
}

pub(super) fn execute(
    command: &str,
    state: &mut MfaState,
    ext: &mut ExternalPrivacyControlState,
    owner: &VerifiedPrivacyActor,
    req: &Value,
    now: i64,
    ctx: &PortalContext<'_>,
) -> Result<PortalOutcome, PortalError> {
    let correlation = ctx.correlation_id;
    let subject = &owner.subject_id;
    if ctx.subject_id != subject
        || ctx.session_id != owner.session_id
        || ctx.session_purpose != "STANDARD"
        || ctx.session_expires_at_secs <= now
    {
        return Err(denied());
    }
    let scope = PrivacyScope::GlobalOwner {
        owner_subject_id: subject.clone(),
    };
    if req["scope"] != json!({"kind":"GLOBAL_OWNER"})
        || owner.session_scope_kind != "GLOBAL_OWNER"
        || owner.session_scope_id != *subject
    {
        return Err(denied());
    }
    if ext.control_epoch == 0
        || ext.current_restore_generation == 0
        || ext.current_restore_generation != state.privacy.restore_barrier.restore_generation
    {
        return Err(unavailable());
    }
    ensure_authority_open(&state.privacy, ext, owner, &scope).map_err(privacy_error)?;
    let invalid = || PortalError::invalid_request("INVALID_PROFILE_DELETION_REQUEST");
    let request_id = req["request_id"]
        .as_str()
        .filter(|v| is_valid_opaque_id(v))
        .ok_or_else(invalid)?;
    let input = &req["input"];
    if command == READ {
        let id = input["operation_id"]
            .as_str()
            .filter(|v| is_valid_opaque_id(v))
            .ok_or_else(invalid)?;
        if *req != json!({"request_id":request_id,"scope":req["scope"],"input":{"operation_id":id}})
        {
            return Err(invalid());
        }
        let job = state
            .privacy
            .correction_jobs
            .get(id)
            .filter(|j| {
                j.correction_id == id
                    && j.owner_subject_id == *subject
                    && j.scope == scope
                    && j.action == CorrectionActionKind::GlobalProfileDelete
            })
            .ok_or_else(denied)?;
        let profile = state
            .privacy
            .global_profiles
            .get(&job.target_id)
            .filter(|p| {
                p.owner_subject_id == *subject
                    && p.profile_id == job.target_id
                    && matches!(
                        p.state,
                        ProfileState::DeletionPending | ProfileState::Deleted
                    )
            })
            .ok_or_else(unavailable)?;
        let wm = state
            .privacy
            .watermarks
            .get(&job.watermark_id)
            .filter(|w| {
                w.sealed
                    && w.scope == scope
                    && w.target_id == job.target_id
                    && w.action == job.action
                    && w.target_revision == profile.version
                    && w.state != WatermarkState::Failed
            })
            .ok_or_else(unavailable)?;
        // The quorum helper can also operate on a restored local copy alone.
        // Owner-facing status requires the independent barrier as well.
        let mut external = ext.watermarks.iter().filter(|w| w.id == job.watermark_id);
        let marker = state
            .privacy
            .tombstones
            .values()
            .find(|t| t.scope == scope && t.watermark_id == wm.id)
            .ok_or_else(unavailable)?;
        if wm.id != job.watermark_id
            || wm.target_kind != job.target_kind
            || external.next() != Some(wm)
            || external.next().is_some()
            || !ext.tombstones.contains(marker)
        {
            return Err(unavailable());
        }
        if state
            .portal
            .profiles
            .get(subject)
            .is_some_and(|p| p.profile_id == profile.profile_id && !p.deleted)
        {
            return Err(unavailable());
        }
        let (status, completed) = match job.status {
            Status::Accepted => ("PENDING", None),
            Status::Applying => ("RUNNING", None),
            Status::Confirmed
                if profile.state == ProfileState::Deleted
                    && wm.state == WatermarkState::Confirmed
                    && job.remaining_consumers.is_empty()
                    && wm.required_consumers.iter().all(|member| {
                        state.privacy.acks.iter().any(|ack| {
                            ack.watermark_id == wm.id
                                && ack.lane == member.lane
                                && ext.external_acks.contains(ack)
                        })
                    })
                    && quorum::evaluate_quorum(&state.privacy, ext, &wm.id, true)
                        .map_err(privacy_error)?["confirmed"]
                        == true =>
            {
                ("COMPLETED", Some(store::format_rfc3339_utc(wm.updated_at)))
            }
            _ => return Err(unavailable()),
        };
        return Ok(PortalOutcome::read_only(wrap_ok(
            request_id,
            json!({"operation_id":id,"state":status,"completed_at":completed,"visibility_denied":true}),
            correlation,
        )));
    }
    if command != DELETE
        || input["confirmation"] != "DELETE_PROFILE"
        || req.as_object().is_none_or(|o| o.len() != 5)
        || input.as_object().is_none_or(|obj| {
            obj.iter().any(|(k, v)| {
                !matches!(
                    k.as_str(),
                    "confirmation" | "reason_code" | "confirmation_ref"
                ) || !v.as_str().is_some_and(is_valid_opaque_id)
            })
        })
    {
        return Err(invalid());
    }
    let key = req["idempotency_key"]
        .as_str()
        .filter(|k| is_valid_opaque_id(k))
        .ok_or_else(invalid)?;
    let version = req["expected_version"]
        .as_u64()
        .filter(|v| *v > 0)
        .ok_or_else(invalid)?;
    let row = state
        .portal
        .profiles
        .get(subject)
        .filter(|p| p.subject_id == *subject)
        .ok_or_else(denied)?;
    let id = row.profile_id.clone();
    if input.get("confirmation_ref").is_some_and(|v| v != &id) {
        return Err(invalid());
    }
    if !row.deleted
        && ext.watermarks.iter().any(|w| {
            w.scope == scope
                && w.target_id == id
                && w.action == CorrectionActionKind::GlobalProfileDelete
        })
    {
        return Err(unavailable());
    }
    if !row.deleted && row.version != version {
        return Err(PortalError::version_conflict("EXPECTED_VERSION_MISMATCH"));
    }
    if state.privacy.global_profiles.values().any(|p| {
        p.owner_subject_id == *subject && p.profile_id != id && p.state != ProfileState::Deleted
    }) {
        return Err(unavailable());
    }
    if let Some(existing) = state.privacy.global_profiles.get(&id) {
        if existing.owner_subject_id != *subject
            || existing.version != row.version
            || existing.profile_id != id
        {
            return Err(unavailable());
        }
    } else {
        if row.deleted {
            return Err(unavailable());
        }
        // Bridge the authoritative portal identity/version without copying personal fields.
        state.privacy.global_profiles.insert(
            id.clone(),
            SyntheticGlobalProfile {
                profile_id: id.clone(),
                owner_subject_id: subject.clone(),
                version: row.version,
                display_name: None,
                bio: None,
                context_ids: vec![],
                state: if row.visibility == model::ProfileVisibility::Private {
                    ProfileState::Private
                } else {
                    ProfileState::Published
                },
                privacy_epoch: store::scope_epoch(&state.privacy, &scope),
                created_at: row.created_at_secs,
                updated_at: row.updated_at_secs,
            },
        );
    }
    let result =
        correction::delete_global_profile(&mut state.privacy, ext, owner, version, key, now)
            .map_err(privacy_error)?;
    let op = result["correction_id"].as_str().ok_or_else(unavailable)?;
    if result["profile_id"] != id || operation(state, subject, &id) != Some(op) {
        return Err(unavailable());
    }
    let profile = state
        .privacy
        .global_profiles
        .get(&id)
        .ok_or_else(unavailable)?;
    let reply = wrap_ok(
        request_id,
        json!({"profile_id":id,"version":profile.version,"state":"DELETION_PENDING","fields":{},
 "profile_state":"DISABLED","operation_id":op,"privacy_epoch":profile.privacy_epoch}),
        correlation,
    );

    if row.deleted {
        let status = json!({"request_id":request_id,"scope":{"kind":"GLOBAL_OWNER"},"input":{"operation_id":op}});
        execute(READ, state, ext, owner, &status, now, ctx)?;
        return Ok(PortalOutcome::read_only(reply));
    }
    let row = state.portal.profiles.get_mut(subject).ok_or_else(denied)?;
    row.deleted = true;
    row.deleted_at_secs = Some(now);
    row.updated_at_secs = now;
    row.generation = row.generation.checked_add(1).ok_or_else(unavailable)?;
    row.version = profile.version;
    row.visibility = model::ProfileVisibility::Private;
    row.opt_in = false;
    row.display_name = None;
    row.bio = None;
    row.preferred_badge = None;
    row.published_fields.clear();
    let version = row.version;
    let tenant = row.tenant_id.clone();
    let mut releases = Vec::new();
    // Only quarantine current reservations in this profile's context. Never release another owner's handle.
    for h in state.portal.handles.values_mut().filter(|h| {
        h.owner_subject_id.as_ref() == Some(subject)
            && h.tenant_id.as_ref() == Some(&row.tenant_id)
            && h.state == HandleState::Claimed
    }) {
        h.state = HandleState::Quarantined;
        h.owner_subject_id = None;
        h.updated_at_secs = now;
        h.version = h.version.checked_add(1).ok_or_else(unavailable)?;
        releases.push((h.reservation_id.clone(), h.version));
    }
    for (reservation, revision) in releases {
        record_commit_receipt(
            &mut state.portal,
            "CR-16.handle.release.v1",
            ctx,
            &tenant,
            &reservation,
            revision,
        );
    }
    record_commit_receipt(&mut state.portal, DELETE, ctx, &tenant, &id, version);
    state.portal.profile_delete_watermark = state
        .portal
        .profile_delete_watermark
        .checked_add(1)
        .ok_or_else(unavailable)?;
    state.portal.bump_version();
    Ok(PortalOutcome::mutated(reply))
}
