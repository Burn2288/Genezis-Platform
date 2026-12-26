//! Pilot owner deletion. The external barrier survives an ambiguous DB commit.
use crate::{
    core_ops::portal::*,
    identity::{
        session::{SessionPurpose, SessionScopeKind},
        store::IdentityUnitOfWork,
    },
    mfa::{MfaState, shared::VerifiedActor, store as mfa},
};
use std::{
    fs::{self, OpenOptions},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::PathBuf,
};
fn denied() -> PortalError {
    PortalError::forbidden("PROFILE_OWNER_REQUIRED")
}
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

fn reconcile() -> PortalError {
    PortalError::unavailable("PROFILE_DELETION_RECONCILIATION_REQUIRED")
}

// Lock the directory because DEV-22 replaces the JSON inode on each save.
// All external writers must participate in this same advisory lock.
struct LockedJournal {
    root: PathBuf,
    identity: (u64, u64),
    dir: rustix::fd::OwnedFd,
    pending: PathBuf,
}
impl LockedJournal {
    fn acquire(root: PathBuf) -> Result<Self, PortalError> {
        let identity = store::check_pilot_storage(&root).map_err(privacy_error)?;
        let path = root.join("control");
        use rustix::fs::{Mode, OFlags};
        let name = std::ffi::CString::new(path.as_os_str().as_encoded_bytes())
            .map_err(|_| unavailable())?;
        let dir = rustix::fs::open(
            name.as_c_str(),
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| unavailable())?;
        rustix::fs::flock(&dir, rustix::fs::FlockOperation::NonBlockingLockExclusive)
            .map_err(|_| unavailable())?;
        let this = Self {
            root,
            identity,
            dir,
            pending: path.join(".profile-deletion.pending"),
        };
        this.check()?;
        match fs::symlink_metadata(&this.pending) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(this),
            _ => Err(reconcile()),
        }
    }
    fn check(&self) -> Result<(), PortalError> {
        let m = rustix::fs::fstat(&self.dir).map_err(|_| unavailable())?;
        let n = fs::symlink_metadata(self.root.join("control")).map_err(|_| unavailable())?;
        if store::check_pilot_storage(&self.root).map_err(privacy_error)? != self.identity
            || (m.st_dev, m.st_ino) != (n.dev(), n.ino())
        {
            return Err(unavailable());
        }
        Ok(())
    }
    fn load(&self) -> Result<ExternalPrivacyControlState, PortalError> {
        self.check()?;
        store::ExternalControlStore::load_strict(&self.root).map_err(privacy_error)
    }
    fn publish(
        &self,
        old: &ExternalPrivacyControlState,
        new: &ExternalPrivacyControlState,
    ) -> Result<(), PortalError> {
        if old == new || &self.load()? != old {
            return Err(unavailable());
        }
        let marker = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&self.pending)
            .map_err(|_| reconcile())?;
        marker
            .sync_all()
            .and_then(|_| rustix::fs::fsync(&self.dir).map_err(|_| std::io::Error::other("sync")))
            .map_err(|_| reconcile())?;
        store::ExternalControlStore::save(&self.root, new).map_err(|_| reconcile())?;
        rustix::fs::fsync(&self.dir)
            .map_err(|_| std::io::Error::other("sync"))
            .map_err(|_| reconcile())?;
        if &self.load().map_err(|_| reconcile())? != new {
            return Err(reconcile());
        }
        Ok(())
    }
    fn finish(self) -> Result<(), PortalError> {
        self.check().map_err(|_| reconcile())?;
        fs::remove_file(&self.pending)
            .and_then(|_| rustix::fs::fsync(&self.dir).map_err(|_| std::io::Error::other("sync")))
            .map_err(|_| reconcile())
    }
}

pub(crate) async fn run(
    mut uow: IdentityUnitOfWork,
    actor: &VerifiedActor,
    environment: &str,
    command: &str,
    body: &[u8],
    correlation: &str,
) -> Result<Value, PortalError> {
    if environment != "pilot" || !matches!(command, DELETE | READ) {
        return Err(denied());
    }
    let invalid = || PortalError::invalid_request("INVALID_PROFILE_DELETION_REQUEST");
    if body.len() > 16384 {
        return Err(invalid());
    }
    let req: Value = serde_json::from_slice(body).map_err(|_| invalid())?;
    let mut locked = mfa::lock_op(&mut uow).await.map_err(|_| unavailable())?;
    let journal = LockedJournal::acquire(store::pilot_storage_root().map_err(privacy_error)?)?;
    let clock = uow.db_utc().await.map_err(|_| unavailable())?;
    if !actor.matches_uow(&uow)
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
    let now = clock.value().timestamp();
    let ctx = PortalContext {
        subject_id: actor.subject_id(),
        session_id: actor.session_id(),
        session_purpose: "STANDARD",
        session_expires_at_secs: actor.not_after().timestamp(),
        audience_bot_id: actor.audience(),
        locale: "ru",
        correlation_id: correlation,
        now_secs: now,
        idempotency_key: req["idempotency_key"].as_str(),
        expected_version: req["expected_version"].as_u64(),
        security_references: None,
    };
    let old = journal.load()?;
    let mut ext = old.clone();
    let out = execute(
        command,
        &mut locked.state,
        &mut ext,
        &owner,
        &req,
        now,
        &ctx,
    )?;
    if out.mutated {
        if command != DELETE {
            return Err(unavailable());
        }
        let (completion, _) = mfa::write_op(
            &mut uow,
            locked,
            DELETE,
            store::fresh_id("delete").map_err(privacy_error)?,
            actor.session_id(),
        )
        .await
        .map_err(|_| unavailable())?;
        if let Err(e) = journal.publish(&old, &ext) {
            let _ = uow.rollback().await;
            return Err(e);
        }
        uow.commit_mfa(completion).await.map_err(|_| reconcile())?;
        journal.finish()?;
    } else {
        if old != ext || journal.load()? != old {
            return Err(unavailable());
        }
        uow.rollback().await.map_err(|_| unavailable())?;
    }
    Ok(out.envelope)
}

pub(crate) fn operation<'a>(state: &'a MfaState, subject: &str, profile: &str) -> Option<&'a str> {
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

fn execute(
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

#[test]
fn pilot_deletion_journal_fence() {
    use std::os::unix::fs::DirBuilderExt;
    struct Fixture(PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let path = std::env::temp_dir().join(store::fresh_id("journal").unwrap());
    fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
    let fixture = Fixture(path);
    let lock = || LockedJournal::acquire(fixture.0.clone());
    assert!(lock().is_err());
    store::ExternalControlStore::load_or_init(&fixture.0, 1).unwrap();
    let guard = lock().unwrap();
    let old = guard.load().unwrap();
    let mut ext = old.clone();
    let mut state = MfaState::default();
    correction::ensure_store_registry_initialized(&mut state.privacy, 100);
    state.portal.profiles.insert(
        "owner".into(),
        ProfileRecord {
            profile_id: "profile".into(),
            subject_id: "owner".into(),
            tenant_id: "club".into(),
            version: 1,
            generation: 1,
            opt_in: true,
            ..Default::default()
        },
    );
    let actor = VerifiedPrivacyActor::from_subject_session(
        "owner",
        "session",
        1,
        1,
        1,
        "GLOBAL_OWNER",
        "owner",
    );
    let ctx = PortalContext {
        subject_id: "owner",
        session_id: "session",
        session_purpose: "STANDARD",
        session_expires_at_secs: 500,
        audience_bot_id: "bot",
        locale: "ru",
        correlation_id: "corr",
        now_secs: 100,
        idempotency_key: Some("key"),
        expected_version: Some(1),
        security_references: None,
    };
    let req = json!({"request_id":"d","scope":{"kind":"GLOBAL_OWNER"},"input":{"confirmation":"DELETE_PROFILE","confirmation_ref":"profile"},"idempotency_key":"key","expected_version":1});
    let out = execute(DELETE, &mut state, &mut ext, &actor, &req, 100, &ctx).unwrap();
    assert_eq!(out.envelope["result"]["state"], "DELETION_PENDING");
    assert!(lock().is_err());
    guard.publish(&old, &ext).unwrap();
    assert!(lock().is_err());
    let read = json!({"request_id":"r","scope":{"kind":"GLOBAL_OWNER"},"input":{"operation_id":out.envelope["result"]["operation_id"]}});
    assert_eq!(
        execute(READ, &mut state, &mut ext, &actor, &read, 101, &ctx)
            .unwrap()
            .envelope["result"]["state"],
        "RUNNING"
    );
    guard.finish().unwrap();
    let next = lock().unwrap();
    assert_eq!(next.load().unwrap(), ext);
    let mut changed = ext.clone();
    changed.control_epoch += 1;
    next.publish(&ext, &changed).unwrap();
    drop(next); // simulate an unknown DB commit outcome
    assert!(lock().is_err());
}
