//! Profile exports. The caller authenticates the cookie and verifies origin/CSRF.
//! Each operation owns its transaction and resolves the private DEV-22 root.
use crate::{
    identity::{
        session::{SessionPurpose, SessionScopeKind},
        store::{DbUtc, IdentityUnitOfWork},
    },
    mfa::{MfaState, shared::VerifiedActor},
    privacy::{
        authority::{self, VerifiedPrivacyActor},
        export_build, export_delivery,
        model::{DownloadReceiptState, ExportJobState, PrivacyError as Error, PrivacyScope, PrivacyScopeInput},
        store::{self, ExternalControlStore},
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

struct PilotRoot {
    path: PathBuf,
    identity: (u64, u64),
}

impl PilotRoot {
    fn configured() -> Result<Self, Error> {
        Self::checked(&store::pilot_storage_root()?)
    }

    fn checked(path: &Path) -> Result<Self, Error> {
        let identity = store::check_pilot_storage(path)?;
        Ok(Self {
            path: path.to_owned(),
            identity,
        })
    }

    fn path(&self) -> Result<&Path, Error> {
        if store::check_pilot_storage(&self.path)? != self.identity {
            return Err(Error::StorageUnavailable);
        }
        Ok(&self.path)
    }
}

pub(crate) const REQUEST: &str = "CR-13.export.request.v1";
pub(crate) const READ: &str = "CR-13.export.read.v1";
pub(crate) const ISSUE: &str = "CR-13.export.download.issue.v1";
pub(crate) const DOWNLOAD: &str = export_delivery::EXPORT_DOWNLOAD_REDEEM_PATH;

pub(crate) enum VisibilityFailure {
    Current,
    Storage,
    Authority(Error),
}

// Selector only. READ, ISSUE and redemption still verify the current session.
pub(crate) fn recent(
    state: &MfaState, tenant: &str, subject: &str, now: i64,
) -> Option<Value> {
    let scope = PrivacyScope::Tenant { tenant_id: tenant.to_owned() };
    let (_, job) = state.privacy.export_jobs.iter()
        .filter(|(key, job)| {
            key.as_str() == job.id && job.scope == scope && job.subject_id == subject
                && job.created_at <= now && job.state == ExportJobState::Ready
                && job.expires_at.is_some_and(|expiry| now < expiry)
        })
        .max_by(|(_, a), (_, b)| a.created_at.cmp(&b.created_at).then_with(|| a.id.cmp(&b.id)))?;
    Some(json!({
        "export_id": job.id,
        "from": store::format_rfc3339_utc(job.from_ts),
        "to": store::format_rfc3339_utc(job.to_ts)
    }))
}

pub(crate) fn visible(
    state: &MfaState, actor: &VerifiedActor, uow: &IdentityUnitOfWork, clock: &DbUtc,
) -> Result<(), VisibilityFailure> {
    use VisibilityFailure::*;
    let user = current(actor, uow, clock).map_err(|_| Current)?;
    let tenant_id = actor.tenant_id().ok_or(Current)?.to_owned();
    let root = PilotRoot::configured().map_err(|_| Storage)?;
    let _journal_guard = root.path().and_then(store::lock_exports).map_err(|_| Storage)?;
    let ext = root.path().and_then(ExternalControlStore::load_strict).map_err(|_| Storage)?;
    if ext.control_epoch == 0 || ext.current_restore_generation == 0 {
        return Err(Storage);
    }
    authority::authorize_export_action(
        &state.privacy, &state.authority, &ext, &user, &PrivacyScope::Tenant { tenant_id },
        false, clock.value().timestamp(),
    ).map_err(Authority)
}

pub(crate) enum Operation<'a> {
    Contract(&'a str, &'a [u8]),
    // Internal only. Never accept a materialization selector from the browser.
    Build(&'a str),
    Download(&'a [u8]),
}
pub(crate) enum Reply {
    Json(Value),
    Built,
    Zip(export_delivery::ExportDownloadResponse),
}

/// Call after cookie authentication and origin/CSRF checks. Re-resolve the
/// project session and current FT policy even for the post-commit worker.
pub(crate) async fn run(
    mut uow: IdentityUnitOfWork,
    parent: &crate::identity::store::CurrentTelegramSession,
    secrets_dir: &Path,
    environment: &str,
    op: Operation<'_>,
    correlation: &str,
) -> Result<Reply, Error> {
    use crate::{core_ops::ft_projects, mfa::store as mfa};
    if environment != "pilot" {
        return Err(Error::Forbidden);
    }
    let actor = ft_projects::project_actor(&mut uow, parent, secrets_dir, environment)
        .await
        .map_err(|_| Error::Forbidden)?;
    let mut locked = mfa::lock_op(&mut uow)
        .await
        .map_err(|_| Error::StorageUnavailable)?;
    let storage = PilotRoot::configured()?;
    let _journal_guard = store::lock_exports(storage.path()?)?;
    let ext = ExternalControlStore::load_strict(storage.path()?)?;
    if ext.control_epoch == 0 || ext.current_restore_generation == 0 {
        return Err(Error::ControlUnavailable);
    }

    let clock = uow.db_utc().await.map_err(|_| Error::StorageUnavailable)?;
    let mut apply = || {
        let parse = |raw: &[u8]| -> Result<Value, Error> {
            if raw.len() > 16384 {
                return Err(Error::InvalidRequest);
            }
            serde_json::from_slice(raw).map_err(|_| Error::InvalidRequest)
        };
        let state = &mut locked.state;
        let (reply, audit) = match op {
            Operation::Contract(cmd, raw) => {
                let audit = match cmd {
                    REQUEST => Some(REQUEST),
                    READ => None,
                    ISSUE => Some(ISSUE),
                    _ => return Err(Error::InvalidRequest),
                };
                let json = execute(
                    state,
                    &actor,
                    &uow,
                    &clock,
                    &storage,
                    cmd,
                    &parse(raw)?,
                    correlation,
                )?;
                (Reply::Json(json), audit)
            }
            Operation::Build(id) => {
                let built = materialize(state, &storage, &actor, &uow, &clock, id)?;
                (Reply::Built, built.then_some("ft.export.materialize.v1"))
            }
            Operation::Download(raw) => {
                let zip = redeem(state, &actor, &uow, &clock, &storage, &parse(raw)?)?;
                (Reply::Zip(zip), Some("ft.export.redeem.v1"))
            }
        };
        if ExternalControlStore::load_strict(storage.path()?)? != ext {
            return Err(Error::StaleGeneration);
        }
        Ok((reply, audit))
    };
    let (reply, audit) = match apply() {
        Ok(r) => r,
        Err(e) => {
            let _ = uow.rollback().await;
            return Err(e);
        }
    };
    if let Some(operation) = audit {
        let (completion, _) = mfa::write_op(
            &mut uow,
            locked,
            operation,
            store::fresh_id("export")?,
            actor.session_id(),
        )
        .await
        .map_err(|_| Error::StorageUnavailable)?;
        uow.commit_mfa(completion)
            .await
            .map_err(|_| Error::StorageUnavailable)?;
    } else {
        uow.rollback()
            .await
            .map_err(|_| Error::StorageUnavailable)?;
    }
    Ok(reply)
}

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

pub(super) fn privacy_epochs(epochs: crate::identity::session::SessionEpochs) -> Option<[i64; 3]> {
    use crate::identity::principal::positive_to_pg_i64;
    Some([
        positive_to_pg_i64(&epochs.session).ok()?,
        positive_to_pg_i64(&epochs.identity).ok()?,
        positive_to_pg_i64(&epochs.privacy).ok()?,
    ])
}

#[test]
fn profile_epochs_accept_canonical_integers_and_reject_overflow() {
    let epochs = |values: [&str; 3]| crate::identity::session::SessionEpochs {
        session: values[0].parse().unwrap(),
        identity: values[1].parse().unwrap(),
        binding: None,
        privacy: values[2].parse().unwrap(),
    };
    assert_eq!(privacy_epochs(epochs(["1", "10", "2"])), Some([1, 10, 2]));
    for index in 0..3 {
        let mut values = ["1", "10", "2"];
        values[index] = "9223372036854775808";
        assert_eq!(privacy_epochs(epochs(values)), None);
    }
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
    let [session, identity, privacy] = privacy_epochs(actor.epochs()).ok_or(Error::Unauthenticated)?;
    Ok(VerifiedPrivacyActor::from_subject_session(
        actor.subject_id(),
        actor.session_id(),
        session,
        identity,
        privacy,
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
fn execute(
    state: &mut MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    storage: &PilotRoot,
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
    storage: &PilotRoot,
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
                export_build::request_export_with_admission(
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
                    |privacy, scope| crate::core_ops::portal::plans::ft::admit_export(
                        &state.portal, &state.platform_settings.defaults, privacy, scope, now,
                    ),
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
fn materialize(
    state: &mut MfaState,
    storage: &PilotRoot,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    export_id: &str,
) -> Result<bool, Error> {
    let user = current(actor, uow, clock)?;
    build(state, storage, &user, export_id, clock.value().timestamp())
}

fn build(
    state: &mut MfaState,
    storage: &PilotRoot,
    user: &VerifiedPrivacyActor,
    export_id: &str,
    now: i64,
) -> Result<bool, Error> {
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
    // A replay returns the original QUEUED receipt even after the worker
    // committed READY. Do not overwrite the archive or commit a second build.
    let job = state.privacy.export_jobs.get(export_id).ok_or(Error::NotFound)?;
    if job.state == ExportJobState::Ready {
        if !job.expires_at.is_some_and(|end| now < end)
            || job.privacy_epoch_at_build != store::scope_epoch(&state.privacy, &scope)
            || job.artifact_rel_path.is_none() || job.artifact_sha256.is_none()
        {
            return Err(Error::InvalidState);
        }
        return Ok(false);
    }
    export_build::materialize_with_onboarding(
        &mut state.privacy,
        &state.authority,
        &ext,
        root,
        export_id,
        now,
        user.session_scope_id.starts_with("ft-project-").then_some(&state.onboarding),
    )?;
    Ok(true)
}

/// Only for POST /v2/exports/download. Commit the consumed gate before streaming.
fn redeem(
    state: &mut MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    storage: &PilotRoot,
    body: &Value,
) -> Result<export_delivery::ExportDownloadResponse, Error> {
    let user = current(actor, uow, clock)?;
    download(state, &user, storage, body, clock.value().timestamp())
}

fn download(
    state: &mut MfaState,
    user: &VerifiedPrivacyActor,
    storage: &PilotRoot,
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
    profile_roundtrip("club", false);
}

#[test]
fn ft_profile_zip_submitted_answer_without_privacy_seed() {
    profile_roundtrip("ft-project-club", true);
}

#[cfg(test)]
fn submitted_v5(state: &mut MfaState, tenant: &str, now: i64) -> String {
    use crate::core_ops::onboarding::{OnboardingContext, dispatch_onboarding_contract, model::*};
    let mut template = MfaState::default();
    ensure_synthetic_dev27_fixtures(&mut template);
    let mut community = template.onboarding.communities.remove("comm-alpha").unwrap();
    let mut form = template.onboarding.get_form_version("form-alpha-v1", 1).unwrap().clone();
    form.tenant_id = tenant.into();
    form.version = 5;
    community.tenant_id = tenant.into();
    community.current_form_version = Some(5);
    let cid = community.community_id.clone();
    state.onboarding.communities.insert(cid.clone(), community);
    state.onboarding.forms.insert(OnboardingState::form_version_key(&form.form_id, 5), form);
    let mut own = String::new();
    for subject in ["owner", "other-member"] {
        let mut ctx = OnboardingContext {
            subject_id: subject, provider_subject: "42", audience_bot_id: "bot",
            session_id: "session", session_purpose: "STANDARD", session_expires_at_secs: now + 600,
            locale: "ru", correlation_id: "corr", now_secs: now, idempotency_key: None,
            expected_version: None, security_references: None, audit_events: Vec::new(),
        };
        let scope = json!({"kind":"TENANT","tenant_id":tenant});
        grant_capabilities(&mut state.onboarding, tenant, &cid, subject,
            &[OnboardingCapability::OnboardingSelf, OnboardingCapability::SubmissionSelf]);
        let started = dispatch_onboarding_contract("CR-04.onboarding.start.v1", state, &mut ctx,
            &json!({"scope":scope,"request_id":"start","idempotency_key":"start-key",
                "expected_version":1,"input":{"community_id":cid}})).unwrap();
        let row = &started.envelope["result"];
        let id = row["submission_id"].as_str().unwrap();
        dispatch_onboarding_contract("CR-05.source.submit.v1", state, &mut ctx,
            &json!({"scope":scope,"request_id":"submit","idempotency_key":"submit-key",
                "expected_version":row["version"],"input":{"submission_id":id,"form_version":5,
                "rules_version":1,"accepted_rules":true,
                "answer":{"choice_id":"ch-other","other_text":"private-fixture"}}})).unwrap();
        state.onboarding.grants.remove(&OnboardingState::grant_key(tenant, &cid, subject));
        if subject == "owner" { own = id.into(); }
    }
    assert!(state.privacy.submissions.is_empty());
    own
}

#[cfg(test)]
fn profile_roundtrip(tenant_id: &str, ft: bool) {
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
    assert!(store::configured_root(None, None).is_err());
    assert!(store::configured_root(Some(dir.0.clone()), Some(dir.0.join("other"))).is_err());
    assert!(PilotRoot::checked(Path::new(".")).is_err());
    assert!(PilotRoot::checked(&dir.0).is_err());
    ExternalControlStore::load_or_init(&dir.0, 1).unwrap();
    let configured = store::configured_root(Some(dir.0.clone()), None).unwrap();
    let root = PilotRoot::checked(&configured).unwrap();
    let _journal_guard = store::lock_exports(root.path().unwrap()).unwrap();
    let mut state = MfaState::default();
    let user =
        VerifiedPrivacyActor::from_subject_session("owner", "session", 1, 1, 1, "TENANT", tenant_id);
    let now = store::parse_rfc3339_utc("2026-01-02T23:59:59Z").unwrap();
    use crate::privacy::model::{SubmissionState, SyntheticSubmission};
    let own = if ft { submitted_v5(&mut state, tenant_id, now - 90_000) } else { "sample-club".into() };
    for tenant in [tenant_id, "other"].into_iter().filter(|_| !ft) {
        let row = SyntheticSubmission {
            id: format!("sample-{tenant}"), tenant_id: tenant.into(),
            owner_subject_id: "owner".into(), version: 1, choice_id: "sample".into(),
            answer_text: None, state: SubmissionState::Current, created_at: now - 90_000,
            updated_at: now - 90_000, retention_anchor_at: now - 90_000,
            internal_custody_note: None,
        };
        state.privacy.submissions.insert(row.id.clone(), row);
    }
    let scope = json!({"kind":"TENANT","tenant_id":tenant_id});
    let req = json!({"request_id":"req","scope":scope,"input":{"from":"2026-01-01T00:00:00Z","to":"2026-01-02T00:00:00Z"},"expected_version":1,"idempotency_key":"request-key"});
    let run = |state: &mut MfaState, cmd: &str, body: &Value| {
        dispatch(state, &user, &root, cmd, body, "corr", now, now + 600)
    };
    assert!(run(&mut state, REQUEST, &req).is_err());
    let auth = &mut state.authority;
    auth.projects.insert(
        tenant_id.into(),
        Project {
            id: tenant_id.into(),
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
            project_id: tenant_id.into(),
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
                project_id: tenant_id.into(),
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
    auth.projects.insert("other".into(), Project {
        id: "other".into(), ..auth.projects[tenant_id].clone()
    });
    auth.memberships.insert("member2".into(), Membership {
        id: "member2".into(), project_id: "other".into(), ..auth.memberships["member"].clone()
    });
    auth.grants.insert("grant2".into(), CapabilityGrant {
        id: "grant2".into(), scope: Scope::Project { project_id: "other".into() },
        ..auth.grants["grant"].clone()
    });
    use crate::core_ops::portal::{model::PlanTier, plans::{default_tenant_plan, ft::snapshot}};
    let mut plan = default_tenant_plan(tenant_id, now);
    plan.tier = PlanTier::Pro;
    state.portal.plans.insert(tenant_id.into(), plan);
    state.platform_settings.defaults.max_exports_per_day = Some(1);
    let usage = |s: &MfaState, tenant: &str, at| {
        let view = snapshot(s, tenant, at).unwrap();
        assert_eq!(view["limits"]["max_exports_per_day"], 1);
        view["exports_used"].as_u64().unwrap()
    };
    assert_eq!(usage(&state, tenant_id, now), 0);
    let queued = run(&mut state, REQUEST, &req).unwrap();
    assert_eq!(queued, run(&mut state, REQUEST, &req).unwrap());
    let mut next = req.clone();
    next["idempotency_key"] = json!("new-request");
    let audits_before = state.privacy.export_audits.len();
    assert_eq!(run(&mut state, REQUEST, &next), Err(Error::ExportQuotaExceeded));
    assert_eq!(state.privacy.export_jobs.len(), 1);
    assert_eq!(state.privacy.export_audits.len(), audits_before);
    assert_eq!(usage(&state, tenant_id, now), 1);
    assert_eq!(usage(&state, "other", now), 0);
    let other = VerifiedPrivacyActor::from_subject_session(
        "owner", "other-session", 1, 1, 1, "TENANT", "other",
    );
    let mut other_req = req.clone();
    other_req["scope"]["tenant_id"] = json!("other");
    dispatch(&mut state, &other, &root, REQUEST, &other_req, "corr", now, now + 600).unwrap();
    assert_eq!(usage(&state, "other", now), 1);
    assert_eq!(usage(&state, tenant_id, now), 1);
    let id = queued["result"]["export_id"].as_str().unwrap();
    let read = json!({"request_id":"read","scope":scope,"input":{"export_id":id}});
    assert_eq!(
        run(&mut state, READ, &read).unwrap()["result"]["state"],
        "QUEUED"
    );
    let issue = json!({"request_id":"issue","scope":scope,"input":{"export_id":id},"expected_version":2,"idempotency_key":"issue-key"});
    assert!(run(&mut state, ISSUE, &issue).is_err());
    assert!(build(&mut state, &root, &user, id, now).unwrap());
    let ready = run(&mut state, READ, &read).unwrap();
    assert_eq!(ready["result"]["state"], "READY");
    assert_eq!(recent(&state, tenant_id, &user.subject_id, now).unwrap()["export_id"], id);
    assert!(recent(&state, tenant_id, "foreign-user", now).is_none());
    assert!(recent(&state, "other", &user.subject_id, now).is_none());
    assert!(recent(&state, tenant_id, &user.subject_id, i64::MAX).is_none());
    assert_eq!(ready["result"]["version"], 2);
    let audits = state.privacy.export_audits.len();
    assert_eq!(run(&mut state, REQUEST, &req).unwrap(), queued);
    assert!(!build(&mut state, &root, &user, id, now + 1).unwrap());
    assert_eq!(state.privacy.export_audits.len(), audits);
    assert_eq!(run(&mut state, READ, &read).unwrap(), ready);
    assert_eq!(
        run(&mut state, READ, &read).unwrap()["result"]["download_available"],
        true
    );
    let issued = run(&mut state, ISSUE, &issue).unwrap();
    assert_eq!(run(&mut state, ISSUE, &issue).unwrap(), issued);
    let body = json!({"download_receipt_id":issued["result"]["download_receipt_id"]});
    let zip = download(&mut state, &user, &root, &body, now).unwrap();
    assert_eq!(zip.content_type, "application/zip");
    assert!(export_build::extract_stored_zip_entry(&zip.zip_bytes, "manifest.json").is_ok());
    let bytes = export_build::extract_stored_zip_entry(&zip.zip_bytes, "data.json").unwrap();
    let data: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(data["records"].as_array().unwrap().len(), 1);
    assert_eq!(data["records"][0]["submission_id"], own);
    if ft {
        let record = &data["records"][0];
        assert_eq!(record["owner_subject_id"], "owner");
        assert_eq!(record["choice_id"], "ch-other");
        assert_eq!(record["version"], state.onboarding.submissions[&own].version);
        assert_eq!(record.get("answer_text"), Some(&Value::Null));
        assert!(!data.to_string().contains("private-fixture"));
        assert!(!data.to_string().contains("other-member"));
        assert!(state.privacy.submissions.is_empty());
        let manifest = export_build::extract_stored_zip_entry(&zip.zip_bytes, "manifest.json").unwrap();
        let manifest: Value = serde_json::from_slice(&manifest).unwrap();
        assert_eq!(manifest["record_count"], 1);
        assert_eq!(manifest["files"][0]["sha256"], store::sha256_hex(&bytes));
    }
    assert!(download(&mut state, &user, &root, &body, now).is_err());
    // Issuing and redeeming a receipt do not charge again. Midnight UTC
    // resets both projects, and yesterday's key still replays for free.
    assert_eq!(usage(&state, tenant_id, now), 1);
    let midnight = now + 1;
    let request = |s: &mut MfaState, body: &Value| {
        dispatch(s, &user, &root, REQUEST, body, "corr", midnight, now + 600)
    };
    assert_eq!(request(&mut state, &req).unwrap(), queued);
    assert_eq!(usage(&state, tenant_id, midnight), 0);
    assert_eq!(usage(&state, "other", midnight), 0);
    state.platform_settings.defaults.exports_enabled = false;
    assert_eq!(request(&mut state, &next), Err(Error::ExportQuotaExceeded));
    state.platform_settings.defaults.exports_enabled = true;
    assert_ne!(request(&mut state, &next).unwrap()["result"]["export_id"], id);
    assert_eq!(usage(&state, tenant_id, midnight), 1);
    assert_eq!(usage(&state, "other", midnight), 0);
}
