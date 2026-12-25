//! Profile surface for tenant exports. The caller owns the authenticated
//! same-origin transaction, CSRF admission and the private storage root.
use crate::{
    identity::{
        session::{SessionPurpose, SessionScopeKind},
        store::{DbUtc, IdentityUnitOfWork},
    },
    mfa::{MfaState, shared::VerifiedActor},
    privacy::{
        authority::{self, VerifiedPrivacyActor},
        export_build, export_delivery,
        model::{DownloadReceiptState, PrivacyError as Error, PrivacyScope, PrivacyScopeInput},
        store::{self, ExternalControlStore},
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Available only from the isolated DEV-22 app. Do not infer a directory from
/// HTTP, restore snapshots, or the demo's automatic temporary fallback.
pub(crate) struct IsolatedRoot(PathBuf);

impl IsolatedRoot {
    #[cfg(all(feature = "dev07-isolated-harness", debug_assertions))]
    pub(crate) fn configured(app: &crate::privacy::demo::DemoApp) -> Result<Self, Error> {
        let path =
            std::env::var("DEV22_PRIVACY_STORAGE_ROOT").map_err(|_| Error::StorageUnavailable)?;
        if app.storage_root() != Path::new(&path) {
            return Err(Error::StorageUnavailable);
        }
        ExternalControlStore::load_strict(app.storage_root())?;
        Self::checked(app.storage_root())
    }

    fn checked(path: &Path) -> Result<Self, Error> {
        use std::os::unix::fs::PermissionsExt;
        if !path.is_absolute()
            || path.parent().is_none()
            || path.canonicalize().map_err(|_| Error::StorageUnavailable)? != path
            || path
                .metadata()
                .map_err(|_| Error::StorageUnavailable)?
                .permissions()
                .mode()
                & 0o077
                != 0
        {
            return Err(Error::StorageUnavailable);
        }
        Ok(Self(path.to_owned()))
    }

    fn path(&self) -> Result<&Path, Error> {
        Self::checked(&self.0)?;
        Ok(&self.0)
    }
}

const REQUEST: &str = "CR-13.export.request.v1";
const READ: &str = "CR-13.export.read.v1";
const ISSUE: &str = "CR-13.export.download.issue.v1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire<T> {
    request_id: String,
    scope: PrivacyScopeInput,
    input: T,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mutation<T> {
    request_id: String,
    scope: PrivacyScopeInput,
    input: T,
    idempotency_key: String,
    expected_version: u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Period {
    from: String,
    to: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Job {
    export_id: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Download {
    download_receipt_id: String,
}

fn period(p: Period) -> Result<(i64, i64), Error> {
    if !p.from.ends_with('Z') || !p.to.ends_with('Z') {
        return Err(Error::InvalidRequest);
    }
    let from = store::parse_rfc3339_utc(&p.from)?;
    let to = store::parse_rfc3339_utc(&p.to)?;
    if from > to {
        return Err(Error::InvalidRequest);
    }
    Ok((from, to))
}

fn current(
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> Result<VerifiedPrivacyActor, Error> {
    if !actor.matches_uow(uow)
        || !uow.matches_binding(clock.binding())
        || actor.purpose() != SessionPurpose::Standard
        || actor.scope_kind() != SessionScopeKind::Tenant
        || actor.bootstrap_nomination_id().is_some()
        || actor.ensure_current(clock.value()).is_err()
    {
        return Err(Error::Forbidden);
    }
    let epochs = actor.epochs();
    let epoch = |s: String| s.parse::<i64>().map_err(|_| Error::Unauthenticated);
    Ok(VerifiedPrivacyActor::from_subject_session(
        actor.subject_id(),
        actor.session_id(),
        epoch(epochs.session.to_string())?,
        epoch(epochs.identity.to_string())?,
        epoch(epochs.privacy.to_string())?,
        "TENANT",
        actor.tenant_id().ok_or(Error::Forbidden)?,
    ))
}

fn scoped(actor: &VerifiedPrivacyActor, scope: &PrivacyScopeInput) -> Result<PrivacyScope, Error> {
    if !matches!(scope, PrivacyScopeInput::Tenant { .. }) {
        return Err(Error::Forbidden);
    }
    authority::resolve_scope(scope.clone(), actor)
}

fn own_job(
    state: &MfaState,
    actor: &VerifiedPrivacyActor,
    scope: &PrivacyScope,
    id: &str,
) -> Result<(), Error> {
    store::validate_opaque_id(id)?;
    state
        .privacy
        .export_jobs
        .get(id)
        .filter(|job| job.id == id && &job.scope == scope && job.subject_id == actor.subject_id)
        .map(|_| ())
        .ok_or(Error::NotFound)
}

/// Execute under the current locked MFA state. Persist mutations before replying.
/// A request only queues work. No artifact is built in this HTTP transaction.
pub(crate) fn execute(
    state: &mut MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    storage: &IsolatedRoot,
    command: &str,
    body: &Value,
    correlation: &str,
) -> Result<Value, Error> {
    let user = current(actor, uow, clock)?;
    dispatch(
        state,
        &user,
        storage,
        command,
        body,
        correlation,
        clock.value().timestamp(),
        actor.not_after().timestamp(),
    )
}

fn dispatch(
    state: &mut MfaState,
    user: &VerifiedPrivacyActor,
    storage: &IsolatedRoot,
    command: &str,
    body: &Value,
    correlation: &str,
    now: i64,
    session_end: i64,
) -> Result<Value, Error> {
    let ext = ExternalControlStore::load_strict(storage.path()?)?;
    let invalid = |_| Error::InvalidRequest;
    let (request_id, result) = match command {
        REQUEST => {
            let req: Mutation<Period> = serde_json::from_value(body.clone()).map_err(invalid)?;
            store::validate_opaque_id(&req.request_id)?;
            scoped(user, &req.scope)?;
            let (from, to) = period(req.input)?;
            (
                req.request_id,
                export_build::request_export(
                    &mut state.privacy,
                    &state.authority,
                    &ext,
                    user,
                    req.scope,
                    from,
                    to,
                    req.expected_version,
                    &req.idempotency_key,
                    false,
                    now,
                )?,
            )
        }
        READ => {
            let req: Wire<Job> = serde_json::from_value(body.clone()).map_err(invalid)?;
            store::validate_opaque_id(&req.request_id)?;
            let scope = scoped(user, &req.scope)?;
            authority::authorize_export_action(
                &state.privacy,
                &state.authority,
                &ext,
                user,
                &scope,
                false,
                now,
            )?;
            own_job(state, user, &scope, &req.input.export_id)?;
            (
                req.request_id,
                export_delivery::read_export_status(
                    &state.privacy,
                    &state.authority,
                    &ext,
                    user,
                    req.scope,
                    &req.input.export_id,
                    now,
                )?,
            )
        }
        ISSUE => {
            let req: Mutation<Job> = serde_json::from_value(body.clone()).map_err(invalid)?;
            store::validate_opaque_id(&req.request_id)?;
            let scope = scoped(user, &req.scope)?;
            authority::authorize_export_action(
                &state.privacy,
                &state.authority,
                &ext,
                user,
                &scope,
                false,
                now,
            )?;
            let id = &req.input.export_id;
            own_job(state, user, &scope, id)?;
            let status = export_delivery::read_export_status(
                &state.privacy,
                &state.authority,
                &ext,
                user,
                req.scope.clone(),
                id,
                now,
            )?;
            if status["download_available"] != true || status["state"] != "READY" {
                return Err(Error::InvalidState);
            }
            let mut result = export_delivery::issue_download_receipt(
                &mut state.privacy,
                &state.authority,
                &ext,
                user,
                req.scope,
                id,
                req.expected_version,
                &req.idempotency_key,
                false,
                now,
            )?;
            // Also validate cached receipts on idempotent replay.
            let key = result["download_receipt_id"]
                .as_str()
                .ok_or(Error::InvalidState)?;
            let receipt = state
                .privacy
                .export_receipts
                .get_mut(key)
                .filter(|r| {
                    r.scope == scope
                        && r.subject_id == user.subject_id
                        && r.session_id == user.session_id
                        && r.session_epoch == user.session_epoch
                        && r.identity_epoch == user.identity_epoch
                        && r.export_job_id == *id
                        && r.export_job_version == req.expected_version
                        && r.state == DownloadReceiptState::Issued
                })
                .ok_or(Error::InvalidState)?;
            receipt.expires_at = receipt.expires_at.min(session_end);
            if receipt.expires_at <= now {
                return Err(Error::Expired);
            }
            result["expires_at"] = json!(store::format_rfc3339_utc(receipt.expires_at));
            (req.request_id, result)
        }
        _ => return Err(Error::InvalidRequest),
    };
    Ok(json!({"request_id":request_id,"correlation_id":correlation,"result":result}))
}

/// Called only by the local worker after the queue transaction commits.
/// Re-read the same tenant job under a fresh MFA lock and DB clock. No HTTP
/// command may invoke this as a side effect of status polling.
pub(crate) fn materialize(
    state: &mut MfaState,
    storage: &IsolatedRoot,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    export_id: &str,
) -> Result<Value, Error> {
    let user = current(actor, uow, clock)?;
    build(state, storage, &user, export_id, clock.value().timestamp())
}

fn build(
    state: &mut MfaState,
    storage: &IsolatedRoot,
    user: &VerifiedPrivacyActor,
    export_id: &str,
    now: i64,
) -> Result<Value, Error> {
    let scope = PrivacyScope::Tenant {
        tenant_id: user.session_scope_id.clone(),
    };
    own_job(state, user, &scope, export_id)?;
    let root = storage.path()?;
    let ext = ExternalControlStore::load_strict(root)?;
    authority::authorize_export_action(
        &state.privacy,
        &state.authority,
        &ext,
        user,
        &scope,
        false,
        now,
    )?;
    export_build::materialize_export_job(
        &mut state.privacy,
        &state.authority,
        &ext,
        root,
        export_id,
        now,
    )
}

/// Only for POST /v2/exports/download. Commit the consumed gate before streaming.
pub(crate) fn redeem(
    state: &mut MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    storage: &IsolatedRoot,
    body: &Value,
) -> Result<export_delivery::ExportDownloadResponse, Error> {
    let user = current(actor, uow, clock)?;
    download(state, &user, storage, body, clock.value().timestamp())
}

fn download(
    state: &mut MfaState,
    user: &VerifiedPrivacyActor,
    storage: &IsolatedRoot,
    body: &Value,
    now: i64,
) -> Result<export_delivery::ExportDownloadResponse, Error> {
    let root = storage.path()?;
    let req: Download = serde_json::from_value(body.clone()).map_err(|_| Error::InvalidRequest)?;
    let ext = ExternalControlStore::load_strict(root)?;
    let scope = PrivacyScope::Tenant {
        tenant_id: user.session_scope_id.clone(),
    };
    let receipt = state
        .privacy
        .export_receipts
        .get(&req.download_receipt_id)
        .filter(|r| {
            r.scope == scope && r.session_id == user.session_id && r.subject_id == user.subject_id
        })
        .ok_or(Error::NotFound)?;
    own_job(state, user, &scope, &receipt.export_job_id)?;
    export_delivery::redeem_download(
        &mut state.privacy,
        &state.authority,
        &ext,
        root,
        user,
        &req.download_receipt_id,
        now,
    )
}

#[test]
fn profile_export_scope_and_wire() {
    let actor =
        VerifiedPrivacyActor::from_subject_session("owner", "session", 1, 1, 1, "TENANT", "club");
    let wire = json!({"request_id":"req","scope":{"kind":"TENANT","tenant_id":"club"},
        "input":{"from":"2026-01-01T00:00:00Z","to":"2026-01-02T00:00:00Z"},"expected_version":1,"idempotency_key":"key"});
    let req: Mutation<Period> = serde_json::from_value(wire).unwrap();
    assert!(scoped(&actor, &req.scope).is_ok());
    assert!(
        scoped(
            &actor,
            &PrivacyScopeInput::Tenant {
                tenant_id: "foreign".into()
            }
        )
        .is_err()
    );
    assert!(scoped(&actor, &PrivacyScopeInput::GlobalOwner {}).is_err());
    assert!(
        period(Period {
            from: req.input.to.clone(),
            to: req.input.from.clone()
        })
        .is_err()
    );
    assert!(period(req.input).is_ok());
    assert!(
        serde_json::from_value::<Download>(json!({"download_receipt_id":"x","url":"external"}))
            .is_err()
    );
    assert!(serde_json::from_value::<Wire<Job>>(json!({"request_id":"read","scope":{"kind":"TENANT","tenant_id":"club"},"input":{"export_id":"job"},"expected_version":1})).is_err());
}

#[test]
fn isolated_profile_export_roundtrip() {
    use crate::authority::model::{
        Action, CapabilityGrant, Membership, Project, ProjectStatus, Role, Scope, Status,
    };
    use std::os::unix::fs::DirBuilderExt;
    // Never read the process's configured data in a test.
    struct Fixture(PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let path = std::env::temp_dir().join(store::fresh_id("profile-export").unwrap());
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&path)
        .unwrap();
    let dir = Fixture(path);
    assert!(IsolatedRoot::checked(Path::new(".")).is_err());
    ExternalControlStore::load_or_init(&dir.0, 1).unwrap();
    let root = IsolatedRoot::checked(&dir.0).unwrap();
    let mut state = MfaState::default();
    let user =
        VerifiedPrivacyActor::from_subject_session("owner", "session", 1, 1, 1, "TENANT", "club");
    let now = 1_780_000_000;
    let scope = json!({"kind":"TENANT","tenant_id":"club"});
    let req = json!({"request_id":"req","scope":scope,"input":{"from":"2026-01-01T00:00:00Z","to":"2026-01-02T00:00:00Z"},"expected_version":1,"idempotency_key":"request-key"});
    let run = |state: &mut MfaState, cmd: &str, body: &Value| {
        dispatch(state, &user, &root, cmd, body, "corr", now, now + 600)
    };
    assert!(run(&mut state, REQUEST, &req).is_err());
    let auth = &mut state.authority;
    auth.projects.insert(
        "club".into(),
        Project {
            id: "club".into(),
            owner_subject_id: "owner".into(),
            ownership_epoch: 1,
            version: 1,
            status: ProjectStatus::Active,
        },
    );
    auth.memberships.insert(
        "member".into(),
        Membership {
            id: "member".into(),
            subject_id: "owner".into(),
            project_id: "club".into(),
            role: Role::Owner,
            epoch: 1,
            version: 1,
            status: Status::Active,
        },
    );
    auth.grants.insert(
        "grant".into(),
        CapabilityGrant {
            id: "grant".into(),
            subject_id: "owner".into(),
            scope: Scope::Project {
                project_id: "club".into(),
            },
            actions: [Action::DataExport].into_iter().collect(),
            delegable: true,
            issuer_subject_id: "owner".into(),
            parent_grant_id: None,
            issuer_epoch: 1,
            subject_epoch: 1,
            ownership_epoch: 1,
            version: 1,
            status: Status::Active,
            expires_at: Some(now + 600),
        },
    );
    let queued = run(&mut state, REQUEST, &req).unwrap();
    assert_eq!(queued, run(&mut state, REQUEST, &req).unwrap());
    let id = queued["result"]["export_id"].as_str().unwrap();
    let read = json!({"request_id":"read","scope":scope,"input":{"export_id":id}});
    assert_eq!(
        run(&mut state, READ, &read).unwrap()["result"]["state"],
        "QUEUED"
    );
    let issue = json!({"request_id":"issue","scope":scope,"input":{"export_id":id},"expected_version":2,"idempotency_key":"issue-key"});
    assert!(run(&mut state, ISSUE, &issue).is_err());
    build(&mut state, &root, &user, id, now).unwrap();
    assert_eq!(
        run(&mut state, READ, &read).unwrap()["result"]["download_available"],
        true
    );
    let issued = run(&mut state, ISSUE, &issue).unwrap();
    let body = json!({"download_receipt_id":issued["result"]["download_receipt_id"]});
    let zip = download(&mut state, &user, &root, &body, now).unwrap();
    assert_eq!(zip.content_type, "application/zip");
    assert!(export_build::extract_stored_zip_entry(&zip.zip_bytes, "manifest.json").is_ok());
    assert!(download(&mut state, &user, &root, &body, now).is_err());
}
