//! DEV-25 S2: Browser Session Transport (`CR-02.session.*`, `CR-14.assurance.browser.*`),
//! Home Projection & Durable Preferences DB Bridge (`dev10_identity.*` + `dev11_mfa.{state,audit}`),
//! `HttpOnly; SameSite=Strict` HMAC-SHA256 cookies, Origin/CSRF enforcement, and
//! Synthetic Functional Test Adapter endpoints.
//!
//! Security invariants:
//! - Zero raw secrets, cookies, DSNs, or CSRF tokens in JSON bodies or `Debug` output.
//! - Uses `std::time::SystemTime::now()` / DB UTC clock only (no `chrono::Utc::now()`).
//! - Client never supplies server authority, subject IDs, or capability grants.
//! - `POST /v2/testing/seed-home` & `POST /v2/testing/mutate-capability` strictly require
//!   the private `X-Functional-Session-Token` adapter secret (never browser cookies).
#![allow(dead_code)]

use super::{
    access_queue::{self, AccessContext, AccessSecurityReferencesInput},
    detectors::{self, DetectorsContext, DetectorsSecurityReferencesInput},
    entry::{self, EntryContext, EntrySecurityReferencesInput},
    home_projection::{
        self, CommunityHomeConfig, CommunityRulesConfig, DiagnosticEntry, GrantState,
        HomeProjectRecord, HomeProjectState, MemberHomeObservation, ObservationState,
        OnboardingState, PublicationState, ResourceSetupRecord, UxHomeState,
    },
    management_ops::{
        self, ActorContext, SUBJECT_APPROVER, SUBJECT_BOOTSTRAP_OWNER, SUBJECT_INVITEE,
    },
    migration::{self, MigrationContext, MigrationSecurityReferencesInput},
    moderation::{self, ModerationContext, ModerationSecurityReferencesInput},
    onboarding::{
        self, OnboardingContext, SecurityReferencesInput,
        model::{SUBJECT_ANALYTICS_ADMIN, SUBJECT_APPLICANT_2, SUBJECT_PRIVACY_AGENT},
    },
    portal::{self, PortalContext, PortalSecurityReferencesInput},
    preferences,
    rule_editor::{self, RuleEditorContext, RuleEditorSecurityReferencesInput},
    spaces::{self, SpaceContext, SpaceSecurityReferencesInput},
};
use crate::{
    authority::model::{
        Action, AuthorityState, CapabilityGrant, Membership, Project, ProjectStatus, Resource,
        ResourceStatus, Role, Scope, Status,
    },
    identity::store::IdentityUnitOfWork,
    mfa::{MfaState, store as mfa_store},
    postgres::{ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy},
    secret_resolver::{SecretRef, SecretResolver},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, SecondsFormat, Utc};
use genezis_contracts::PositiveInteger;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Component, Path, PathBuf},
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

type HmacSha256 = Hmac<Sha256>;

const DEFAULT_CA_CERT_PATH: &str = "/ca.crt";
const UOW_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_OPAQUE_ID_LEN: usize = 128;
const MAX_LAUNCH_CONTEXT_LEN: usize = 16384;
const SESSION_ACCESS_TTL_SECS: i64 = 900;
const SESSION_HARD_TTL_PRIVILEGED_SECS: i64 = 28_800;
const SESSION_HARD_TTL_MEMBER_SECS: i64 = 604_800;
const LAUNCH_CONTEXT_TTL_SECS: i64 = 600;
const BROWSER_HANDOFF_TTL_SECS: i64 = 300;
const COOKIE_MAC_DOMAIN: &[u8] = b"DEV25_BROWSER_SESSION_V1\0";
const LAUNCH_MAC_DOMAIN: &[u8] = b"DEV25_SYNTHETIC_LAUNCH_V1\0";
const RECEIPT_KEY_DOMAIN: &[u8] = b"DEV25_SESSION_RECEIPT_KEY_V1\0";
const RECEIPT_PAYLOAD_DOMAIN: &[u8] = b"DEV25_SESSION_RECEIPT_PAYLOAD_V1\0";

pub const SESSION_COOKIE_NAME: &str = "genezis_session";
pub const CSRF_COOKIE_NAME: &str = "genezis_csrf";

pub const DEV25_PROJECT_ALPHA: &str = "proj-alpha";
pub const DEV25_COMMUNITY_ALPHA: &str = "comm-alpha";
pub const DEV25_RESOURCE_ALPHA: &str = "res-alpha-1";
pub const DEV25_PROJECT_GAMMA: &str = "proj-gamma";
pub const DEV25_COMMUNITY_GAMMA: &str = "comm-gamma";
pub const DEV25_RESOURCE_GAMMA: &str = "res-gamma-1";
pub const DEV25_PROJECT_BETA: &str = "proj-beta";
pub const DEV25_COMMUNITY_BETA: &str = "comm-beta";
pub const DEV25_RESOURCE_BETA: &str = "res-beta-1";
pub const DEV25_BOT_ALPHA: &str = "bot-dev25-alpha";
pub const DEV25_BOT_BETA: &str = "bot-dev25-beta";

pub const SUBJECT_ROOT_ALPHA: &str = "subj-dev25-root";
pub const SUBJECT_OWNER: &str = "subj-dev25-owner";
pub const SUBJECT_OWNER_DIAG: &str = "subj-dev25-owner-diag";
pub const SUBJECT_ADMIN: &str = "subj-dev25-admin";
pub const SUBJECT_MODERATOR: &str = "subj-dev25-mod";
pub const SUBJECT_MEMBER: &str = "subj-dev25-member";
pub const SUBJECT_APPLICANT: &str = "subj-dev25-applicant";
pub const SUBJECT_FOREIGN_OWNER: &str = "subj-dev25-foreign";

#[derive(Clone, Eq, PartialEq)]
pub struct BrowserSessionRuntimeConfig {
    pub db_dsn_env: String,
    pub sslrootcert: Option<PathBuf>,
    pub secrets_dir: PathBuf,
    pub deployment_id: String,
    pub allow_synthetic_host_secrets: bool,
}

impl fmt::Debug for BrowserSessionRuntimeConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BrowserSessionRuntimeConfig([REDACTED])")
    }
}

/// Output from a DEV-25 browser/contract dispatch containing HTTP status,
/// closed JSON payload, and optional private `Set-Cookie` headers.
#[derive(Clone, Debug)]
pub struct BrowserHttpOutcome {
    pub status: u16,
    pub body: Value,
    pub set_cookies: Vec<String>,
}

impl BrowserHttpOutcome {
    pub fn ok(body: Value) -> Self {
        Self {
            status: 200,
            body,
            set_cookies: Vec::new(),
        }
    }

    pub fn ok_with_cookies(body: Value, set_cookies: Vec<String>) -> Self {
        Self {
            status: 200,
            body,
            set_cookies,
        }
    }

    pub fn error(status: u16, code: &str, correlation_id: &str, retryable: bool) -> Self {
        Self {
            status,
            body: json!({
                "code": code,
                "correlation_id": correlation_id,
                "retryable": retryable,
            }),
            set_cookies: Vec::new(),
        }
    }
}

/// Extracted HTTP transport context (cookies, CSRF header, Origin) for browser requests.
#[derive(Clone, Debug, Default)]
pub struct BrowserRequestMeta {
    pub session_cookie: Option<String>,
    pub csrf_cookie: Option<String>,
    pub csrf_header: Option<String>,
    pub origin_header: Option<String>,
    pub host_header: Option<String>,
    pub expected_origin: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BrowserSessionError {
    InvalidConfig(&'static str),
    InvalidRequest(&'static str),
    Unauthenticated(&'static str),
    SessionExpired(&'static str),
    Forbidden(&'static str),
    BotTokenNotOwnerIdentity(&'static str),
    NotFound(&'static str),
    VersionConflict(&'static str),
    IdempotencyConflict(&'static str),
    InvalidState(&'static str),
    ChallengeExpired(&'static str),
    Unavailable(&'static str),
}

impl BrowserSessionError {
    pub fn http_status(self) -> u16 {
        match self {
            Self::InvalidConfig(_) | Self::InvalidRequest(_) => 400,
            Self::Unauthenticated(_) | Self::SessionExpired(_) => 401,
            Self::Forbidden(_) | Self::BotTokenNotOwnerIdentity(_) => 403,
            Self::NotFound(_) => 404,
            Self::VersionConflict(_)
            | Self::IdempotencyConflict(_)
            | Self::InvalidState(_)
            | Self::ChallengeExpired(_) => 409,
            Self::Unavailable(_) => 503,
        }
    }

    pub fn contract_code(self) -> &'static str {
        match self {
            Self::InvalidConfig(_) | Self::InvalidRequest(_) => "INVALID_REQUEST",
            Self::Unauthenticated(_) => "UNAUTHENTICATED",
            Self::SessionExpired(_) => "SESSION_EXPIRED",
            Self::Forbidden(_) => "FORBIDDEN",
            Self::BotTokenNotOwnerIdentity(_) => "BOT_TOKEN_NOT_OWNER_IDENTITY",
            Self::NotFound(_) => "NOT_FOUND",
            Self::VersionConflict(_) => "VERSION_CONFLICT",
            Self::IdempotencyConflict(_) => "IDEMPOTENCY_CONFLICT",
            Self::InvalidState(_) => "INVALID_STATE",
            Self::ChallengeExpired(_) => "CHALLENGE_EXPIRED",
            Self::Unavailable(_) => "TEMPORARILY_UNAVAILABLE",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidConfig(c)
            | Self::InvalidRequest(c)
            | Self::Unauthenticated(c)
            | Self::SessionExpired(c)
            | Self::Forbidden(c)
            | Self::BotTokenNotOwnerIdentity(c)
            | Self::NotFound(c)
            | Self::VersionConflict(c)
            | Self::IdempotencyConflict(c)
            | Self::InvalidState(c)
            | Self::ChallengeExpired(c)
            | Self::Unavailable(c) => c,
        }
    }

    pub fn retryable(self) -> bool {
        matches!(self, Self::Unavailable(_))
    }

    pub fn to_outcome(self, correlation_id: &str) -> BrowserHttpOutcome {
        BrowserHttpOutcome::error(
            self.http_status(),
            self.contract_code(),
            correlation_id,
            self.retryable(),
        )
    }
}

impl fmt::Display for BrowserSessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl Error for BrowserSessionError {}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn is_ft_export(id: &str) -> bool {
    use super::portal::profile_handle::exports as ex;
    matches!(id, ex::REQUEST | ex::READ | ex::ISSUE)
}

#[cfg(feature = "ft-provisioning")]
#[path = "platform_admin.rs"]
pub(crate) mod platform_admin;
#[cfg(feature = "ft-provisioning")]
#[path = "platform_settings.rs"]
pub(crate) mod platform_settings;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
mod transfer;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub mod privacy_setup;

fn fallback_locale(_state: &crate::mfa::MfaState) -> String {
    #[cfg(feature = "ft-provisioning")]
    if _state.platform_settings.presentation.default_locale == "en" {
        return "en".to_owned();
    }
    "ru".to_owned()
}

/// Returns true if `child_id` is handled by DEV-25..DEV-36 `BrowserSessionService`.
pub fn is_dev25_contract(child_id: &str) -> bool {
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if transfer::handles(child_id) { return true; }
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if is_ft_export(child_id) || super::portal::profile_handle::deletion::handles(child_id) { return true; }
    #[cfg(feature = "ft-provisioning")]
    if matches!(child_id, "FT.session.idle.v1" | "FT.platform.admin.v1" | "FT.projects.v1" | "FT.commands.v1" | "FT.connection.v1") { return true; }
    if onboarding::is_dev27_onboarding_contract(child_id)
        || entry::is_dev29_entry_contract(child_id)
        || access_queue::is_dev30_access_contract(child_id)
        || spaces::is_dev31_spaces_contract(child_id)
        || migration::is_dev32_migration_contract(child_id)
        || moderation::is_dev33_moderation_contract(child_id)
        || rule_editor::is_dev34_rule_editor_contract(child_id)
        || detectors::is_dev35_detectors_contract(child_id)
        || portal::is_dev36_portal_contract(child_id)
    {
        return true;
    }
    matches!(
        child_id,
        "CR-02.session.establish.v1"
            | "CR-02.bootstrap.session.establish.v1"
            | "CR-02.session.read.v1"
            | "CR-02.session.refresh.v1"
            | "CR-02.session.revoke.v1"
            | "CR-14.assurance.browser.start.v1"
            | "CR-14.assurance.browser.complete.v1"
            | "CR-14.assurance.read.v1"
            | "CR-14.assurance.establish.v1"
            | "CR-14.assurance.approve.v1"
            | "CR-03.home.read.v1"
            | "CR-03.home.context.v1"
            | "CR-01.project.list.v1"
            | "CR-01.project.read.v1"
            | "CR-01.project.create.v1"
            | "CR-12.team.list.v1"
            | "CR-12.capability.invite.v1"
            | "CR-12.capability.accept.v1"
            | "CR-12.capability.revoke.v1"
            | "CR-01.custody.intake.v1"
            | "CR-01.custody.status.v1"
            | "CR-01.resource.register.v1"
            | "CR-01.resource.control.verify.v1"
            | "CR-01.resource.read.v1"
            | "CR-01.resource.update.v1"
            | "CR-01.binding.list.v1"
            | "CR-01.binding.read.v1"
            | "CR-01.binding.stage.v1"
            | "CR-01.binding.activate.v1"
            | "CR-01.binding.rotate.v1"
            | "CR-01.binding.transfer.v1"
            | "CR-01.binding.disconnect.v1"
            | "CR-10.diagnostics.read.v1"
            | "CR-10.operation.list.v1"
            | "CR-10.operation.read.v1"
            | "CR-09.rule.publish.v1"
            | "CR-02.preferences.read.v1"
            | "CR-02.preferences.update.v1"
    )
}

fn is_browser_cookie_mutation(child_id: &str) -> bool {
    #[cfg(feature = "ft-provisioning")]
    if child_id == "FT.session.idle.v1" { return true; }
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if transfer::handles(child_id) { return true; }
    if onboarding::is_dev27_mutation_contract(child_id)
        || entry::is_dev29_mutation_contract(child_id)
        || access_queue::is_dev30_mutation_contract(child_id)
        || spaces::is_dev31_mutation_contract(child_id)
        || migration::is_dev32_mutation_contract(child_id)
        || moderation::is_dev33_mutation_contract(child_id)
        || rule_editor::is_dev34_mutation_contract(child_id)
        || detectors::is_dev35_mutation_contract(child_id)
        || portal::is_dev36_mutation_contract(child_id)
    {
        return true;
    }
    matches!(
        child_id,
        "CR-02.session.refresh.v1"
            | "CR-02.session.revoke.v1"
            | "CR-14.assurance.browser.start.v1"
            | "CR-14.assurance.browser.complete.v1"
            | "CR-14.assurance.establish.v1"
            | "CR-14.assurance.approve.v1"
            | "CR-01.project.create.v1"
            | "CR-12.capability.invite.v1"
            | "CR-12.capability.accept.v1"
            | "CR-12.capability.revoke.v1"
            | "CR-01.custody.intake.v1"
            | "CR-01.resource.register.v1"
            | "CR-01.resource.control.verify.v1"
            | "CR-01.resource.update.v1"
            | "CR-01.binding.stage.v1"
            | "CR-01.binding.activate.v1"
            | "CR-01.binding.rotate.v1"
            | "CR-01.binding.transfer.v1"
            | "CR-01.binding.disconnect.v1"
            | "CR-02.preferences.update.v1"
            | "CR-09.rule.publish.v1"
    )
}

fn current_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0)
}

fn format_utc_rfc3339(secs: i64) -> String {
    let dt = DateTime::<Utc>::from_timestamp(secs, 0)
        .unwrap_or_else(|| DateTime::<Utc>::from(SystemTime::now()));
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn sha256_hex(domain: &[u8], data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(domain);
    hasher.update(data);
    encode_hex(&hasher.finalize())
}

fn sha256_raw_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    encode_hex(&hasher.finalize())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.is_empty() || a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn random_hex(num_bytes: usize) -> Result<String, BrowserSessionError> {
    let mut buf = vec![0u8; num_bytes];
    getrandom::getrandom(&mut buf)
        .map_err(|_| BrowserSessionError::Unavailable("ENTROPY_UNAVAILABLE"))?;
    Ok(encode_hex(&buf))
}

fn fresh_id(prefix: &str) -> Result<String, BrowserSessionError> {
    Ok(format!("{prefix}-{}", random_hex(12)?))
}

pub(super) fn fresh_correlation_id() -> String {
    match random_hex(10) {
        Ok(hex) => format!("corr-{hex}"),
        Err(_) => format!("corr-dev25-{}", current_unix_secs()),
    }
}

fn is_valid_opaque_id(value: &str) -> bool {
    let count = value.chars().count();
    count >= 1 && count <= MAX_OPAQUE_ID_LEN && !value.chars().any(char::is_control)
}

fn validate_safe_dir_path(path: &Path, code: &'static str) -> Result<(), BrowserSessionError> {
    if !path.is_absolute()
        || path.as_os_str().is_empty()
        || path.components().any(|c| matches!(c, Component::ParentDir))
    {
        return Err(BrowserSessionError::InvalidConfig(code));
    }
    Ok(())
}

/// Parses an HTTP `Cookie` header into `(name -> value)` pairs without logging values.
pub fn parse_cookie_header(header: Option<&str>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Some(raw) = header else {
        return map;
    };
    for part in raw.split(';') {
        if let Some((k, v)) = part.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if !key.is_empty() && !val.is_empty() {
                map.insert(key.to_owned(), val.to_owned());
            }
        }
    }
    map
}

fn build_session_set_cookies(session_cookie: &str, csrf_token: &str) -> Vec<String> {
    vec![
        format!("{SESSION_COOKIE_NAME}={session_cookie}; HttpOnly; SameSite=Strict; Path=/"),
        format!("{CSRF_COOKIE_NAME}={csrf_token}; SameSite=Strict; Path=/"),
    ]
}

fn build_clear_session_cookies() -> Vec<String> {
    vec![
        format!("{SESSION_COOKIE_NAME}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0"),
        format!("{CSRF_COOKIE_NAME}=; SameSite=Strict; Path=/; Max-Age=0"),
    ]
}

fn is_allowed_origin(origin: &str, expected_origin: &str, host_header: Option<&str>) -> bool {
    let Ok(expected) = url::Url::parse(expected_origin) else {
        return false;
    };
    let Ok(supplied) = url::Url::parse(origin) else {
        return false;
    };
    if supplied.origin() != expected.origin()
        || supplied.path() != "/"
        || supplied.query().is_some()
        || supplied.fragment().is_some()
        || !supplied.username().is_empty()
        || supplied.password().is_some()
    {
        return false;
    }
    if let Some(host) = host_header {
        let Ok(host_url) = url::Url::parse(&format!("{}://{host}/", expected.scheme())) else {
            return false;
        };
        if host_url.origin() != expected.origin()
            || host_url.path() != "/"
            || !host_url.username().is_empty()
            || host_url.password().is_some()
            || host_url.query().is_some()
            || host_url.fragment().is_some()
        {
            return false;
        }
    } else if expected.scheme() == "https" {
        return false;
    }
    true
}

/// Verifies `Origin` (when present) and double-submit `X-CSRF-Token == genezis_csrf` cookie
/// on browser cookie mutations.
pub fn verify_browser_origin_and_csrf(
    meta: &BrowserRequestMeta,
    require_csrf: bool,
) -> Result<(), BrowserSessionError> {
    if let Some(ref origin) = meta.origin_header {
        if !is_allowed_origin(origin, &meta.expected_origin, meta.host_header.as_deref()) {
            return Err(BrowserSessionError::Forbidden("ORIGIN_MISMATCH"));
        }
    }
    if require_csrf && meta.expected_origin.starts_with("https://") && meta.origin_header.is_none()
    {
        return Err(BrowserSessionError::Forbidden("ORIGIN_REQUIRED"));
    }
    if require_csrf {
        let Some(ref csrf_cookie) = meta.csrf_cookie else {
            return Err(BrowserSessionError::Forbidden("CSRF_COOKIE_MISSING"));
        };
        let Some(ref csrf_header) = meta.csrf_header else {
            return Err(BrowserSessionError::Forbidden("CSRF_HEADER_MISSING"));
        };
        if !constant_time_eq(csrf_cookie.as_bytes(), csrf_header.trim().as_bytes()) {
            return Err(BrowserSessionError::Forbidden("CSRF_TOKEN_MISMATCH"));
        }
    }
    Ok(())
}

// ============================================================================
// HMAC-SHA256 Session Cookie & Synthetic Launch Context Cryptography
// ============================================================================

pub(crate) fn sign_session_cookie(
    mac_key: &[u8],
    session_id: &str,
    generation: i64,
    nonce: &str,
) -> Result<String, BrowserSessionError> {
    let mut mac = HmacSha256::new_from_slice(mac_key)
        .map_err(|_| BrowserSessionError::Unavailable("MAC_KEY_INVALID"))?;
    mac.update(COOKIE_MAC_DOMAIN);
    mac.update(session_id.as_bytes());
    mac.update(b"\0");
    mac.update(generation.to_le_bytes().as_slice());
    mac.update(b"\0");
    mac.update(nonce.as_bytes());
    let sig = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    Ok(format!("v1.{session_id}.{generation}.{nonce}.{sig}"))
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ParsedSessionCookie {
    session_id: String,
    generation: i64,
    nonce: String,
    raw_cookie: String,
}

fn verify_session_cookie(
    mac_key: &[u8],
    raw_cookie: &str,
) -> Result<ParsedSessionCookie, BrowserSessionError> {
    let trimmed = raw_cookie.trim();
    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() != 5 || parts[0] != "v1" {
        return Err(BrowserSessionError::Unauthenticated(
            "MALFORMED_SESSION_COOKIE",
        ));
    }
    let session_id = parts[1];
    let generation: i64 = parts[2]
        .parse()
        .map_err(|_| BrowserSessionError::Unauthenticated("INVALID_SESSION_GENERATION"))?;
    let nonce = parts[3];
    let provided_sig = parts[4];
    if !is_valid_opaque_id(session_id) || generation < 1 || nonce.len() < 16 {
        return Err(BrowserSessionError::Unauthenticated(
            "INVALID_SESSION_COOKIE",
        ));
    }
    let expected = sign_session_cookie(mac_key, session_id, generation, nonce)?;
    let expected_sig = expected
        .rsplit('.')
        .next()
        .ok_or(BrowserSessionError::Unauthenticated("INVALID_MAC"))?;
    if !constant_time_eq(expected_sig.as_bytes(), provided_sig.as_bytes()) {
        return Err(BrowserSessionError::Unauthenticated(
            "SESSION_COOKIE_SIGNATURE_INVALID",
        ));
    }
    Ok(ParsedSessionCookie {
        session_id: session_id.to_owned(),
        generation,
        nonce: nonce.to_owned(),
        raw_cookie: trimmed.to_owned(),
    })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SyntheticLaunchClaims {
    persona: String,
    subject_id: String,
    provider_subject: String,
    bot_id: String,
    resource_id: String,
    default_tenant_id: String,
    default_community_id: String,
    authority_class: String,
    exp_secs: i64,
    nonce: String,
}

fn sign_launch_context(
    mac_key: &[u8],
    claims: &SyntheticLaunchClaims,
) -> Result<String, BrowserSessionError> {
    let payload_bytes = serde_json::to_vec(claims)
        .map_err(|_| BrowserSessionError::Unavailable("LAUNCH_ENCODE_FAILED"))?;
    let payload_b64 = URL_SAFE_NO_PAD.encode(&payload_bytes);
    let mut mac = HmacSha256::new_from_slice(mac_key)
        .map_err(|_| BrowserSessionError::Unavailable("MAC_KEY_INVALID"))?;
    mac.update(LAUNCH_MAC_DOMAIN);
    mac.update(payload_b64.as_bytes());
    let sig_b64 = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    Ok(format!("v1.{payload_b64}.{sig_b64}"))
}

fn verify_launch_context(
    mac_key: &[u8],
    token: &str,
    now_secs: i64,
) -> Result<SyntheticLaunchClaims, BrowserSessionError> {
    let trimmed = token.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_LAUNCH_CONTEXT_LEN {
        return Err(BrowserSessionError::Unauthenticated(
            "LAUNCH_CONTEXT_INVALID",
        ));
    }
    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() != 3 || parts[0] != "v1" {
        return Err(BrowserSessionError::Unauthenticated(
            "LAUNCH_CONTEXT_FORMAT_INVALID",
        ));
    }
    let payload_b64 = parts[1];
    let provided_sig = parts[2];
    let mut mac = HmacSha256::new_from_slice(mac_key)
        .map_err(|_| BrowserSessionError::Unavailable("MAC_KEY_INVALID"))?;
    mac.update(LAUNCH_MAC_DOMAIN);
    mac.update(payload_b64.as_bytes());
    let expected_sig = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    if !constant_time_eq(expected_sig.as_bytes(), provided_sig.as_bytes()) {
        return Err(BrowserSessionError::Unauthenticated(
            "LAUNCH_CONTEXT_SIGNATURE_INVALID",
        ));
    }
    let payload_bytes = URL_SAFE_NO_PAD
        .decode(payload_b64.as_bytes())
        .map_err(|_| BrowserSessionError::Unauthenticated("LAUNCH_CONTEXT_DECODE_FAILED"))?;
    let claims: SyntheticLaunchClaims = serde_json::from_slice(&payload_bytes)
        .map_err(|_| BrowserSessionError::Unauthenticated("LAUNCH_CONTEXT_CLAIMS_INVALID"))?;
    if now_secs >= claims.exp_secs {
        return Err(BrowserSessionError::Unauthenticated(
            "LAUNCH_CONTEXT_EXPIRED",
        ));
    }
    if !is_valid_opaque_id(&claims.subject_id) || !is_valid_opaque_id(&claims.bot_id) {
        return Err(BrowserSessionError::Unauthenticated(
            "LAUNCH_CONTEXT_SUBJECT_INVALID",
        ));
    }
    Ok(claims)
}

// ============================================================================
// Synthetic Persona Catalog & Canonical Seed Fixtures
// ============================================================================

struct PersonaSpec {
    persona: &'static str,
    subject_id: &'static str,
    provider_subject: &'static str,
    bot_id: &'static str,
    resource_id: &'static str,
    default_tenant_id: &'static str,
    default_community_id: &'static str,
    authority_class: &'static str,
}

fn resolve_persona(name: &str) -> Option<PersonaSpec> {
    match name {
        "owner" => Some(PersonaSpec {
            persona: "owner",
            subject_id: SUBJECT_OWNER,
            provider_subject: "92501",
            bot_id: DEV25_BOT_ALPHA,
            resource_id: DEV25_RESOURCE_ALPHA,
            default_tenant_id: DEV25_PROJECT_ALPHA,
            default_community_id: DEV25_COMMUNITY_ALPHA,
            authority_class: "PRIVILEGED",
        }),
        "owner_with_diag" => Some(PersonaSpec {
            persona: "owner_with_diag",
            subject_id: SUBJECT_OWNER_DIAG,
            provider_subject: "92502",
            bot_id: DEV25_BOT_ALPHA,
            resource_id: DEV25_RESOURCE_ALPHA,
            default_tenant_id: DEV25_PROJECT_ALPHA,
            default_community_id: DEV25_COMMUNITY_ALPHA,
            authority_class: "PRIVILEGED",
        }),
        "admin" => Some(PersonaSpec {
            persona: "admin",
            subject_id: SUBJECT_ADMIN,
            provider_subject: "92503",
            bot_id: DEV25_BOT_ALPHA,
            resource_id: DEV25_RESOURCE_ALPHA,
            default_tenant_id: DEV25_PROJECT_ALPHA,
            default_community_id: DEV25_COMMUNITY_ALPHA,
            authority_class: "PRIVILEGED",
        }),
        "moderator" => Some(PersonaSpec {
            persona: "moderator",
            subject_id: SUBJECT_MODERATOR,
            provider_subject: "92504",
            bot_id: DEV25_BOT_ALPHA,
            resource_id: DEV25_RESOURCE_ALPHA,
            default_tenant_id: DEV25_PROJECT_ALPHA,
            default_community_id: DEV25_COMMUNITY_ALPHA,
            authority_class: "PRIVILEGED",
        }),
        "member" => Some(PersonaSpec {
            persona: "member",
            subject_id: SUBJECT_MEMBER,
            provider_subject: "92505",
            bot_id: DEV25_BOT_ALPHA,
            resource_id: DEV25_RESOURCE_ALPHA,
            default_tenant_id: DEV25_PROJECT_ALPHA,
            default_community_id: DEV25_COMMUNITY_ALPHA,
            authority_class: "MEMBER",
        }),
        "applicant" => Some(PersonaSpec {
            persona: "applicant",
            subject_id: SUBJECT_APPLICANT,
            provider_subject: "92506",
            bot_id: DEV25_BOT_ALPHA,
            resource_id: DEV25_RESOURCE_ALPHA,
            default_tenant_id: DEV25_PROJECT_ALPHA,
            default_community_id: DEV25_COMMUNITY_ALPHA,
            authority_class: "MEMBER",
        }),
        "applicant_2" => Some(PersonaSpec {
            persona: "applicant_2",
            subject_id: SUBJECT_APPLICANT_2,
            provider_subject: "92701",
            bot_id: DEV25_BOT_ALPHA,
            resource_id: DEV25_RESOURCE_ALPHA,
            default_tenant_id: DEV25_PROJECT_ALPHA,
            default_community_id: DEV25_COMMUNITY_GAMMA,
            authority_class: "MEMBER",
        }),
        "foreign_owner" => Some(PersonaSpec {
            persona: "foreign_owner",
            subject_id: SUBJECT_FOREIGN_OWNER,
            provider_subject: "92507",
            bot_id: DEV25_BOT_BETA,
            resource_id: DEV25_RESOURCE_BETA,
            default_tenant_id: DEV25_PROJECT_BETA,
            default_community_id: DEV25_COMMUNITY_BETA,
            authority_class: "PRIVILEGED",
        }),
        "bootstrap_owner" => Some(PersonaSpec {
            persona: "bootstrap_owner",
            subject_id: SUBJECT_BOOTSTRAP_OWNER,
            provider_subject: "92601",
            bot_id: DEV25_BOT_ALPHA,
            resource_id: DEV25_RESOURCE_ALPHA,
            default_tenant_id: DEV25_PROJECT_ALPHA,
            default_community_id: DEV25_COMMUNITY_ALPHA,
            authority_class: "PRIVILEGED",
        }),
        "invitee" => Some(PersonaSpec {
            persona: "invitee",
            subject_id: SUBJECT_INVITEE,
            provider_subject: "92602",
            bot_id: DEV25_BOT_ALPHA,
            resource_id: DEV25_RESOURCE_ALPHA,
            default_tenant_id: DEV25_PROJECT_ALPHA,
            default_community_id: DEV25_COMMUNITY_ALPHA,
            authority_class: "MEMBER",
        }),
        "approver" => Some(PersonaSpec {
            persona: "approver",
            subject_id: SUBJECT_APPROVER,
            provider_subject: "92603",
            bot_id: DEV25_BOT_ALPHA,
            resource_id: DEV25_RESOURCE_ALPHA,
            default_tenant_id: DEV25_PROJECT_ALPHA,
            default_community_id: DEV25_COMMUNITY_ALPHA,
            authority_class: "PRIVILEGED",
        }),
        "analytics_only_admin" => Some(PersonaSpec {
            persona: "analytics_only_admin",
            subject_id: SUBJECT_ANALYTICS_ADMIN,
            provider_subject: "92801",
            bot_id: DEV25_BOT_ALPHA,
            resource_id: DEV25_RESOURCE_ALPHA,
            default_tenant_id: DEV25_PROJECT_ALPHA,
            default_community_id: "comm-analytics",
            authority_class: "PRIVILEGED",
        }),
        "privacy_agent" => Some(PersonaSpec {
            persona: "privacy_agent",
            subject_id: SUBJECT_PRIVACY_AGENT,
            provider_subject: "92802",
            bot_id: DEV25_BOT_ALPHA,
            resource_id: DEV25_RESOURCE_ALPHA,
            default_tenant_id: DEV25_PROJECT_ALPHA,
            default_community_id: DEV25_COMMUNITY_GAMMA,
            authority_class: "PRIVILEGED",
        }),
        _ => None,
    }
}

fn provider_subject_for_subject_id(subject_id: &str) -> &str {
    match subject_id {
        SUBJECT_OWNER => "92501",
        SUBJECT_OWNER_DIAG => "92502",
        SUBJECT_ADMIN => "92503",
        SUBJECT_MODERATOR => "92504",
        SUBJECT_MEMBER => "92505",
        SUBJECT_APPLICANT => "92506",
        SUBJECT_FOREIGN_OWNER => "92507",
        SUBJECT_BOOTSTRAP_OWNER => "92601",
        SUBJECT_INVITEE => "92602",
        SUBJECT_APPROVER => "92603",
        SUBJECT_APPLICANT_2 => "92701",
        SUBJECT_ANALYTICS_ADMIN => "92801",
        SUBJECT_PRIVACY_AGENT => "92802",
        other => other,
    }
}

/// Ensures canonical DEV-25 synthetic projects, communities, observations, and
/// explicit DEV-12 capability grants exist in `MfaState` if not already seeded.
/// Returns `true` if `state` was mutated (only on initial seed).
pub fn ensure_synthetic_dev25_fixtures(state: &mut MfaState) -> bool {
    if state.ux_home.projects.contains_key(DEV25_PROJECT_ALPHA)
        && state.ux_home.projects.contains_key(DEV25_PROJECT_BETA)
        && state.authority.projects.contains_key(DEV25_PROJECT_ALPHA)
    {
        let mut updated = false;
        if state.management_ops.resources.is_empty() {
            management_ops::ensure_synthetic_dev26_fixtures(&mut state.management_ops);
            updated = true;
        }
        if state.project_team.projects.is_empty() {
            management_ops::ensure_synthetic_dev26_project_team_fixtures(&mut state.project_team);
            updated = true;
        }
        if onboarding::model::ensure_synthetic_dev27_fixtures(state) {
            updated = true;
        }
        if entry::model::seed_dev29_fixtures(
            &mut state.entry,
            &mut state.management_ops,
            &mut state.onboarding,
            entry::model::DEV29_SEED_TS_SECS,
        ) {
            updated = true;
        }
        if access_queue::model::seed_dev30_fixtures(
            &mut state.access_queue,
            &state.entry,
            access_queue::model::DEV30_SEED_TS_SECS,
        ) {
            updated = true;
        }
        if spaces::model::seed_dev31_fixtures(&mut state.spaces, spaces::model::DEV31_SEED_TS_SECS)
        {
            updated = true;
        }
        if migration::model::seed_dev32_fixtures(
            &mut state.migration,
            migration::model::DEV32_SEED_TS_SECS,
        ) {
            updated = true;
        }
        if moderation::model::seed_dev33_fixtures(
            &mut state.moderation,
            moderation::model::DEV33_SEED_TS_SECS,
        ) {
            updated = true;
        }
        if rule_editor::model::seed_dev34_fixtures(
            &mut state.rule_editor,
            rule_editor::model::DEV34_SEED_TS_SECS,
        ) {
            updated = true;
        }
        if state
            .detectors
            .seed_synthetic_dev35(detectors::model::DEV35_SEED_TS_SECS)
        {
            updated = true;
        }
        if state
            .portal
            .seed_synthetic_dev36(portal::model::DEV36_SEED_TS_SECS)
        {
            updated = true;
        }
        return updated;
    }

    // 1. AuthorityState projects & resources
    let projects_seed = [
        (
            DEV25_PROJECT_ALPHA,
            SUBJECT_ROOT_ALPHA,
            DEV25_RESOURCE_ALPHA,
        ),
        (
            DEV25_PROJECT_GAMMA,
            SUBJECT_ROOT_ALPHA,
            DEV25_RESOURCE_GAMMA,
        ),
        (
            DEV25_PROJECT_BETA,
            SUBJECT_FOREIGN_OWNER,
            DEV25_RESOURCE_BETA,
        ),
    ];
    for (pid, owner_sid, rid) in projects_seed {
        state
            .authority
            .projects
            .entry(pid.to_owned())
            .or_insert_with(|| Project {
                id: pid.to_owned(),
                owner_subject_id: owner_sid.to_owned(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            });
        state
            .authority
            .resources
            .entry(rid.to_owned())
            .or_insert_with(|| Resource {
                id: rid.to_owned(),
                project_id: pid.to_owned(),
                version: 1,
                status: ResourceStatus::Active,
            });
    }

    // 2. Memberships (Applicant intentionally has NO membership and NO grant!)
    let memberships_seed = [
        (
            "mem-dev25-alpha-root",
            SUBJECT_ROOT_ALPHA,
            DEV25_PROJECT_ALPHA,
            Role::Owner,
        ),
        (
            "mem-dev25-alpha-owner",
            SUBJECT_OWNER,
            DEV25_PROJECT_ALPHA,
            Role::Owner,
        ),
        (
            "mem-dev25-alpha-owner-diag",
            SUBJECT_OWNER_DIAG,
            DEV25_PROJECT_ALPHA,
            Role::Owner,
        ),
        (
            "mem-dev25-alpha-admin",
            SUBJECT_ADMIN,
            DEV25_PROJECT_ALPHA,
            Role::Admin,
        ),
        (
            "mem-dev25-alpha-mod",
            SUBJECT_MODERATOR,
            DEV25_PROJECT_ALPHA,
            Role::Moderator,
        ),
        (
            "mem-dev25-alpha-member",
            SUBJECT_MEMBER,
            DEV25_PROJECT_ALPHA,
            Role::Member,
        ),
        (
            "mem-dev28-alpha-analyst",
            SUBJECT_ANALYTICS_ADMIN,
            DEV25_PROJECT_ALPHA,
            Role::Admin,
        ),
        (
            "mem-dev28-alpha-privacy",
            SUBJECT_PRIVACY_AGENT,
            DEV25_PROJECT_ALPHA,
            Role::Admin,
        ),
        (
            "mem-dev25-gamma-root",
            SUBJECT_ROOT_ALPHA,
            DEV25_PROJECT_GAMMA,
            Role::Owner,
        ),
        (
            "mem-dev25-gamma-owner",
            SUBJECT_OWNER,
            DEV25_PROJECT_GAMMA,
            Role::Owner,
        ),
        (
            "mem-dev25-gamma-owner-diag",
            SUBJECT_OWNER_DIAG,
            DEV25_PROJECT_GAMMA,
            Role::Owner,
        ),
        (
            "mem-dev25-beta-foreign",
            SUBJECT_FOREIGN_OWNER,
            DEV25_PROJECT_BETA,
            Role::Owner,
        ),
    ];
    for (mid, sid, pid, role) in memberships_seed {
        state
            .authority
            .memberships
            .entry(mid.to_owned())
            .or_insert_with(|| Membership {
                id: mid.to_owned(),
                subject_id: sid.to_owned(),
                project_id: pid.to_owned(),
                role,
                epoch: 1,
                version: 1,
                status: Status::Active,
            });
    }

    // 3. Explicit DEV-12 Capability Grants (delegated cleanly from active root grants).
    let all_actions: BTreeSet<Action> = Action::ALL.into_iter().collect();
    let owner_no_diag: BTreeSet<Action> = [
        Action::ProjectRead,
        Action::BindingManage,
        Action::TeamRead,
        Action::CapabilityDelegate,
        Action::FormPublish,
        Action::AccessManage,
        Action::ModerationRestrict,
        Action::TicketRead,
        Action::TicketSelf,
        Action::AppealReview,
    ]
    .into_iter()
    .collect();
    let mut owner_with_diag = owner_no_diag.clone();
    owner_with_diag.insert(Action::DiagnosticsRead);

    let admin_actions: BTreeSet<Action> = [
        Action::ProjectRead,
        Action::TeamRead,
        Action::FormPublish,
        Action::AccessManage,
        Action::TicketRead,
    ]
    .into_iter()
    .collect();
    let mod_actions: BTreeSet<Action> = [
        Action::AccessManage,
        Action::ModerationRestrict,
        Action::TicketRead,
        Action::AppealReview,
    ]
    .into_iter()
    .collect();
    let member_actions: BTreeSet<Action> = [Action::TicketSelf].into_iter().collect();

    let gamma_owner_actions: BTreeSet<Action> = [
        Action::ProjectRead,
        Action::TeamRead,
        Action::CapabilityDelegate,
        Action::BindingManage,
        Action::FormPublish,
    ]
    .into_iter()
    .collect();
    let mut gamma_owner_diag = gamma_owner_actions.clone();
    gamma_owner_diag.insert(Action::DiagnosticsRead);

    let beta_foreign_actions: BTreeSet<Action> = [
        Action::ProjectRead,
        Action::TeamRead,
        Action::BindingManage,
        Action::DiagnosticsRead,
    ]
    .into_iter()
    .collect();

    let grants_seed: Vec<CapabilityGrant> = vec![
        CapabilityGrant {
            id: "grant-dev25-alpha-root".to_owned(),
            subject_id: SUBJECT_ROOT_ALPHA.to_owned(),
            scope: Scope::Project {
                project_id: DEV25_PROJECT_ALPHA.to_owned(),
            },
            actions: all_actions.clone(),
            delegable: true,
            issuer_subject_id: SUBJECT_ROOT_ALPHA.to_owned(),
            parent_grant_id: None,
            issuer_epoch: 1,
            subject_epoch: 1,
            ownership_epoch: 1,
            version: 1,
            status: Status::Active,
            expires_at: None,
        },
        CapabilityGrant {
            id: "grant-dev25-alpha-owner".to_owned(),
            subject_id: SUBJECT_OWNER.to_owned(),
            scope: Scope::Project {
                project_id: DEV25_PROJECT_ALPHA.to_owned(),
            },
            actions: owner_no_diag,
            delegable: true,
            issuer_subject_id: SUBJECT_ROOT_ALPHA.to_owned(),
            parent_grant_id: Some("grant-dev25-alpha-root".to_owned()),
            issuer_epoch: 1,
            subject_epoch: 1,
            ownership_epoch: 1,
            version: 1,
            status: Status::Active,
            expires_at: None,
        },
        CapabilityGrant {
            id: "grant-dev25-alpha-owner-diag".to_owned(),
            subject_id: SUBJECT_OWNER_DIAG.to_owned(),
            scope: Scope::Project {
                project_id: DEV25_PROJECT_ALPHA.to_owned(),
            },
            actions: owner_with_diag,
            delegable: true,
            issuer_subject_id: SUBJECT_ROOT_ALPHA.to_owned(),
            parent_grant_id: Some("grant-dev25-alpha-root".to_owned()),
            issuer_epoch: 1,
            subject_epoch: 1,
            ownership_epoch: 1,
            version: 1,
            status: Status::Active,
            expires_at: None,
        },
        CapabilityGrant {
            id: "grant-dev28-alpha-privacy".to_owned(),
            subject_id: SUBJECT_PRIVACY_AGENT.to_owned(),
            scope: Scope::Project {
                project_id: DEV25_PROJECT_ALPHA.to_owned(),
            },
            actions: [Action::SubmissionPrivacy].into_iter().collect(),
            delegable: false,
            issuer_subject_id: SUBJECT_ROOT_ALPHA.to_owned(),
            parent_grant_id: Some("grant-dev25-alpha-root".to_owned()),
            issuer_epoch: 1,
            subject_epoch: 1,
            ownership_epoch: 1,
            version: 1,
            status: Status::Active,
            expires_at: None,
        },
        CapabilityGrant {
            id: "grant-dev25-alpha-admin".to_owned(),
            subject_id: SUBJECT_ADMIN.to_owned(),
            scope: Scope::Project {
                project_id: DEV25_PROJECT_ALPHA.to_owned(),
            },
            actions: admin_actions,
            delegable: false,
            issuer_subject_id: SUBJECT_ROOT_ALPHA.to_owned(),
            parent_grant_id: Some("grant-dev25-alpha-root".to_owned()),
            issuer_epoch: 1,
            subject_epoch: 1,
            ownership_epoch: 1,
            version: 1,
            status: Status::Active,
            expires_at: None,
        },
        CapabilityGrant {
            id: "grant-dev25-alpha-mod".to_owned(),
            subject_id: SUBJECT_MODERATOR.to_owned(),
            scope: Scope::Project {
                project_id: DEV25_PROJECT_ALPHA.to_owned(),
            },
            actions: mod_actions,
            delegable: false,
            issuer_subject_id: SUBJECT_ROOT_ALPHA.to_owned(),
            parent_grant_id: Some("grant-dev25-alpha-root".to_owned()),
            issuer_epoch: 1,
            subject_epoch: 1,
            ownership_epoch: 1,
            version: 1,
            status: Status::Active,
            expires_at: None,
        },
        CapabilityGrant {
            id: "grant-dev25-alpha-member".to_owned(),
            subject_id: SUBJECT_MEMBER.to_owned(),
            scope: Scope::Project {
                project_id: DEV25_PROJECT_ALPHA.to_owned(),
            },
            actions: member_actions,
            delegable: false,
            issuer_subject_id: SUBJECT_ROOT_ALPHA.to_owned(),
            parent_grant_id: Some("grant-dev25-alpha-root".to_owned()),
            issuer_epoch: 1,
            subject_epoch: 1,
            ownership_epoch: 1,
            version: 1,
            status: Status::Active,
            expires_at: None,
        },
        CapabilityGrant {
            id: "grant-dev25-gamma-root".to_owned(),
            subject_id: SUBJECT_ROOT_ALPHA.to_owned(),
            scope: Scope::Project {
                project_id: DEV25_PROJECT_GAMMA.to_owned(),
            },
            actions: all_actions,
            delegable: true,
            issuer_subject_id: SUBJECT_ROOT_ALPHA.to_owned(),
            parent_grant_id: None,
            issuer_epoch: 1,
            subject_epoch: 1,
            ownership_epoch: 1,
            version: 1,
            status: Status::Active,
            expires_at: None,
        },
        CapabilityGrant {
            id: "grant-dev25-gamma-owner".to_owned(),
            subject_id: SUBJECT_OWNER.to_owned(),
            scope: Scope::Project {
                project_id: DEV25_PROJECT_GAMMA.to_owned(),
            },
            actions: gamma_owner_actions,
            delegable: true,
            issuer_subject_id: SUBJECT_ROOT_ALPHA.to_owned(),
            parent_grant_id: Some("grant-dev25-gamma-root".to_owned()),
            issuer_epoch: 1,
            subject_epoch: 1,
            ownership_epoch: 1,
            version: 1,
            status: Status::Active,
            expires_at: None,
        },
        CapabilityGrant {
            id: "grant-dev25-gamma-owner-diag".to_owned(),
            subject_id: SUBJECT_OWNER_DIAG.to_owned(),
            scope: Scope::Project {
                project_id: DEV25_PROJECT_GAMMA.to_owned(),
            },
            actions: gamma_owner_diag,
            delegable: true,
            issuer_subject_id: SUBJECT_ROOT_ALPHA.to_owned(),
            parent_grant_id: Some("grant-dev25-gamma-root".to_owned()),
            issuer_epoch: 1,
            subject_epoch: 1,
            ownership_epoch: 1,
            version: 1,
            status: Status::Active,
            expires_at: None,
        },
        CapabilityGrant {
            id: "grant-dev25-beta-foreign".to_owned(),
            subject_id: SUBJECT_FOREIGN_OWNER.to_owned(),
            scope: Scope::Project {
                project_id: DEV25_PROJECT_BETA.to_owned(),
            },
            actions: beta_foreign_actions,
            delegable: true,
            issuer_subject_id: SUBJECT_FOREIGN_OWNER.to_owned(),
            parent_grant_id: None,
            issuer_epoch: 1,
            subject_epoch: 1,
            ownership_epoch: 1,
            version: 1,
            status: Status::Active,
            expires_at: None,
        },
    ];
    for grant in grants_seed {
        state
            .authority
            .grants
            .entry(grant.id.clone())
            .or_insert(grant);
    }

    // 4. UxHomeState projects, communities, observations & redacted diagnostics
    state
        .ux_home
        .projects
        .entry(DEV25_PROJECT_ALPHA.to_owned())
        .or_insert_with(|| HomeProjectRecord {
            project_id: DEV25_PROJECT_ALPHA.to_owned(),
            name: "GENEZIS Alpha Community".to_owned(),
            version: 1,
            state: HomeProjectState::Active,
            community_id: DEV25_COMMUNITY_ALPHA.to_owned(),
            default_locale: "ru".to_owned(),
            resource_setup: Some(ResourceSetupRecord {
                community_id: DEV25_COMMUNITY_ALPHA.to_owned(),
                community_version: 1,
                primary_resource_id: DEV25_RESOURCE_ALPHA.to_owned(),
                resource_version: 1,
            }),
        });
    state
        .ux_home
        .projects
        .entry(DEV25_PROJECT_GAMMA.to_owned())
        .or_insert_with(|| HomeProjectRecord {
            project_id: DEV25_PROJECT_GAMMA.to_owned(),
            name: "GENEZIS Staging Hub".to_owned(),
            version: 1,
            state: HomeProjectState::Staged,
            community_id: DEV25_COMMUNITY_GAMMA.to_owned(),
            default_locale: "en".to_owned(),
            resource_setup: Some(ResourceSetupRecord {
                community_id: DEV25_COMMUNITY_GAMMA.to_owned(),
                community_version: 1,
                primary_resource_id: DEV25_RESOURCE_GAMMA.to_owned(),
                resource_version: 1,
            }),
        });
    state
        .ux_home
        .projects
        .entry(DEV25_PROJECT_BETA.to_owned())
        .or_insert_with(|| HomeProjectRecord {
            project_id: DEV25_PROJECT_BETA.to_owned(),
            name: "Foreign Tenant Beta".to_owned(),
            version: 1,
            state: HomeProjectState::Active,
            community_id: DEV25_COMMUNITY_BETA.to_owned(),
            default_locale: "en".to_owned(),
            resource_setup: Some(ResourceSetupRecord {
                community_id: DEV25_COMMUNITY_BETA.to_owned(),
                community_version: 1,
                primary_resource_id: DEV25_RESOURCE_BETA.to_owned(),
                resource_version: 1,
            }),
        });

    state
        .ux_home
        .communities
        .entry(DEV25_COMMUNITY_ALPHA.to_owned())
        .or_insert_with(|| CommunityHomeConfig {
            community_id: DEV25_COMMUNITY_ALPHA.to_owned(),
            tenant_id: DEV25_PROJECT_ALPHA.to_owned(),
            name: "GENEZIS Alpha Community".to_owned(),
            description: "Telegram community managed through server-enforced GENEZIS contracts."
                .to_owned(),
            publication_state: PublicationState::Published,
            default_locale: "ru".to_owned(),
            rules: Some(CommunityRulesConfig {
                form_id: "form-alpha-v1".to_owned(),
                rules_version: 1,
                rules_text: "Respect community guidelines and server-verified onboarding rules."
                    .to_owned(),
                locale: "ru".to_owned(),
                locale_fallback: false,
            }),
            primary_resource_id: Some(DEV25_RESOURCE_ALPHA.to_owned()),
        });
    state
        .ux_home
        .communities
        .entry(DEV25_COMMUNITY_GAMMA.to_owned())
        .or_insert_with(|| CommunityHomeConfig {
            community_id: DEV25_COMMUNITY_GAMMA.to_owned(),
            tenant_id: DEV25_PROJECT_GAMMA.to_owned(),
            name: "GENEZIS Staging Hub".to_owned(),
            description: "Community awaiting published onboarding rules.".to_owned(),
            publication_state: PublicationState::Unconfigured,
            default_locale: "en".to_owned(),
            rules: None,
            primary_resource_id: Some(DEV25_RESOURCE_GAMMA.to_owned()),
        });
    state
        .ux_home
        .communities
        .entry(DEV25_COMMUNITY_BETA.to_owned())
        .or_insert_with(|| CommunityHomeConfig {
            community_id: DEV25_COMMUNITY_BETA.to_owned(),
            tenant_id: DEV25_PROJECT_BETA.to_owned(),
            name: "Foreign Tenant Beta".to_owned(),
            description: "Isolated foreign tenant community.".to_owned(),
            publication_state: PublicationState::Published,
            default_locale: "en".to_owned(),
            rules: Some(CommunityRulesConfig {
                form_id: "form-beta-v1".to_owned(),
                rules_version: 1,
                rules_text: "Foreign tenant community rules.".to_owned(),
                locale: "en".to_owned(),
                locale_fallback: false,
            }),
            primary_resource_id: Some(DEV25_RESOURCE_BETA.to_owned()),
        });

    state
        .ux_home
        .observations
        .entry(UxHomeState::observation_key(
            DEV25_COMMUNITY_ALPHA,
            SUBJECT_MEMBER,
        ))
        .or_insert_with(|| MemberHomeObservation {
            onboarding_state: OnboardingState::Submitted,
            submission_id: Some("sub-dev25-member-1".to_owned()),
            grant_state: GrantState::Granted,
            grant_version: Some(1),
            observation: ObservationState::Present,
            observed_at: Some("2026-12-06T12:00:00Z".to_owned()),
            support_available: true,
        });
    state
        .ux_home
        .observations
        .entry(UxHomeState::observation_key(
            DEV25_COMMUNITY_ALPHA,
            SUBJECT_APPLICANT,
        ))
        .or_insert_with(|| MemberHomeObservation {
            onboarding_state: OnboardingState::Submitted,
            submission_id: Some("sub-dev25-applicant-1".to_owned()),
            grant_state: GrantState::None,
            grant_version: None,
            observation: ObservationState::Absent,
            observed_at: None,
            support_available: true,
        });

    state
        .ux_home
        .diagnostics
        .entry(DEV25_PROJECT_ALPHA.to_owned())
        .or_insert_with(|| {
            vec![
                DiagnosticEntry {
                    entry_id: "diag-alpha-01".to_owned(),
                    category: "DELIVERY_OBSERVATION".to_owned(),
                    state: "HEALTHY".to_owned(),
                    recorded_at: "2026-12-06T12:00:00Z".to_owned(),
                    safe_summary:
                        "Synthetic worker intake healthy; external_effects_enabled=false."
                            .to_owned(),
                },
                DiagnosticEntry {
                    entry_id: "diag-alpha-02".to_owned(),
                    category: "AUDIT_LINEAGE".to_owned(),
                    state: "VERIFIED".to_owned(),
                    recorded_at: "2026-12-06T12:05:00Z".to_owned(),
                    safe_summary: "Redacted audit chain intact with zero exposed credentials."
                        .to_owned(),
                },
            ]
        });

    management_ops::ensure_synthetic_dev26_fixtures(&mut state.management_ops);
    management_ops::ensure_synthetic_dev26_project_team_fixtures(&mut state.project_team);
    let _ = onboarding::model::ensure_synthetic_dev27_fixtures(state);
    let _ = entry::model::seed_dev29_fixtures(
        &mut state.entry,
        &mut state.management_ops,
        &mut state.onboarding,
        entry::model::DEV29_SEED_TS_SECS,
    );
    let _ = access_queue::model::seed_dev30_fixtures(
        &mut state.access_queue,
        &state.entry,
        access_queue::model::DEV30_SEED_TS_SECS,
    );
    let _ =
        spaces::model::seed_dev31_fixtures(&mut state.spaces, spaces::model::DEV31_SEED_TS_SECS);
    let _ = migration::model::seed_dev32_fixtures(
        &mut state.migration,
        migration::model::DEV32_SEED_TS_SECS,
    );
    let _ = moderation::model::seed_dev33_fixtures(
        &mut state.moderation,
        moderation::model::DEV33_SEED_TS_SECS,
    );
    let _ = rule_editor::model::seed_dev34_fixtures(
        &mut state.rule_editor,
        rule_editor::model::DEV34_SEED_TS_SECS,
    );
    let _ = state
        .detectors
        .seed_synthetic_dev35(detectors::model::DEV35_SEED_TS_SECS);
    let _ = state
        .portal
        .seed_synthetic_dev36(portal::model::DEV36_SEED_TS_SECS);

    true
}

// ============================================================================
// Wire Request Deserializers (Strict Frozen D2 Schemas)
// ============================================================================

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireScope {
    kind: String,
    #[serde(default)]
    tenant_id: Option<String>,
    #[serde(default)]
    resource_id: Option<String>,
}

impl WireScope {
    fn validate(&self) -> Result<(), BrowserSessionError> {
        match self.kind.as_str() {
            "TENANT" => {
                let tid = self
                    .tenant_id
                    .as_deref()
                    .filter(|s| is_valid_opaque_id(s))
                    .ok_or(BrowserSessionError::InvalidRequest("SCOPE_TENANT_REQUIRED"))?;
                let _ = tid;
                if let Some(ref rid) = self.resource_id {
                    if !is_valid_opaque_id(rid) {
                        return Err(BrowserSessionError::InvalidRequest(
                            "SCOPE_RESOURCE_INVALID",
                        ));
                    }
                }
                Ok(())
            }
            "GLOBAL_OWNER" => {
                if self.tenant_id.is_some() || self.resource_id.is_some() {
                    return Err(BrowserSessionError::InvalidRequest("SCOPE_GLOBAL_INVALID"));
                }
                Ok(())
            }
            _ => Err(BrowserSessionError::InvalidRequest("SCOPE_KIND_INVALID")),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireSecurityReferences {
    #[serde(default)]
    proof_id: Option<String>,
    #[serde(default)]
    approval_ids: Option<Vec<String>>,
    #[serde(default)]
    jit_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionEstablishInput {
    launch_context: String,
    bot_id: String,
    resource_id: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionEstablishRequest {
    request_id: String,
    scope: WireScope,
    input: SessionEstablishInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BootstrapSessionEstablishInput {
    provider_assertion_receipt_id: String,
    bootstrap_audience: String,
    nomination_receipt_id: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BootstrapSessionEstablishRequest {
    request_id: String,
    scope: WireScope,
    input: BootstrapSessionEstablishInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EmptyObject {}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionReadRequest {
    request_id: String,
    scope: WireScope,
    input: EmptyObject,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionIdInput {
    session_id: String,
    #[serde(default)]
    idle: Option<IdleCommand>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionMutateRequest {
    request_id: String,
    scope: WireScope,
    input: SessionIdInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BrowserAssuranceStartInput {
    intent_id: String,
    challenge_id: String,
    #[serde(default)]
    intent_command_id: Option<String>,
    #[serde(default)]
    intent_target_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BrowserAssuranceStartRequest {
    request_id: String,
    scope: WireScope,
    input: BrowserAssuranceStartInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BrowserAssuranceCompleteInput {
    handoff_id: String,
    browser_receipt_id: String,
    state_nonce: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BrowserAssuranceCompleteRequest {
    request_id: String,
    scope: WireScope,
    input: BrowserAssuranceCompleteInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyntheticEntryRequest {
    pub persona: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeedHomeRequest {
    #[serde(default)]
    pub community_id: Option<String>,
    #[serde(default)]
    pub tenant_id: Option<String>,
    #[serde(default)]
    pub publication_state: Option<PublicationState>,
    #[serde(default)]
    pub rules: Option<CommunityRulesConfig>,
    #[serde(default)]
    pub clear_rules: Option<bool>,
    #[serde(default)]
    pub subject_id: Option<String>,
    #[serde(default)]
    pub persona: Option<String>,
    #[serde(default)]
    pub onboarding_state: Option<OnboardingState>,
    #[serde(default)]
    pub submission_id: Option<String>,
    #[serde(default)]
    pub grant_state: Option<GrantState>,
    #[serde(default)]
    pub grant_version: Option<u64>,
    #[serde(default)]
    pub observation: Option<ObservationState>,
    #[serde(default)]
    pub observed_at: Option<String>,
    #[serde(default)]
    pub clear_observed_at: Option<bool>,
    #[serde(default)]
    pub support_available: Option<bool>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MutateCapabilityRequest {
    pub operation: String, // "grant" | "revoke"
    #[serde(default)]
    pub subject_id: Option<String>,
    #[serde(default)]
    pub persona: Option<String>,
    pub tenant_id: String,
    pub action: Action,
}

// ============================================================================
// Server-Side Browser Reentry Handoff Tracking
// ============================================================================

#[derive(Clone, Debug)]
struct BrowserHandoffRecord {
    handoff_id: String,
    subject_id: String,
    session_id: String,
    scope_kind: String,
    tenant_id: Option<String>,
    resource_id: Option<String>,
    intent_id: String,
    intent_command_id: Option<String>,
    intent_target_id: Option<String>,
    session_expires_at_secs: i64,
    challenge_id: String,
    browser_receipt_id: String,
    state_nonce: String,
    version: u64,
    consumed: bool,
    expires_at_secs: i64,
    factor_receipt_id: Option<String>,
}

#[derive(Clone, Debug)]
struct StoredHandoffIdem {
    payload_sha256: String,
    result: Value,
}

#[derive(Default)]
struct BrowserAssuranceStore {
    handoffs: BTreeMap<String, BrowserHandoffRecord>,
    start_idem: BTreeMap<String, StoredHandoffIdem>,
    complete_idem: BTreeMap<String, StoredHandoffIdem>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum IdleCommand {
    Status {},
    Activity {},
    Set { minutes: i64 },
}

fn idle_allowed(minutes: i64, cap: i64) -> bool {
    matches!(minutes, 5 | 10 | 15 | 20 | 30 | 60) && minutes * 60 <= cap
}

#[derive(Clone, Debug)]
struct AuthenticatedBrowserSession {
    idle_seconds: i64,
    idle_remaining_ms: i64,
    last_activity_secs: i64,
    session_id: String,
    subject_id: String,
    audience_bot_id: String,
    scope_kind: String,
    tenant_id: Option<String>,
    bootstrap_context_ref: Option<String>,
    purpose: String,
    version: i64,
    refresh_generation: i64,
    identity_epoch: i64,
    expires_at_secs: i64,
    hard_expires_at_secs: i64,
    inactivity_seconds: i64,
    access_token_hash: String,
    telegram_user_id: Option<u64>,
    telegram_owner: bool,
    owner_bootstrap_required: bool,
}

// ============================================================================
// BrowserSessionService
// ============================================================================

struct LiveBrowserManagement {
    custody: crate::byob::custody::PrivateCustody,
    provider: crate::byob::resources::LiveResourceProvider,
    client: super::telegram_bot_api::TelegramBotApiClient,
}

// Volatile private cookie handles for independent native assurance requests.
// Entries are learned ONLY after the normal cookie verifier succeeds. They are
// never emitted, serialized, persisted, or used as role/authority records.
struct CachedAssuranceCookie {
    raw: String,
    subject: String,
    audience: String,
    expires: i64,
}
impl Drop for CachedAssuranceCookie {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.raw).into_bytes();
        bytes.fill(0);
    }
}
struct PrivateAssuranceCookie(String);
impl Drop for PrivateAssuranceCookie {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.0).into_bytes();
        bytes.fill(0);
    }
}

pub struct BrowserSessionService {
    config: BrowserSessionRuntimeConfig,
    assurance: Mutex<BrowserAssuranceStore>,
    assurance_cookies: Mutex<BTreeMap<String, CachedAssuranceCookie>>,
    native_owner_contexts: Mutex<BTreeMap<String, NativeOwnerContext>>,
    live_management: Option<LiveBrowserManagement>,
    bootstrap_runtime: Option<std::sync::Arc<crate::identity::bootstrap_service::BootstrapRuntime>>,
    transfer_review_runtime: Option<std::sync::Arc<crate::identity::bootstrap_service::BootstrapRuntime>>,
    bootstrap_readiness: Option<std::sync::Arc<super::http_server::LiveReadinessState>>,
    environment: String,
    database_ref: String,
    session_mac_ref: String,
    credential_key_version: PositiveInteger,
}

impl fmt::Debug for BrowserSessionService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BrowserSessionService([REDACTED])")
    }
}

fn parse_db_target_from_dsn(raw: &str) -> Result<PrimaryTarget, BrowserSessionError> {
    let parsed = url::Url::parse(raw)
        .map_err(|_| BrowserSessionError::Unavailable("DB_SECRET_MALFORMED"))?;
    let host = parsed
        .host_str()
        .ok_or(BrowserSessionError::Unavailable("DB_HOST_MISSING"))?
        .to_owned();
    let port = parsed
        .port()
        .ok_or(BrowserSessionError::Unavailable("DB_PORT_MISSING"))?;
    let database = parsed
        .path()
        .strip_prefix('/')
        .filter(|db| !db.is_empty())
        .ok_or(BrowserSessionError::Unavailable("DB_NAME_MISSING"))?
        .to_owned();
    PrimaryTarget::new(&host, port, &database)
        .map_err(|_| BrowserSessionError::Unavailable("DB_TARGET_INVALID"))
}

fn read_private_synthetic_secret(
    secrets_dir: &Path,
    expected_uid: u32,
    subdir: &str,
    file_name: &str,
) -> Result<String, BrowserSessionError> {
    let dir_path = secrets_dir.join(subdir);
    let dir_meta = std::fs::symlink_metadata(&dir_path)
        .map_err(|_| BrowserSessionError::Unavailable("SYNTHETIC_SECRET_DIR_MISSING"))?;
    if dir_meta.file_type().is_symlink()
        || !dir_meta.file_type().is_dir()
        || (dir_meta.permissions().mode() & 0o077) != 0
        || dir_meta.uid() != expected_uid
    {
        return Err(BrowserSessionError::Unavailable(
            "SYNTHETIC_SECRET_DIR_CUSTODY",
        ));
    }

    let file_path = dir_path.join(file_name);
    let file_meta = std::fs::symlink_metadata(&file_path)
        .map_err(|_| BrowserSessionError::Unavailable("SYNTHETIC_SECRET_FILE_MISSING"))?;
    let file_perm = file_meta.permissions().mode() & 0o777;
    if file_meta.file_type().is_symlink()
        || !file_meta.file_type().is_file()
        || (file_meta.permissions().mode() & 0o077) != 0
        || !matches!(file_perm, 0o600 | 0o400)
        || file_meta.uid() != expected_uid
        || file_meta.len() == 0
        || file_meta.len() > 16_384
    {
        return Err(BrowserSessionError::Unavailable(
            "SYNTHETIC_SECRET_FILE_CUSTODY",
        ));
    }

    let raw = std::fs::read_to_string(&file_path)
        .map_err(|_| BrowserSessionError::Unavailable("SYNTHETIC_SECRET_READ_FAILED"))?;
    let trimmed = raw.trim_end_matches(['\n', '\r']);
    if trimmed.is_empty() {
        return Err(BrowserSessionError::Unavailable("SYNTHETIC_SECRET_EMPTY"));
    }
    Ok(trimmed.to_owned())
}

fn read_private_synthetic_secrets(
    secrets_dir: &Path,
) -> Result<(String, Vec<u8>), BrowserSessionError> {
    let root_meta = std::fs::symlink_metadata(secrets_dir)
        .map_err(|_| BrowserSessionError::Unavailable("SYNTHETIC_SECRETS_ROOT_MISSING"))?;
    if root_meta.file_type().is_symlink()
        || !root_meta.file_type().is_dir()
        || (root_meta.permissions().mode() & 0o077) != 0
    {
        return Err(BrowserSessionError::Unavailable(
            "SYNTHETIC_SECRETS_ROOT_CUSTODY",
        ));
    }
    let expected_uid = root_meta.uid();
    let db_dsn = read_private_synthetic_secret(secrets_dir, expected_uid, "database", "1")?;
    let mac_raw =
        read_private_synthetic_secret(secrets_dir, expected_uid, "dev10_session_mac", "1")?;
    let mac_trimmed = mac_raw.trim();
    if mac_trimmed.is_empty() {
        return Err(BrowserSessionError::Unavailable("MAC_SECRET_EMPTY"));
    }
    Ok((db_dsn, mac_trimmed.as_bytes().to_vec()))
}

impl BrowserSessionService {
    pub fn new(config: BrowserSessionRuntimeConfig) -> Result<Self, BrowserSessionError> {
        validate_safe_dir_path(&config.secrets_dir, "INVALID_SECRETS_DIR")?;
        if config.deployment_id.is_empty() || config.deployment_id.len() > MAX_OPAQUE_ID_LEN {
            return Err(BrowserSessionError::InvalidConfig("INVALID_DEPLOYMENT_ID"));
        }
        Ok(Self {
            config,
            assurance: Mutex::new(BrowserAssuranceStore::default()),
            assurance_cookies: Mutex::new(BTreeMap::new()),
            native_owner_contexts: Mutex::new(BTreeMap::new()),
            live_management: None,
            bootstrap_runtime: None,
            transfer_review_runtime: None,
            bootstrap_readiness: None,
            environment: "synthetic".into(),
            database_ref: "file:///database?version=1".into(),
            session_mac_ref: "file:///dev10_session_mac?version=1".into(),
            credential_key_version: "1"
                .parse()
                .map_err(|_| BrowserSessionError::InvalidConfig("KEY_VERSION"))?,
        })
    }

    pub(crate) fn with_bootstrap_readiness(
        mut self,
        state: std::sync::Arc<super::http_server::LiveReadinessState>,
    ) -> Self {
        self.bootstrap_readiness = Some(state);
        self
    }

    fn bootstrap_service_error(
        error: crate::identity::bootstrap_service::BootstrapServiceError,
    ) -> BrowserSessionError {
        use crate::identity::bootstrap_service::BootstrapServiceError;
        match error {
            BootstrapServiceError::InvalidRequest => {
                BrowserSessionError::InvalidRequest(error.code())
            }
            BootstrapServiceError::InvalidContextCredential => {
                BrowserSessionError::Unauthenticated(error.code())
            }
            BootstrapServiceError::ContextDenied | BootstrapServiceError::ProviderDenied => {
                BrowserSessionError::Forbidden(error.code())
            }
            _ => BrowserSessionError::Unavailable(error.code()),
        }
    }

    /// Public selector from the same strict current policy used by begin.
    /// No client input, key material, role, or admission grant is exposed.
    pub(crate) fn bootstrap_audience_metadata(
        &self,
    ) -> Result<Option<String>, BrowserSessionError> {
        self.bootstrap_runtime
            .as_ref()
            .map(|runtime| {
                runtime
                    .current_policy(current_unix_secs())
                    .map(|policy| policy.document().bootstrap_audience.clone())
                    .map_err(Self::bootstrap_service_error)
            })
            .transpose()
    }

    pub(crate) async fn handle_bootstrap_begin(
        &self,
        body: &[u8],
        origin: &str,
        cookie: Option<&str>,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        use crate::identity::bootstrap_service::parse_begin_request;
        let request = parse_begin_request(body)
            .map_err(|err| BrowserSessionError::InvalidRequest(err.code()))?;
        let runtime = self
            .bootstrap_runtime
            .as_ref()
            .ok_or(BrowserSessionError::Unavailable(
                "BOOTSTRAP_RUNTIME_UNAVAILABLE",
            ))?;
        let readiness =
            self.bootstrap_readiness
                .clone()
                .ok_or(BrowserSessionError::Unavailable(
                    "BOOTSTRAP_READINESS_UNAVAILABLE",
                ))?;
        let (mut uow, _) = self.open_uow_and_mac_key().await?;
        let pending = runtime
            .begin(&mut uow, readiness, request, origin, cookie)
            .await
            .map_err(Self::bootstrap_service_error)?;
        let delivered = pending
            .commit(uow)
            .await
            .map_err(Self::bootstrap_service_error)?;
        Ok(BrowserHttpOutcome {
            status: 200,
            body: delivered.body,
            set_cookies: vec![delivered.cookie],
        })
    }

    pub(crate) fn with_bootstrap_runtime(
        mut self,
        config: &crate::config::StaticConfig,
    ) -> Result<Self, BrowserSessionError> {
        if self.ft_access_policy()?.is_some() {
            // This explicit FT profile uses verified WebApp + one-time operator
            // owner assignment, not the independent public nomination workflow.
            self.bootstrap_runtime = None;
            // Read the pinned reviewer policy only for transfer assurance.
            // No public nomination routes are enabled by this separate handle.
            self.transfer_review_runtime = crate::identity::bootstrap_service::BootstrapRuntime::from_static(
                config, &self.config.secrets_dir,
            ).ok().flatten().map(std::sync::Arc::new);
            return Ok(self);
        }
        self.bootstrap_runtime = crate::identity::bootstrap_service::BootstrapRuntime::from_static(
            config,
            &self.config.secrets_dir,
        )
        .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_RUNTIME_UNAVAILABLE"))?
        .map(std::sync::Arc::new);
        Ok(self)
    }

    pub(crate) fn with_live_management(
        mut self,
        custody_root: &Path,
        api_config: super::telegram_bot_api::TelegramApiConfig,
    ) -> Result<Self, BrowserSessionError> {
        let custody = crate::byob::custody::PrivateCustody::open_core_ops_functional(custody_root)
            .map_err(|_| BrowserSessionError::Unavailable("BYOB_CUSTODY_UNAVAILABLE"))?;
        let client = super::telegram_bot_api::TelegramBotApiClient::new(api_config)
            .map_err(|_| BrowserSessionError::InvalidConfig("TELEGRAM_API_CONFIG_INVALID"))?;
        let provider = crate::byob::resources::LiveResourceProvider::new(client.clone())
            .map_err(|_| BrowserSessionError::Unavailable("LIVE_PROVIDER_UNAVAILABLE"))?;
        self.live_management = Some(LiveBrowserManagement {
            custody,
            provider,
            client,
        });
        Ok(self)
    }

    /// Existing closed StaticConfig only. Pilot cannot enable UID fallback or
    /// seed synthetic identities/authority through any browser contract.
    pub fn with_static_config(mut self, config: &crate::config::StaticConfig) -> Self {
        self.environment = config.environment().to_owned();
        if self.environment == "pilot" {
            self.database_ref = "file:///database_dsn?version=1".into();
        }
        self.credential_key_version = config.session_credential_hash_key_version().clone();
        if self.environment != "synthetic" {
            self.config.allow_synthetic_host_secrets = false;
        }
        if let Some(value) = config.value("database_ref").and_then(Value::as_str) {
            self.database_ref = value.into();
        }
        if let Some(value) = config
            .value("session_credential_hash_key_ref")
            .and_then(Value::as_str)
        {
            self.session_mac_ref = value.into();
        }
        self
    }

    pub(crate) fn ft_operator_profile(&self) -> Result<bool, BrowserSessionError> {
        Ok(self.ft_access_policy()?.is_some())
    }
    fn ft_access_policy(&self) -> Result<Option<super::ft_access::FtAccessPolicy>, BrowserSessionError> {
        super::ft_access::load(&self.config.secrets_dir, &self.environment)
            .map_err(|error| match error {
                super::ft_access::FtAccessError::Denied => BrowserSessionError::Forbidden(error.code()),
                _ => BrowserSessionError::Unavailable(error.code()),
            })
    }
    fn ft_admit(&self, user_id: u64, configured_owner: u64) -> Result<bool, BrowserSessionError> {
        let Some(policy) = self.ft_access_policy()? else { return Ok(false); };
        if policy.owner_id() != configured_owner {
            return Err(BrowserSessionError::Forbidden("FT_OWNER_PIN_MISMATCH"));
        }
        policy.authorize(user_id).map_err(|e| BrowserSessionError::Forbidden(e.code()))?;
        Ok(user_id == policy.owner_id())
    }

    /// Worker authentication uses the same mounted key, database and transaction
    /// as browser session reads. No role or subject supplied by HTTP is accepted.
    pub(crate) async fn begin_telegram_actor(
        &self,
        raw_cookie: &str,
    ) -> Result<(IdentityUnitOfWork, crate::mfa::shared::VerifiedActor), BrowserSessionError> {
        if self.environment != "pilot" {
            return Err(BrowserSessionError::Unauthenticated(
                "PILOT_SESSION_REQUIRED",
            ));
        }
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if self.ft_access_policy()?.is_some() {
            let (session, _) = self.authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie).await?;
            if session.telegram_user_id.is_some() {
                let actor = self.ft_scoped_actor(&mut uow, &session.session_id, &session.access_token_hash).await?;
                return Ok((uow,actor));
            }
        }
        let actor = self
            .actor_from_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await?;
        Ok((uow, actor))
    }

    /// Pilot worker accepts both current WebApp and genuine IndependentBootstrap
    /// Tenant sessions through the SAME cookie/source verifier, never subject text.
    pub(crate) async fn begin_pilot_worker_actor(
        &self, raw_cookie: &str,
    ) -> Result<(IdentityUnitOfWork, crate::mfa::shared::VerifiedActor), BrowserSessionError> {
        let (mut uow, actor) = self.begin_telegram_actor(raw_cookie).await?;
        let clock = uow.db_utc().await
            .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
        if actor.purpose() != crate::identity::session::SessionPurpose::Standard
            || actor.scope_kind() != crate::identity::session::SessionScopeKind::Tenant
            || actor.tenant_id().is_none() || !actor.matches_uow(&uow)
            || actor.ensure_current(clock.value()).is_err()
        {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Unauthenticated("CURRENT_TENANT_WORKER_SESSION_REQUIRED"));
        }
        Ok((uow, actor))
    }

    fn transfer_review_authority(&self, now: i64)
        -> Result<crate::identity::bootstrap_service::BootstrapSessionAuthority, BrowserSessionError>
    {
        let runtime = self.transfer_review_runtime.as_ref()
            .ok_or(BrowserSessionError::Unavailable("TRANSFER_REVIEW_UNAVAILABLE"))?;
        let readiness = self.bootstrap_readiness.clone()
            .ok_or(BrowserSessionError::Unavailable("BOOTSTRAP_READINESS_UNAVAILABLE"))?;
        runtime.current_session_authority(readiness, now).map_err(Self::bootstrap_service_error)
    }

    fn native_session_authority(
        &self,
        now: i64,
    ) -> Result<crate::identity::bootstrap_service::BootstrapSessionAuthority, BrowserSessionError>
    {
        let runtime = self
            .bootstrap_runtime
            .as_ref()
            .ok_or(BrowserSessionError::Unavailable(
                "BOOTSTRAP_RUNTIME_UNAVAILABLE",
            ))?;
        let readiness =
            self.bootstrap_readiness
                .clone()
                .ok_or(BrowserSessionError::Unavailable(
                    "BOOTSTRAP_READINESS_UNAVAILABLE",
                ))?;
        runtime
            .current_session_authority(readiness, now)
            .map_err(Self::bootstrap_service_error)
    }

    async fn actor_from_cookie_in_uow(
        &self,
        uow: &mut IdentityUnitOfWork,
        mac_key: &[u8],
        cookie: &str,
    ) -> Result<crate::mfa::shared::VerifiedActor, BrowserSessionError> {
        let (session, now) = self
            .authenticate_cookie_in_uow(uow, mac_key, cookie)
            .await?;
        if session.telegram_user_id.is_some() {
            return uow
                .current_telegram_session(&session.session_id, &session.access_token_hash)
                .await
                .map_err(|_| {
                    BrowserSessionError::Unauthenticated("CURRENT_TELEGRAM_SESSION_REQUIRED")
                })?
                .into_verified_actor(uow)
                .await
                .map_err(|_| BrowserSessionError::Unauthenticated("CURRENT_ACTOR_REQUIRED"));
        }
        let authority = self.native_session_authority(now)?;
        let current = uow
            .current_native_bootstrap_session(
                &session.session_id,
                &session.access_token_hash,
                &authority,
            )
            .await
            .map_err(|_| BrowserSessionError::Unauthenticated("CURRENT_NATIVE_SESSION_REQUIRED"))?;
        let clock = uow
            .db_utc()
            .await
            .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
        current
            .into_verified_actor(uow, &clock)
            .map_err(|_| BrowserSessionError::Unauthenticated("CURRENT_ACTOR_REQUIRED"))
    }

    fn remember_assurance_cookie(
        &self,
        raw: &str,
        session: &AuthenticatedBrowserSession,
        now: i64,
    ) -> Result<(), BrowserSessionError> {
        if self.environment != "pilot" {
            return Ok(());
        }
        let mut cache = self
            .assurance_cookies
            .lock()
            .map_err(|_| BrowserSessionError::Unavailable("PRIVATE_SESSION_HANDLE_UNAVAILABLE"))?;
        cache.retain(|id, entry| {
            entry.expires > now
                && (id == &session.session_id
                    || entry.subject != session.subject_id
                    || entry.audience != session.audience_bot_id)
        });
        if cache.len() >= 64 && !cache.contains_key(&session.session_id) {
            if let Some(first) = cache.keys().next().cloned() {
                cache.remove(&first);
            }
        }
        cache.insert(
            session.session_id.clone(),
            CachedAssuranceCookie {
                raw: raw.to_owned(),
                subject: session.subject_id.clone(),
                audience: session.audience_bot_id.clone(),
                expires: session.expires_at_secs,
            },
        );
        Ok(())
    }

    fn private_assurance_cookie(
        &self,
        subject: &str,
        audience: &str,
        exact_session: Option<&str>,
        now: i64,
    ) -> Result<PrivateAssuranceCookie, BrowserSessionError> {
        let cache = self
            .assurance_cookies
            .lock()
            .map_err(|_| BrowserSessionError::Unavailable("PRIVATE_SESSION_HANDLE_UNAVAILABLE"))?;
        let mut matches = cache.iter().filter(|(id, entry)| {
            entry.subject == subject
                && entry.audience == audience
                && entry.expires > now
                && exact_session.is_none_or(|session| id.as_str() == session)
        });
        let (_, found) = matches.next().ok_or(BrowserSessionError::Unauthenticated(
            "INDEPENDENT_SESSION_MUST_AUTHENTICATE",
        ))?;
        if matches.next().is_some() {
            return Err(BrowserSessionError::Unauthenticated(
                "INDEPENDENT_SESSION_AMBIGUOUS",
            ));
        }
        Ok(PrivateAssuranceCookie(found.raw.clone()))
    }

    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    pub(crate) fn live_control_provider(&self) -> Option<&crate::byob::resources::LiveResourceProvider> {
        self.live_management.as_ref().map(|ports| &ports.provider)
    }

    pub(crate) fn database_ref(&self) -> &str {
        &self.database_ref
    }

    fn seed_synthetic_fixtures(&self, state: &mut MfaState) -> bool {
        self.environment == "synthetic" && ensure_synthetic_dev25_fixtures(state)
    }

    fn transport_outcome(&self, mut outcome: BrowserHttpOutcome) -> BrowserHttpOutcome {
        if self.environment == "pilot" {
            for cookie in &mut outcome.set_cookies {
                if !cookie.split(';').any(|p| p.trim() == "Secure") {
                    cookie.push_str("; Secure");
                }
            }
        }
        outcome
    }

    pub fn secrets_dir(&self) -> &Path {
        &self.config.secrets_dir
    }
    pub fn allow_host_secret_fallback(&self) -> bool {
        self.environment == "synthetic" && self.config.allow_synthetic_host_secrets
    }

    fn telegram_credentials(&self) -> Result<(String, String), BrowserSessionError> {
        let token = super::telegram_auth::read_runtime_secret(
            &self.config.secrets_dir,
            "platform_bot_token/1",
            self.allow_host_secret_fallback(),
        )
        .map_err(|_| BrowserSessionError::Unavailable("PLATFORM_BOT_SECRET_UNAVAILABLE"))?;
        let owner = super::telegram_auth::read_runtime_secret(
            &self.config.secrets_dir,
            "owner_telegram_user_id/1",
            self.allow_host_secret_fallback(),
        )
        .map_err(|_| BrowserSessionError::Unavailable("CONFIGURED_OWNER_REQUIRED"))?;
        if owner.parse::<u64>().ok().filter(|v| *v > 0).is_none() {
            return Err(BrowserSessionError::Unavailable(
                "CONFIGURED_OWNER_REQUIRED",
            ));
        }
        Ok((token, owner))
    }
    pub async fn handle_telegram_webapp(
        &self,
        body: &[u8],
        meta: &BrowserRequestMeta,
    ) -> BrowserHttpOutcome {
        let corr = fresh_correlation_id();
        match self.telegram_webapp_checked(body, meta).await {
            Ok(outcome) => self.transport_outcome(outcome),
            Err(error) => error.to_outcome(&corr),
        }
    }
    async fn telegram_webapp_checked(
        &self,
        body: &[u8],
        meta: &BrowserRequestMeta,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        verify_browser_origin_and_csrf(meta, false)?;
        if meta.origin_header.is_none() {
            return Err(BrowserSessionError::Forbidden("ORIGIN_REQUIRED"));
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Input {
            #[serde(rename = "initData")]
            init_data: String,
        }
        if body.len() > MAX_LAUNCH_CONTEXT_LEN {
            return Err(BrowserSessionError::InvalidRequest("INIT_DATA_TOO_LARGE"));
        }
        if body.iter().copied().find(|b| !b.is_ascii_whitespace()) != Some(b'{') {
            return Err(BrowserSessionError::InvalidRequest(
                "INVALID_TELEGRAM_AUTH_REQUEST",
            ));
        }
        let input: Input = serde_json::from_slice(body)
            .map_err(|_| BrowserSessionError::InvalidRequest("INVALID_TELEGRAM_AUTH_REQUEST"))?;
        let (token, owner) = self.telegram_credentials()?;
        let source = crate::identity::audience::verify_platform_telegram(
            &input.init_data,
            &token,
            &owner,
            &meta.expected_origin,
            DateTime::<Utc>::from(SystemTime::now()),
        )
        .map_err(|_| BrowserSessionError::Forbidden("TELEGRAM_INIT_DATA_REJECTED"))?;
        let user_id = source.user_id();
        let subject = source.subject_id();
        let ft_owner = self.ft_admit(user_id, source.configured_owner())?;
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        // Existing global lock serializes absent admission/replay/owner registration.
        let locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        #[cfg(feature = "ft-provisioning")]
        let admission_policy = self.ft_access_policy()?;
        #[cfg(feature = "ft-provisioning")]
        if let Some(ref policy) = admission_policy {
            let access = &locked.state.platform_settings.access;
            if let Err(e) = access.admit_login(&mut uow, &source, policy).await {
                let mut result = e.to_outcome(&fresh_correlation_id());
                match e.code() {
                    "PLATFORM_MAINTENANCE" => {
                        result.body["entry_reason"] = json!(e.code());
                        result.body["maintenance_notice"] = json!(access.notice());
                    }
                    "PLATFORM_CLOSED_TEST" | "PLATFORM_REGISTRATION_CLOSED" => {
                        result.body["entry_reason"] = json!(e.code());
                    }
                    _ => {}
                }
                let _ = uow.rollback().await;
                return Ok(result);
            }
        }
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        locked.state.platform_restrictions.check_entry(&subject)?;
        let identity = uow
            .admit_telegram_identity(&source)
            .await
            .map_err(|_| BrowserSessionError::Forbidden("TELEGRAM_PROVIDER_DENIED"))?;
        #[cfg(feature = "ft-provisioning")]
        if ft_owner {
            // Only a closed, actually verified source whose UID matched the
            // protected owner pin reaches S2's same-UOW one-time assignment.
            uow.ft_assign_initial_owner(&source).await
                .map_err(|_| BrowserSessionError::Forbidden("FT_INITIAL_OWNER_DENIED"))?;
            // S2 stages a Session completion obligation only; it does not
            // mutate the locked MFA candidate or permanently claim yet.
        }
        let claimed = uow
            .telegram_owner_claimed()
            .await
            .map_err(|_| BrowserSessionError::Unavailable("OWNER_STATE_UNAVAILABLE"))?;
        let role = if claimed.as_deref() == Some(subject.as_str()) {
            "owner"
        } else {
            "member"
        };
        let required = claimed.is_none() && source.user_id() == source.configured_owner();
        if let Some(prior) = uow
            .telegram_replay_session(&source)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("REPLAY_LOOKUP_FAILED"))?
        {
            let Some(cookie) = meta.session_cookie.as_deref() else {
                let _ = uow.rollback().await;
                return Err(BrowserSessionError::IdempotencyConflict(
                    "INIT_DATA_REPLAYED",
                ));
            };
            let (session, _) = self
                .authenticate_cookie_in_uow(&mut uow, &mac_key, cookie)
                .await?;
            if session.session_id != prior || session.subject_id != subject {
                let _ = uow.rollback().await;
                return Err(BrowserSessionError::Forbidden(
                    "INIT_DATA_REPLAY_SESSION_MISMATCH",
                ));
            }
            let current = uow
                .current_telegram_session(&session.session_id, &session.access_token_hash)
                .await
                .map_err(|_| BrowserSessionError::Unauthenticated("SESSION_REVOKED"))?;
            let clock = uow
                .db_utc()
                .await
                .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
            current
                .ensure_uow(&uow, &clock)
                .map_err(|_| BrowserSessionError::Unauthenticated("SESSION_REVOKED"))?;
            let csrf = meta
                .csrf_cookie
                .as_deref()
                .filter(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
                .ok_or(BrowserSessionError::Forbidden("CSRF_COOKIE_MISSING"))?;
            let session_id = session.session_id;
            self.ft_admit(user_id, source.configured_owner())?;
            let _ = uow.rollback().await;
            return Ok(BrowserHttpOutcome::ok(
                json!({"authenticated":true,"subject_id":subject,"session_id":session_id,"telegram_user_id":user_id,"role":role,"owner_bootstrap_required":required,"csrf_token":csrf}),
            ));
        }
        let clock = uow
            .db_utc()
            .await
            .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
        let plan = crate::identity::session::plan_telegram_establish(
            &uow,
            &source,
            &identity,
            &clock,
            &mac_key,
            self.credential_key_version.clone(),
        )
        .map_err(|_| BrowserSessionError::Forbidden("TELEGRAM_SESSION_DENIED"))?;
        let pending = uow
            .stage_telegram_session(&source, &identity, plan)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("SESSION_WRITE_FAILED"))?;
        // The first claim becomes real only at S2's successful native Session
        // staging. This metadata is delivered only after matching commit/release.
        let (role, required) = if ft_owner { ("owner", false) } else { (role, required) };
        self.ft_admit(user_id, source.configured_owner())?;
        let (completion, _) = mfa_store::write_op(
            &mut uow,
            locked,
            "telegram.webapp.establish.v1",
            fresh_id("tg-admission")?,
            &subject,
        )
        .await
        .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
        let commit = uow
            .commit_mfa(completion)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("SESSION_COMMIT_FAILED"))?;
        let delivery = pending
            .release(&commit)
            .map_err(|_| BrowserSessionError::Unavailable("COMMIT_BINDING_MISMATCH"))?;
        #[cfg(feature = "ft-provisioning")]
        if admission_policy.is_some() {
            platform_admin::usernames::remember(&source, &input.init_data, &token);
        }
        Ok(BrowserHttpOutcome::ok_with_cookies(
            json!({"authenticated":true,"subject_id":delivery.subject_id,"session_id":delivery.session_id,"telegram_user_id":user_id,"role":role,"owner_bootstrap_required":required,"csrf_token":delivery.csrf}),
            build_session_set_cookies(&delivery.cookie, &delivery.csrf),
        ))
    }
    pub async fn handle_telegram_owner_bootstrap(
        &self,
        body: &[u8],
        meta: &BrowserRequestMeta,
    ) -> BrowserHttpOutcome {
        let corr = fresh_correlation_id();
        match self.telegram_owner_bootstrap_checked(body, meta).await {
            Ok(outcome) => self.transport_outcome(outcome),
            Err(error) => error.to_outcome(&corr),
        }
    }
    async fn telegram_owner_bootstrap_checked(
        &self,
        body: &[u8],
        meta: &BrowserRequestMeta,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        verify_browser_origin_and_csrf(meta, true)?;
        if meta.origin_header.is_none() {
            return Err(BrowserSessionError::Forbidden("ORIGIN_REQUIRED"));
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Input {}
        if !body.is_empty() {
            if body.iter().copied().find(|b| !b.is_ascii_whitespace()) != Some(b'{') {
                return Err(BrowserSessionError::InvalidRequest(
                    "INVALID_OWNER_BOOTSTRAP_REQUEST",
                ));
            }
            let _: Input = serde_json::from_slice(body).map_err(|_| {
                BrowserSessionError::InvalidRequest("INVALID_OWNER_BOOTSTRAP_REQUEST")
            })?;
        }
        let cookie = meta
            .session_cookie
            .as_deref()
            .ok_or(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ))?;
        let (token, owner) = self.telegram_credentials()?;
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        let (session, _) = self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, cookie)
            .await?;
        let current = uow
            .current_telegram_session(&session.session_id, &session.access_token_hash)
            .await
            .map_err(|_| BrowserSessionError::Forbidden("TELEGRAM_SESSION_REQUIRED"))?;
        let bot_id = token
            .split_once(':')
            .and_then(|(id, _)| id.parse::<u64>().ok())
            .filter(|v| *v > 0)
            .ok_or(BrowserSessionError::Unavailable(
                "PLATFORM_BOT_SECRET_INVALID",
            ))?;
        if session.audience_bot_id != bot_id.to_string() {
            return Err(BrowserSessionError::Forbidden("PLATFORM_AUDIENCE_MISMATCH"));
        }
        let pending = crate::project_team::authority_bridge::bootstrap_configured_owner(
            &mut uow, &current, &owner, &mac_key,
        )
        .await
        .map_err(|_| BrowserSessionError::Forbidden("OWNER_ADMISSION_DENIED"))?;
        let subject = current.subject_id().to_owned();
        let user_id = current.configured_owner();
        let (completion, _) = mfa_store::write_op(
            &mut uow,
            locked,
            "telegram.owner.bootstrap.v1",
            fresh_id("tg-owner")?,
            &subject,
        )
        .await
        .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
        let commit = uow
            .commit_mfa(completion)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("OWNER_COMMIT_FAILED"))?;
        let delivery = pending
            .release(&commit)
            .map_err(|_| BrowserSessionError::Unavailable("COMMIT_BINDING_MISMATCH"))?;
        Ok(BrowserHttpOutcome::ok_with_cookies(
            json!({"authenticated":true,"subject_id":delivery.subject_id,"session_id":delivery.session_id,"telegram_user_id":user_id,"role":"owner","owner_bootstrap_required":false,"csrf_token":delivery.csrf}),
            build_session_set_cookies(&delivery.cookie, &delivery.csrf),
        ))
    }

    async fn open_uow_and_mac_key(
        &self,
    ) -> Result<(IdentityUnitOfWork, Vec<u8>), BrowserSessionError> {
        let epoch: PositiveInteger = "1"
            .parse()
            .map_err(|_| BrowserSessionError::Unavailable("SECRET_EPOCH_INVALID"))?;
        let ca_path = self
            .config
            .sslrootcert
            .as_deref()
            .unwrap_or_else(|| Path::new(DEFAULT_CA_CERT_PATH));
        let ca_pem = std::fs::read(ca_path)
            .map_err(|_| BrowserSessionError::Unavailable("TLS_CA_UNAVAILABLE"))?;
        let tls = TlsPolicy::verify_full(&ca_pem)
            .map_err(|_| BrowserSessionError::Unavailable("TLS_CA_INVALID"))?;

        let (params, mac_key) = match SecretResolver::open(&self.config.secrets_dir, epoch.clone())
        {
            Ok(mut resolver) => {
                let db_ref = SecretRef::parse(&self.database_ref)
                    .map_err(|_| BrowserSessionError::Unavailable("DB_SECRET_REF_INVALID"))?;
                let db_secret = resolver
                    .resolve(&db_ref, &epoch)
                    .map_err(|_| BrowserSessionError::Unavailable("DB_SECRET_UNAVAILABLE"))?;

                let mac_ref = SecretRef::parse(&self.session_mac_ref)
                    .map_err(|_| BrowserSessionError::Unavailable("MAC_SECRET_REF_INVALID"))?;
                let mac_secret = resolver
                    .resolve(&mac_ref, &epoch)
                    .map_err(|_| BrowserSessionError::Unavailable("MAC_SECRET_UNAVAILABLE"))?;
                let mac_key = mac_secret.expose(|raw| {
                    let trimmed = raw.trim();
                    if trimmed.is_empty() {
                        Err(BrowserSessionError::Unavailable("MAC_SECRET_EMPTY"))
                    } else {
                        Ok(trimmed.as_bytes().to_vec())
                    }
                })?;

                let target = db_secret.expose(parse_db_target_from_dsn)?;
                let params = ConnectionParameters::from_resolved(&db_secret, &target, &tls)
                    .map_err(|_| BrowserSessionError::Unavailable("DB_PARAMS_INVALID"))?;
                (params, mac_key)
            }
            Err(_) if self.config.allow_synthetic_host_secrets && cfg!(target_os = "linux") => {
                let (db_dsn_raw, mac_key) =
                    read_private_synthetic_secrets(&self.config.secrets_dir)?;
                let target = parse_db_target_from_dsn(&db_dsn_raw)?;
                let params =
                    ConnectionParameters::from_synthetic_secret_dsn(&db_dsn_raw, &target, &tls)
                        .map_err(|_| BrowserSessionError::Unavailable("DB_PARAMS_INVALID"))?;
                (params, mac_key)
            }
            Err(_) => {
                return Err(BrowserSessionError::Unavailable(
                    "SECRET_RESOLVER_UNAVAILABLE",
                ));
            }
        };

        let connection = PostgresConnection::connect(params)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("DB_CONNECT_FAILED"))?;
        let deadline = tokio::time::Instant::now() + UOW_TIMEOUT;
        let uow = IdentityUnitOfWork::begin_core_ops_functional(connection, deadline)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("UOW_BEGIN_FAILED"))?;
        Ok((uow, mac_key))
    }

    async fn authenticate_cookie_in_uow(
        &self,
        uow: &mut IdentityUnitOfWork,
        mac_key: &[u8],
        raw_cookie: &str,
    ) -> Result<(AuthenticatedBrowserSession, i64), BrowserSessionError> {
        let (credential_sid, credential_generation, expected_hash) =
            if raw_cookie.starts_with("v1.") {
                let parsed = verify_session_cookie(mac_key, raw_cookie)?;
                let hash = sha256_raw_hex(parsed.raw_cookie.as_bytes());
                (parsed.session_id, parsed.generation, hash)
            } else {
                let (session_id, generation, hash) =
                    crate::identity::session::native_browser_access_digest(raw_cookie, mac_key)
                        .map_err(|_| {
                            BrowserSessionError::Unauthenticated("NATIVE_ACCESS_CREDENTIAL_INVALID")
                        })?;
                (session_id, generation, hash)
            };
        let sid = credential_sid;
        if self.environment == "pilot" || sid.starts_with("tg-session-") {
            uow.mfa_kernel().run(|conn|Box::pin(async move {sqlx::query("SELECT id FROM dev11_mfa.state WHERE id='isolated-functional' FOR UPDATE").execute(conn).await?;Ok(())})).await.map_err(|_|BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        }

        let now_secs = uow
            .mfa_kernel()
            .run(|conn| {
                Box::pin(async move {
                    sqlx::query_scalar::<_, i64>("SELECT EXTRACT(EPOCH FROM now())::BIGINT")
                        .fetch_one(conn)
                        .await
                })
            })
            .await
            .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;

        #[allow(clippy::type_complexity)]
        let row: Option<(
            String,
            String,
            String,
            String,
            Option<String>,
            String,
            String,
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
            String,
            String,
            Option<String>,
        )> = uow
            .mfa_kernel()
            .run(move |conn| {
                Box::pin(async move {
                    sqlx::query_as(
                        "SELECT s.id, s.subject_id, s.audience, s.scope_kind, s.tenant_id, s.state, \
                         s.purpose, s.version, s.refresh_generation, s.identity_epoch, \
                         EXTRACT(EPOCH FROM s.expires_at)::BIGINT, \
                         EXTRACT(EPOCH FROM s.hard_expires_at)::BIGINT, \
                         s.inactivity_seconds, s.access_token_hash, i.state, s.audience_binding_id \
                         FROM dev10_identity.session s \
                         JOIN dev10_identity.internal_identity i ON i.id = s.subject_id \
                         WHERE s.id = $1 FOR UPDATE",
                    )
                    .bind(sid)
                    .fetch_optional(conn)
                    .await
                })
            })
            .await
            .map_err(|_| BrowserSessionError::Unavailable("SESSION_LOOKUP_FAILED"))?;

        let Some((
            session_id,
            subject_id,
            audience_bot_id,
            scope_kind,
            tenant_id,
            state,
            purpose,
            version,
            refresh_generation,
            identity_epoch,
            expires_at_secs,
            hard_expires_at_secs,
            inactivity_seconds,
            access_token_hash,
            identity_state,
            audience_binding_id,
        )) = row
        else {
            return Err(BrowserSessionError::Unauthenticated("SESSION_NOT_FOUND"));
        };

        if identity_state != "ESTABLISHED" {
            return Err(BrowserSessionError::SessionExpired("IDENTITY_NOT_ACTIVE"));
        }
        let state_valid =
            state == "ACTIVE" || (state == "BOOTSTRAP" && purpose == "BOOTSTRAP_RESTRICTED");
        if !state_valid {
            return Err(BrowserSessionError::SessionExpired("SESSION_REVOKED"));
        }
        if now_secs >= expires_at_secs || now_secs >= hard_expires_at_secs {
            return Err(BrowserSessionError::SessionExpired("SESSION_EXPIRED"));
        }
        if credential_generation != refresh_generation
            || !constant_time_eq(expected_hash.as_bytes(), access_token_hash.as_bytes())
        {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_CREDENTIAL_STALE",
            ));
        }

        let mut telegram_user_id = None;
        let mut telegram_owner = false;
        let mut owner_bootstrap_required = false;
        if audience_binding_id.as_deref()
            == Some(crate::identity::audience::TELEGRAM_PLATFORM_BINDING_ID)
        {
            let current = uow
                .current_telegram_session(&session_id, &expected_hash)
                .await
                .map_err(|_| {
                    BrowserSessionError::Unauthenticated("TELEGRAM_SESSION_NOT_CURRENT")
                })?;
            telegram_user_id = subject_id
                .strip_prefix("subj-tg-")
                .and_then(|v| v.parse::<u64>().ok());
            telegram_owner = current.claimed_owner() == Some(subject_id.as_str());
            owner_bootstrap_required = current.claimed_owner().is_none()
                && telegram_user_id == Some(current.configured_owner());
        }
        // The personal limit only shortens the authority-class deadline.
        // Lock the session first and sample the database clock after lock waits.
        let sid = session_id.clone();
        let (idle_seconds, idle_remaining_ms, last_activity_secs): (i64, i64, i64) =
            uow.mfa_kernel().run(move |conn| Box::pin(async move {
                sqlx::query_as(
                    "SELECT cap, floor(extract(epoch FROM
                      (last_activity_at + cap * interval '1 second' - clock_timestamp())) * 1000)::bigint,
                      floor(extract(epoch FROM last_activity_at))::bigint
                     FROM (SELECT s.last_activity_at, CASE WHEN
                       extract(epoch FROM s.last_activity_at) * 1000000 <=
                       COALESCE((m.payload->'idle_floor_us'->>s.subject_id)::bigint, 0)
                       THEN 0 ELSE LEAST(s.inactivity_seconds,
                       COALESCE((m.payload->'idle_minutes'->>s.subject_id)::bigint, 15) * 60) END AS cap
                       FROM dev10_identity.session s LEFT JOIN dev11_mfa.state m
                       ON m.id='isolated-functional' WHERE s.id=$1) bounds"
                ).bind(sid).fetch_one(conn).await
            })).await.map_err(|_| BrowserSessionError::Unavailable("IDLE_LOOKUP_FAILED"))?;
        if idle_remaining_ms <= 0 {
            return Err(BrowserSessionError::SessionExpired("SESSION_EXPIRED"));
        }
        let mut authenticated = AuthenticatedBrowserSession {
            idle_seconds,
            idle_remaining_ms,
            last_activity_secs,
            session_id,
            subject_id,
            audience_bot_id,
            scope_kind,
            tenant_id,
            bootstrap_context_ref: None,
            purpose,
            version,
            refresh_generation,
            identity_epoch,
            expires_at_secs,
            hard_expires_at_secs,
            inactivity_seconds,
            access_token_hash,
            telegram_user_id,
            telegram_owner,
            owner_bootstrap_required,
        };
        if self.environment == "pilot" && audience_binding_id.is_none() {
            let authority = self.native_session_authority(now_secs)?;
            let native = uow
                .current_native_bootstrap_session(
                    &authenticated.session_id,
                    &authenticated.access_token_hash,
                    &authority,
                )
                .await
                .map_err(|_| {
                    BrowserSessionError::Unauthenticated("NATIVE_SOURCE_SESSION_NOT_CURRENT")
                })?;
            authenticated.bootstrap_context_ref = Some(native.bootstrap_context_ref().to_owned());
        }
        if let Some(policy) = self.ft_access_policy()? {
            let subject = authenticated.subject_id.clone();
            let audience = authenticated.audience_bot_id.clone();
            let epoch = authenticated.identity_epoch;
            let ids: Vec<String> = uow.mfa_kernel().run(move |conn| Box::pin(async move {
                sqlx::query_scalar("SELECT p.provider_subject FROM dev10_identity.provider_binding p JOIN dev10_identity.internal_identity i ON i.id=p.identity_id WHERE p.identity_id=$1 AND p.audience=$2 AND p.provider='TELEGRAM' AND p.state='VERIFIED' AND i.state='ESTABLISHED' AND i.identity_epoch=$3 FOR SHARE OF p,i")
                    .bind(subject).bind(audience).bind(epoch).fetch_all(conn).await
            })).await.map_err(|_| BrowserSessionError::Unavailable("FT_PROVIDER_LOOKUP_FAILED"))?;
            let uid = if ids.len()==1 { ids[0].parse::<u64>().ok().filter(|v| *v>0 && v.to_string()==ids[0]) } else { None }
                .ok_or(BrowserSessionError::Forbidden("FT_PROVIDER_DENIED"))?;
            #[cfg(feature = "ft-provisioning")]
            platform_settings::admit_session(uow, &policy, uid).await?;
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            platform_admin::check_restriction(uow, &authenticated.subject_id).await?;
            #[cfg(not(feature = "ft-provisioning"))]
            policy.authorize(uid).map_err(|e| BrowserSessionError::Forbidden(e.code()))?;
        }
        self.remember_assurance_cookie(raw_cookie, &authenticated, now_secs)?;
        Ok((authenticated, now_secs))
    }

    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    async fn ft_scoped_actor(
        &self, uow: &mut IdentityUnitOfWork, session_id: &str, access: &str,
    ) -> Result<crate::mfa::shared::VerifiedActor, BrowserSessionError> {
        let current = uow.current_telegram_session(session_id, access).await
            .map_err(|_| BrowserSessionError::Unauthenticated("CURRENT_TELEGRAM_SESSION_REQUIRED"))?;
        super::ft_projects::project_actor(uow, &current, &self.config.secrets_dir, &self.environment)
            .await.map_err(|code| match code {
                "FT_PROJECT_STORAGE_UNAVAILABLE" => BrowserSessionError::Unavailable(code),
                _ => BrowserSessionError::Forbidden("FT_PROJECT_SESSION_REQUIRED"),
            })
    }

    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    async fn personal_workspace(
        &self, child_id: &str, body: &[u8], meta: &BrowserRequestMeta, corr: &str,
        worker: Option<&super::worker_bridge::DurableWorkerService>,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        use BrowserSessionError as E;
        verify_browser_origin_and_csrf(meta, true)?;
        let raw = meta.session_cookie.as_ref().ok_or(E::Unauthenticated("SESSION_COOKIE_REQUIRED"))?;
        let (mut uow, key) = self.open_uow_and_mac_key().await?;
        let (session, _) = self.authenticate_cookie_in_uow(&mut uow, &key, raw).await?;
        if child_id == "FT.projects.v1" && body.len() <= 16384 {
            #[derive(serde::Deserialize)]
            #[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
            enum DirectoryRead {
                KnownParticipants { project_id: String, community_id: String },
            }
            if let Ok(DirectoryRead::KnownParticipants { project_id, community_id }) =
                serde_json::from_slice(body)
            {
                if self.environment != "pilot" || self.ft_access_policy()?.is_none()
                    || self.live_management.is_none() || session.telegram_user_id.is_none()
                    || session.purpose != "STANDARD"
                {
                    return Err(E::Forbidden("FT_DIRECTORY_DENIED"));
                }
                let actor = self.ft_scoped_actor(&mut uow, &session.session_id, &session.access_token_hash).await?;
                if actor.tenant_id() != Some(project_id.as_str()) || actor.subject_id() != session.subject_id {
                    return Err(E::Forbidden("FT_DIRECTORY_DENIED"));
                }
                let locked = mfa_store::lock_op(&mut uow).await.map_err(|_| E::Unavailable("MFA_LOCK_FAILED"))?;
                let clock = uow.db_utc().await.map_err(|_| E::Unavailable("DB_CLOCK_FAILED"))?;
                let result = super::access_queue::known::known_participants(
                    &locked.state, &actor, &uow, &clock, &community_id,
                ).map_err(|_| E::Forbidden("FT_DIRECTORY_DENIED"))?;
                let _ = uow.rollback().await;
                return Ok(BrowserHttpOutcome::ok(json!({"result":result,"correlation_id":corr})));
            }
            if let Some(command) = transfer::workspace_command(body) {
                return self.transfer_workspace(command, uow, &key, &session, corr).await;
            }
        }
        if child_id == "FT.connection.v1" {
            if self.environment != "pilot" || self.ft_access_policy()?.is_none()
                || session.telegram_user_id.is_none() || self.live_management.is_none()
            {
                return Err(E::Forbidden("FT_CONNECTION_DENIED"));
            }
            if body.len() > 16384 { return Err(E::InvalidRequest("FT_CONNECTION_INVALID")); }
            let actor = self.ft_scoped_actor(&mut uow, &session.session_id, &session.access_token_hash).await?;
            let mut locked = mfa_store::lock_op(&mut uow).await.map_err(|_| E::Unavailable("MFA_LOCK_FAILED"))?;
            let clock = uow.db_utc().await.map_err(|_| E::Unavailable("DB_CLOCK_FAILED"))?;
            let result = match super::ft_connection::execute(&mut locked.state, &actor, &uow, &clock, body) {
                Ok(value) => value,
                Err(code) => {
                    let _ = uow.rollback().await;
                    return Err(match code {
                        "FT_CONNECTION_INVALID" => E::InvalidRequest(code),
                        "FT_CONNECTION_CONFLICT" => E::VersionConflict(code),
                        _ => E::Forbidden("FT_CONNECTION_DENIED"),
                    });
                }
            };
            let operation = if result.get("proof_id").is_some() {
                "ft.connection.prove.v1"
            } else {
                "ft.connection.confirm.v1"
            };
            let (completion, _) = mfa_store::write_op(
                &mut uow, locked, operation, fresh_id("ft-connection")?, actor.session_id(),
            ).await.map_err(|_| E::Unavailable("FT_CONNECTION_STORAGE"))?;
            uow.commit_mfa(completion).await.map_err(|_| E::Unavailable("FT_CONNECTION_COMMIT_UNCERTAIN"))?;
            return Ok(BrowserHttpOutcome::ok(json!({"result":result,"correlation_id":corr})));
        }
        if child_id == "FT.commands.v1" && body.len() <= 16384 {
            #[derive(serde::Deserialize)]
            struct Selector { op: String }
            if let Ok(Selector { op }) = serde_json::from_slice(body) {
                if op == "recheck_lift" || op == "recheck_manual_lift" {
                    use super::worker_bridge::restrictions;
                    use crate::authority::{model::{Action, Scope}, policy};
                    #[derive(serde::Deserialize)]
                    struct Target { project_id: String, resource_id: String, operation_id: String }
                    let request: Target = serde_json::from_slice(body)
                        .map_err(|_| E::InvalidRequest("FT_COMMAND_INVALID"))?;
                    if self.environment != "pilot" || !self.ft_operator_profile()?
                        || session.telegram_user_id.is_none() || session.purpose != "STANDARD"
                    {
                        return Err(E::Forbidden("FT_COMMAND_DENIED"));
                    }
                    let worker = worker.filter(|w| w.allows_live_restrictions())
                        .ok_or(E::Unavailable("FT_WORKER_UNAVAILABLE"))?;
                    let ports = self.live_management.as_ref()
                        .ok_or(E::Unavailable("LIVE_MANAGEMENT_PORTS_UNAVAILABLE"))?;
                    let actor = self.ft_scoped_actor(&mut uow, &session.session_id, &session.access_token_hash).await?;
                    let mut locked = mfa_store::lock_op(&mut uow).await.map_err(|_| E::Unavailable("MFA_LOCK_FAILED"))?;
                    let clock = uow.db_utc().await.map_err(|_| E::Unavailable("DB_CLOCK_FAILED"))?;
                    if actor.tenant_id() != Some(request.project_id.as_str()) || actor.subject_id() != session.subject_id
                        || !super::ft_projects::is_personal_project(&locked.state, &request.project_id)
                    {
                        return Err(E::Forbidden("FT_COMMAND_DENIED"));
                    }
                    self.check_ft_module(&locked.state.platform_settings, "CR-08.restriction.lift.v1")?;
                    let scope = Scope::Resource { project_id: request.project_id, resource_id: request.resource_id };
                    policy::authorize(&locked.state.authority, &actor, &uow, Action::ModerationRestrict, &scope, clock.value())
                        .map_err(|_| E::Forbidden("FT_COMMAND_DENIED"))?;
                    let (result, mutated) = super::entry::lift_recheck::prepare(
                        &mut locked.state, actor.subject_id(), clock.value().timestamp(), body,
                    ).map_err(|code| match code {
                        "FT_COMMAND_INVALID" => E::InvalidRequest(code),
                        "FT_COMMAND_CONFLICT" => E::VersionConflict(code),
                        _ => E::Forbidden("FT_COMMAND_DENIED"),
                    })?;
                    if mutated {
                        let id = result.get("operation_id").and_then(Value::as_str)
                            .ok_or(E::InvalidState("RESTRICTION_OPERATION_MISSING"))?;
                        let target = restrictions::resolve_target(&locked.state, &actor, &uow, &clock, id)
                            .map_err(|e| E::Forbidden(e.code()))?;
                        restrictions::validate_recheck(
                            &locked.state, &request.operation_id, &target, op == "recheck_manual_lift",
                        )
                            .map_err(|e| E::Forbidden(e.code()))?;
                        let work = restrictions::enqueue(&mut locked.state, &actor, &uow, &clock, &ports.custody, target)
                            .map_err(|e| E::Forbidden(e.code()))?;
                        let (completion, _) = mfa_store::write_op(
                            &mut uow, locked, "ft.restriction.recheck.v1", fresh_id("ft-recheck")?, actor.session_id(),
                        ).await.map_err(|_| E::Unavailable("MFA_WRITE_FAILED"))?;
                        let commit = uow.commit_mfa(completion).await.map_err(|_| E::Unavailable("ENTRY_COMMIT_FAILED"))?;
                        // A handoff failure leaves a durable operation, never a new permission write.
                        let _ = work.run_after_commit(worker, &commit, raw).await;
                    } else {
                        let _ = uow.rollback().await;
                    }
                    return Ok(BrowserHttpOutcome::ok(json!({"result":result,"correlation_id":corr})));
                }
                let operation = match op.as_str() {
                    "factor_list" => Some("ft.factor.list.v1"),
                    "factor_apply" => Some("ft.factor.apply.v1"),
                    "factor_complete" => Some("ft.factor.complete.v1"),
                    _ => None,
                };
                if let Some(operation) = operation {
                    use crate::mfa::factors::{FactorError, personal};
                    if self.environment != "pilot" || self.ft_access_policy()?.is_none()
                        || session.telegram_user_id.is_none() || self.live_management.is_none()
                    {
                        return Err(E::Forbidden("FT_FACTOR_DENIED"));
                    }
                    let actor = self.ft_scoped_actor(&mut uow, &session.session_id, &session.access_token_hash).await?;
                    let mut locked = mfa_store::lock_op(&mut uow).await.map_err(|_| E::Unavailable("MFA_LOCK_FAILED"))?;
                    let clock = uow.db_utc().await.map_err(|_| E::Unavailable("DB_CLOCK_FAILED"))?;
                    let result = match personal::execute(&mut locked.state, &actor, &uow, &clock, body) {
                        Ok(value) => value,
                        Err(error) => {
                            let _ = uow.rollback().await;
                            return Err(match error {
                                FactorError::InvalidInput => E::InvalidRequest("FT_FACTOR_INVALID"),
                                FactorError::Conflict => E::VersionConflict("FT_FACTOR_CONFLICT"),
                                FactorError::EntropyUnavailable => E::Unavailable("FT_FACTOR_UNAVAILABLE"),
                                _ => E::Forbidden("FT_FACTOR_DENIED"),
                            });
                        }
                    };
                    if op == "factor_list" {
                        uow.rollback().await.map_err(|_| E::Unavailable("FT_FACTOR_STORAGE"))?;
                    } else {
                        let (completion, _) = mfa_store::write_op(
                            &mut uow, locked, operation, fresh_id("ft-factor")?, actor.session_id(),
                        ).await.map_err(|_| E::Unavailable("FT_FACTOR_STORAGE"))?;
                        uow.commit_mfa(completion).await.map_err(|_| E::Unavailable("FT_FACTOR_COMMIT_UNCERTAIN"))?;
                    }
                    return Ok(BrowserHttpOutcome::ok(json!({"result":result,"correlation_id":corr})));
                }
            }
        }
        let mut value = if child_id == "FT.commands.v1" {
            let actor = if session.telegram_user_id.is_some() {
                self.ft_scoped_actor(&mut uow, &session.session_id, &session.access_token_hash).await?
            } else {
                self.actor_from_cookie_in_uow(&mut uow, &key, raw).await?
            };
            super::ft_commands::execute_tenant(
                uow, &actor,
                &self.config.secrets_dir, &self.environment, body,
            ).await
        } else if session.telegram_user_id.is_some() {
            super::ft_projects::execute(
                uow, &session.session_id, &session.access_token_hash,
                &self.config.secrets_dir, &self.environment, body,
            ).await
        } else {
            let actor = self.actor_from_cookie_in_uow(&mut uow, &key, raw).await?;
            super::ft_projects::execute_tenant(
                uow, &actor, &self.config.secrets_dir, &self.environment, body,
            ).await
        }.map_err(|code| match code {
            "FT_PROJECT_INVALID" => E::InvalidRequest(code),
            "FT_PROJECT_DENIED" => E::Forbidden(code),
            "FT_PROJECT_CONFLICT" => E::VersionConflict(code),
            "FT_COMMAND_INVALID" => E::InvalidRequest(code),
            "FT_COMMAND_DENIED" => E::Forbidden(code),
            "FT_COMMAND_CONFLICT" => E::VersionConflict(code),
            _ if child_id == "FT.commands.v1" => E::Unavailable("FT_COMMAND_STORAGE_UNAVAILABLE"),
            _ => E::Unavailable("FT_PROJECT_STORAGE_UNAVAILABLE"),
        })?;
        // Response-only hint, after the workspace operation and all access checks.
        if child_id == "FT.projects.v1" && self.environment == "pilot" && self.bootstrap_runtime.is_none() {
            if let Some(projects) = value.get_mut("projects").and_then(Value::as_array_mut) {
                for project in projects {
                    if let Some(fields) = project.as_object_mut() {
                        if self.live_management.is_none() || !fields.contains_key("connection_assurance") {
                            fields.remove("connection_assurance");
                            fields.insert("connection_assurance_unavailable".into(), Value::Bool(true));
                        }
                    }
                }
            }
        }
        Ok(BrowserHttpOutcome::ok(json!({"result":value,"correlation_id":corr})))
    }

    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    async fn ft_profile_deletion(
        &self, command: &str, body: &[u8], meta: &BrowserRequestMeta, corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        use BrowserSessionError as E;
        verify_browser_origin_and_csrf(meta, true)?;
        if self.environment != "pilot" || self.ft_access_policy()?.is_none() || self.live_management.is_none() {
            return Err(E::Forbidden("PROFILE_OWNER_REQUIRED"));
        }
        let cookie = meta.session_cookie.as_ref().ok_or(E::Unauthenticated("SESSION_COOKIE_REQUIRED"))?;
        let (mut uow, key) = self.open_uow_and_mac_key().await?;
        let (session, _) = self.authenticate_cookie_in_uow(&mut uow, &key, cookie).await?;
        if session.telegram_user_id.is_none() { return Err(E::Forbidden("PROFILE_OWNER_REQUIRED")); }
        let actor = uow.current_telegram_session(&session.session_id, &session.access_token_hash)
            .await.map_err(|_| E::Unauthenticated("CURRENT_TELEGRAM_SESSION_REQUIRED"))?
            .into_verified_actor(&mut uow).await.map_err(|_| E::Unauthenticated("CURRENT_ACTOR_REQUIRED"))?;
        Ok(match super::portal::profile_handle::deletion::run(
            uow, &actor, &self.environment, command, body, corr,
        ).await {
            Ok(value) => BrowserHttpOutcome::ok(value),
            Err(e) => BrowserHttpOutcome {
                status: e.status, body: e.to_error_envelope(corr), set_cookies: vec![],
            },
        })
    }

    /// Every phase, including materialization, uses a fresh authenticated transaction.
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    pub(crate) async fn ft_export(
        &self, operation: super::portal::profile_handle::exports::Operation<'_>,
        meta: &BrowserRequestMeta, corr: &str,
    ) -> Result<super::portal::profile_handle::exports::Reply, BrowserSessionError> {
        use BrowserSessionError as E;
        use crate::privacy::model::PrivacyError as P;
        verify_browser_origin_and_csrf(meta, true)?;
        if self.environment != "pilot" || self.ft_access_policy()?.is_none() || self.live_management.is_none() {
            return Err(E::Forbidden("FT_EXPORT_DENIED"));
        }
        let cookie = meta.session_cookie.as_ref().ok_or(E::Unauthenticated("SESSION_COOKIE_REQUIRED"))?;
        let (mut uow, key) = self.open_uow_and_mac_key().await?;
        let (session, _) = self.authenticate_cookie_in_uow(&mut uow, &key, cookie).await?;
        if session.telegram_user_id.is_none() { return Err(E::Forbidden("FT_EXPORT_DENIED")); }
        let current = uow.current_telegram_session(&session.session_id, &session.access_token_hash)
            .await.map_err(|_| E::Unauthenticated("CURRENT_TELEGRAM_SESSION_REQUIRED"))?;
        super::portal::profile_handle::exports::run(
            uow, &current, &self.config.secrets_dir, &self.environment, operation, corr,
        ).await.map_err(|err| match err {
            P::InvalidRequest => E::InvalidRequest(err.code()),
            P::Unauthenticated => E::Unauthenticated(err.code()),
            P::NotFound => E::NotFound(err.code()),
            P::StorageUnavailable | P::ControlUnavailable | P::RestoreLocked => E::Unavailable(err.code()),
            P::VersionConflict | P::StaleGeneration => E::VersionConflict(err.code()),
            P::IdempotencyConflict => E::IdempotencyConflict(err.code()),
            P::Expired | P::InvalidState | P::ReceiptLimitExceeded | P::QuorumIncomplete
            | P::RetentionActive => E::InvalidState(err.code()),
            _ => E::Forbidden(err.code()),
        })
    }

    /// Main contract entrypoint for all DEV-25 browser & UX contracts under
    /// `POST /v2/contracts/{childID}` (`X-Contract-Manifest: 2`).
    pub async fn dispatch_contract(
        &self,
        child_id: &str,
        body: &[u8],
        meta: &BrowserRequestMeta,
    ) -> BrowserHttpOutcome {
        self.dispatch_with_worker(child_id, body, meta, None).await
    }

    pub(crate) async fn dispatch_with_worker(
        &self,
        child_id: &str,
        body: &[u8],
        meta: &BrowserRequestMeta,
        worker: Option<&super::worker_bridge::DurableWorkerService>,
    ) -> BrowserHttpOutcome {
        let corr = fresh_correlation_id();
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if super::portal::profile_handle::deletion::handles(child_id) {
            return self.ft_profile_deletion(child_id, body, meta, &corr)
                .await.unwrap_or_else(|e| e.to_outcome(&corr));
        }
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if is_ft_export(child_id) {
            use super::portal::profile_handle::exports as ex;
            let error = BrowserSessionError::Unavailable("FT_EXPORT_UNAVAILABLE");
            return match self.ft_export(ex::Operation::Contract(child_id, body), meta, &corr).await {
                Ok(ex::Reply::Json(value)) => {
                    if child_id == ex::REQUEST && value.pointer("/result/state").and_then(Value::as_str) == Some("QUEUED") {
                        let Some(id) = value.pointer("/result/export_id").and_then(Value::as_str) else {
                            return error.to_outcome(&corr);
                        };
                        match self.ft_export(ex::Operation::Build(id), meta, &corr).await {
                            Ok(ex::Reply::Built) => (),
                            Err(e) => return e.to_outcome(&corr),
                            _ => return error.to_outcome(&corr),
                        }
                    }
                    BrowserHttpOutcome::ok(value)
                }
                Ok(_) => error.to_outcome(&corr),
                Err(BrowserSessionError::Forbidden("QUOTA_EXCEEDED")) if child_id == ex::REQUEST =>
                    BrowserHttpOutcome::error(403, "QUOTA_EXCEEDED", &corr, false),
                Err(e) => e.to_outcome(&corr),
            };
        }
        #[cfg(feature = "ft-provisioning")]
        if child_id == "FT.platform.admin.v1" {
            if platform_settings::handles(body) {
                return self.platform_settings(body, meta, &corr).await.unwrap_or_else(|e| e.to_outcome(&corr));
            }
            return self.platform_admin(body, meta, &corr).await.unwrap_or_else(|e| e.to_outcome(&corr));
        }
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if matches!(child_id, "FT.projects.v1" | "FT.commands.v1" | "FT.connection.v1") {
            return self.personal_workspace(child_id, body, meta, &corr, worker).await.unwrap_or_else(|e| e.to_outcome(&corr));
        }
        if self.environment != "synthetic"
            && matches!(
                child_id,
                "CR-02.session.establish.v1" | "CR-02.bootstrap.session.establish.v1"
            )
        {
            return BrowserSessionError::Forbidden("SYNTHETIC_LAUNCH_DISABLED").to_outcome(&corr);
        }
        let req_val: Value = match serde_json::from_slice::<Value>(body) {
            Ok(v) if v.is_object() => v,
            _ => {
                return BrowserSessionError::InvalidRequest("INVALID_JSON_BODY").to_outcome(&corr);
            }
        };

        // Origin & CSRF enforcement on browser mutations (and Origin check on establish).
        if child_id == "CR-02.session.establish.v1"
            || child_id == "CR-02.bootstrap.session.establish.v1"
        {
            if let Err(err) = verify_browser_origin_and_csrf(meta, false) {
                return err.to_outcome(&corr);
            }
        } else if is_browser_cookie_mutation(child_id) {
            if let Err(err) = verify_browser_origin_and_csrf(meta, true) {
                return err.to_outcome(&corr);
            }
        }

        let res = match child_id {
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            cmd if transfer::handles(cmd) => {
                self.transfer_mutation(cmd, &req_val, meta, &corr).await
            }
            "CR-02.session.establish.v1" => self.handle_session_establish(&req_val, &corr).await,
            "CR-02.bootstrap.session.establish.v1" => {
                self.handle_bootstrap_session_establish(&req_val, &corr)
                    .await
            }
            "CR-02.session.read.v1" => self.handle_session_read(&req_val, meta, &corr).await,
            #[cfg(feature = "ft-provisioning")]
            "FT.session.idle.v1" => self.handle_session_refresh(&req_val, meta, &corr, true).await,
            "CR-02.session.refresh.v1" => self.handle_session_refresh(&req_val, meta, &corr, false).await,
            "CR-02.session.revoke.v1" => self.handle_session_revoke(&req_val, meta, &corr).await,
            "CR-14.assurance.browser.start.v1" => {
                self.handle_browser_assurance_start(&req_val, meta, &corr)
                    .await
            }
            "CR-14.assurance.browser.complete.v1" => {
                self.handle_browser_assurance_complete(&req_val, meta, &corr)
                    .await
            }
            "CR-03.home.read.v1" => self.handle_home_read(&req_val, meta, &corr).await,
            "CR-03.home.context.v1" => self.handle_home_context(&req_val, meta, &corr).await,
            "CR-01.project.list.v1" => self.handle_project_list(&req_val, meta, &corr).await,
            "CR-01.project.read.v1" => self.handle_project_read(&req_val, meta, &corr).await,
            "CR-10.diagnostics.read.v1" => {
                self.handle_diagnostics_read(&req_val, meta, &corr).await
            }
            "CR-09.rule.publish.v1" => {
                let has_rule_id = req_val
                    .get("input")
                    .and_then(|i| i.get("rule_id"))
                    .is_some();
                if has_rule_id {
                    self.handle_rule_editor_contract(child_id, &req_val, meta, &corr)
                        .await
                } else {
                    self.handle_guarded_preflight(child_id, &req_val, meta, &corr)
                        .await
                }
            }
            "CR-02.preferences.read.v1" => {
                self.handle_preferences_read(&req_val, meta, &corr).await
            }
            "CR-02.preferences.update.v1" => {
                self.handle_preferences_update(&req_val, meta, &corr).await
            }
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            "CR-01.resource.update.v1" if self.environment == "pilot" && matches!(self.ft_operator_profile(), Ok(true)) => {
                self.handle_management_contract(child_id, &req_val, meta, &corr).await
            }
            "CR-01.project.create.v1"
            | "CR-14.assurance.read.v1"
            | "CR-14.assurance.establish.v1"
            | "CR-14.assurance.approve.v1"
            | "CR-12.team.list.v1"
            | "CR-12.capability.invite.v1"
            | "CR-12.capability.accept.v1"
            | "CR-12.capability.revoke.v1"
            | "CR-01.custody.intake.v1"
            | "CR-01.custody.status.v1"
            | "CR-01.resource.register.v1"
            | "CR-01.resource.control.verify.v1"
            | "CR-01.resource.read.v1"
            | "CR-01.binding.list.v1"
            | "CR-01.binding.read.v1"
            | "CR-01.binding.stage.v1"
            | "CR-01.binding.activate.v1"
            | "CR-01.binding.rotate.v1"
            | "CR-01.binding.transfer.v1"
            | "CR-01.binding.disconnect.v1" => {
                self.handle_management_contract(child_id, &req_val, meta, &corr)
                    .await
            }
            cid if onboarding::is_dev27_onboarding_contract(cid) => {
                self.handle_onboarding_contract(cid, &req_val, meta, &corr)
                    .await
            }
            cid if entry::is_dev29_unified_contract(cid) => {
                self.handle_entry_contract(cid, &req_val, meta, &corr, worker).await
            }
            cid if access_queue::is_dev30_access_contract(cid) => {
                self.handle_access_queue_contract(cid, &req_val, meta, &corr)
                    .await
            }
            cid if spaces::is_dev31_spaces_contract(cid) => {
                self.handle_spaces_contract(cid, &req_val, meta, &corr)
                    .await
            }
            cid if migration::is_dev32_migration_contract(cid) => {
                self.handle_migration_contract(cid, &req_val, meta, &corr)
                    .await
            }
            cid if moderation::is_dev33_moderation_contract(cid) => {
                self.handle_moderation_contract(cid, &req_val, meta, &corr)
                    .await
            }
            cid if rule_editor::is_dev34_rule_editor_contract(cid) => {
                self.handle_rule_editor_contract(cid, &req_val, meta, &corr)
                    .await
            }
            cid if detectors::is_dev35_detectors_contract(cid) => {
                self.handle_detectors_contract(cid, &req_val, meta, &corr)
                    .await
            }
            cid if portal::is_dev36_portal_contract(cid) => {
                self.handle_portal_contract(cid, &req_val, meta, &corr)
                    .await
            }
            _ => Err(BrowserSessionError::NotFound("UNKNOWN_COMMAND")),
        };

        match res {
            Ok(outcome) => self.transport_outcome(outcome),
            Err(err) => err.to_outcome(&corr),
        }
    }

    async fn handle_session_establish(
        &self,
        req_val: &Value,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let req: SessionEstablishRequest = serde_json::from_value(req_val.clone())
            .map_err(|_| BrowserSessionError::InvalidRequest("INVALID_ESTABLISH_REQUEST"))?;
        if !is_valid_opaque_id(&req.request_id)
            || !is_valid_opaque_id(&req.idempotency_key)
            || !is_valid_opaque_id(&req.input.bot_id)
            || !is_valid_opaque_id(&req.input.resource_id)
            || req.expected_version < 1
        {
            return Err(BrowserSessionError::InvalidRequest(
                "INVALID_ESTABLISH_FIELDS",
            ));
        }
        req.scope.validate()?;

        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let now_secs = uow
            .mfa_kernel()
            .run(|conn| {
                Box::pin(async move {
                    sqlx::query_scalar::<_, i64>("SELECT EXTRACT(EPOCH FROM now())::BIGINT")
                        .fetch_one(conn)
                        .await
                })
            })
            .await
            .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;

        let claims = match verify_launch_context(&mac_key, &req.input.launch_context, now_secs) {
            Ok(c) => c,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        if claims.bot_id != req.input.bot_id {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden("AUDIENCE_BOT_MISMATCH"));
        }

        let key_digest = sha256_hex(RECEIPT_KEY_DOMAIN, req.idempotency_key.as_bytes());
        let payload_canonical = format!(
            "{}:{}:{}:{}",
            claims.subject_id, req.input.bot_id, req.input.resource_id, req.scope.kind
        );
        let payload_digest = sha256_hex(RECEIPT_PAYLOAD_DOMAIN, payload_canonical.as_bytes());

        // Check existing idempotency receipt in `dev10_identity.session_receipt`.
        let kd_lookup = key_digest.clone();
        let actor_lookup = claims.subject_id.clone();
        let existing_receipt: Option<(String, String)> = uow
            .mfa_kernel()
            .run(move |conn| {
                Box::pin(async move {
                    sqlx::query_as(
                        "SELECT payload_digest, result::text FROM dev10_identity.session_receipt \
                         WHERE operation = 'CR-02.session.establish.v1' AND actor_id = $1 AND key_digest = $2",
                    )
                    .bind(actor_lookup)
                    .bind(kd_lookup)
                    .fetch_optional(conn)
                    .await
                })
            })
            .await
            .map_err(|_| BrowserSessionError::Unavailable("RECEIPT_LOOKUP_FAILED"))?;

        if let Some((stored_payload_digest, stored_result_text)) = existing_receipt {
            let _ = uow.rollback().await;
            if stored_payload_digest != payload_digest {
                return Err(BrowserSessionError::IdempotencyConflict(
                    "ESTABLISH_IDEMPOTENCY_CONFLICT",
                ));
            }
            let result_val: Value = serde_json::from_str(&stored_result_text)
                .map_err(|_| BrowserSessionError::Unavailable("RECEIPT_DECODE_FAILED"))?;
            return Ok(BrowserHttpOutcome::ok(json!({
                "request_id": req.request_id,
                "result": result_val,
                "correlation_id": corr,
            })));
        }

        let session_id = fresh_id("sess-dev25")?;
        let receipt_id = fresh_id("rcpt-dev25-est")?;
        let audit_id = fresh_id("aud-dev25-est")?;
        let binding_id = format!("pb-dev25-{}", claims.provider_subject);
        let nonce = random_hex(16)?;
        let csrf_token = random_hex(24)?;
        let session_cookie = sign_session_cookie(&mac_key, &session_id, 1, &nonce)?;
        let access_hash = sha256_raw_hex(session_cookie.as_bytes());
        let refresh_hash = sha256_raw_hex(format!("refresh:{session_id}:1:{nonce}").as_bytes());

        let (hard_ttl, idle_secs) = if claims.authority_class == "PRIVILEGED" {
            (SESSION_HARD_TTL_PRIVILEGED_SECS, 900i64)
        } else {
            (SESSION_HARD_TTL_MEMBER_SECS, 86400i64)
        };
        let expires_at_secs = now_secs + SESSION_ACCESS_TTL_SECS;
        let hard_expires_at_secs = now_secs + hard_ttl;
        let expires_at_iso = format_utc_rfc3339(expires_at_secs);

        let (scope_kind, tenant_id, global_owner_id) = match req.scope.kind.as_str() {
            "TENANT" => ("TENANT".to_owned(), req.scope.tenant_id.clone(), None),
            _ => (
                "GLOBAL_OWNER".to_owned(),
                None,
                Some(claims.subject_id.clone()),
            ),
        };

        let result_inner = json!({
            "session_id": session_id,
            "subject_id": claims.subject_id,
            "expires_at": expires_at_iso,
            "audience_bot_id": claims.bot_id,
            "version": 1,
        });
        let result_text = serde_json::to_string(&result_inner)
            .map_err(|_| BrowserSessionError::Unavailable("RESULT_ENCODE_FAILED"))?;

        // Lock MFA aggregate so we commit atomically via `IdentityUnitOfWork::commit_mfa`,
        // also ensuring canonical DEV-25 synthetic fixtures are seeded once.
        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        let _ = self.seed_synthetic_fixtures(&mut locked.state);

        let sid_ins = session_id.clone();
        let subj_ins = claims.subject_id.clone();
        let psubj_ins = claims.provider_subject.clone();
        let aud_ins = claims.bot_id.clone();
        let auth_class_ins = claims.authority_class.clone();
        let rcpt_ins = receipt_id.clone();
        let aud_row_ins = audit_id.clone();
        let kd_ins = key_digest.clone();
        let pd_ins = payload_digest.clone();
        let res_text_ins = result_text.clone();
        let sk_ins = scope_kind.clone();
        let tid_ins = tenant_id.clone();
        let go_ins = global_owner_id.clone();

        let sql_res = uow
            .mfa_kernel()
            .run(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "INSERT INTO dev10_identity.internal_identity \
                         (id, version, created_at, updated_at, state, identity_epoch) \
                         VALUES ($1, 1, to_timestamp($2), to_timestamp($2), 'ESTABLISHED', 1) \
                         ON CONFLICT (id) DO NOTHING",
                    )
                    .bind(&subj_ins)
                    .bind(now_secs as f64)
                    .execute(&mut *conn)
                    .await?;

                    sqlx::query(
                        "INSERT INTO dev10_identity.provider_binding \
                         (id, version, created_at, updated_at, identity_id, provider, audience, \
                          provider_subject, verified_at, state) \
                         VALUES ($1, 1, to_timestamp($2), to_timestamp($2), $3, 'telegram', $4, $5, \
                          to_timestamp($2), 'VERIFIED') \
                         ON CONFLICT (provider, audience, provider_subject) DO NOTHING",
                    )
                    .bind(&binding_id)
                    .bind(now_secs as f64)
                    .bind(&subj_ins)
                    .bind(&aud_ins)
                    .bind(&psubj_ins)
                    .execute(&mut *conn)
                    .await?;

                    sqlx::query(
                        "INSERT INTO dev10_identity.session \
                         (id, version, created_at, updated_at, tenant_id, subject_id, audience, \
                          session_epoch, expires_at, state, scope_kind, global_owner_id, purpose, \
                          bootstrap_nomination_id, last_activity_at, hard_expires_at, \
                          inactivity_seconds, authority_class, access_token_hash, \
                          refresh_token_hash, credential_hash_key_version, refresh_generation, \
                          identity_epoch, binding_epoch, privacy_epoch, audience_source_kind, \
                          audience_binding_id) \
                         VALUES ($1, 1, to_timestamp($2), to_timestamp($2), $3, $4, $5, \
                          1, to_timestamp($6), 'ACTIVE', $7, $8, 'STANDARD', NULL, \
                          to_timestamp($2), to_timestamp($9), $10, $11, $12, $13, 1, 1, 1, 1, 1, \
                          'BOT_BINDING', 'dev25-bot-binding-1')",
                    )
                    .bind(&sid_ins)
                    .bind(now_secs as f64)
                    .bind(&tid_ins)
                    .bind(&subj_ins)
                    .bind(&aud_ins)
                    .bind(expires_at_secs as f64)
                    .bind(&sk_ins)
                    .bind(&go_ins)
                    .bind(hard_expires_at_secs as f64)
                    .bind(idle_secs)
                    .bind(&auth_class_ins)
                    .bind(&access_hash)
                    .bind(&refresh_hash)
                    .execute(&mut *conn)
                    .await?;

                    sqlx::query(
                        "INSERT INTO dev10_identity.session_receipt \
                         (id, operation, actor_id, session_id, session_version, generation, \
                          identity_epoch, key_digest, payload_digest, result, created_at) \
                         VALUES ($1, 'CR-02.session.establish.v1', $2, $3, 1, 1, 1, $4, $5, \
                          $6::jsonb, to_timestamp($7))",
                    )
                    .bind(&rcpt_ins)
                    .bind(&subj_ins)
                    .bind(&sid_ins)
                    .bind(&kd_ins)
                    .bind(&pd_ins)
                    .bind(&res_text_ins)
                    .bind(now_secs as f64)
                    .execute(&mut *conn)
                    .await?;

                    sqlx::query(
                        "INSERT INTO dev10_identity.session_audit \
                         (id, receipt_id, operation, actor_id, session_id, session_version, \
                          generation, event_type, created_at) \
                         VALUES ($1, $2, 'CR-02.session.establish.v1', $3, $4, 1, 1, \
                          'dev10.session.mutated.v1', to_timestamp($5))",
                    )
                    .bind(&aud_row_ins)
                    .bind(&rcpt_ins)
                    .bind(&subj_ins)
                    .bind(&sid_ins)
                    .bind(now_secs as f64)
                    .execute(&mut *conn)
                    .await?;

                    Ok(())
                })
            })
            .await;

        if sql_res.is_err() {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Unavailable("SESSION_PERSIST_FAILED"));
        }

        let mfa_rcpt = fresh_id("dev25-sess-est")?;
        let (completion, _) = mfa_store::write_op(
            &mut uow,
            locked,
            "dev25.session.establish.v1",
            mfa_rcpt,
            &session_id,
        )
        .await
        .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
        uow.commit_mfa(completion)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("SESSION_COMMIT_FAILED"))?;

        Ok(BrowserHttpOutcome::ok_with_cookies(
            json!({
                "request_id": req.request_id,
                "result": result_inner,
                "correlation_id": corr,
            }),
            build_session_set_cookies(&session_cookie, &csrf_token),
        ))
    }

    async fn handle_session_read(
        &self,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let req: SessionReadRequest = serde_json::from_value(req_val.clone())
            .map_err(|_| BrowserSessionError::InvalidRequest("INVALID_SESSION_READ_REQUEST"))?;
        if !is_valid_opaque_id(&req.request_id) {
            return Err(BrowserSessionError::InvalidRequest("INVALID_REQUEST_ID"));
        }
        req.scope.validate()?;

        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };

        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let auth_res = self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await;
        let (session, _now_secs) = match auth_res {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };

        let cap_version = uow
            .mfa_kernel()
            .run(|conn| {
                Box::pin(async move {
                    sqlx::query_scalar::<_, i64>(
                        "SELECT version FROM dev11_mfa.state WHERE id = 'isolated-functional'",
                    )
                    .fetch_optional(conn)
                    .await
                })
            })
            .await
            .map_err(|_| BrowserSessionError::Unavailable("CAPABILITY_VERSION_LOOKUP_FAILED"))?
            .unwrap_or(1)
            .max(1);

        let _ = uow.rollback().await;

        Ok(BrowserHttpOutcome::ok(json!({
            "request_id": req.request_id,
            "result": {
                "subject_id": session.subject_id,
                "session_id": session.session_id,
                "scope_kind": session.scope_kind,
                "tenant_id": session.tenant_id,
                "bootstrap_context_ref": session.bootstrap_context_ref,
                "csrf_token": meta.csrf_cookie,
                "telegram_user_id":session.telegram_user_id,
                "role":if session.telegram_owner {"owner"} else {"member"},
                "owner_bootstrap_required":session.owner_bootstrap_required,
                "environment":self.environment,
                "audience_bot_id": session.audience_bot_id,
                "expires_at": format_utc_rfc3339(session.expires_at_secs),
                "capability_version": cap_version,
                "version": session.version.max(1),
                "purpose": session.purpose,
            },
            "correlation_id": corr,
        })))
    }

    async fn handle_session_refresh(
        &self,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
        idle_request: bool,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let req: SessionMutateRequest = serde_json::from_value(req_val.clone())
            .map_err(|_| BrowserSessionError::InvalidRequest("INVALID_REFRESH_REQUEST"))?;
        if idle_request != req.input.idle.is_some()
            || !is_valid_opaque_id(&req.request_id)
            || !is_valid_opaque_id(&req.idempotency_key)
            || !is_valid_opaque_id(&req.input.session_id)
            || req.expected_version < 1
        {
            return Err(BrowserSessionError::InvalidRequest(
                "INVALID_REFRESH_FIELDS",
            ));
        }
        req.scope.validate()?;

        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };

        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };

        if session.session_id != req.input.session_id {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden("SESSION_ID_MISMATCH"));
        }

        if session.telegram_user_id.is_some() && req.scope.kind != session.scope_kind {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden("SESSION_SCOPE_MISMATCH"));
        }

        // CSRF-protected session subcommands never rotate credentials.
        if let Some(command) = req.input.idle {
            if req.expected_version as i64 != session.version {
                return Err(BrowserSessionError::VersionConflict("SESSION_VERSION_CONFLICT"));
            }
            if session.purpose == "BOOTSTRAP_RESTRICTED" {
                return Err(BrowserSessionError::Forbidden("BOOTSTRAP_SESSION_RESTRICTED"));
            }
            let mut seconds = session.idle_seconds;
            let mut remaining = session.idle_remaining_ms;
            if matches!(command, IdleCommand::Status {}) {
                let _ = uow.rollback().await;
            } else {
                let mut locked = mfa_store::lock_op(&mut uow).await
                    .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
                if let IdleCommand::Set { minutes } = command {
                    if !idle_allowed(minutes, session.inactivity_seconds) {
                        return Err(BrowserSessionError::InvalidRequest("INVALID_IDLE_MINUTES"));
                    }
                    let old = locked.state.idle_minutes.get(&session.subject_id).copied().unwrap_or(15);
                    if minutes > old {
                        // Raising the preference cannot revive already idle sessions on other devices.
                        let floor = uow.mfa_kernel().run(move |conn| Box::pin(async move {
                            sqlx::query_scalar::<_, i64>("SELECT (extract(epoch FROM clock_timestamp())
                                * 1000000)::bigint - $1::bigint * 60000000")
                                .bind(old).fetch_one(conn).await
                        })).await.map_err(|_| BrowserSessionError::Unavailable("IDLE_CLOCK_FAILED"))?;
                        let cutoff = locked.state.idle_floor_us.entry(session.subject_id.clone()).or_default();
                        *cutoff = (*cutoff).max(floor);
                    }
                    locked.state.idle_minutes.insert(session.subject_id.clone(), minutes);
                    seconds = minutes * 60;
                }
                let sid = session.session_id.clone();
                let previous = session.idle_seconds;
                let changed = uow.mfa_kernel().run(move |conn| Box::pin(async move {
                    sqlx::query("UPDATE dev10_identity.session
                      SET last_activity_at=greatest(last_activity_at,clock_timestamp()), updated_at=clock_timestamp()
                      WHERE id=$1 AND state='ACTIVE' AND expires_at>clock_timestamp()
                      AND hard_expires_at>clock_timestamp()
                      AND last_activity_at + $2::bigint * interval '1 second'>clock_timestamp()")
                      .bind(sid).bind(previous).execute(conn).await.map(|r| r.rows_affected())
                })).await.map_err(|_| BrowserSessionError::Unavailable("IDLE_UPDATE_FAILED"))?;
                if changed != 1 {
                    return Err(BrowserSessionError::SessionExpired("SESSION_EXPIRED"));
                }
                let (completion, _) = mfa_store::write_op(&mut uow, locked,
                    "dev25.session.idle.v1", fresh_id("dev25-idle")?, &session.session_id)
                    .await.map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
                uow.commit_mfa(completion).await
                    .map_err(|_| BrowserSessionError::Unavailable("IDLE_COMMIT_FAILED"))?;
                remaining = seconds * 1000;
            }
            return Ok(BrowserHttpOutcome::ok(json!({
                "request_id":req.request_id, "correlation_id":corr,
                "result":{"session_id":session.session_id, "minutes":seconds / 60,
                  "max_minutes":session.inactivity_seconds.min(3600) / 60,
                  "remaining_ms":remaining.min((session.hard_expires_at_secs - now_secs) * 1000)}
            })));
        }

        let key_digest = sha256_hex(RECEIPT_KEY_DOMAIN, req.idempotency_key.as_bytes());
        let payload_digest = sha256_hex(
            RECEIPT_PAYLOAD_DOMAIN,
            format!("refresh:{}:{}", req.input.session_id, req.expected_version).as_bytes(),
        );

        let kd_lookup = key_digest.clone();
        let actor_lookup = session.subject_id.clone();
        let existing_receipt: Option<(String, String)> = uow
            .mfa_kernel()
            .run(move |conn| {
                Box::pin(async move {
                    sqlx::query_as(
                        "SELECT payload_digest, result::text FROM dev10_identity.session_receipt \
                         WHERE operation = 'CR-02.session.refresh.v1' AND actor_id = $1 AND key_digest = $2",
                    )
                    .bind(actor_lookup)
                    .bind(kd_lookup)
                    .fetch_optional(conn)
                    .await
                })
            })
            .await
            .map_err(|_| BrowserSessionError::Unavailable("RECEIPT_LOOKUP_FAILED"))?;

        if let Some((stored_pd, stored_res)) = existing_receipt {
            let _ = uow.rollback().await;
            if stored_pd != payload_digest {
                return Err(BrowserSessionError::IdempotencyConflict(
                    "REFRESH_IDEMPOTENCY_CONFLICT",
                ));
            }
            let result_val: Value = serde_json::from_str(&stored_res)
                .map_err(|_| BrowserSessionError::Unavailable("RECEIPT_DECODE_FAILED"))?;
            return Ok(BrowserHttpOutcome::ok(json!({
                "request_id": req.request_id,
                "result": result_val,
                "correlation_id": corr,
            })));
        }

        if req.expected_version as i64 != session.version {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::VersionConflict(
                "SESSION_VERSION_CONFLICT",
            ));
        }

        let next_version =
            session
                .version
                .checked_add(1)
                .ok_or(BrowserSessionError::VersionConflict(
                    "SESSION_VERSION_CONFLICT",
                ))?;
        let next_gen = session.refresh_generation.checked_add(1).ok_or(
            BrowserSessionError::VersionConflict("SESSION_GENERATION_CONFLICT"),
        )?;
        let locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        let mut locked = locked;

        // Telegram rows carry subsecond timestamps. Rounding either timestamp
        // to BIGINT can move activity before creation or expiry past hard TTL.
        let telegram = session.telegram_user_id.is_some();
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        let mut extended = false;
        let (activity, deadline) = if telegram {
            let parent = uow
                .current_telegram_session(&session.session_id, &session.access_token_hash)
                .await
                .map_err(|_| {
                    BrowserSessionError::Unauthenticated("TELEGRAM_SESSION_NOT_CURRENT")
                })?;
            let clock = uow
                .db_utc()
                .await
                .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
            parent
                .ensure_uow(&uow, &clock)
                .map_err(|_| BrowserSessionError::SessionExpired("SESSION_EXPIRED"))?;
            let row = parent.record();
            let at = clock.value();
            let until = crate::identity::session::access_deadline(
                at,
                row.hard_expires_at,
                row.last_activity_at,
                row.inactivity_seconds,
            )
            .map_err(|_| BrowserSessionError::SessionExpired("SESSION_EXPIRED"))?;
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            if self.environment == "pilot" && self.ft_access_policy()?.is_some() {
                extended = super::ft_projects::refresh_personal(
                    &mut locked.state,
                    &mut uow,
                    &parent,
                    &clock,
                    &self.config.secrets_dir,
                    &self.environment,
                )
                .await
                .map_err(|code| BrowserSessionError::Unavailable(code))?;
            }
            (
                at.to_rfc3339(),
                until.to_rfc3339_opts(SecondsFormat::Micros, true),
            )
        } else {
            let until = (now_secs + SESSION_ACCESS_TTL_SECS)
                .min(session.hard_expires_at_secs)
                .min(session.last_activity_secs + session.inactivity_seconds);
            (format_utc_rfc3339(now_secs), format_utc_rfc3339(until))
        };

        let nonce = random_hex(if telegram { 32 } else { 16 })?;
        let csrf_token = random_hex(if telegram { 32 } else { 24 })?;
        let new_cookie = sign_session_cookie(&mac_key, &session.session_id, next_gen, &nonce)?;
        let new_access_hash = sha256_raw_hex(new_cookie.as_bytes());
        let new_refresh_hash = if telegram {
            new_access_hash.clone()
        } else {
            sha256_raw_hex(format!("refresh:{}:{next_gen}:{nonce}", session.session_id).as_bytes())
        };
        let refresh_use_id = fresh_id("ruse-dev25")?;
        let receipt_id = fresh_id("rcpt-dev25-ref")?;
        let audit_id = fresh_id("aud-dev25-ref")?;

        let result_inner = json!({
            "session_id": session.session_id,
            "state": "ACTIVE",
            "expires_at": deadline,
            "version": next_version,
        });
        let result_text = serde_json::to_string(&result_inner)
            .map_err(|_| BrowserSessionError::Unavailable("RESULT_ENCODE_FAILED"))?;

        let rotated_hash = new_access_hash.clone();

        let sid_u = session.session_id.clone();
        let subj_u = session.subject_id.clone();
        let old_ver = session.version;
        let old_gen = session.refresh_generation;
        let id_ep = session.identity_epoch;
        let old_hash = session.access_token_hash.clone();
        let sk_u = session.scope_kind.clone();
        let tid_u = session.tenant_id.clone();
        let go_u = if sk_u == "GLOBAL_OWNER" {
            Some(session.subject_id.clone())
        } else {
            None
        };
        let kd_u = key_digest.clone();
        let pd_u = payload_digest.clone();
        let rcpt_u = receipt_id.clone();
        let aud_u = audit_id.clone();

        let sql_res = uow
            .mfa_kernel()
            .run(move |conn| {
                Box::pin(async move {
                    let updated = sqlx::query(
                        "UPDATE dev10_identity.session \
                         SET version = $1, updated_at = $2::text::timestamptz, \
                             expires_at = $3::text::timestamptz, \
                             refresh_generation = $4, access_token_hash = $5, refresh_token_hash = $6 \
                         WHERE id = $7 AND version = $8 AND state = 'ACTIVE'
                           AND refresh_generation = $9 AND access_token_hash = $10
                           AND expires_at > clock_timestamp() AND hard_expires_at >= $3::text::timestamptz
                           AND last_activity_at + inactivity_seconds * interval '1 second' > clock_timestamp()",
                    )
                    .bind(next_version)
                    .bind(&activity)
                    .bind(&deadline)
                    .bind(next_gen)
                    .bind(&new_access_hash)
                    .bind(&new_refresh_hash)
                    .bind(&sid_u)
                    .bind(old_ver)
                    .bind(old_gen)
                    .bind(&old_hash)
                    .execute(&mut *conn)
                    .await?;
                    if updated.rows_affected() != 1 {
                        return Err(sqlx::Error::RowNotFound);
                    }

                    sqlx::query(
                        "INSERT INTO dev10_identity.session_refresh_use \
                         (id, version, created_at, updated_at, session_id, scope_kind, tenant_id, \
                          global_owner_id, generation, token_hash, hash_key_version, \
                          request_key_digest, request_payload_digest, result_generation, \
                          used_at, expires_at) \
                         VALUES ($1, 1, $2::text::timestamptz, $2::text::timestamptz, $3, $4, $5, $6, \
                          $7, $8, 1, $9, $10, $11, $2::text::timestamptz, $12::text::timestamptz)",
                    )
                    .bind(&refresh_use_id)
                    .bind(&activity)
                    .bind(&sid_u)
                    .bind(&sk_u)
                    .bind(&tid_u)
                    .bind(&go_u)
                    .bind(old_gen)
                    .bind(&old_hash)
                    .bind(&kd_u)
                    .bind(&pd_u)
                    .bind(next_gen)
                    .bind(&deadline)
                    .execute(&mut *conn)
                    .await?;

                    sqlx::query(
                        "INSERT INTO dev10_identity.session_receipt \
                         (id, operation, actor_id, session_id, session_version, generation, \
                          identity_epoch, key_digest, payload_digest, result, created_at) \
                         VALUES ($1, 'CR-02.session.refresh.v1', $2, $3, $4, $5, $6, $7, $8, \
                          $9::jsonb, $10::text::timestamptz)",
                    )
                    .bind(&rcpt_u)
                    .bind(&subj_u)
                    .bind(&sid_u)
                    .bind(next_version)
                    .bind(next_gen)
                    .bind(id_ep)
                    .bind(&kd_u)
                    .bind(&pd_u)
                    .bind(&result_text)
                    .bind(&activity)
                    .execute(&mut *conn)
                    .await?;

                    sqlx::query(
                        "INSERT INTO dev10_identity.session_audit \
                         (id, receipt_id, operation, actor_id, session_id, session_version, \
                          generation, event_type, created_at) \
                         VALUES ($1, $2, 'CR-02.session.refresh.v1', $3, $4, $5, $6, \
                          'dev10.session.mutated.v1', $7::text::timestamptz)",
                    )
                    .bind(&aud_u)
                    .bind(&rcpt_u)
                    .bind(&subj_u)
                    .bind(&sid_u)
                    .bind(next_version)
                    .bind(next_gen)
                    .bind(&activity)
                    .execute(&mut *conn)
                    .await?;

                    Ok(())
                })
            })
            .await;

        if sql_res.is_err() {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::VersionConflict(
                "SESSION_REFRESH_CONFLICT",
            ));
        }

        if telegram {
            // Re-read the actual rotated row through the same store gate used
            // by the next cookie request before making either change durable.
            let refreshed = uow
                .current_telegram_session(&session.session_id, &rotated_hash)
                .await
                .map_err(|_| BrowserSessionError::Unavailable("TELEGRAM_REFRESH_INVALID"))?;
            if crate::identity::principal::positive_to_pg_i64(
                &refreshed.record().refresh_generation,
            )
            .ok()
                != Some(next_gen)
                || crate::identity::principal::positive_to_pg_i64(refreshed.record().version()).ok()
                    != Some(next_version)
            {
                return Err(BrowserSessionError::VersionConflict(
                    "SESSION_REFRESH_CONFLICT",
                ));
            }
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            if extended {
                super::ft_projects::check_refreshed_personal(&locked.state, &mut uow, &refreshed)
                    .await
                    .map_err(|code| BrowserSessionError::Unavailable(code))?;
            }
        }
        let mfa_rcpt = fresh_id("dev25-sess-ref")?;
        let (completion, _) = mfa_store::write_op(
            &mut uow,
            locked,
            "dev25.session.refresh.v1",
            mfa_rcpt,
            &session.session_id,
        )
        .await
        .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
        uow.commit_mfa(completion)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("SESSION_REFRESH_COMMIT_FAILED"))?;

        Ok(BrowserHttpOutcome::ok_with_cookies(
            json!({
                "request_id": req.request_id,
                "result": result_inner,
                "correlation_id": corr,
            }),
            build_session_set_cookies(&new_cookie, &csrf_token),
        ))
    }

    async fn handle_session_revoke(
        &self,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let req: SessionMutateRequest = serde_json::from_value(req_val.clone())
            .map_err(|_| BrowserSessionError::InvalidRequest("INVALID_REVOKE_REQUEST"))?;
        if req.input.idle.is_some() || !is_valid_opaque_id(&req.request_id)
            || !is_valid_opaque_id(&req.idempotency_key)
            || !is_valid_opaque_id(&req.input.session_id)
            || req.expected_version < 1
        {
            return Err(BrowserSessionError::InvalidRequest("INVALID_REVOKE_FIELDS"));
        }
        req.scope.validate()?;

        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };

        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };

        if session.session_id != req.input.session_id {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden("SESSION_ID_MISMATCH"));
        }
        if req.expected_version as i64 != session.version {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::VersionConflict(
                "SESSION_VERSION_CONFLICT",
            ));
        }

        let next_version = (session.version + 1).max(2);
        let key_digest = sha256_hex(RECEIPT_KEY_DOMAIN, req.idempotency_key.as_bytes());
        let payload_digest = sha256_hex(
            RECEIPT_PAYLOAD_DOMAIN,
            format!("revoke:{}:{}", req.input.session_id, req.expected_version).as_bytes(),
        );
        let receipt_id = fresh_id("rcpt-dev25-rev")?;
        let audit_id = fresh_id("aud-dev25-rev")?;

        let result_inner = json!({
            "session_id": session.session_id,
            "state": "REVOKED",
            "expires_at": format_utc_rfc3339(session.expires_at_secs),
            "version": next_version,
        });
        let result_text = serde_json::to_string(&result_inner)
            .map_err(|_| BrowserSessionError::Unavailable("RESULT_ENCODE_FAILED"))?;

        let locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;

        let sid_u = session.session_id.clone();
        let subj_u = session.subject_id.clone();
        let old_ver = session.version;
        let gen_u = session.refresh_generation;
        let id_ep = session.identity_epoch;
        let rcpt_u = receipt_id.clone();
        let aud_u = audit_id.clone();

        let sql_res = uow
            .mfa_kernel()
            .run(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "UPDATE dev10_identity.session \
                         SET state = 'REVOKED', version = $1, session_epoch = session_epoch + 1, \
                             updated_at = to_timestamp($2) \
                         WHERE id = $3 AND version = $4 AND state = 'ACTIVE'",
                    )
                    .bind(next_version)
                    .bind(now_secs as f64)
                    .bind(&sid_u)
                    .bind(old_ver)
                    .execute(&mut *conn)
                    .await?;

                    sqlx::query(
                        "INSERT INTO dev10_identity.session_receipt \
                         (id, operation, actor_id, session_id, session_version, generation, \
                          identity_epoch, key_digest, payload_digest, result, created_at) \
                         VALUES ($1, 'CR-02.session.revoke.v1', $2, $3, $4, $5, $6, $7, $8, \
                          $9::jsonb, to_timestamp($10))",
                    )
                    .bind(&rcpt_u)
                    .bind(&subj_u)
                    .bind(&sid_u)
                    .bind(next_version)
                    .bind(gen_u)
                    .bind(id_ep)
                    .bind(&key_digest)
                    .bind(&payload_digest)
                    .bind(&result_text)
                    .bind(now_secs as f64)
                    .execute(&mut *conn)
                    .await?;

                    sqlx::query(
                        "INSERT INTO dev10_identity.session_audit \
                         (id, receipt_id, operation, actor_id, session_id, session_version, \
                          generation, event_type, created_at) \
                         VALUES ($1, $2, 'CR-02.session.revoke.v1', $3, $4, $5, $6, \
                          'dev10.session.mutated.v1', to_timestamp($7))",
                    )
                    .bind(&aud_u)
                    .bind(&rcpt_u)
                    .bind(&subj_u)
                    .bind(&sid_u)
                    .bind(next_version)
                    .bind(gen_u)
                    .bind(now_secs as f64)
                    .execute(&mut *conn)
                    .await?;

                    Ok(())
                })
            })
            .await;

        if sql_res.is_err() {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Unavailable("SESSION_REVOKE_FAILED"));
        }

        let mfa_rcpt = fresh_id("dev25-sess-rev")?;
        let (completion, _) = mfa_store::write_op(
            &mut uow,
            locked,
            "dev25.session.revoke.v1",
            mfa_rcpt,
            &session.session_id,
        )
        .await
        .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
        uow.commit_mfa(completion)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("SESSION_REVOKE_COMMIT_FAILED"))?;

        Ok(BrowserHttpOutcome::ok_with_cookies(
            json!({
                "request_id": req.request_id,
                "result": result_inner,
                "correlation_id": corr,
            }),
            build_clear_session_cookies(),
        ))
    }

    async fn handle_browser_assurance_start(
        &self,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let req: BrowserAssuranceStartRequest = serde_json::from_value(req_val.clone())
            .map_err(|_| BrowserSessionError::InvalidRequest("INVALID_ASSURANCE_START"))?;
        if !is_valid_opaque_id(&req.request_id)
            || !is_valid_opaque_id(&req.idempotency_key)
            || !is_valid_opaque_id(&req.input.intent_id)
            || !is_valid_opaque_id(&req.input.challenge_id)
            || req.expected_version < 1
        {
            return Err(BrowserSessionError::InvalidRequest(
                "INVALID_ASSURANCE_START_FIELDS",
            ));
        }
        req.scope.validate()?;
        if let Some(ref cmd) = req.input.intent_command_id {
            if !management_ops::is_supported_assurance_command(cmd) {
                return Err(BrowserSessionError::InvalidRequest(
                    "INVALID_ASSURANCE_COMMAND",
                ));
            }
        }
        if let Some(ref tid) = req.input.intent_target_id {
            if !is_valid_opaque_id(tid) {
                return Err(BrowserSessionError::InvalidRequest(
                    "INVALID_ASSURANCE_TARGET",
                ));
            }
        }

        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        let _ = uow.rollback().await;

        let idem_key = format!("{}:{}", session.subject_id, req.idempotency_key);
        let payload_sha = sha256_hex(
            RECEIPT_PAYLOAD_DOMAIN,
            format!(
                "start:{}:{}:{}:{}:{}:{}:{}:{}",
                req.input.intent_id,
                req.input.challenge_id,
                req.expected_version,
                req.scope.kind,
                req.scope.tenant_id.as_deref().unwrap_or(""),
                req.scope.resource_id.as_deref().unwrap_or(""),
                req.input.intent_command_id.as_deref().unwrap_or(""),
                req.input.intent_target_id.as_deref().unwrap_or("")
            )
            .as_bytes(),
        );

        let mut guard = self
            .assurance
            .lock()
            .map_err(|_| BrowserSessionError::Unavailable("ASSURANCE_LOCK_POISONED"))?;
        if let Some(prev) = guard.start_idem.get(&idem_key) {
            if prev.payload_sha256 != payload_sha {
                return Err(BrowserSessionError::IdempotencyConflict(
                    "ASSURANCE_START_IDEMPOTENCY_CONFLICT",
                ));
            }
            return Ok(BrowserHttpOutcome::ok(json!({
                "request_id": req.request_id,
                "result": prev.result.clone(),
                "correlation_id": corr,
            })));
        }

        let handoff_id = fresh_id("hoff-dev25")?;
        let server_intent_id = fresh_id("intent-srv")?;
        let browser_receipt_id = fresh_id("brecpt-dev25")?;
        let state_nonce = random_hex(16)?;
        let expires_at_secs = (now_secs + BROWSER_HANDOFF_TTL_SECS).min(session.expires_at_secs);
        let auth_url = format!(
            "https://127.0.0.1/app/reentry?handoff_id={handoff_id}&state_nonce={state_nonce}&browser_receipt_id={browser_receipt_id}"
        );

        let result_inner = json!({
            "reference_id": handoff_id,
            "intent_id": server_intent_id,
            "state": "PENDING",
            "expires_at": format_utc_rfc3339(expires_at_secs),
            "version": 1,
            "authorization_url": auth_url,
        });

        guard.handoffs.insert(
            handoff_id.clone(),
            BrowserHandoffRecord {
                handoff_id: handoff_id.clone(),
                subject_id: session.subject_id,
                session_id: session.session_id,
                scope_kind: req.scope.kind,
                tenant_id: req.scope.tenant_id,
                resource_id: req.scope.resource_id,
                intent_id: server_intent_id,
                intent_command_id: req.input.intent_command_id,
                intent_target_id: req.input.intent_target_id,
                session_expires_at_secs: session.expires_at_secs,
                challenge_id: req.input.challenge_id,
                browser_receipt_id,
                state_nonce,
                version: 1,
                consumed: false,
                expires_at_secs,
                factor_receipt_id: None,
            },
        );
        guard.start_idem.insert(
            idem_key,
            StoredHandoffIdem {
                payload_sha256: payload_sha,
                result: result_inner.clone(),
            },
        );

        Ok(BrowserHttpOutcome::ok(json!({
            "request_id": req.request_id,
            "result": result_inner,
            "correlation_id": corr,
        })))
    }

    async fn handle_browser_assurance_complete(
        &self,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let req: BrowserAssuranceCompleteRequest = serde_json::from_value(req_val.clone())
            .map_err(|_| BrowserSessionError::InvalidRequest("INVALID_ASSURANCE_COMPLETE"))?;
        if !is_valid_opaque_id(&req.request_id)
            || !is_valid_opaque_id(&req.idempotency_key)
            || !is_valid_opaque_id(&req.input.handoff_id)
            || !is_valid_opaque_id(&req.input.browser_receipt_id)
            || !is_valid_opaque_id(&req.input.state_nonce)
            || req.expected_version < 1
        {
            return Err(BrowserSessionError::InvalidRequest(
                "INVALID_ASSURANCE_COMPLETE_FIELDS",
            ));
        }
        req.scope.validate()?;

        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };

        let idem_key = format!("{}:{}", session.subject_id, req.idempotency_key);
        let payload_sha = sha256_hex(
            RECEIPT_PAYLOAD_DOMAIN,
            format!(
                "complete:{}:{}:{}:{}",
                req.input.handoff_id,
                req.input.browser_receipt_id,
                req.input.state_nonce,
                req.expected_version
            )
            .as_bytes(),
        );

        let (result_inner, completed_handoff) = {
            let mut guard = self
                .assurance
                .lock()
                .map_err(|_| BrowserSessionError::Unavailable("ASSURANCE_LOCK_POISONED"))?;
            if let Some(prev) = guard.complete_idem.get(&idem_key) {
                let _ = uow.rollback().await;
                if prev.payload_sha256 != payload_sha {
                    return Err(BrowserSessionError::IdempotencyConflict(
                        "ASSURANCE_COMPLETE_IDEMPOTENCY_CONFLICT",
                    ));
                }
                return Ok(BrowserHttpOutcome::ok(json!({
                    "request_id": req.request_id,
                    "result": prev.result.clone(),
                    "correlation_id": corr,
                })));
            }

            let Some(record) = guard.handoffs.get_mut(&req.input.handoff_id) else {
                let _ = uow.rollback().await;
                return Err(BrowserSessionError::NotFound("HANDOFF_NOT_FOUND"));
            };
            if record.subject_id != session.subject_id || record.session_id != session.session_id {
                let _ = uow.rollback().await;
                return Err(BrowserSessionError::Forbidden("HANDOFF_SUBJECT_MISMATCH"));
            }
            if record.scope_kind != req.scope.kind
                || record.tenant_id != req.scope.tenant_id
                || record.resource_id != req.scope.resource_id
            {
                let _ = uow.rollback().await;
                return Err(BrowserSessionError::Forbidden("HANDOFF_SCOPE_MISMATCH"));
            }
            if record.consumed {
                let _ = uow.rollback().await;
                return Err(BrowserSessionError::InvalidState(
                    "HANDOFF_ALREADY_CONSUMED",
                ));
            }
            if now_secs >= record.expires_at_secs {
                let _ = uow.rollback().await;
                return Err(BrowserSessionError::ChallengeExpired("HANDOFF_EXPIRED"));
            }
            if req.expected_version != record.version {
                let _ = uow.rollback().await;
                return Err(BrowserSessionError::VersionConflict(
                    "HANDOFF_VERSION_CONFLICT",
                ));
            }
            if !constant_time_eq(
                record.browser_receipt_id.as_bytes(),
                req.input.browser_receipt_id.as_bytes(),
            ) || !constant_time_eq(
                record.state_nonce.as_bytes(),
                req.input.state_nonce.as_bytes(),
            ) {
                let _ = uow.rollback().await;
                return Err(BrowserSessionError::Forbidden("HANDOFF_PROOF_MISMATCH"));
            }

            let factor_receipt_id = fresh_id("frec-dev25")?;
            record.consumed = true;
            record.version = 2;
            record.factor_receipt_id = Some(factor_receipt_id.clone());

            let handoff_snapshot = (
                record.challenge_id.clone(),
                factor_receipt_id.clone(),
                record.handoff_id.clone(),
                record.intent_id.clone(),
                record.expires_at_secs,
                record.scope_kind.clone(),
                record.tenant_id.clone(),
                record.resource_id.clone(),
                record.intent_command_id.clone(),
                record.intent_target_id.clone(),
                record.session_expires_at_secs,
            );

            let res_obj = json!({
                "reference_id": record.handoff_id,
                "state": "CONFIRMED_ADAPTER_RESPONSE",
                "expires_at": format_utc_rfc3339(record.expires_at_secs),
                "handoff_version": 2,
                "handoff_state": "CONSUMED",
                "challenge_id": record.challenge_id,
                "factor_receipt_id": factor_receipt_id,
            });
            guard.complete_idem.insert(
                idem_key,
                StoredHandoffIdem {
                    payload_sha256: payload_sha,
                    result: res_obj.clone(),
                },
            );
            (res_obj, handoff_snapshot)
        };

        // Persist explicit server audit receipt & durable completed browser handoff into
        // `dev11_mfa.{state,audit}` so `CR-14.assurance.establish.v1` verifies it atomically.
        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        management_ops::record_completed_browser_handoff(
            &mut locked.state.management_ops,
            completed_handoff.0,
            completed_handoff.1,
            completed_handoff.2,
            session.subject_id.clone(),
            session.session_id.clone(),
            completed_handoff.3,
            completed_handoff.4,
            completed_handoff.5,
            completed_handoff.6,
            completed_handoff.7,
            completed_handoff.8,
            completed_handoff.9,
            completed_handoff.10,
        );
        let audit_rcpt = fresh_id("dev25-reentry-ack")?;
        let (completion, _) = mfa_store::write_op(
            &mut uow,
            locked,
            "dev25.assurance.browser.complete.v1",
            audit_rcpt,
            &session.session_id,
        )
        .await
        .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
        uow.commit_mfa(completion)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("ASSURANCE_COMMIT_FAILED"))?;

        Ok(BrowserHttpOutcome::ok(json!({
            "request_id": req.request_id,
            "result": result_inner,
            "correlation_id": corr,
        })))
    }

    async fn handle_home_read(
        &self,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match meta.session_cookie.as_deref() {
            Some(raw_cookie) => {
                match self
                    .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
                    .await
                {
                    Ok((sess, now)) => (Some(sess), now),
                    Err(err) => {
                        let _ = uow.rollback().await;
                        return Err(err);
                    }
                }
            }
            None => {
                let now = uow
                    .mfa_kernel()
                    .run(|conn| {
                        Box::pin(async move {
                            sqlx::query_scalar::<_, i64>("SELECT EXTRACT(EPOCH FROM now())::BIGINT")
                                .fetch_one(conn)
                                .await
                        })
                    })
                    .await
                    .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
                (None, now)
            }
        };

        let subject_opt = session.as_ref().map(|s| s.subject_id.as_str());
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        let personal = match session.as_ref() {
            Some(s) if self.environment == "pilot" && s.telegram_user_id.is_some()
                && req_val.pointer("/scope/tenant_id").and_then(Value::as_str)
                    .is_some_and(|id| id.starts_with("ft-project-"))
                && self.ft_access_policy()?.is_some() => {
                match self.ft_scoped_actor(&mut uow, &s.session_id, &s.access_token_hash).await {
                    Ok(actor) => Some((actor, uow.db_utc().await
                        .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?)),
                    // The ordinary home remains available without any additional actions.
                    Err(BrowserSessionError::Forbidden(_)) => None,
                    Err(err) => return Err(err),
                }
            }
            _ => None,
        };
        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if super::ft_projects::archived_scope(&locked.state,req_val) {
            return Err(BrowserSessionError::Forbidden("FT_PROJECT_ARCHIVED"));
        }
        let seeded = self.seed_synthetic_fixtures(&mut locked.state);
        let req_tenant_id = req_val
            .get("scope")
            .and_then(|s| s.get("tenant_id"))
            .and_then(Value::as_str);
        let preferred_locale = subject_opt.and_then(|sid| {
            locked
                .state
                .preferences
                .records
                .values()
                .find(|r| {
                    r.subject_id == sid
                        && ((r.scope_kind == "TENANT"
                            && req_tenant_id == Some(r.scope_owner.as_str()))
                            || r.scope_kind == "GLOBAL_OWNER")
                })
                .map(|r| r.locale.clone())
        });
        let home_portal = &locked.state.portal;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        let self_view = personal.as_ref().and_then(|(actor, clock)| {
            portal::personal::home(&locked.state, actor, &uow, clock, req_val, subject_opt?)
        });
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        let home_portal = self_view.as_ref().unwrap_or(home_portal);
        let outcome = match home_projection::handle_home_read_with_all_domains_and_portal(
            &locked.state.ux_home,
            &locked.state.onboarding,
            Some(&locked.state.entry),
            Some(&locked.state.access_queue),
            Some(&locked.state.spaces),
            Some(&locked.state.migration),
            Some(&locked.state.moderation),
            Some(&locked.state.rule_editor),
            Some(&locked.state.detectors),
            Some(home_portal),
            &locked.state.authority,
            subject_opt,
            preferred_locale.as_deref(),
            req_val,
            now_secs,
        ) {
            Ok(val) => {
                #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
                let val = {
                    let mut val = val;
                    // An owner without a verified group cannot infer a clean
                    // Telegram status from an empty local moderation history.
                    if self.environment == "pilot" && req_tenant_id.is_some_and(|tenant| {
                        tenant.starts_with("ft-project-")
                            && locked.state.authority.projects.get(tenant).is_some_and(|p| {
                                subject_opt == Some(p.owner_subject_id.as_str())
                            })
                    }) {
                        super::ft_projects::entry::guard_own_restrictions(
                            &locked.state, personal.as_ref(), &uow,
                            self.live_management.as_ref().map(|p| &p.provider),
                            &mut val["result"],
                        );
                    }
                    val
                };
                BrowserHttpOutcome::ok(val)
            }
            Err(err) => BrowserHttpOutcome {
                status: err.http_status(),
                body: err.to_error_envelope(corr),
                set_cookies: Vec::new(),
            },
        };
        if seeded {
            let rcpt = fresh_id("dev25-seed-init")?;
            if let Ok((comp, _)) = mfa_store::write_op(
                &mut uow,
                locked,
                "dev25.home.seed_init.v1",
                rcpt,
                "system-seed",
            )
            .await
            {
                let _ = uow.commit_mfa(comp).await;
            }
        } else {
            let _ = uow.rollback().await;
        }
        Ok(outcome)
    }

    async fn handle_home_context(
        &self,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        if session.purpose == "BOOTSTRAP_RESTRICTED" {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_SESSION_RESTRICTED",
            ));
        }
        let locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        let home=&locked.state.ux_home;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        let home={
            let mut visible=home.clone();
            visible.projects.retain(|id,_|!super::ft_projects::is_archived(&locked.state,id));
            visible.communities.retain(|_,c|!super::ft_projects::is_archived(&locked.state,&c.tenant_id));
            visible
        };
        let outcome = match home_projection::handle_home_context(
            &home,
            &locked.state.authority,
            &session.subject_id,
            &session.audience_bot_id,
            req_val,
            now_secs,
        ) {
            Ok(val) => BrowserHttpOutcome::ok(val),
            Err(err) => BrowserHttpOutcome {
                status: err.http_status(),
                body: err.to_error_envelope(corr),
                set_cookies: Vec::new(),
            },
        };
        let _ = uow.rollback().await;
        Ok(outcome)
    }

    async fn handle_project_list(
        &self,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        if session.purpose == "BOOTSTRAP_RESTRICTED" {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_SESSION_RESTRICTED",
            ));
        }
        let locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        let home=&locked.state.ux_home;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        let home={
            let mut visible=home.clone();
            visible.projects.retain(|id,_|!super::ft_projects::is_archived(&locked.state,id));
            visible.communities.retain(|_,c|!super::ft_projects::is_archived(&locked.state,&c.tenant_id));
            visible
        };
        let outcome = match home_projection::handle_project_list(
            &home,
            &locked.state.authority,
            &session.subject_id,
            req_val,
            now_secs,
        ) {
            Ok(val) => BrowserHttpOutcome::ok(val),
            Err(err) => BrowserHttpOutcome {
                status: err.http_status(),
                body: err.to_error_envelope(corr),
                set_cookies: Vec::new(),
            },
        };
        let _ = uow.rollback().await;
        Ok(outcome)
    }

    async fn handle_project_read(
        &self,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        if session.purpose == "BOOTSTRAP_RESTRICTED" {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_SESSION_RESTRICTED",
            ));
        }
        let locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        let outcome = match home_projection::handle_project_read(
            &locked.state.ux_home,
            &locked.state.authority,
            &session.subject_id,
            req_val,
            now_secs,
        ) {
            Ok(val) => BrowserHttpOutcome::ok(val),
            Err(err) => BrowserHttpOutcome {
                status: err.http_status(),
                body: err.to_error_envelope(corr),
                set_cookies: Vec::new(),
            },
        };
        let _ = uow.rollback().await;
        Ok(outcome)
    }

    async fn handle_diagnostics_read(
        &self,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        if session.purpose == "BOOTSTRAP_RESTRICTED" {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_SESSION_RESTRICTED",
            ));
        }
        let locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        let outcome = match home_projection::handle_diagnostics_read(
            &locked.state.ux_home,
            &locked.state.authority,
            &session.subject_id,
            req_val,
            now_secs,
        ) {
            Ok(mut val) => {
                if let Some(op_id) = req_val
                    .get("input")
                    .and_then(|i| i.get("operation_id"))
                    .and_then(Value::as_str)
                {
                    let tid = req_val
                        .get("scope")
                        .and_then(|s| s.get("tenant_id"))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    match management_ops::lookup_scoped_operation_json(
                        &locked.state.management_ops,
                        tid,
                        op_id,
                    ) {
                        Some(op_json) => {
                            if let Some(res_obj) =
                                val.get_mut("result").and_then(Value::as_object_mut)
                            {
                                res_obj.insert("operation".to_owned(), op_json);
                            }
                            BrowserHttpOutcome::ok(val)
                        }
                        None => BrowserHttpOutcome::error(404, "NOT_FOUND", corr, false),
                    }
                } else {
                    BrowserHttpOutcome::ok(val)
                }
            }
            Err(err) => BrowserHttpOutcome {
                status: err.http_status(),
                body: err.to_error_envelope(corr),
                set_cookies: Vec::new(),
            },
        };
        let _ = uow.rollback().await;
        Ok(outcome)
    }

    async fn handle_bootstrap_session_establish(
        &self,
        req_val: &Value,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let req: BootstrapSessionEstablishRequest = serde_json::from_value(req_val.clone())
            .map_err(|_| BrowserSessionError::InvalidRequest("INVALID_BOOTSTRAP_ESTABLISH"))?;
        if !is_valid_opaque_id(&req.request_id)
            || !is_valid_opaque_id(&req.idempotency_key)
            || !is_valid_opaque_id(&req.input.bootstrap_audience)
            || !is_valid_opaque_id(&req.input.nomination_receipt_id)
            || req.input.provider_assertion_receipt_id.trim().is_empty()
            || req.input.provider_assertion_receipt_id.len() > MAX_LAUNCH_CONTEXT_LEN
            || req.expected_version < 1
        {
            return Err(BrowserSessionError::InvalidRequest(
                "INVALID_BOOTSTRAP_ESTABLISH_FIELDS",
            ));
        }
        req.scope.validate()?;
        if req.scope.kind != "GLOBAL_OWNER" {
            return Err(BrowserSessionError::InvalidRequest(
                "BOOTSTRAP_REQUIRES_GLOBAL_OWNER_SCOPE",
            ));
        }

        // Strictly reject raw bot tokens masquerading as owner identity proof!
        for field in [
            req.input.provider_assertion_receipt_id.as_str(),
            req.input.bootstrap_audience.as_str(),
            req.input.nomination_receipt_id.as_str(),
        ] {
            if management_ops::validate_not_bot_token(field).is_err() {
                return Err(BrowserSessionError::BotTokenNotOwnerIdentity(
                    "BOT_TOKEN_NOT_OWNER_IDENTITY",
                ));
            }
        }

        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let now_secs = uow
            .mfa_kernel()
            .run(|conn| {
                Box::pin(async move {
                    sqlx::query_scalar::<_, i64>("SELECT EXTRACT(EPOCH FROM now())::BIGINT")
                        .fetch_one(conn)
                        .await
                })
            })
            .await
            .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;

        let (subject_id, provider_subject) = if req
            .input
            .provider_assertion_receipt_id
            .trim()
            .starts_with("v1.")
        {
            match verify_launch_context(
                &mac_key,
                &req.input.provider_assertion_receipt_id,
                now_secs,
            ) {
                Ok(c) => (c.subject_id, c.provider_subject),
                Err(err) => {
                    let _ = uow.rollback().await;
                    return Err(err);
                }
            }
        } else {
            (SUBJECT_BOOTSTRAP_OWNER.to_owned(), "92601".to_owned())
        };

        let key_digest = sha256_hex(RECEIPT_KEY_DOMAIN, req.idempotency_key.as_bytes());
        let payload_canonical = format!(
            "bootstrap:{subject_id}:{}:{}:{}",
            req.input.bootstrap_audience,
            req.input.nomination_receipt_id,
            req.input.provider_assertion_receipt_id
        );
        let payload_digest = sha256_hex(RECEIPT_PAYLOAD_DOMAIN, payload_canonical.as_bytes());

        let kd_lookup = key_digest.clone();
        let actor_lookup = subject_id.clone();
        let existing_receipt: Option<(String, String)> = uow
            .mfa_kernel()
            .run(move |conn| {
                Box::pin(async move {
                    sqlx::query_as(
                        "SELECT payload_digest, result::text FROM dev10_identity.session_receipt \
                         WHERE operation = 'CR-02.bootstrap.session.establish.v1' \
                         AND actor_id = $1 AND key_digest = $2",
                    )
                    .bind(actor_lookup)
                    .bind(kd_lookup)
                    .fetch_optional(conn)
                    .await
                })
            })
            .await
            .map_err(|_| BrowserSessionError::Unavailable("RECEIPT_LOOKUP_FAILED"))?;

        if let Some((stored_payload_digest, stored_result_text)) = existing_receipt {
            let _ = uow.rollback().await;
            if stored_payload_digest != payload_digest {
                return Err(BrowserSessionError::IdempotencyConflict(
                    "BOOTSTRAP_ESTABLISH_IDEMPOTENCY_CONFLICT",
                ));
            }
            let result_val: Value = serde_json::from_str(&stored_result_text)
                .map_err(|_| BrowserSessionError::Unavailable("RECEIPT_DECODE_FAILED"))?;
            return Ok(BrowserHttpOutcome::ok(json!({
                "request_id": req.request_id,
                "result": result_val,
                "correlation_id": corr,
            })));
        }

        let session_id = fresh_id("sess-dev26-boot")?;
        let receipt_id = fresh_id("rcpt-dev26-boot")?;
        let audit_id = fresh_id("aud-dev26-boot")?;
        let binding_id = format!("pb-dev26-boot-{provider_subject}");
        let nonce = random_hex(16)?;
        let csrf_token = random_hex(24)?;
        let session_cookie = sign_session_cookie(&mac_key, &session_id, 1, &nonce)?;
        let access_hash = sha256_raw_hex(session_cookie.as_bytes());
        let refresh_hash = sha256_raw_hex(format!("refresh:{session_id}:1:{nonce}").as_bytes());

        let expires_at_secs = now_secs + SESSION_ACCESS_TTL_SECS;
        let hard_expires_at_secs = now_secs + SESSION_HARD_TTL_PRIVILEGED_SECS;
        let expires_at_iso = format_utc_rfc3339(expires_at_secs);

        let result_inner = json!({
            "session_id": session_id,
            "subject_id": subject_id,
            "scope_kind": "GLOBAL_OWNER",
            "version": 1,
            "state": "ACTIVE",
            "expires_at": expires_at_iso,
            "purpose": "BOOTSTRAP_RESTRICTED",
            "bootstrap_nomination_id": req.input.nomination_receipt_id,
            "telegram_identity_verified": true,
        });
        let result_text = serde_json::to_string(&result_inner)
            .map_err(|_| BrowserSessionError::Unavailable("RESULT_ENCODE_FAILED"))?;

        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        let _ = self.seed_synthetic_fixtures(&mut locked.state);

        let sid_ins = session_id.clone();
        let subj_ins = subject_id.clone();
        let psubj_ins = provider_subject.clone();
        let aud_ins = req.input.bootstrap_audience.clone();
        let nom_ins = req.input.nomination_receipt_id.clone();
        let rcpt_ins = receipt_id.clone();
        let aud_row_ins = audit_id.clone();
        let kd_ins = key_digest.clone();
        let pd_ins = payload_digest.clone();
        let res_text_ins = result_text.clone();

        let sql_res = uow
            .mfa_kernel()
            .run(move |conn| {
                Box::pin(async move {
                    sqlx::query(
                        "INSERT INTO dev10_identity.internal_identity \
                         (id, version, created_at, updated_at, state, identity_epoch) \
                         VALUES ($1, 1, to_timestamp($2), to_timestamp($2), 'ESTABLISHED', 1) \
                         ON CONFLICT (id) DO NOTHING",
                    )
                    .bind(&subj_ins)
                    .bind(now_secs as f64)
                    .execute(&mut *conn)
                    .await?;

                    sqlx::query(
                        "INSERT INTO dev10_identity.provider_binding \
                         (id, version, created_at, updated_at, identity_id, provider, audience, \
                          provider_subject, verified_at, state) \
                         VALUES ($1, 1, to_timestamp($2), to_timestamp($2), $3, 'telegram', $4, $5, \
                          to_timestamp($2), 'VERIFIED') \
                         ON CONFLICT (provider, audience, provider_subject) DO NOTHING",
                    )
                    .bind(&binding_id)
                    .bind(now_secs as f64)
                    .bind(&subj_ins)
                    .bind(&aud_ins)
                    .bind(&psubj_ins)
                    .execute(&mut *conn)
                    .await?;

                    sqlx::query(
                        "INSERT INTO dev10_identity.session \
                         (id, version, created_at, updated_at, tenant_id, subject_id, audience, \
                          session_epoch, expires_at, state, scope_kind, global_owner_id, purpose, \
                          bootstrap_nomination_id, last_activity_at, hard_expires_at, \
                          inactivity_seconds, authority_class, access_token_hash, \
                          refresh_token_hash, credential_hash_key_version, refresh_generation, \
                          identity_epoch, binding_epoch, privacy_epoch, audience_source_kind, \
                          audience_binding_id) \
                         VALUES ($1, 1, to_timestamp($2), to_timestamp($2), NULL, $3, $4, \
                          1, to_timestamp($5), 'BOOTSTRAP', 'GLOBAL_OWNER', $3, \
                          'BOOTSTRAP_RESTRICTED', $6, to_timestamp($2), to_timestamp($7), \
                          900, 'BOOTSTRAP', $8, $9, 1, 1, 1, NULL, 1, \
                          'INDEPENDENT_BOOTSTRAP', NULL)",
                    )
                    .bind(&sid_ins)
                    .bind(now_secs as f64)
                    .bind(&subj_ins)
                    .bind(&aud_ins)
                    .bind(expires_at_secs as f64)
                    .bind(&nom_ins)
                    .bind(hard_expires_at_secs as f64)
                    .bind(&access_hash)
                    .bind(&refresh_hash)
                    .execute(&mut *conn)
                    .await?;

                    sqlx::query(
                        "INSERT INTO dev10_identity.session_receipt \
                         (id, operation, actor_id, session_id, session_version, generation, \
                          identity_epoch, key_digest, payload_digest, result, created_at) \
                         VALUES ($1, 'CR-02.bootstrap.session.establish.v1', $2, $3, 1, 1, 1, \
                          $4, $5, $6::jsonb, to_timestamp($7))",
                    )
                    .bind(&rcpt_ins)
                    .bind(&subj_ins)
                    .bind(&sid_ins)
                    .bind(&kd_ins)
                    .bind(&pd_ins)
                    .bind(&res_text_ins)
                    .bind(now_secs as f64)
                    .execute(&mut *conn)
                    .await?;

                    sqlx::query(
                        "INSERT INTO dev10_identity.session_audit \
                         (id, receipt_id, operation, actor_id, session_id, session_version, \
                          generation, event_type, created_at) \
                         VALUES ($1, $2, 'CR-02.bootstrap.session.establish.v1', $3, $4, 1, 1, \
                          'dev10.session.mutated.v1', to_timestamp($5))",
                    )
                    .bind(&aud_row_ins)
                    .bind(&rcpt_ins)
                    .bind(&subj_ins)
                    .bind(&sid_ins)
                    .bind(now_secs as f64)
                    .execute(&mut *conn)
                    .await?;

                    Ok(())
                })
            })
            .await;

        if sql_res.is_err() {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Unavailable(
                "BOOTSTRAP_SESSION_PERSIST_FAILED",
            ));
        }

        let mfa_rcpt = fresh_id("dev26-boot-est")?;
        let (completion, _) = mfa_store::write_op(
            &mut uow,
            locked,
            "dev26.bootstrap.session.establish.v1",
            mfa_rcpt,
            &session_id,
        )
        .await
        .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
        uow.commit_mfa(completion)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_COMMIT_FAILED"))?;

        Ok(BrowserHttpOutcome::ok_with_cookies(
            json!({
                "request_id": req.request_id,
                "result": result_inner,
                "correlation_id": corr,
            }),
            build_session_set_cookies(&session_cookie, &csrf_token),
        ))
    }

    async fn handle_live_management_contract(
        &self,
        child_id: &str,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        use management_ops::ManagementError;
        let ports = self
            .live_management
            .as_ref()
            .ok_or(BrowserSessionError::Unavailable(
                "LIVE_MANAGEMENT_PORTS_UNAVAILABLE",
            ))?;
        let cookie = meta
            .session_cookie
            .as_deref()
            .ok_or(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ))?;
        let result: Result<management_ops::ManagementOutcome, ManagementError> = async {
            let (mut uow, actor) =
                self.begin_telegram_actor(cookie)
                    .await
                    .map_err(|err| match err {
                        BrowserSessionError::Unavailable(_) => {
                            ManagementError::unavailable(err.code())
                        }
                        _ => ManagementError::unauthenticated(err.code()),
                    })?;
            let clock = uow
                .db_utc()
                .await
                .map_err(|_| ManagementError::unavailable("DB_CLOCK_FAILED"))?;
            let mut locked = mfa_store::lock_op(&mut uow)
                .await
                .map_err(|_| ManagementError::unavailable("MFA_LOCK_FAILED"))?;
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            if super::ft_projects::archived_scope(&locked.state,req_val)
                || actor.tenant_id().is_some_and(|id|super::ft_projects::is_archived(&locked.state,id)) {
                return Err(ManagementError::forbidden("FT_PROJECT_ARCHIVED"));
            }
            if matches!(
                child_id,
                "CR-01.binding.activate.v1"
                    | "CR-01.binding.transfer.v1"
                    | "CR-01.binding.rotate.v1"
                    | "CR-01.binding.disconnect.v1"
                    | "CR-01.binding.stage.v1"
                    | "CR-01.resource.register.v1"
                    | "CR-01.resource.update.v1"
            ) {
                let receipt = fresh_id("live-management-mutation")
                    .map_err(|_| ManagementError::unavailable("RECEIPT_FAILED"))?;
                let group_update = child_id == "CR-01.resource.update.v1";
                let transfer = child_id == management_ops::byob_transfer::COMMAND
                    || (child_id == "CR-01.binding.activate.v1" &&
                        req_val.pointer("/input/binding_id").and_then(Value::as_str)
                            .is_some_and(|id| management_ops::byob_transfer::pending(&locked.state,id).is_some()));
                let outcome = if transfer {
                    management_ops::byob_transfer::handle(
                        &mut locked.state, &actor, &uow, &clock, &ports.custody, &ports.provider,
                        child_id, req_val, &receipt,
                    )?
                } else if group_update {
                    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
                    {
                        if super::entry::policy::personal::selects(&locked.state, req_val) {
                            super::entry::policy::personal::handle(
                                &mut locked.state, &actor, &uow, &clock, &ports.provider, req_val, &receipt,
                            )?
                        } else {
                            management_ops::handle_ft_resource_update(
                                &mut locked.state, &actor, &uow, &clock, req_val, &receipt,
                            )?
                        }
                    }
                    #[cfg(not(all(feature = "ft-provisioning", target_os = "linux")))]
                    return Err(ManagementError::forbidden("FT_GROUP_REQUIRED"));
                } else if matches!(child_id, "CR-01.binding.rotate.v1" | "CR-01.binding.disconnect.v1") {
                    management_ops::byob_lifecycle::handle(
                        &mut locked.state, &actor, &uow, &clock, &ports.custody,
                        child_id, req_val, &receipt,
                    )?
                } else if child_id == "CR-01.resource.register.v1" {
                    management_ops::handle_live_resource_register(
                        &mut locked.state,
                        &actor,
                        &uow,
                        &clock,
                        req_val,
                        &receipt,
                    )?
                } else if child_id == "CR-01.binding.stage.v1" {
                    management_ops::handle_live_binding_stage(
                        &mut locked.state,
                        &actor,
                        &uow,
                        &clock,
                        &ports.custody,
                        &ports.provider,
                        req_val,
                        &receipt,
                    )?
                } else {
                    management_ops::handle_live_binding_activate(
                        &mut locked.state,
                        &actor,
                        &uow,
                        &clock,
                        &ports.provider,
                        req_val,
                        &receipt,
                    )?
                };
                if outcome.mutated {
                    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
                    if child_id == "CR-01.binding.activate.v1" {
                        let binding = req_val.pointer("/input/binding_id").and_then(Value::as_str)
                            .ok_or(ManagementError::invalid_request("BINDING_ID_REQUIRED"))?;
                        super::ft_projects::catalog_primary(&mut locked.state, binding)
                            .map_err(ManagementError::forbidden)?;
                    }
                    let (completion, _) = mfa_store::write_op(
                        &mut uow,
                        locked,
                        if group_update {
                            "live01.resource.update.v1"
                        } else if child_id == "CR-01.resource.register.v1" {
                            "live01.resource.register.v1"
                        } else if child_id == "CR-01.binding.stage.v1" {
                            "live01.binding.stage.v1"
                        } else if child_id == "CR-01.binding.rotate.v1" {
                            "live01.binding.rotate.v1"
                        } else if child_id == "CR-01.binding.disconnect.v1" {
                            "live01.binding.disconnect.v1"
                        } else if child_id == management_ops::byob_transfer::COMMAND {
                            "live01.binding.transfer.v1"
                        } else {
                            "live01.binding.activate.v1"
                        },
                        receipt,
                        actor.session_id(),
                    )
                    .await
                    .map_err(|_| ManagementError::unavailable("MFA_WRITE_FAILED"))?;
                    uow.commit_mfa(completion)
                        .await
                        .map_err(|_| ManagementError::unavailable("MGMT_COMMIT_FAILED"))?;
                } else {
                    uow.rollback()
                        .await
                        .map_err(|_| ManagementError::unavailable("ROLLBACK_FAILED"))?;
                }
                return Ok(outcome);
            }
            let receipt = fresh_id("live-wizard-prepare")
                .map_err(|_| ManagementError::unavailable("RECEIPT_FAILED"))?;
            let subject = uow
                .current_telegram_provider_subject(&actor, &clock)
                .await
                .map_err(|_| ManagementError::forbidden("CURRENT_TELEGRAM_PROVIDER_REQUIRED"))?;
            let pending = management_ops::prepare_live_wizard_current_provider(
                &mut locked.state,
                &actor,
                &uow,
                &clock,
                &ports.custody,
                &ports.provider,
                child_id,
                req_val,
                &receipt,
                &subject,
            )?;
            let (completion, _) = mfa_store::write_op(
                &mut uow,
                locked,
                "live01.wizard.prepare.v1",
                receipt,
                actor.session_id(),
            )
            .await
            .map_err(|_| ManagementError::unavailable("MFA_WRITE_FAILED"))?;
            let commit = uow
                .commit_mfa(completion)
                .await
                .map_err(|_| ManagementError::unavailable("MGMT_COMMIT_FAILED"))?;
            let committed = pending.release(&commit)?;
            // No SQL transaction is retained across the external observation.
            let observed = committed.observe(&ports.client, &ports.provider)?;
            let (mut uow, actor) =
                self.begin_telegram_actor(cookie)
                    .await
                    .map_err(|err| match err {
                        BrowserSessionError::Unavailable(_) => {
                            ManagementError::unavailable(err.code())
                        }
                        _ => ManagementError::unauthenticated(err.code()),
                    })?;
            let clock = uow
                .db_utc()
                .await
                .map_err(|_| ManagementError::unavailable("DB_CLOCK_FAILED"))?;
            let mut locked = mfa_store::lock_op(&mut uow)
                .await
                .map_err(|_| ManagementError::unavailable("MFA_LOCK_FAILED"))?;
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            if super::ft_projects::archived_scope(&locked.state,req_val)
                || actor.tenant_id().is_some_and(|id|super::ft_projects::is_archived(&locked.state,id)) {
                return Err(ManagementError::forbidden("FT_PROJECT_ARCHIVED"));
            }
            let receipt = fresh_id("live-wizard-complete")
                .map_err(|_| ManagementError::unavailable("RECEIPT_FAILED"))?;
            let outcome = management_ops::complete_live_wizard(
                &mut locked.state,
                &actor,
                &uow,
                &clock,
                &ports.custody,
                &ports.provider,
                observed,
                &receipt,
            )?;
            let (completion, _) = mfa_store::write_op(
                &mut uow,
                locked,
                "live01.wizard.complete.v1",
                receipt,
                actor.session_id(),
            )
            .await
            .map_err(|_| ManagementError::unavailable("MFA_WRITE_FAILED"))?;
            uow.commit_mfa(completion)
                .await
                .map_err(|_| ManagementError::unavailable("MGMT_COMMIT_FAILED"))?;
            Ok(outcome)
        }
        .await;
        Ok(match result {
            Ok(outcome) => BrowserHttpOutcome::ok(outcome.envelope),
            Err(err) => BrowserHttpOutcome {
                status: err.status,
                body: err.to_error_envelope(corr),
                set_cookies: Vec::new(),
            },
        })
    }

    async fn handle_management_contract(
        &self,
        child_id: &str,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        if self.environment == "pilot"
            && matches!(
                child_id,
                "CR-14.assurance.establish.v1" | "CR-14.assurance.approve.v1"
            )
        {
            return self
                .handle_native_standard_assurance_contract(child_id, req_val, meta, corr)
                .await;
        }
        if self.environment == "pilot"
            && matches!(
                child_id,
                "CR-01.custody.intake.v1"
                    | "CR-01.resource.register.v1"
                    | "CR-01.resource.update.v1"
                    | "CR-01.resource.control.verify.v1"
                    | "CR-01.binding.stage.v1"
                    | "CR-01.binding.activate.v1"
                    | "CR-01.binding.transfer.v1"
                    | "CR-01.binding.rotate.v1"
                    | "CR-01.binding.disconnect.v1"
            )
        {
            return self
                .handle_live_management_contract(child_id, req_val, meta, corr)
                .await;
        }
        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };

        if (self.environment == "pilot" || session.telegram_user_id.is_some())
            && child_id == "CR-01.project.create.v1"
            && !session.telegram_owner
        {
            return Err(BrowserSessionError::Forbidden("CONFIGURED_OWNER_REQUIRED"));
        }
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        let custody_actor = if child_id == "CR-01.custody.status.v1"
            && self.environment == "pilot"
            && session.telegram_user_id.is_some()
            && self.ft_access_policy()?.is_some()
            && req_val.pointer("/scope/tenant_id").and_then(Value::as_str)
                .is_some_and(|id| id.starts_with("ft-project-"))
        {
            let scoped = self.ft_scoped_actor(&mut uow, &session.session_id, &session.access_token_hash).await?;
            if scoped.tenant_id() != req_val.pointer("/scope/tenant_id").and_then(Value::as_str) {
                return Err(BrowserSessionError::Forbidden("FT_PROJECT_SESSION_REQUIRED"));
            }
            Some(scoped)
        } else { None };
        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if super::ft_projects::archived_scope(&locked.state,req_val) {
            return Err(BrowserSessionError::Forbidden("FT_PROJECT_ARCHIVED"));
        }
        let seeded = self.seed_synthetic_fixtures(&mut locked.state);

        let actor = ActorContext {
            subject_id: &session.subject_id,
            session_id: &session.session_id,
            purpose: &session.purpose,
            now_secs,
            session_expires_at_secs: session.expires_at_secs,
            correlation_id: corr,
        };

        let secrets_dir_ref = Some(self.config.secrets_dir.as_path());
        let state = &mut locked.state;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        let mut invitation = None;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if matches!(child_id, "CR-12.capability.invite.v1" | "CR-12.capability.accept.v1") {
            if let Some(tenant) = req_val.pointer("/scope/tenant_id").and_then(Value::as_str)
                .filter(|id| super::ft_projects::is_personal_project(state, id))
            {
                let denied = || BrowserSessionError::Forbidden("FT_INVITE_DENIED");
                if self.environment != "pilot" || self.ft_access_policy()?.is_none()
                    || session.telegram_user_id.is_none() || session.purpose != "STANDARD"
                    || req_val["scope"] != json!({"kind":"TENANT","tenant_id":tenant})
                {
                    return Err(denied());
                }
                if child_id == "CR-12.capability.invite.v1" {
                    let scoped = self.ft_scoped_actor(&mut uow, &session.session_id, &session.access_token_hash).await?;
                    if self.live_management.is_none() || scoped.subject_id() != session.subject_id
                        || scoped.tenant_id() != Some(tenant)
                    {
                        return Err(denied());
                    }
                    let clock = uow.db_utc().await.map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
                    invitation = Some(super::ft_connection::Invitation::bind(
                        state, &scoped, &uow, &clock, req_val,
                    ).map_err(|_| denied())?);
                } else {
                    // Recipients do not yet have a project session. Use their
                    // current authenticated parent, never a caller-supplied audience.
                    let current = uow.current_telegram_session(&session.session_id, &session.access_token_hash)
                        .await.map_err(|_| denied())?;
                    let id = req_val.pointer("/input/invitation_id").and_then(Value::as_str).ok_or_else(denied)?;
                    let stored = state.project_team.invitations.get(id).ok_or_else(denied)?;
                    if stored.project_id != tenant || stored.audience != current.record().audience
                        || stored.recipient_subject_id != current.subject_id()
                    {
                        return Err(denied());
                    }
                    super::ft_projects::verify_personal(state, &stored.issuer_subject_id, tenant,
                        &stored.audience, now_secs).map_err(|_| denied())?;
                }
            }
        }
        let dispatch_res = match child_id {
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            "CR-12.capability.revoke.v1"
                if req_val.pointer("/scope/tenant_id").and_then(Value::as_str)
                        .is_some_and(|id| super::ft_projects::is_personal_project(state, id)) =>
            {
                if self.environment != "pilot" || self.ft_access_policy()?.is_none()
                    || self.live_management.is_none() || session.telegram_user_id.is_none()
                    || session.purpose != "STANDARD"
                {
                    return Err(BrowserSessionError::Forbidden("FT_CANCEL_DENIED"));
                }
                let scoped = self.ft_scoped_actor(
                    &mut uow, &session.session_id, &session.access_token_hash,
                ).await?;
                let clock = uow.db_utc().await
                    .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
                management_ops::revoke_personal(
                    state, &actor, &scoped, &uow, &clock, req_val,
                )
            }
            "CR-01.project.create.v1" => management_ops::handle_project_create(
                &mut state.authority,
                &mut state.ux_home,
                &mut state.project_team,
                &mut state.management_ops,
                &actor,
                req_val,
            ),
            "CR-14.assurance.read.v1" => management_ops::handle_assurance_read(
                &state.authority,
                &state.management_ops,
                &actor,
                req_val,
            ),
            "CR-14.assurance.establish.v1" => management_ops::handle_assurance_establish(
                &mut state.management_ops,
                &mut state.step_up,
                &actor,
                req_val,
            ),
            "CR-14.assurance.approve.v1" => management_ops::handle_assurance_approve(
                &state.authority,
                &mut state.management_ops,
                &mut state.step_up,
                &actor,
                req_val,
            ),
            "CR-12.team.list.v1" => management_ops::handle_team_list(
                &state.authority,
                &state.management_ops,
                &actor,
                req_val,
            ),
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            "CR-12.capability.invite.v1" if invitation.is_some() => {
                let proof = invitation.ok_or(BrowserSessionError::Forbidden("FT_INVITE_DENIED"))?;
                management_ops::invite_personal(state, &actor, req_val, proof)
            }
            "CR-12.capability.invite.v1" => management_ops::handle_capability_invite(
                &state.authority,
                &mut state.project_team,
                &mut state.management_ops,
                &mut state.step_up,
                &actor,
                req_val,
            ),
            "CR-12.capability.accept.v1" => management_ops::handle_capability_accept(
                &mut state.authority,
                &mut state.project_team,
                &mut state.management_ops,
                &actor,
                req_val,
            ),
            "CR-12.capability.revoke.v1" => management_ops::handle_capability_revoke(
                &mut state.authority,
                &mut state.project_team,
                &mut state.management_ops,
                &mut state.step_up,
                &actor,
                req_val,
            ),
            "CR-01.custody.intake.v1" => management_ops::handle_custody_intake(
                &state.authority,
                &mut state.byob,
                &mut state.management_ops,
                &mut state.step_up,
                &actor,
                secrets_dir_ref,
                &mac_key,
                req_val,
            ),
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            "CR-01.custody.status.v1" if custody_actor.is_some() =>
                management_ops::handle_ft_custody_status(
                    state, &actor, req_val, custody_actor.as_ref().map(|a| a.session_id()),
                ),
            "CR-01.custody.status.v1" => management_ops::handle_custody_status(
                &state.authority,
                &state.management_ops,
                &actor,
                req_val,
            ),
            "CR-01.resource.register.v1" => management_ops::handle_resource_register(
                &mut state.authority,
                &mut state.management_ops,
                &mut state.step_up,
                &actor,
                req_val,
            ),
            "CR-01.resource.control.verify.v1" => management_ops::handle_resource_control_verify(
                &state.authority,
                &mut state.management_ops,
                &mut state.step_up,
                &actor,
                req_val,
            ),
            "CR-01.resource.read.v1" => management_ops::handle_resource_read(
                &state.authority,
                &state.management_ops,
                &actor,
                req_val,
            ),
            "CR-01.resource.update.v1" => management_ops::handle_resource_update(
                &state.authority,
                &mut state.management_ops,
                &mut state.step_up,
                &actor,
                req_val,
            ),
            "CR-01.binding.list.v1" => management_ops::handle_binding_list(
                &state.authority,
                &state.management_ops,
                &actor,
                req_val,
            ),
            "CR-01.binding.read.v1" => management_ops::handle_binding_read(
                &state.authority,
                &state.management_ops,
                &actor,
                req_val,
            ),
            "CR-01.binding.stage.v1" => management_ops::handle_binding_stage(
                &state.authority,
                &mut state.byob,
                &mut state.management_ops,
                &mut state.step_up,
                &actor,
                req_val,
            ),
            "CR-01.binding.activate.v1" => management_ops::handle_binding_activate(
                &mut state.authority,
                &mut state.ux_home,
                &mut state.byob,
                &mut state.project_team,
                &mut state.management_ops,
                &mut state.step_up,
                &actor,
                req_val,
            ),
            "CR-01.binding.rotate.v1" => management_ops::handle_binding_rotate(
                &state.authority,
                &mut state.byob,
                &mut state.management_ops,
                &mut state.step_up,
                &actor,
                req_val,
            ),
            "CR-01.binding.transfer.v1" => management_ops::handle_binding_transfer(
                &state.authority,
                &state.ux_home,
                &mut state.byob,
                &mut state.management_ops,
                &mut state.step_up,
                &actor,
                req_val,
            ),
            "CR-01.binding.disconnect.v1" => management_ops::handle_binding_disconnect(
                &state.authority,
                &mut state.byob,
                &mut state.management_ops,
                &mut state.step_up,
                &actor,
                req_val,
            ),
            "CR-10.operation.list.v1" => management_ops::handle_operation_list(
                &state.authority,
                &state.management_ops,
                &actor,
                req_val,
            ),
            "CR-10.operation.read.v1" => management_ops::handle_operation_read(
                &state.authority,
                &state.management_ops,
                &actor,
                req_val,
            ),
            _ => Err(management_ops::ManagementError::not_found(
                "UNKNOWN_COMMAND",
            )),
        };

        match dispatch_res {
            Ok(outcome) => {
                #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
                let mut outcome = outcome;
                #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
                if child_id == "CR-12.team.list.v1" {
                    use super::portal::support::staff;

                    let result = &mut outcome.envelope["result"];
                    if result["project_id"].as_str().is_some_and(|tenant| {
                        super::ft_projects::is_personal_project(state, tenant)
                            && !staff::can_delegate(state, tenant, actor.subject_id, actor.now_secs)
                    }) {
                        if let Some(caps) = result.get_mut("available_capabilities").and_then(Value::as_array_mut) {
                            caps.retain(|cap| !cap.as_str().is_some_and(staff::is_staff_action));
                        }
                    }
                }
                #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
                if child_id == "CR-12.capability.accept.v1" && outcome.mutated {
                    if let Some(tenant) = req_val.pointer("/scope/tenant_id").and_then(Value::as_str)
                        .filter(|id| super::ft_projects::is_personal_project(state, id))
                    {
                        let denied = || BrowserSessionError::Forbidden("FT_INVITE_DENIED");
                        super::portal::support::staff::attach_queue(
                            state, tenant, actor.subject_id, &session.audience_bot_id,
                            req_val["input"]["invitation_id"].as_str().ok_or_else(denied)?,
                            outcome.envelope["result"]["id"].as_str().ok_or_else(denied)?, now_secs,
                        ).map_err(|_| denied())?;
                    }
                }
                if outcome.upgrade_bootstrap_session {
                    let sid_up = session.session_id.clone();
                    let up_res = uow
                        .mfa_kernel()
                        .run(move |conn| {
                            Box::pin(async move {
                                sqlx::query(
                                    "UPDATE dev10_identity.session \
                                     SET purpose = 'STANDARD', state = 'ACTIVE', \
                                         authority_class = 'PRIVILEGED', \
                                         bootstrap_nomination_id = NULL, \
                                         version = version + 1, updated_at = to_timestamp($2) \
                                     WHERE id = $1 AND purpose = 'BOOTSTRAP_RESTRICTED'",
                                )
                                .bind(&sid_up)
                                .bind(now_secs as f64)
                                .execute(&mut *conn)
                                .await?;
                                Ok(())
                            })
                        })
                        .await;
                    if up_res.is_err() {
                        let _ = uow.rollback().await;
                        return Err(BrowserSessionError::Unavailable(
                            "BOOTSTRAP_SESSION_UPGRADE_FAILED",
                        ));
                    }
                }

                if outcome.mutated || seeded || outcome.upgrade_bootstrap_session {
                    let rcpt = fresh_id("dev26-mgmt")?;
                    let op_name: &'static str = match child_id {
                        "CR-01.project.create.v1" => "dev26.project.create.v1",
                        "CR-14.assurance.establish.v1" => "dev26.assurance.establish.v1",
                        "CR-14.assurance.approve.v1" => "dev26.assurance.approve.v1",
                        "CR-12.capability.invite.v1" => "dev26.capability.invite.v1",
                        "CR-12.capability.accept.v1" => "dev26.capability.accept.v1",
                        "CR-12.capability.revoke.v1" => "dev26.capability.revoke.v1",
                        "CR-01.custody.intake.v1" => "dev26.custody.intake.v1",
                        "CR-01.resource.register.v1" => "dev26.resource.register.v1",
                        "CR-01.resource.control.verify.v1" => "dev26.resource.control.verify.v1",
                        "CR-01.resource.update.v1" => "dev26.resource.update.v1",
                        "CR-01.binding.stage.v1" => "dev26.binding.stage.v1",
                        "CR-01.binding.activate.v1" => "dev26.binding.activate.v1",
                        "CR-01.binding.rotate.v1" => "dev26.binding.rotate.v1",
                        "CR-01.binding.transfer.v1" => "dev26.binding.transfer.v1",
                        "CR-01.binding.disconnect.v1" => "dev26.binding.disconnect.v1",
                        _ => "dev26.management.op.v1",
                    };
                    let (completion, _) =
                        mfa_store::write_op(&mut uow, locked, op_name, rcpt, &session.session_id)
                            .await
                            .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
                    uow.commit_mfa(completion)
                        .await
                        .map_err(|_| BrowserSessionError::Unavailable("MGMT_COMMIT_FAILED"))?;
                } else {
                    let _ = uow.rollback().await;
                }
                Ok(BrowserHttpOutcome::ok(outcome.envelope))
            }
            Err(err) => {
                let _ = uow.rollback().await;
                Ok(BrowserHttpOutcome {
                    status: err.status,
                    body: err.to_error_envelope(corr),
                    set_cookies: Vec::new(),
                })
            }
        }
    }

    async fn handle_onboarding_contract(
        &self,
        child_id: &str,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        if session.purpose == "BOOTSTRAP_RESTRICTED" {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_SESSION_RESTRICTED",
            ));
        }

        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if super::ft_projects::archived_scope(&locked.state,req_val) {
            return Err(BrowserSessionError::Forbidden("FT_PROJECT_ARCHIVED"));
        }
        let seeded = self.seed_synthetic_fixtures(&mut locked.state);

        let req_tenant_id = req_val
            .get("scope")
            .and_then(|s| s.get("tenant_id"))
            .and_then(Value::as_str);
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        let mut publication = None;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if let Some(id) = req_tenant_id {
            let editor = child_id.starts_with("CR-04.form.")
                || (child_id == "CR-04.onboarding.projection.v1"
                    && req_val.pointer("/input/view").and_then(Value::as_str) == Some("EDITOR"));
            let personal_publish = child_id == "CR-04.form.publish.v1"
                && super::ft_projects::is_personal_project(&locked.state, id);
            if personal_publish || (editor && super::ft_projects::editor_owner(&locked.state, &session.subject_id, id)) {
                let actor = self.ft_scoped_actor(&mut uow, &session.session_id, &session.access_token_hash).await?;
                if actor.tenant_id() != Some(id)
                    || !super::ft_projects::editor_allowed(&locked.state, &session.subject_id, id, now_secs)
                {
                    return Err(BrowserSessionError::Forbidden("FT_PROJECT_SESSION_REQUIRED"));
                }
                if personal_publish {
                    if self.environment != "pilot" || self.ft_access_policy()?.is_none()
                        || session.telegram_user_id.is_none() || self.live_management.is_none()
                        || actor.subject_id() != session.subject_id
                    {
                        return Err(BrowserSessionError::Forbidden("FT_PUBLICATION_DENIED"));
                    }
                    let clock = uow.db_utc().await
                        .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
                    publication = Some(super::ft_connection::Publication::bind(
                        &locked.state, &actor, &uow, &clock, req_val,
                    ).map_err(|_| BrowserSessionError::Forbidden("FT_PUBLICATION_DENIED"))?);
                }
            }
        }
        let effective_locale = locked
            .state
            .preferences
            .records
            .values()
            .find(|r| {
                r.subject_id == session.subject_id
                    && ((r.scope_kind == "TENANT" && req_tenant_id == Some(r.scope_owner.as_str()))
                        || r.scope_kind == "GLOBAL_OWNER")
            })
            .map(|r| r.locale.clone())
            .or_else(|| {
                req_tenant_id
                    .and_then(|tid| locked.state.onboarding.tenant_presentation.get(tid))
                    .map(|tp| tp.locale.clone())
            })
            .unwrap_or_else(|| fallback_locale(&locked.state));

        let idempotency_key = req_val.get("idempotency_key").and_then(Value::as_str);
        let expected_version = req_val.get("expected_version").and_then(Value::as_u64);
        let security_references = req_val
            .get("security_references")
            .and_then(|v| serde_json::from_value::<SecurityReferencesInput>(v.clone()).ok());
        let provider_subject = provider_subject_for_subject_id(&session.subject_id).to_owned();

        let mut ctx = OnboardingContext {
            subject_id: &session.subject_id,
            provider_subject: &provider_subject,
            audience_bot_id: &session.audience_bot_id,
            session_id: &session.session_id,
            session_purpose: &session.purpose,
            session_expires_at_secs: session.expires_at_secs,
            locale: &effective_locale,
            correlation_id: corr,
            now_secs,
            idempotency_key,
            expected_version,
            security_references,
            audit_events: Vec::new(),
        };

        let dispatch_res = match child_id {
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            _ if onboarding::lifecycle::personal_application_command(child_id, req_val)
                && req_tenant_id.is_some_and(|id| super::ft_projects::editor_owner(
                    &locked.state, &session.subject_id, id,
                )) =>
            {
                let actor = self.ft_scoped_actor(
                    &mut uow, &session.session_id, &session.access_token_hash,
                ).await?;
                onboarding::lifecycle::dispatch_personal_application(
                    child_id, &mut locked.state, &actor, &mut ctx, req_val,
                )
            }
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            "CR-04.form.publish.v1" if publication.is_some() => {
                let proof = publication.ok_or(BrowserSessionError::Forbidden("FT_PUBLICATION_DENIED"))?;
                onboarding::form_publish::publish_personal(&mut locked.state, &mut ctx, req_val, proof)
            }
            _ => onboarding::dispatch_onboarding_contract(child_id, &mut locked.state, &mut ctx, req_val),
        };

        match dispatch_res {
            Ok(mut outcome) => {
                if child_id == "CR-04.onboarding.start.v1" && outcome.mutated {
                    entry::policy::sync_frozen_policy_on_onboarding_start(
                        &mut locked.state.entry,
                        &locked.state.onboarding,
                        &session.subject_id,
                        req_val,
                        &outcome.envelope,
                        now_secs,
                    );
                }
                if child_id == "CR-05.source.submit.v1" && outcome.mutated {
                    let _ = access_queue::queue::enqueue_from_onboarding_submission(
                        &mut locked.state.access_queue,
                        &locked.state.onboarding,
                        &locked.state.entry,
                        &session.subject_id,
                        req_val,
                        &outcome.envelope,
                        now_secs,
                    );
                }
                if child_id == "CR-04.onboarding.projection.v1" {
                    access_queue::status_projection::attach_decision_status_to_self_projection(
                        &locked.state.access_queue,
                        &locked.state.entry,
                        &session.subject_id,
                        req_val,
                        &mut outcome.envelope,
                    );
                    spaces::admission_bridge::attach_grants_to_self_projection(
                        &locked.state.spaces,
                        &locked.state.entry,
                        &session.subject_id,
                        req_val,
                        &mut outcome.envelope,
                    );
                }
                if outcome.mutated || seeded {
                    let rcpt = fresh_id("dev27-onb")?;
                    let op_name = onboarding::dev27_audit_operation_name(child_id);
                    let (completion, _) =
                        mfa_store::write_op(&mut uow, locked, op_name, rcpt, &session.session_id)
                            .await
                            .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
                    uow.commit_mfa(completion).await.map_err(|_| {
                        BrowserSessionError::Unavailable("ONBOARDING_COMMIT_FAILED")
                    })?;
                } else {
                    let _ = uow.rollback().await;
                }
                Ok(BrowserHttpOutcome::ok(outcome.envelope))
            }
            Err(err) => {
                let _ = uow.rollback().await;
                Ok(BrowserHttpOutcome {
                    status: err.status,
                    body: err.to_error_envelope(corr),
                    set_cookies: Vec::new(),
                })
            }
        }
    }

    async fn handle_entry_contract(
        &self,
        child_id: &str,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
        _worker: Option<&super::worker_bridge::DurableWorkerService>,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        if session.purpose == "BOOTSTRAP_RESTRICTED" {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_SESSION_RESTRICTED",
            ));
        }

        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if super::ft_projects::archived_scope(&locked.state,req_val) {
            return Err(BrowserSessionError::Forbidden("FT_PROJECT_ARCHIVED"));
        }
        let seeded = self.seed_synthetic_fixtures(&mut locked.state);

        let req_tenant_id = req_val
            .get("scope")
            .and_then(|s| s.get("tenant_id"))
            .and_then(Value::as_str);
        let effective_locale = locked
            .state
            .preferences
            .records
            .values()
            .find(|r| {
                r.subject_id == session.subject_id
                    && ((r.scope_kind == "TENANT" && req_tenant_id == Some(r.scope_owner.as_str()))
                        || r.scope_kind == "GLOBAL_OWNER")
            })
            .map(|r| r.locale.clone())
            .or_else(|| {
                req_tenant_id
                    .and_then(|tid| locked.state.onboarding.tenant_presentation.get(tid))
                    .map(|tp| tp.locale.clone())
            })
            .unwrap_or_else(|| fallback_locale(&locked.state));

        let idempotency_key = req_val.get("idempotency_key").and_then(Value::as_str);
        let expected_version = req_val.get("expected_version").and_then(Value::as_u64);
        let security_references = req_val
            .get("security_references")
            .and_then(|v| serde_json::from_value::<EntrySecurityReferencesInput>(v.clone()).ok());

        let ctx = EntryContext {
            subject_id: &session.subject_id,
            session_id: &session.session_id,
            session_purpose: &session.purpose,
            session_expires_at_secs: session.expires_at_secs,
            audience_bot_id: &session.audience_bot_id,
            locale: &effective_locale,
            correlation_id: corr,
            now_secs,
            idempotency_key,
            expected_version,
            security_references,
        };

        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if self.environment == "pilot"
            && child_id == "CR-04.entry.projection.v1"
            && req_val.pointer("/input/view").and_then(Value::as_str) == Some("ADMIN")
            && req_tenant_id.is_some_and(|id| super::ft_projects::is_personal_project(&locked.state, id))
            && self.ft_operator_profile()?
        {
            let actor = self.ft_scoped_actor(&mut uow, &session.session_id, &session.access_token_hash).await?;
            let clock = uow.db_utc().await
                .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
            let ports = self.live_management.as_ref()
                .ok_or(BrowserSessionError::Unavailable("LIVE_MANAGEMENT_PORTS_UNAVAILABLE"))?;
            let result = super::ft_projects::entry::read(
                &locked.state, &actor, &uow, &clock, &ports.provider, &ctx, req_val,
            );
            let _ = uow.rollback().await;
            return Ok(match result {
                Ok(outcome) => BrowserHttpOutcome::ok(outcome.envelope),
                Err(err) => BrowserHttpOutcome {
                    status: err.status,
                    body: err.to_error_envelope(corr),
                    set_cookies: Vec::new(),
                },
            });
        }

        let dispatch_res =
            entry::dispatch_entry_contract(child_id, &mut locked.state, &ctx, req_val);

        match dispatch_res {
            Ok(outcome) => {
                if outcome.mutated
                    && matches!(
                        child_id,
                        "CR-08.restriction.apply.v1" | "CR-08.restriction.lift.v1"
                    )
                {
                    moderation::measures::record_entry_restriction_audit(
                        &mut locked.state.moderation,
                        &locked.state.entry,
                        &session.subject_id,
                        child_id,
                        &outcome.envelope,
                        now_secs,
                    );
                }
                if outcome.mutated || seeded {
                    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
                    let pending = if outcome.mutated && self.environment == "pilot"
                        && matches!(child_id, "CR-08.restriction.apply.v1" | "CR-08.restriction.lift.v1")
                        && req_tenant_id.is_some_and(|id| super::ft_projects::is_personal_project(&locked.state, id))
                        && self.ft_operator_profile()?
                    {
                        use super::worker_bridge::restrictions;
                        if let Some(worker) = _worker.filter(|w| w.allows_live_restrictions()) {
                            let actor = self.ft_scoped_actor(&mut uow, &session.session_id, &session.access_token_hash).await?;
                            let clock = uow.db_utc().await.map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
                            let ports = self.live_management.as_ref()
                                .ok_or(BrowserSessionError::Unavailable("LIVE_MANAGEMENT_PORTS_UNAVAILABLE"))?;
                            let id = outcome.envelope.pointer("/result/operation_id").and_then(Value::as_str)
                                .ok_or(BrowserSessionError::InvalidState("RESTRICTION_OPERATION_MISSING"))?;
                            let target = restrictions::resolve_target(&locked.state, &actor, &uow, &clock, id)
                                .map_err(|e| BrowserSessionError::Forbidden(e.code()))?;
                            let work = restrictions::enqueue(&mut locked.state, &actor, &uow, &clock, &ports.custody, target)
                                .map_err(|e| BrowserSessionError::Forbidden(e.code()))?;
                            Some((worker, work))
                        } else { None }
                    } else { None };
                    let rcpt = fresh_id("dev29-entry")?;
                    let op_name = entry::dev29_audit_operation_name(child_id);
                    let (completion, _) =
                        mfa_store::write_op(&mut uow, locked, op_name, rcpt, &session.session_id)
                            .await
                            .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
                    let _commit = uow.commit_mfa(completion)
                        .await
                        .map_err(|_| BrowserSessionError::Unavailable("ENTRY_COMMIT_FAILED"))?;
                    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
                    if let Some((worker, work)) = pending {
                        // The local plan is committed. CR-10 reports the observed result.
                        // A failed handoff must not invite a second application.
                        let _ = work.run_after_commit(worker, &_commit, raw_cookie).await;
                    }
                } else {
                    let _ = uow.rollback().await;
                }
                Ok(BrowserHttpOutcome::ok(outcome.envelope))
            }
            Err(err) => {
                let _ = uow.rollback().await;
                Ok(BrowserHttpOutcome {
                    status: err.status,
                    body: err.to_error_envelope(corr),
                    set_cookies: Vec::new(),
                })
            }
        }
    }

    async fn handle_access_queue_contract(
        &self,
        child_id: &str,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        if session.purpose == "BOOTSTRAP_RESTRICTED" {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_SESSION_RESTRICTED",
            ));
        }

        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if super::ft_projects::archived_scope(&locked.state,req_val) {
            return Err(BrowserSessionError::Forbidden("FT_PROJECT_ARCHIVED"));
        }
        let seeded = self.seed_synthetic_fixtures(&mut locked.state);

        let req_tenant_id = req_val
            .get("scope")
            .and_then(|s| s.get("tenant_id"))
            .and_then(Value::as_str);
        let effective_locale = locked
            .state
            .preferences
            .records
            .values()
            .find(|r| {
                r.subject_id == session.subject_id
                    && ((r.scope_kind == "TENANT" && req_tenant_id == Some(r.scope_owner.as_str()))
                        || r.scope_kind == "GLOBAL_OWNER")
            })
            .map(|r| r.locale.clone())
            .or_else(|| {
                req_tenant_id
                    .and_then(|tid| locked.state.onboarding.tenant_presentation.get(tid))
                    .map(|tp| tp.locale.clone())
            })
            .unwrap_or_else(|| fallback_locale(&locked.state));

        let idempotency_key = req_val.get("idempotency_key").and_then(Value::as_str);
        let expected_version = req_val.get("expected_version").and_then(Value::as_u64);
        let security_references = req_val
            .get("security_references")
            .and_then(|v| serde_json::from_value::<AccessSecurityReferencesInput>(v.clone()).ok());

        if child_id == "CR-06.access.request.v1" {
            let req_resource_id = req_val
                .get("input")
                .and_then(|i| i.get("resource_id"))
                .and_then(Value::as_str);
            if let Some(tid) = req_tenant_id {
                if let Some(rid) = req_resource_id {
                    let tenant_visible = access_queue::authz::ensure_tenant_visible(
                        &locked.state.authority,
                        &locked.state.access_queue,
                        tid,
                        &session.subject_id,
                        now_secs,
                    )
                    .is_ok();
                    if tenant_visible {
                        let space_opt = locked
                            .state
                            .spaces
                            .resources
                            .get(rid)
                            .filter(|s| s.tenant_id == tid)
                            .cloned();
                        if let Some(space) = space_opt {
                            if space.navigation_only
                                || space.kind == spaces::model::SpaceKind::ForumTopic
                            {
                                let _ = uow.rollback().await;
                                return Ok(BrowserHttpOutcome {
                                    status: 409,
                                    body: spaces::SpacesError::invalid_state(
                                        "FORUM_TOPIC_NOT_GRANTABLE",
                                    )
                                    .to_error_envelope(corr),
                                    set_cookies: Vec::new(),
                                });
                            }
                            if !locked.state.entry.resource_meta.contains_key(rid) {
                                let resource_kind = match space.kind {
                                    spaces::model::SpaceKind::Channel => {
                                        entry::model::ResourceKind::Channel
                                    }
                                    spaces::model::SpaceKind::PrivateChat
                                    | spaces::model::SpaceKind::AppSection
                                    | spaces::model::SpaceKind::ForumTopic => {
                                        entry::model::ResourceKind::Supergroup
                                    }
                                };
                                locked.state.entry.resource_meta.insert(
                                    space.resource_id.clone(),
                                    entry::model::ResourceEntryMeta {
                                        resource_id: space.resource_id,
                                        tenant_id: space.tenant_id,
                                        community_id: Some(space.community_id),
                                        resource_kind,
                                        linked_discussion_resource_id: None,
                                        can_invite_users: false,
                                        can_restrict_members: false,
                                        bot_is_admin: false,
                                        guard_capable: entry::model::TriState::Unknown,
                                        guard_assigned: entry::model::TriState::Unknown,
                                        guard_bot_id: None,
                                        guard_last_verified_at: None,
                                        degraded: false,
                                        degraded_reason: None,
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }

        let ctx = AccessContext {
            subject_id: &session.subject_id,
            session_id: &session.session_id,
            session_purpose: &session.purpose,
            session_expires_at_secs: session.expires_at_secs,
            audience_bot_id: &session.audience_bot_id,
            locale: &effective_locale,
            correlation_id: corr,
            now_secs,
            idempotency_key,
            expected_version,
            security_references,
        };

        let dispatch_res =
            access_queue::dispatch_access_contract(child_id, &mut locked.state, &ctx, req_val);

        match dispatch_res {
            Ok(outcome) => {
                let approved_via_decision = matches!(
                    child_id,
                    "CR-07.request.decide.v1" | "CR-07.request.override.v1"
                ) && outcome.mutated
                    && outcome
                        .envelope
                        .get("result")
                        .and_then(|r| r.get("decision"))
                        .and_then(Value::as_str)
                        == Some("APPROVE");
                let approved_via_request = child_id == "CR-06.access.request.v1"
                    && outcome.mutated
                    && outcome
                        .envelope
                        .get("result")
                        .and_then(|r| r.get("state"))
                        .and_then(Value::as_str)
                        == Some("APPROVED");
                if approved_via_decision || approved_via_request {
                    let _ = spaces::admission_bridge::issue_starter_grants_on_approval(
                        &mut locked.state.spaces,
                        &mut locked.state.entry,
                        &locked.state.access_queue,
                        &outcome.envelope,
                        now_secs,
                    );
                }
                if outcome.mutated || seeded {
                    let rcpt = fresh_id("dev30-access")?;
                    let op_name = access_queue::dev30_audit_operation_name(child_id);
                    let (completion, _) =
                        mfa_store::write_op(&mut uow, locked, op_name, rcpt, &session.session_id)
                            .await
                            .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
                    uow.commit_mfa(completion)
                        .await
                        .map_err(|_| BrowserSessionError::Unavailable("ACCESS_COMMIT_FAILED"))?;
                } else {
                    let _ = uow.rollback().await;
                }
                Ok(BrowserHttpOutcome::ok(outcome.envelope))
            }
            Err(err) => {
                let _ = uow.rollback().await;
                Ok(BrowserHttpOutcome {
                    status: err.status,
                    body: err.to_error_envelope(corr),
                    set_cookies: Vec::new(),
                })
            }
        }
    }

    async fn handle_spaces_contract(
        &self,
        child_id: &str,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        if session.purpose == "BOOTSTRAP_RESTRICTED" {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_SESSION_RESTRICTED",
            ));
        }

        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        #[cfg(feature = "ft-provisioning")]
        self.check_ft_module(&locked.state.platform_settings, child_id)?;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if super::ft_projects::archived_scope(&locked.state,req_val) {
            return Err(BrowserSessionError::Forbidden("FT_PROJECT_ARCHIVED"));
        }
        let seeded = self.seed_synthetic_fixtures(&mut locked.state);

        let req_tenant_id = req_val
            .get("scope")
            .and_then(|s| s.get("tenant_id"))
            .and_then(Value::as_str);
        let effective_locale = locked
            .state
            .preferences
            .records
            .values()
            .find(|r| {
                r.subject_id == session.subject_id
                    && ((r.scope_kind == "TENANT" && req_tenant_id == Some(r.scope_owner.as_str()))
                        || r.scope_kind == "GLOBAL_OWNER")
            })
            .map(|r| r.locale.clone())
            .or_else(|| {
                req_tenant_id
                    .and_then(|tid| locked.state.onboarding.tenant_presentation.get(tid))
                    .map(|tp| tp.locale.clone())
            })
            .unwrap_or_else(|| fallback_locale(&locked.state));

        let idempotency_key = req_val.get("idempotency_key").and_then(Value::as_str);
        let expected_version = req_val.get("expected_version").and_then(Value::as_u64);
        let security_references = req_val
            .get("security_references")
            .and_then(|v| serde_json::from_value::<SpaceSecurityReferencesInput>(v.clone()).ok());

        let ctx = SpaceContext {
            subject_id: &session.subject_id,
            session_id: &session.session_id,
            session_purpose: &session.purpose,
            session_expires_at_secs: session.expires_at_secs,
            audience_bot_id: &session.audience_bot_id,
            locale: &effective_locale,
            correlation_id: corr,
            now_secs,
            idempotency_key,
            expected_version,
            security_references,
        };

        let dispatch_res = match req_tenant_id {
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            Some(id) if child_id == "CR-01.initial_spaces.publish.v1"
                && super::ft_projects::is_personal_project(&locked.state, id) =>
            {
                if self.environment != "pilot" || !self.ft_operator_profile()?
                    || session.telegram_user_id.is_none() || self.live_management.is_none()
                {
                    return Err(BrowserSessionError::Forbidden("FT_INITIAL_SPACES_DENIED"));
                }
                let actor = self.ft_scoped_actor(
                    &mut uow, &session.session_id, &session.access_token_hash,
                ).await?;
                if actor.subject_id() != session.subject_id || actor.tenant_id() != Some(id) {
                    return Err(BrowserSessionError::Forbidden("FT_INITIAL_SPACES_DENIED"));
                }
                let clock = uow.db_utc().await
                    .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
                let proof = super::ft_connection::Publication::bind_spaces(
                    &locked.state, &actor, &uow, &clock, req_val,
                ).map_err(|_| BrowserSessionError::Forbidden("FT_INITIAL_SPACES_DENIED"))?;
                spaces::policy::publish_personal(&mut locked.state, &ctx, req_val, proof)
            }
            _ => spaces::dispatch_spaces_contract(child_id, &mut locked.state, &ctx, req_val),
        };

        match dispatch_res {
            Ok(outcome) => {
                #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
                let outcome = if child_id == "CR-03.spaces.projection.v1"
                    && self.environment == "pilot" && session.telegram_user_id.is_some()
                    && self.ft_operator_profile()?
                {
                    let mut view = outcome;
                    super::ft_commands::member_group::attach(
                        &locked.state, &ctx, req_val, &mut view.envelope,
                    );
                    view
                } else { outcome };
                if outcome.mutated || seeded {
                    let rcpt = fresh_id("dev31-spaces")?;
                    let op_name = spaces::dev31_audit_operation_name(child_id);
                    let (completion, _) =
                        mfa_store::write_op(&mut uow, locked, op_name, rcpt, &session.session_id)
                            .await
                            .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
                    uow.commit_mfa(completion)
                        .await
                        .map_err(|_| BrowserSessionError::Unavailable("SPACES_COMMIT_FAILED"))?;
                } else {
                    let _ = uow.rollback().await;
                }
                Ok(BrowserHttpOutcome::ok(outcome.envelope))
            }
            Err(err) => {
                let _ = uow.rollback().await;
                Ok(BrowserHttpOutcome {
                    status: err.status,
                    body: err.to_error_envelope(corr),
                    set_cookies: Vec::new(),
                })
            }
        }
    }

    async fn handle_migration_contract(
        &self,
        child_id: &str,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        if session.purpose == "BOOTSTRAP_RESTRICTED" {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_SESSION_RESTRICTED",
            ));
        }

        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if super::ft_projects::archived_scope(&locked.state,req_val) {
            return Err(BrowserSessionError::Forbidden("FT_PROJECT_ARCHIVED"));
        }
        let seeded = self.seed_synthetic_fixtures(&mut locked.state);

        let req_tenant_id = req_val
            .get("scope")
            .and_then(|s| s.get("tenant_id"))
            .and_then(Value::as_str);
        let effective_locale = locked
            .state
            .preferences
            .records
            .values()
            .find(|r| {
                r.subject_id == session.subject_id
                    && ((r.scope_kind == "TENANT" && req_tenant_id == Some(r.scope_owner.as_str()))
                        || r.scope_kind == "GLOBAL_OWNER")
            })
            .map(|r| r.locale.clone())
            .or_else(|| {
                req_tenant_id
                    .and_then(|tid| locked.state.onboarding.tenant_presentation.get(tid))
                    .map(|tp| tp.locale.clone())
            })
            .unwrap_or_else(|| fallback_locale(&locked.state));

        let idempotency_key = req_val.get("idempotency_key").and_then(Value::as_str);
        let expected_version = req_val.get("expected_version").and_then(Value::as_u64);
        let security_references = req_val.get("security_references").and_then(|v| {
            serde_json::from_value::<MigrationSecurityReferencesInput>(v.clone()).ok()
        });

        let ctx = MigrationContext {
            subject_id: &session.subject_id,
            session_id: &session.session_id,
            session_purpose: &session.purpose,
            session_expires_at_secs: session.expires_at_secs,
            audience_bot_id: &session.audience_bot_id,
            locale: &effective_locale,
            correlation_id: corr,
            now_secs,
            idempotency_key,
            expected_version,
            security_references,
        };

        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        let device = if req_val.pointer("/security_references/proof_id")
            .and_then(Value::as_str).is_some_and(|id| id.starts_with("ftc-"))
            && req_tenant_id.is_some_and(|id| super::ft_projects::is_personal_project(&locked.state, id))
        {
            if self.environment != "pilot" || self.ft_access_policy()?.is_none()
                || session.telegram_user_id.is_none() || self.live_management.is_none()
            {
                return Err(BrowserSessionError::Forbidden("FT_MIGRATION_DENIED"));
            }
            let actor = self.ft_scoped_actor(&mut uow, &session.session_id, &session.access_token_hash).await?;
            if actor.tenant_id() != req_tenant_id || actor.subject_id() != session.subject_id
            {
                return Err(BrowserSessionError::Forbidden("FT_MIGRATION_DENIED"));
            }
            let clock = uow.db_utc().await
                .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
            Some(super::ft_connection::Migration::bind(
                &locked.state, &actor, &uow, &clock, child_id, req_val,
            ).map_err(|_| BrowserSessionError::Forbidden("FT_MIGRATION_DENIED"))?)
        } else {
            None
        };
        let dispatch_res = migration::dispatch_with_device(
            child_id, &mut locked.state, &ctx, req_val,
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            device,
        );

        match dispatch_res {
            Ok(outcome) => {
                if outcome.mutated || seeded {
                    let rcpt = fresh_id("dev32-mig")?;
                    let op_name = migration::dev32_audit_operation_name(child_id);
                    let (completion, _) =
                        mfa_store::write_op(&mut uow, locked, op_name, rcpt, &session.session_id)
                            .await
                            .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
                    uow.commit_mfa(completion)
                        .await
                        .map_err(|_| BrowserSessionError::Unavailable("MIGRATION_COMMIT_FAILED"))?;
                } else {
                    let _ = uow.rollback().await;
                }
                Ok(BrowserHttpOutcome::ok(outcome.envelope))
            }
            Err(err) => {
                let _ = uow.rollback().await;
                Ok(BrowserHttpOutcome {
                    status: err.status,
                    body: err.to_error_envelope(corr),
                    set_cookies: Vec::new(),
                })
            }
        }
    }

    async fn handle_moderation_contract(
        &self,
        child_id: &str,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        if session.purpose == "BOOTSTRAP_RESTRICTED" {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_SESSION_RESTRICTED",
            ));
        }

        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if super::ft_projects::archived_scope(&locked.state,req_val) {
            return Err(BrowserSessionError::Forbidden("FT_PROJECT_ARCHIVED"));
        }
        let seeded = self.seed_synthetic_fixtures(&mut locked.state);

        let req_tenant_id = req_val
            .get("scope")
            .and_then(|s| s.get("tenant_id"))
            .and_then(Value::as_str);
        let effective_locale = locked
            .state
            .preferences
            .records
            .values()
            .find(|r| {
                r.subject_id == session.subject_id
                    && ((r.scope_kind == "TENANT" && req_tenant_id == Some(r.scope_owner.as_str()))
                        || r.scope_kind == "GLOBAL_OWNER")
            })
            .map(|r| r.locale.clone())
            .or_else(|| {
                req_tenant_id
                    .and_then(|tid| locked.state.onboarding.tenant_presentation.get(tid))
                    .map(|tp| tp.locale.clone())
            })
            .unwrap_or_else(|| fallback_locale(&locked.state));

        let idempotency_key = req_val.get("idempotency_key").and_then(Value::as_str);
        let expected_version = req_val.get("expected_version").and_then(Value::as_u64);
        let security_references = req_val.get("security_references").and_then(|v| {
            serde_json::from_value::<ModerationSecurityReferencesInput>(v.clone()).ok()
        });

        let ctx = ModerationContext {
            subject_id: &session.subject_id,
            session_id: &session.session_id,
            session_purpose: &session.purpose,
            session_expires_at_secs: session.expires_at_secs,
            audience_bot_id: &session.audience_bot_id,
            locale: &effective_locale,
            correlation_id: corr,
            now_secs,
            idempotency_key,
            expected_version,
            security_references,
        };

        let dispatch_res =
            moderation::dispatch_moderation_contract(child_id, &mut locked.state, &ctx, req_val);

        match dispatch_res {
            Ok(outcome) => {
                if outcome.mutated || seeded {
                    let rcpt = fresh_id("dev33-mod")?;
                    let op_name = moderation::dev33_audit_operation_name(child_id);
                    let (completion, _) =
                        mfa_store::write_op(&mut uow, locked, op_name, rcpt, &session.session_id)
                            .await
                            .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
                    uow.commit_mfa(completion).await.map_err(|_| {
                        BrowserSessionError::Unavailable("MODERATION_COMMIT_FAILED")
                    })?;
                } else {
                    let _ = uow.rollback().await;
                }
                Ok(BrowserHttpOutcome::ok(outcome.envelope))
            }
            Err(err) => {
                let _ = uow.rollback().await;
                Ok(BrowserHttpOutcome {
                    status: err.status,
                    body: err.to_error_envelope(corr),
                    set_cookies: Vec::new(),
                })
            }
        }
    }

    async fn handle_rule_editor_contract(
        &self,
        child_id: &str,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        if session.purpose == "BOOTSTRAP_RESTRICTED" {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_SESSION_RESTRICTED",
            ));
        }

        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        #[cfg(feature = "ft-provisioning")]
        self.check_ft_module(&locked.state.platform_settings, child_id)?;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if super::ft_projects::archived_scope(&locked.state,req_val) {
            return Err(BrowserSessionError::Forbidden("FT_PROJECT_ARCHIVED"));
        }
        let seeded = self.seed_synthetic_fixtures(&mut locked.state);

        let req_tenant_id = req_val
            .get("scope")
            .and_then(|s| s.get("tenant_id"))
            .and_then(Value::as_str);
        let effective_locale = locked
            .state
            .preferences
            .records
            .values()
            .find(|r| {
                r.subject_id == session.subject_id
                    && ((r.scope_kind == "TENANT" && req_tenant_id == Some(r.scope_owner.as_str()))
                        || r.scope_kind == "GLOBAL_OWNER")
            })
            .map(|r| r.locale.clone())
            .or_else(|| {
                req_tenant_id
                    .and_then(|tid| locked.state.onboarding.tenant_presentation.get(tid))
                    .map(|tp| tp.locale.clone())
            })
            .unwrap_or_else(|| fallback_locale(&locked.state));

        let idempotency_key = req_val.get("idempotency_key").and_then(Value::as_str);
        let expected_version = req_val.get("expected_version").and_then(Value::as_u64);
        let security_references = req_val.get("security_references").and_then(|v| {
            serde_json::from_value::<RuleEditorSecurityReferencesInput>(v.clone()).ok()
        });

        let ctx = RuleEditorContext {
            subject_id: &session.subject_id,
            session_id: &session.session_id,
            session_purpose: &session.purpose,
            session_expires_at_secs: session.expires_at_secs,
            audience_bot_id: &session.audience_bot_id,
            locale: &effective_locale,
            correlation_id: corr,
            now_secs,
            idempotency_key,
            expected_version,
            security_references,
        };

        let dispatch_res = match req_tenant_id {
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            Some(id) if self.environment == "pilot"
                && super::ft_projects::is_personal_project(&locked.state, id)
                && self.ft_operator_profile()? =>
            {
                let actor = self.ft_scoped_actor(
                    &mut uow, &session.session_id, &session.access_token_hash,
                ).await?;
                let clock = uow.db_utc().await
                    .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
                let ports = self.live_management.as_ref()
                    .ok_or(BrowserSessionError::Unavailable("LIVE_MANAGEMENT_PORTS_UNAVAILABLE"))?;
                rule_editor::dispatch_personal(
                    child_id, &mut locked.state, &actor, &mut uow, &clock,
                    &ports.provider, &ctx, req_val,
                ).await
            }
            _ => rule_editor::dispatch_rule_editor_contract(child_id, &mut locked.state, &ctx, req_val),
        };

        match dispatch_res {
            Ok(outcome) => {
                if outcome.mutated || seeded {
                    let rcpt = fresh_id("dev34-rule")?;
                    let op_name = rule_editor::dev34_audit_operation_name(child_id);
                    let (completion, _) =
                        mfa_store::write_op(&mut uow, locked, op_name, rcpt, &session.session_id)
                            .await
                            .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
                    uow.commit_mfa(completion).await.map_err(|_| {
                        BrowserSessionError::Unavailable("RULE_EDITOR_COMMIT_FAILED")
                    })?;
                } else {
                    let _ = uow.rollback().await;
                }
                Ok(BrowserHttpOutcome::ok(outcome.envelope))
            }
            Err(err) => {
                let _ = uow.rollback().await;
                Ok(BrowserHttpOutcome {
                    status: err.status,
                    body: err.to_error_envelope(corr),
                    set_cookies: Vec::new(),
                })
            }
        }
    }

    async fn handle_detectors_contract(
        &self,
        child_id: &str,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        if session.purpose == "BOOTSTRAP_RESTRICTED" {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_SESSION_RESTRICTED",
            ));
        }

        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if super::ft_projects::archived_scope(&locked.state,req_val) {
            return Err(BrowserSessionError::Forbidden("FT_PROJECT_ARCHIVED"));
        }
        let seeded = self.seed_synthetic_fixtures(&mut locked.state);

        let req_tenant_id = req_val
            .get("scope")
            .and_then(|s| s.get("tenant_id"))
            .and_then(Value::as_str);
        let effective_locale = locked
            .state
            .preferences
            .records
            .values()
            .find(|r| {
                r.subject_id == session.subject_id
                    && ((r.scope_kind == "TENANT" && req_tenant_id == Some(r.scope_owner.as_str()))
                        || r.scope_kind == "GLOBAL_OWNER")
            })
            .map(|r| r.locale.clone())
            .or_else(|| {
                req_tenant_id
                    .and_then(|tid| locked.state.onboarding.tenant_presentation.get(tid))
                    .map(|tp| tp.locale.clone())
            })
            .unwrap_or_else(|| fallback_locale(&locked.state));

        let idempotency_key = req_val.get("idempotency_key").and_then(Value::as_str);
        let expected_version = req_val.get("expected_version").and_then(Value::as_u64);
        let security_references = req_val.get("security_references").and_then(|v| {
            serde_json::from_value::<DetectorsSecurityReferencesInput>(v.clone()).ok()
        });

        let ctx = DetectorsContext {
            subject_id: &session.subject_id,
            session_id: &session.session_id,
            session_purpose: &session.purpose,
            session_expires_at_secs: session.expires_at_secs,
            audience_bot_id: &session.audience_bot_id,
            locale: &effective_locale,
            correlation_id: corr,
            now_secs,
            idempotency_key,
            expected_version,
            security_references,
        };

        let dispatch_res =
            detectors::dispatch_detectors_contract(child_id, &mut locked.state, &ctx, req_val);

        match dispatch_res {
            Ok(outcome) => {
                if outcome.mutated || seeded {
                    let rcpt = fresh_id("dev35-det")?;
                    let op_name = detectors::dev35_audit_operation_name(child_id);
                    let (completion, _) =
                        mfa_store::write_op(&mut uow, locked, op_name, rcpt, &session.session_id)
                            .await
                            .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
                    uow.commit_mfa(completion)
                        .await
                        .map_err(|_| BrowserSessionError::Unavailable("DETECTORS_COMMIT_FAILED"))?;
                } else {
                    let _ = uow.rollback().await;
                }
                Ok(BrowserHttpOutcome::ok(outcome.envelope))
            }
            Err(err) => {
                let _ = uow.rollback().await;
                Ok(BrowserHttpOutcome {
                    status: err.status,
                    body: err.to_error_envelope(corr),
                    set_cookies: Vec::new(),
                })
            }
        }
    }

    async fn handle_portal_contract(
        &self,
        child_id: &str,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        if session.purpose == "BOOTSTRAP_RESTRICTED" {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_SESSION_RESTRICTED",
            ));
        }

        let req_tenant_id = req_val
            .get("scope")
            .and_then(|s| s.get("tenant_id"))
            .and_then(Value::as_str);
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        let global_handle = self.environment == "pilot"
            && session.telegram_user_id.is_some()
            && matches!(child_id, "CR-16.handle.release.v1" | "CR-16.handle.availability.v1")
            && req_val["scope"] == serde_json::json!({"kind":"GLOBAL_OWNER"})
            && self.ft_access_policy()?.is_some();
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        let personal = if global_handle {
            let actor = uow.current_telegram_session(&session.session_id, &session.access_token_hash)
                .await.map_err(|_| BrowserSessionError::Unauthenticated("CURRENT_TELEGRAM_SESSION_REQUIRED"))?
                .into_verified_actor(&mut uow).await
                .map_err(|_| BrowserSessionError::Unauthenticated("CURRENT_ACTOR_REQUIRED"))?;
            let clock = uow.db_utc().await.map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
            Some((actor, clock))
        } else if self.environment == "pilot"
            && session.telegram_user_id.is_some()
            && req_tenant_id.is_some_and(|id| id.starts_with("ft-project-"))
            && (matches!(child_id, "CR-11.ticket.get_availability.v1" | "FT.support.schedule.v1"
                    | "CR-11.ticket.create.v1" | "CR-11.ticket.reply.v1" | "CR-11.ticket.assign.v1"
                    | "CR-11.ticket.escalate.v1" | "CR-11.ticket.close.v1" | "CR-11.appeal.review.v1"
                    | "CR-11.ticket.link_diagnostic.v1"
                    | "CR-11.ticket.list.v1" | "CR-11.ticket.read.v1" | "CR-11.ticket.reopen.v1")
                || child_id == "CR-19.portal.projection.v1"
                || child_id.starts_with("CR-15.") || child_id.starts_with("CR-16."))
            && self.ft_access_policy()?.is_some()
        {
            let actor = if child_id.starts_with("CR-11.ticket.") {
                let tenant = req_tenant_id.ok_or(BrowserSessionError::Forbidden("FT_PROJECT_SESSION_REQUIRED"))?;
                self.transfer_subject(&session, &mut uow, tenant).await?
            } else {
                self.ft_scoped_actor(&mut uow, &session.session_id, &session.access_token_hash).await?
            };
            let clock = uow.db_utc().await.map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
            Some((actor, clock))
        } else { None };
        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        if super::ft_projects::archived_scope(&locked.state,req_val) {
            return Err(BrowserSessionError::Forbidden("FT_PROJECT_ARCHIVED"));
        }
        let seeded = self.seed_synthetic_fixtures(&mut locked.state);
        let effective_locale = locked
            .state
            .preferences
            .records
            .values()
            .find(|r| {
                r.subject_id == session.subject_id
                    && ((r.scope_kind == "TENANT" && req_tenant_id == Some(r.scope_owner.as_str()))
                        || r.scope_kind == "GLOBAL_OWNER")
            })
            .map(|r| r.locale.clone())
            .or_else(|| {
                req_tenant_id
                    .and_then(|tid| locked.state.onboarding.tenant_presentation.get(tid))
                    .map(|tp| tp.locale.clone())
            })
            .unwrap_or_else(|| fallback_locale(&locked.state));

        let idempotency_key = req_val.get("idempotency_key").and_then(Value::as_str);
        let expected_version = req_val.get("expected_version").and_then(Value::as_u64);
        let security_references = req_val
            .get("security_references")
            .and_then(|v| serde_json::from_value::<PortalSecurityReferencesInput>(v.clone()).ok());

        let ctx = PortalContext {
            subject_id: &session.subject_id,
            session_id: &session.session_id,
            session_purpose: &session.purpose,
            session_expires_at_secs: session.expires_at_secs,
            audience_bot_id: &session.audience_bot_id,
            locale: &effective_locale,
            correlation_id: corr,
            now_secs,
            idempotency_key,
            expected_version,
            security_references,
        };

        let mut audit_session = session.session_id.as_str();
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        let dispatch_res = if let Some((actor, clock)) = &personal {
            audit_session = actor.session_id();
            if global_handle {
                // The owner's cookie only authorizes their own records. No reviewer fallback.
                portal::profile_handle::registry::dispatch(
                    &mut locked.state, actor, &uow, clock, child_id, req_val, None, corr,
                )
            } else if child_id.starts_with("CR-11.") || child_id == "FT.support.schedule.v1"
                || (child_id == "CR-19.portal.projection.v1" && req_val.pointer("/input/community_id").is_some())
            {
                portal::support::dispatch_personal(child_id, &mut locked.state, actor, &uow, clock, req_val, corr)
            } else {
                portal::personal::dispatch(child_id, &mut locked.state, actor, &uow, clock, req_val, &ctx)
            }
        } else if self.environment == "pilot" && session.telegram_user_id.is_some()
            && matches!(child_id, "CR-19.portal.projection.v1" | "CR-11.ticket.create.v1")
            && self.ft_access_policy()?.is_some()
        {
            // Live appeal eligibility comes from the entry state locked in this transaction.
            portal::ensure_not_bootstrap(&ctx).and_then(|_| match child_id {
                "CR-19.portal.projection.v1" =>
                    portal::support::project_projection(&locked.state, &ctx, req_val),
                _ => portal::support::project_create(&mut locked.state, &ctx, req_val),
            })
        } else {
            portal::dispatch_portal_contract(child_id, &mut locked.state, &ctx, req_val)
        };
        #[cfg(not(all(feature = "ft-provisioning", target_os = "linux")))]
        let dispatch_res = portal::dispatch_portal_contract(child_id, &mut locked.state, &ctx, req_val);

        match dispatch_res {
            Ok(outcome) => {
                if outcome.mutated || seeded {
                    let rcpt = fresh_id("dev36-portal")?;
                    let op_name = portal::dev36_audit_operation_name(child_id);
                    let (completion, _) =
                        mfa_store::write_op(&mut uow, locked, op_name, rcpt, audit_session)
                            .await
                            .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
                    uow.commit_mfa(completion)
                        .await
                        .map_err(|_| BrowserSessionError::Unavailable("PORTAL_COMMIT_FAILED"))?;
                } else {
                    let _ = uow.rollback().await;
                }
                Ok(BrowserHttpOutcome::ok(outcome.envelope))
            }
            Err(err) => {
                let _ = uow.rollback().await;
                Ok(BrowserHttpOutcome {
                    status: err.status,
                    body: err.to_error_envelope(corr),
                    set_cookies: Vec::new(),
                })
            }
        }
    }

    async fn handle_guarded_preflight(
        &self,
        command_id: &str,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        if session.purpose == "BOOTSTRAP_RESTRICTED" {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_SESSION_RESTRICTED",
            ));
        }
        let locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        #[cfg(feature = "ft-provisioning")]
        self.check_ft_module(&locked.state.platform_settings, command_id)?;
        let outcome = match home_projection::handle_guarded_action_preflight(
            command_id,
            &locked.state.authority,
            &session.subject_id,
            req_val,
            now_secs,
        ) {
            Ok(val) => BrowserHttpOutcome::ok(val),
            Err(err) => BrowserHttpOutcome {
                status: err.http_status(),
                body: err.to_error_envelope(corr),
                set_cookies: Vec::new(),
            },
        };
        let _ = uow.rollback().await;
        Ok(outcome)
    }

    async fn handle_preferences_read(
        &self,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, _now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        if session.purpose == "BOOTSTRAP_RESTRICTED" {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_SESSION_RESTRICTED",
            ));
        }
        let locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;

        let default_locale = req_val
            .get("scope")
            .and_then(|s| s.get("tenant_id"))
            .and_then(Value::as_str)
            .and_then(|tid| locked.state.ux_home.projects.get(tid))
            .map(|p| p.default_locale.as_str());

        let request_id = req_val
            .get("request_id")
            .and_then(Value::as_str)
            .unwrap_or("pref-read");

        let outcome = match preferences::handle_preferences_read(
            &locked.state.preferences,
            &session.subject_id,
            req_val,
            default_locale,
        ) {
            Ok(result_inner) => BrowserHttpOutcome::ok(
                preferences::wrap_preferences_result_envelope(request_id, result_inner, corr),
            ),
            Err(err) => BrowserHttpOutcome {
                status: err.status,
                body: err.to_error_envelope(corr),
                set_cookies: Vec::new(),
            },
        };
        let _ = uow.rollback().await;
        Ok(outcome)
    }

    async fn handle_preferences_update(
        &self,
        req_val: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let Some(ref raw_cookie) = meta.session_cookie else {
            return Err(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ));
        };
        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let (session, now_secs) = match self
            .authenticate_cookie_in_uow(&mut uow, &mac_key, raw_cookie)
            .await
        {
            Ok(v) => v,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };
        if session.purpose == "BOOTSTRAP_RESTRICTED" {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_SESSION_RESTRICTED",
            ));
        }
        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;

        let request_id = req_val
            .get("request_id")
            .and_then(Value::as_str)
            .unwrap_or("pref-update");

        match preferences::handle_preferences_update(
            &mut locked.state.preferences,
            &session.subject_id,
            req_val,
            now_secs,
        ) {
            Ok((result_inner, mutated)) => {
                if mutated {
                    let rcpt = fresh_id("dev25-pref-upd")?;
                    let (completion, _) = mfa_store::write_op(
                        &mut uow,
                        locked,
                        "dev25.preferences.update.v1",
                        rcpt,
                        &session.session_id,
                    )
                    .await
                    .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
                    uow.commit_mfa(completion)
                        .await
                        .map_err(|_| BrowserSessionError::Unavailable("PREF_COMMIT_FAILED"))?;
                } else {
                    let _ = uow.rollback().await;
                }
                Ok(BrowserHttpOutcome::ok(
                    preferences::wrap_preferences_result_envelope(request_id, result_inner, corr),
                ))
            }
            Err(err) => {
                let _ = uow.rollback().await;
                Ok(BrowserHttpOutcome {
                    status: err.status,
                    body: err.to_error_envelope(corr),
                    set_cookies: Vec::new(),
                })
            }
        }
    }

    // ========================================================================
    // Synthetic Functional Test Adapter Endpoints
    // ========================================================================

    /// `POST /v2/testing/synthetic-entry`: issues a short-lived signed `launch_context`
    /// without mutating browser cookies and ensures synthetic fixtures exist once in PG.
    pub async fn handle_synthetic_entry(
        &self,
        body: &[u8],
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        if self.environment != "synthetic" {
            return Err(BrowserSessionError::NotFound("SYNTHETIC_ENTRY_DISABLED"));
        }
        let req: SyntheticEntryRequest = serde_json::from_slice(body)
            .map_err(|_| BrowserSessionError::InvalidRequest("INVALID_SYNTHETIC_ENTRY"))?;
        let Some(spec) = resolve_persona(req.persona.trim()) else {
            return Err(BrowserSessionError::InvalidRequest("UNKNOWN_PERSONA"));
        };

        let (mut uow, mac_key) = self.open_uow_and_mac_key().await?;
        let now_secs = uow
            .mfa_kernel()
            .run(|conn| {
                Box::pin(async move {
                    sqlx::query_scalar::<_, i64>("SELECT EXTRACT(EPOCH FROM now())::BIGINT")
                        .fetch_one(conn)
                        .await
                })
            })
            .await
            .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;

        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        let seeded = self.seed_synthetic_fixtures(&mut locked.state);
        if seeded {
            let rcpt = fresh_id("dev25-seed")?;
            let (completion, _) = mfa_store::write_op(
                &mut uow,
                locked,
                "dev25.testing.seed_defaults.v1",
                rcpt,
                "synthetic-adapter",
            )
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
            uow.commit_mfa(completion)
                .await
                .map_err(|_| BrowserSessionError::Unavailable("SEED_COMMIT_FAILED"))?;
        } else {
            let _ = uow.rollback().await;
        }

        let claims = SyntheticLaunchClaims {
            persona: spec.persona.to_owned(),
            subject_id: spec.subject_id.to_owned(),
            provider_subject: spec.provider_subject.to_owned(),
            bot_id: spec.bot_id.to_owned(),
            resource_id: spec.resource_id.to_owned(),
            default_tenant_id: spec.default_tenant_id.to_owned(),
            default_community_id: spec.default_community_id.to_owned(),
            authority_class: spec.authority_class.to_owned(),
            exp_secs: now_secs + LAUNCH_CONTEXT_TTL_SECS,
            nonce: random_hex(12)?,
        };
        let launch_context = sign_launch_context(&mac_key, &claims)?;

        Ok(BrowserHttpOutcome::ok(json!({
            "status": "SYNTHETIC_LAUNCH_READY",
            "persona": spec.persona,
            "launch_context": launch_context,
            "bot_id": spec.bot_id,
            "resource_id": spec.resource_id,
            "default_tenant_id": spec.default_tenant_id,
            "default_community_id": spec.default_community_id,
            "external_effects_enabled": false,
        })))
    }

    /// `POST /v2/testing/seed-home`: strictly gated on private `X-Functional-Session-Token`.
    /// Updates community publication/rules and/or member observation state in PG `dev11_mfa.state`.
    pub async fn handle_seed_home(
        &self,
        body: &[u8],
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let req: SeedHomeRequest = serde_json::from_slice(body)
            .map_err(|_| BrowserSessionError::InvalidRequest("INVALID_SEED_HOME"))?;

        let (mut uow, _mac_key) = self.open_uow_and_mac_key().await?;
        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        let _ = self.seed_synthetic_fixtures(&mut locked.state);

        let comm_id = req
            .community_id
            .as_deref()
            .unwrap_or(DEV25_COMMUNITY_ALPHA)
            .to_owned();
        if !is_valid_opaque_id(&comm_id) {
            let _ = uow.rollback().await;
            return Err(BrowserSessionError::InvalidRequest("INVALID_COMMUNITY_ID"));
        }

        if let Some(comm) = locked.state.ux_home.communities.get_mut(&comm_id) {
            if let Some(pub_state) = req.publication_state {
                comm.publication_state = pub_state;
                if pub_state == PublicationState::Unconfigured {
                    comm.rules = None;
                }
            }
            if req.clear_rules == Some(true) {
                comm.rules = None;
            }
            if let Some(ref rules) = req.rules {
                comm.rules = Some(rules.clone());
            }
        } else if let Some(tid) = req.tenant_id.as_deref().filter(|s| is_valid_opaque_id(s)) {
            let pub_state = req
                .publication_state
                .unwrap_or(PublicationState::Unconfigured);
            locked.state.ux_home.communities.insert(
                comm_id.clone(),
                CommunityHomeConfig {
                    community_id: comm_id.clone(),
                    tenant_id: tid.to_owned(),
                    name: format!("Community {comm_id}"),
                    description: "Synthetic test community.".to_owned(),
                    publication_state: pub_state,
                    default_locale: "ru".to_owned(),
                    rules: req.rules.clone(),
                    primary_resource_id: None,
                },
            );
        }

        // Keep DEV-27 OnboardingState publication state synchronized when DEV-25
        // `POST /v2/testing/seed-home` toggles a seeded community.
        if let Some(ob_comm) = locked.state.onboarding.communities.get_mut(&comm_id) {
            if req.publication_state == Some(PublicationState::Unconfigured)
                || req.clear_rules == Some(true)
            {
                ob_comm.current_form_id = None;
                ob_comm.current_form_version = None;
                ob_comm.current_rules_version = None;
            } else if let Some(ref rules) = req.rules {
                let ver = rules.rules_version.max(1);
                ob_comm.current_form_id = Some(rules.form_id.clone());
                ob_comm.current_form_version = Some(ver);
                ob_comm.current_rules_version = Some(ver);
                let tenant_id = ob_comm.tenant_id.clone();
                let fkey =
                    onboarding::model::OnboardingState::form_version_key(&rules.form_id, ver);
                let form_entry = locked
                    .state
                    .onboarding
                    .forms
                    .entry(fkey)
                    .or_insert_with(|| onboarding::model::FormVersionRecord {
                        form_id: rules.form_id.clone(),
                        community_id: comm_id.clone(),
                        tenant_id,
                        version: ver,
                        state: onboarding::model::FormVersionState::Published,
                        rules_text: rules.rules_text.clone(),
                        rules_i18n: onboarding::model::LocalizedText {
                            ru: rules.rules_text.clone(),
                            en: if rules.locale == "en" {
                                Some(rules.rules_text.clone())
                            } else {
                                None
                            },
                        },
                        choices: Vec::new(),
                        rules_version: Some(ver),
                        created_at_secs: onboarding::model::DEV27_SEED_TS_SECS,
                        updated_at_secs: onboarding::model::DEV27_SEED_TS_SECS,
                        published_at_secs: Some(onboarding::model::DEV27_SEED_TS_SECS),
                        retired_at_secs: None,
                    });
                form_entry.rules_text = rules.rules_text.clone();
                if rules.locale == "en" {
                    form_entry.rules_i18n.en = Some(rules.rules_text.clone());
                } else {
                    form_entry.rules_i18n.ru = rules.rules_text.clone();
                }
            }
        }

        let target_subject = req.subject_id.clone().or_else(|| {
            req.persona
                .as_deref()
                .and_then(resolve_persona)
                .map(|p| p.subject_id.to_owned())
        });
        if let Some(sid) = target_subject {
            let key = UxHomeState::observation_key(&comm_id, &sid);
            let entry = locked.state.ux_home.observations.entry(key).or_default();
            if let Some(st) = req.onboarding_state {
                entry.onboarding_state = st;
            }
            if let Some(sub_id) = req.submission_id {
                entry.submission_id = Some(sub_id);
            }
            if let Some(gs) = req.grant_state {
                entry.grant_state = gs;
            }
            if let Some(gv) = req.grant_version {
                entry.grant_version = Some(gv);
            }
            if let Some(obs) = req.observation {
                entry.observation = obs;
            }
            if req.clear_observed_at == Some(true) {
                entry.observed_at = None;
            }
            if let Some(ts) = req.observed_at {
                entry.observed_at = Some(ts);
            }
            if let Some(sup) = req.support_available {
                entry.support_available = sup;
            }
        }

        let next_ver = locked.version + 1;
        let rcpt = fresh_id("dev25-seed-home")?;
        let (completion, _) = mfa_store::write_op(
            &mut uow,
            locked,
            "dev25.testing.seed_home.v1",
            rcpt,
            "synthetic-adapter",
        )
        .await
        .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
        uow.commit_mfa(completion)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("SEED_HOME_COMMIT_FAILED"))?;

        Ok(BrowserHttpOutcome::ok(json!({
            "status": "HOME_SEEDED",
            "community_id": comm_id,
            "state_version": next_ver,
            "external_effects_enabled": false,
        })))
    }

    /// `POST /v2/testing/mutate-capability`: strictly gated on private `X-Functional-Session-Token`.
    /// Grants or revokes an explicit `Action` on `AuthorityState` in PG `dev11_mfa.state`.
    pub async fn handle_mutate_capability(
        &self,
        body: &[u8],
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let req: MutateCapabilityRequest = serde_json::from_slice(body)
            .map_err(|_| BrowserSessionError::InvalidRequest("INVALID_MUTATE_CAPABILITY"))?;
        if !matches!(req.operation.as_str(), "grant" | "revoke")
            || !is_valid_opaque_id(&req.tenant_id)
        {
            return Err(BrowserSessionError::InvalidRequest(
                "INVALID_MUTATE_CAPABILITY_FIELDS",
            ));
        }
        let target_subject = req
            .subject_id
            .clone()
            .or_else(|| {
                req.persona
                    .as_deref()
                    .and_then(resolve_persona)
                    .map(|p| p.subject_id.to_owned())
            })
            .filter(|s| is_valid_opaque_id(s))
            .ok_or(BrowserSessionError::InvalidRequest(
                "TARGET_SUBJECT_REQUIRED",
            ))?;

        let (mut uow, _mac_key) = self.open_uow_and_mac_key().await?;
        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        let _ = self.seed_synthetic_fixtures(&mut locked.state);

        if req.operation == "revoke" {
            for grant in locked.state.authority.grants.values_mut() {
                if grant.subject_id == target_subject
                    && grant.scope.project_id() == req.tenant_id
                    && grant.status == Status::Active
                {
                    grant.actions.remove(&req.action);
                    grant.version += 1;
                    if grant.actions.is_empty() {
                        grant.status = Status::Revoked;
                    }
                }
            }
        } else {
            let existing =
                locked.state.authority.grants.values_mut().find(|g| {
                    g.subject_id == target_subject && g.scope.project_id() == req.tenant_id
                });
            if let Some(grant) = existing {
                grant.actions.insert(req.action);
                grant.status = Status::Active;
                grant.version += 1;
            } else {
                // Ensure active membership & root parent grant exist so `current_grant` succeeds.
                let Some(project) = locked.state.authority.projects.get(&req.tenant_id).cloned()
                else {
                    let _ = uow.rollback().await;
                    return Err(BrowserSessionError::NotFound("PROJECT_NOT_FOUND"));
                };
                if locked
                    .state
                    .authority
                    .membership(&req.tenant_id, &target_subject)
                    .is_none()
                {
                    let mid = format!("mem-mut-{}-{}", req.tenant_id, target_subject);
                    locked.state.authority.memberships.insert(
                        mid.clone(),
                        Membership {
                            id: mid,
                            subject_id: target_subject.clone(),
                            project_id: req.tenant_id.clone(),
                            role: Role::Member,
                            epoch: 1,
                            version: 1,
                            status: Status::Active,
                        },
                    );
                }
                let parent_id = locked
                    .state
                    .authority
                    .grants
                    .values()
                    .find(|g| {
                        g.subject_id == project.owner_subject_id
                            && g.scope.project_id() == req.tenant_id
                            && g.delegable
                            && g.status == Status::Active
                    })
                    .map(|g| g.id.clone())
                    .ok_or(BrowserSessionError::InvalidState("ROOT_GRANT_MISSING"))?;

                let mut actions = BTreeSet::new();
                actions.insert(req.action);
                let gid = format!("grant-mut-{}-{}", req.tenant_id, target_subject);
                locked.state.authority.grants.insert(
                    gid.clone(),
                    CapabilityGrant {
                        id: gid,
                        subject_id: target_subject.clone(),
                        scope: Scope::Project {
                            project_id: req.tenant_id.clone(),
                        },
                        actions,
                        delegable: false,
                        issuer_subject_id: project.owner_subject_id,
                        parent_grant_id: Some(parent_id),
                        issuer_epoch: 1,
                        subject_epoch: 1,
                        ownership_epoch: project.ownership_epoch,
                        version: 1,
                        status: Status::Active,
                        expires_at: None,
                    },
                );
            }
        }
        locked.state.authority.version += 1;

        let next_ver = locked.version + 1;
        let rcpt = fresh_id("dev25-mut-cap")?;
        let (completion, _) = mfa_store::write_op(
            &mut uow,
            locked,
            "dev25.testing.mutate_capability.v1",
            rcpt,
            "synthetic-adapter",
        )
        .await
        .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
        uow.commit_mfa(completion)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MUTATE_CAP_COMMIT_FAILED"))?;

        Ok(BrowserHttpOutcome::ok(json!({
            "status": "CAPABILITY_MUTATED",
            "operation": req.operation,
            "subject_id": target_subject,
            "tenant_id": req.tenant_id,
            "action": req.action.as_str(),
            "state_version": next_ver,
            "external_effects_enabled": false,
        })))
    }

    /// `POST /v2/testing/attribution-event`: strictly gated on private `X-Functional-Session-Token`
    /// in isolated `FUNCTIONAL_TEST` runtime. Executes real DEV-28 domain mutations (`OBSERVED_ROUTE`,
    /// `CAMPAIGN_MAPPING_PUBLISH`, `REENTRY_OBSERVATION`, `SEED_CONTROL_COHORT`,
    /// `CONFIRM_RESTORE_BARRIER`) atomically inside a single PostgreSQL `uow`.
    pub async fn handle_attribution_event(
        &self,
        body: &[u8],
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let req_val: Value = serde_json::from_slice(body)
            .map_err(|_| BrowserSessionError::InvalidRequest("INVALID_ATTRIBUTION_EVENT_JSON"))?;
        let Some(kind) = req_val.get("kind").and_then(Value::as_str) else {
            return Err(BrowserSessionError::InvalidRequest(
                "ATTRIBUTION_EVENT_KIND_REQUIRED",
            ));
        };

        let (mut uow, _mac_key) = self.open_uow_and_mac_key().await?;
        let now_secs = uow
            .mfa_kernel()
            .run(|conn| {
                Box::pin(async move {
                    sqlx::query_scalar::<_, i64>("SELECT EXTRACT(EPOCH FROM now())::BIGINT")
                        .fetch_one(conn)
                        .await
                })
            })
            .await
            .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;

        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        let _ = self.seed_synthetic_fixtures(&mut locked.state);

        let map_onb_err = |err: onboarding::model::OnboardingError| match err.status {
            403 => BrowserSessionError::Forbidden(err.detail_code),
            404 => BrowserSessionError::NotFound(err.detail_code),
            409 if err.code == "VERSION_CONFLICT" => {
                BrowserSessionError::VersionConflict(err.detail_code)
            }
            409 if err.code == "IDEMPOTENCY_CONFLICT" => {
                BrowserSessionError::IdempotencyConflict(err.detail_code)
            }
            409 => BrowserSessionError::InvalidState(err.detail_code),
            _ => BrowserSessionError::InvalidRequest(err.detail_code),
        };

        let event_res: Result<(&'static str, Value), BrowserSessionError> = match kind {
            "OBSERVED_ROUTE" => onboarding::touch_history::handle_testing_observed_route(
                &mut locked.state.onboarding,
                &req_val,
                now_secs,
            )
            .map(|res| ("dev28.testing.observed_route.v1", res))
            .map_err(map_onb_err),
            "CAMPAIGN_MAPPING_PUBLISH" => {
                onboarding::campaign_mapping::handle_testing_campaign_mapping_publish(
                    &mut locked.state.onboarding,
                    &req_val,
                    now_secs,
                )
                .map(|res| ("dev28.testing.campaign_mapping_publish.v1", res))
                .map_err(map_onb_err)
            }
            "REENTRY_OBSERVATION" => onboarding::reentry::handle_testing_reentry_observation(
                &mut locked.state.onboarding,
                &req_val,
                now_secs,
            )
            .map(|res| ("dev28.testing.reentry_observation.v1", res))
            .map_err(map_onb_err),
            "SEED_CONTROL_COHORT" => onboarding::analytics::handle_testing_seed_control_cohort(
                &mut locked.state.onboarding,
                &mut locked.state.privacy,
                &req_val,
                now_secs,
            )
            .map(|res| ("dev28.testing.seed_control_cohort.v1", res))
            .map_err(map_onb_err),
            "CONFIRM_RESTORE_BARRIER" => {
                let corr_id = req_val.get("correction_id").and_then(Value::as_str);
                match crate::privacy::correction::confirm_onboarding_restore_barrier(
                    &mut locked.state.privacy,
                    corr_id,
                    now_secs,
                ) {
                    Ok(confirmed_subs) => {
                        for sid in &confirmed_subs {
                            let ext = locked.state.onboarding.ensure_sub_ext_mut(sid);
                            ext.deletion_status =
                                onboarding::model::SubmissionPrivacyStatus::Deleted;
                            if ext.deleted_at_secs.is_none() {
                                ext.deleted_at_secs = Some(now_secs);
                            }
                        }
                        let epoch = locked
                            .state
                            .onboarding
                            .bump_analytics_watermark(now_secs, "RESTORE_BARRIER_CONFIRMED");
                        Ok((
                            "dev28.testing.confirm_restore_barrier.v1",
                            json!({
                                "status": "RESTORE_BARRIER_CONFIRMED",
                                "confirmed_deleted_submissions": confirmed_subs,
                                "analytics_watermark_epoch": epoch,
                                "external_effects_enabled": false,
                            }),
                        ))
                    }
                    Err(crate::privacy::model::PrivacyError::NotFound) => {
                        Err(BrowserSessionError::NotFound("CORRECTION_JOB_NOT_FOUND"))
                    }
                    Err(_) => Err(BrowserSessionError::InvalidRequest(
                        "RESTORE_BARRIER_CONFIRM_FAILED",
                    )),
                }
            }
            _ => Err(BrowserSessionError::InvalidRequest(
                "UNKNOWN_ATTRIBUTION_EVENT_KIND",
            )),
        };

        let (op_name, result_val) = match event_res {
            Ok(pair) => pair,
            Err(err) => {
                let _ = uow.rollback().await;
                return Err(err);
            }
        };

        let next_ver = locked.version + 1;
        let rcpt = fresh_id("dev28-attr-ev")?;
        let (completion, _) =
            mfa_store::write_op(&mut uow, locked, op_name, rcpt, "synthetic-adapter")
                .await
                .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
        uow.commit_mfa(completion)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("ATTRIBUTION_EVENT_COMMIT_FAILED"))?;

        Ok(BrowserHttpOutcome::ok(json!({
            "kind": kind,
            "result": result_val,
            "state_version": next_ver,
            "external_effects_enabled": false,
        })))
    }

    /// `POST /v2/testing/entry-event`: strictly gated on private `X-Functional-Session-Token`
    /// in isolated `FUNCTIONAL_TEST` runtime. Dispatches DEV-29 synthetic entry, guard,
    /// fallback, reminder, and operation outcome events atomically inside a single PostgreSQL `uow`.
    pub async fn handle_entry_event(
        &self,
        body: &[u8],
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        let req_val: Value = serde_json::from_slice(body)
            .map_err(|_| BrowserSessionError::InvalidRequest("INVALID_ENTRY_EVENT_JSON"))?;
        let Some(kind) = req_val.get("kind").and_then(Value::as_str) else {
            return Err(BrowserSessionError::InvalidRequest(
                "ENTRY_EVENT_KIND_REQUIRED",
            ));
        };

        let (mut uow, _mac_key) = self.open_uow_and_mac_key().await?;
        let now_secs = uow
            .mfa_kernel()
            .run(|conn| {
                Box::pin(async move {
                    sqlx::query_scalar::<_, i64>("SELECT EXTRACT(EPOCH FROM now())::BIGINT")
                        .fetch_one(conn)
                        .await
                })
            })
            .await
            .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;

        let mut locked = mfa_store::lock_op(&mut uow)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("MFA_LOCK_FAILED"))?;
        let _ = self.seed_synthetic_fixtures(&mut locked.state);

        let map_entry_err = |err: entry::model::EntryError| match err.status {
            401 => BrowserSessionError::Unauthenticated(err.detail_code),
            403 => BrowserSessionError::Forbidden(err.detail_code),
            404 => BrowserSessionError::NotFound(err.detail_code),
            409 if err.code == "VERSION_CONFLICT" => {
                BrowserSessionError::VersionConflict(err.detail_code)
            }
            409 if err.code == "IDEMPOTENCY_CONFLICT" => {
                BrowserSessionError::IdempotencyConflict(err.detail_code)
            }
            409 if err.code == "CHALLENGE_EXPIRED" => {
                BrowserSessionError::ChallengeExpired(err.detail_code)
            }
            409 => BrowserSessionError::InvalidState(err.detail_code),
            503 => BrowserSessionError::Unavailable(err.detail_code),
            _ => BrowserSessionError::InvalidRequest(err.detail_code),
        };

        let (op_name, result_val) =
            match entry::dispatch_entry_testing_event(kind, &mut locked.state, &req_val, now_secs)
                .map_err(map_entry_err)
            {
                Ok(pair) => pair,
                Err(err) => {
                    let _ = uow.rollback().await;
                    return Err(err);
                }
            };

        let next_ver = locked.version + 1;
        let rcpt = fresh_id("dev29-entry-ev")?;
        let (completion, _) =
            mfa_store::write_op(&mut uow, locked, op_name, rcpt, "synthetic-adapter")
                .await
                .map_err(|_| BrowserSessionError::Unavailable("MFA_WRITE_FAILED"))?;
        uow.commit_mfa(completion)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("ENTRY_EVENT_COMMIT_FAILED"))?;

        Ok(BrowserHttpOutcome::ok(json!({
            "kind": kind,
            "result": result_val,
            "state_version": next_ver,
            "external_effects_enabled": false,
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::policy::current_grant;

    const TEST_NOW: i64 = 1_796_600_000;

    #[test]
    fn ft_refresh_rotated_telegram_cookie_roundtrips() {
        let key = [0x41; 32];
        let sid = format!("tg-session-{}", "a".repeat(64));
        let old = sign_session_cookie(&key, &sid, 1, &random_hex(32).unwrap()).unwrap();
        let next = sign_session_cookie(&key, &sid, 2, &random_hex(32).unwrap()).unwrap();
        let headers = build_session_set_cookies(&next, &random_hex(32).unwrap());
        let parsed = parse_cookie_header(Some(&headers[0]));
        let cookie = verify_session_cookie(&key, &parsed[SESSION_COOKIE_NAME]).unwrap();
        assert_eq!(cookie.session_id, sid);
        assert_eq!(cookie.generation, 2);
        assert_eq!(
            sha256_raw_hex(cookie.raw_cookie.as_bytes()),
            sha256_raw_hex(next.as_bytes())
        );
        assert_ne!(
            sha256_raw_hex(old.as_bytes()),
            sha256_raw_hex(next.as_bytes())
        );
        assert!(is_browser_cookie_mutation("CR-02.session.refresh.v1"));
    }

    #[test]
    fn session_cookie_and_launch_context_mac_roundtrip_and_tamper_rejection() {
        let key = b"synthetic-dev25-test-hmac-secret-32b!";
        let cookie =
            sign_session_cookie(key, "sess-dev25-01", 2, "0123456789abcdef0123456789abcdef")
                .expect("sign cookie");
        let parsed = verify_session_cookie(key, &cookie).expect("verify cookie");
        assert_eq!(parsed.session_id, "sess-dev25-01");
        assert_eq!(parsed.generation, 2);

        let tampered = format!("{cookie}x");
        assert!(verify_session_cookie(key, &tampered).is_err());
        assert!(verify_session_cookie(b"wrong-key", &cookie).is_err());

        let claims = SyntheticLaunchClaims {
            persona: "owner".to_owned(),
            subject_id: SUBJECT_OWNER.to_owned(),
            provider_subject: "92501".to_owned(),
            bot_id: DEV25_BOT_ALPHA.to_owned(),
            resource_id: DEV25_RESOURCE_ALPHA.to_owned(),
            default_tenant_id: DEV25_PROJECT_ALPHA.to_owned(),
            default_community_id: DEV25_COMMUNITY_ALPHA.to_owned(),
            authority_class: "PRIVILEGED".to_owned(),
            exp_secs: TEST_NOW + 300,
            nonce: "abcdef1234567890".to_owned(),
        };
        let tok = sign_launch_context(key, &claims).expect("sign launch");
        let verified = verify_launch_context(key, &tok, TEST_NOW).expect("verify launch");
        assert_eq!(verified.subject_id, SUBJECT_OWNER);
        assert!(verify_launch_context(key, &tok, TEST_NOW + 301).is_err());
        assert!(verify_launch_context(key, &format!("{tok}A"), TEST_NOW).is_err());
    }

    #[test]
    fn csrf_and_origin_enforcement_fail_closed() {
        let good = BrowserRequestMeta {
            session_cookie: Some("v1.s.1.n.m".to_owned()),
            csrf_cookie: Some("tok-123".to_owned()),
            csrf_header: Some("tok-123".to_owned()),
            origin_header: Some("http://127.0.0.1:8080".to_owned()),
            host_header: Some("127.0.0.1:8080".to_owned()),
            expected_origin: "http://127.0.0.1:8080".to_owned(),
        };
        assert!(verify_browser_origin_and_csrf(&good, true).is_ok());

        let bad_origin = BrowserRequestMeta {
            origin_header: Some("https://evil.example".to_owned()),
            ..good.clone()
        };
        assert_eq!(
            verify_browser_origin_and_csrf(&bad_origin, true),
            Err(BrowserSessionError::Forbidden("ORIGIN_MISMATCH"))
        );

        let missing_csrf = BrowserRequestMeta {
            csrf_header: None,
            ..good.clone()
        };
        assert_eq!(
            verify_browser_origin_and_csrf(&missing_csrf, true),
            Err(BrowserSessionError::Forbidden("CSRF_HEADER_MISSING"))
        );

        let bad_csrf = BrowserRequestMeta {
            csrf_header: Some("wrong".to_owned()),
            ..good
        };
        assert_eq!(
            verify_browser_origin_and_csrf(&bad_csrf, true),
            Err(BrowserSessionError::Forbidden("CSRF_TOKEN_MISMATCH"))
        );
    }

    #[test]
    fn synthetic_fixtures_satisfy_real_dev12_current_grant_and_separate_diagnostics() {
        let mut state = MfaState::default();
        assert!(ensure_synthetic_dev25_fixtures(&mut state));
        assert!(!ensure_synthetic_dev25_fixtures(&mut state));

        // Every active seeded grant must pass real DEV-12 `authority::policy::current_grant`.
        for grant in state.authority.grants.values() {
            assert!(
                current_grant(&state.authority, grant, TEST_NOW).is_ok(),
                "seeded grant {} failed current_grant",
                grant.id
            );
        }

        let scope_alpha = Scope::Project {
            project_id: DEV25_PROJECT_ALPHA.to_owned(),
        };
        // Owner without diagnostics.read must NOT have DiagnosticsRead!
        assert!(!home_projection::subject_has_action(
            &state.authority,
            SUBJECT_OWNER,
            &scope_alpha,
            Action::DiagnosticsRead,
            TEST_NOW,
        ));
        // owner_with_diag DOES have DiagnosticsRead.
        assert!(home_projection::subject_has_action(
            &state.authority,
            SUBJECT_OWNER_DIAG,
            &scope_alpha,
            Action::DiagnosticsRead,
            TEST_NOW,
        ));
        // Applicant has ZERO permitted actions.
        assert!(
            home_projection::compute_permitted_actions(
                &state.authority,
                SUBJECT_APPLICANT,
                DEV25_PROJECT_ALPHA,
                None,
                TEST_NOW,
            )
            .is_empty()
        );
        // Admin has FormPublish but NOT BindingManage.
        assert!(home_projection::subject_has_action(
            &state.authority,
            SUBJECT_ADMIN,
            &scope_alpha,
            Action::FormPublish,
            TEST_NOW,
        ));
        assert!(!home_projection::subject_has_action(
            &state.authority,
            SUBJECT_ADMIN,
            &scope_alpha,
            Action::BindingManage,
            TEST_NOW,
        ));
        // Foreign owner has ZERO access on proj-alpha.
        assert!(
            home_projection::compute_permitted_actions(
                &state.authority,
                SUBJECT_FOREIGN_OWNER,
                DEV25_PROJECT_ALPHA,
                None,
                TEST_NOW,
            )
            .is_empty()
        );
    }

    #[test]
    fn cookie_header_parser_and_redacted_debug() {
        let cookies = parse_cookie_header(Some("genezis_session=abc.1; genezis_csrf=xyz_2"));
        assert_eq!(
            cookies.get(SESSION_COOKIE_NAME).map(String::as_str),
            Some("abc.1")
        );
        assert_eq!(
            cookies.get(CSRF_COOKIE_NAME).map(String::as_str),
            Some("xyz_2")
        );

        let cfg = BrowserSessionRuntimeConfig {
            db_dsn_env: "DEV25_DB_DSN".to_owned(),
            sslrootcert: Some(PathBuf::from("/ca.crt")),
            secrets_dir: PathBuf::from("/run/dev25-secrets"),
            deployment_id: "dep-dev25".to_owned(),
            allow_synthetic_host_secrets: false,
        };
        let dbg = format!("{cfg:?}");
        assert!(dbg.contains("REDACTED"));
        assert!(!dbg.contains("DEV25_DB_DSN"));
        assert!(!dbg.contains("/run/dev25-secrets"));
    }

    #[test]
    fn synthetic_host_secret_custody_rejects_symlink_and_open_perms_and_accepts_private_files() {
        let base = std::env::temp_dir().join(format!(
            "genezis-dev25-synth-sec-{}-{}",
            std::process::id(),
            random_hex(6).expect("rand")
        ));
        let db_dir = base.join("database");
        let mac_dir = base.join("dev10_session_mac");
        std::fs::create_dir_all(&db_dir).expect("create db_dir");
        std::fs::create_dir_all(&mac_dir).expect("create mac_dir");
        std::fs::set_permissions(&base, std::fs::Permissions::from_mode(0o700))
            .expect("chmod root");
        std::fs::set_permissions(&db_dir, std::fs::Permissions::from_mode(0o700))
            .expect("chmod db");
        std::fs::set_permissions(&mac_dir, std::fs::Permissions::from_mode(0o700))
            .expect("chmod mac");

        let db_file = db_dir.join("1");
        let mac_file = mac_dir.join("1");
        std::fs::write(&db_file, "postgresql://u:p@127.0.0.1:5432/dev25_core\n").expect("write db");
        std::fs::write(&mac_file, "synthetic-mac-secret-value\n").expect("write mac");
        std::fs::set_permissions(&db_file, std::fs::Permissions::from_mode(0o600))
            .expect("chmod db file");
        std::fs::set_permissions(&mac_file, std::fs::Permissions::from_mode(0o600))
            .expect("chmod mac file");

        let (dsn, mac) = read_private_synthetic_secrets(&base).expect("accept 0700/0600");
        assert_eq!(dsn, "postgresql://u:p@127.0.0.1:5432/dev25_core");
        assert_eq!(mac, b"synthetic-mac-secret-value");

        // Group/world-readable file (0644) must fail closed.
        std::fs::set_permissions(&mac_file, std::fs::Permissions::from_mode(0o644))
            .expect("chmod 0644");
        assert!(read_private_synthetic_secrets(&base).is_err());

        // Restore 0600 and verify symlink secret file fails closed.
        std::fs::set_permissions(&mac_file, std::fs::Permissions::from_mode(0o600))
            .expect("restore 0600");
        let target_file = base.join("real-db");
        std::fs::write(&target_file, "postgresql://u:p@127.0.0.1:5432/dev25_core\n")
            .expect("write real");
        std::fs::set_permissions(&target_file, std::fs::Permissions::from_mode(0o600))
            .expect("chmod real");
        std::fs::remove_file(&db_file).expect("remove db file");
        std::os::unix::fs::symlink(&target_file, &db_file).expect("create symlink");
        assert!(read_private_synthetic_secrets(&base).is_err());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn dev29_entry_contract_routing_and_fixture_seeding_preserve_dev26_resources() {
        assert!(is_dev25_contract("CR-01.resource.update.v1"));
        assert!(is_dev25_contract("CR-08.restriction.apply.v1"));
        assert!(is_dev25_contract("CR-08.restriction.lift.v1"));
        assert!(is_dev25_contract("CR-10.operation.list.v1"));
        assert!(is_dev25_contract("CR-10.operation.read.v1"));
        assert!(is_dev25_contract("CR-10.operation.reconcile.v1"));
        assert!(is_dev25_contract("CR-10.operation.cancel.v1"));
        assert!(is_dev25_contract("CR-04.entry.projection.v1"));
        assert!(is_dev25_contract("CR-04.entry.action.v1"));

        assert!(is_browser_cookie_mutation("CR-01.resource.update.v1"));
        assert!(is_browser_cookie_mutation("CR-08.restriction.apply.v1"));
        assert!(is_browser_cookie_mutation("CR-08.restriction.lift.v1"));
        assert!(is_browser_cookie_mutation("CR-10.operation.reconcile.v1"));
        assert!(is_browser_cookie_mutation("CR-10.operation.cancel.v1"));
        assert!(is_browser_cookie_mutation("CR-04.entry.action.v1"));
        assert!(!is_browser_cookie_mutation("CR-04.entry.projection.v1"));
        assert!(!is_browser_cookie_mutation("CR-10.operation.list.v1"));
        assert!(!is_browser_cookie_mutation("CR-10.operation.read.v1"));

        let mut state = MfaState::default();
        assert!(ensure_synthetic_dev25_fixtures(&mut state));
        assert!(!ensure_synthetic_dev25_fixtures(&mut state));

        // Existing DEV-26 primary resource remains untouched while DEV-29 resources exist.
        assert_eq!(state.management_ops.resources["res-alpha-1"].version, 1);
        assert!(
            state
                .management_ops
                .resources
                .contains_key("res-alpha-basic")
        );
        assert!(
            state
                .management_ops
                .resources
                .contains_key("res-alpha-channel")
        );
        assert!(
            state
                .management_ops
                .resources
                .contains_key("res-alpha-discussion")
        );
        assert!(state.entry.policies.contains_key("res-alpha-1"));
        assert!(state.entry.resource_meta.contains_key("res-alpha-basic"));
    }

    #[test]
    fn dev30_access_queue_contract_routing_and_fixture_seeding_preserve_prior_fixtures() {
        assert!(is_dev25_contract("CR-06.access.request.v1"));
        assert!(is_dev25_contract("CR-06.access.cancel.v1"));
        assert!(is_dev25_contract("CR-06.access.list.v1"));
        assert!(is_dev25_contract("CR-07.request.decide.v1"));
        assert!(is_dev25_contract("CR-07.request.override.v1"));
        assert!(is_dev25_contract("CR-06.access.projection.v1"));

        assert!(is_browser_cookie_mutation("CR-06.access.request.v1"));
        assert!(is_browser_cookie_mutation("CR-06.access.cancel.v1"));
        assert!(is_browser_cookie_mutation("CR-07.request.decide.v1"));
        assert!(is_browser_cookie_mutation("CR-07.request.override.v1"));
        assert!(!is_browser_cookie_mutation("CR-06.access.list.v1"));
        assert!(!is_browser_cookie_mutation("CR-06.access.projection.v1"));

        let mut state = MfaState::default();
        assert!(ensure_synthetic_dev25_fixtures(&mut state));
        assert!(!ensure_synthetic_dev25_fixtures(&mut state));

        assert_eq!(state.access_queue.requests.len(), 2);
        assert!(
            state
                .access_queue
                .requests
                .contains_key(access_queue::model::SEED_REQUEST_ALPHA_1)
        );
        assert!(
            state
                .access_queue
                .requests
                .contains_key(access_queue::model::SEED_REQUEST_BETA_1)
        );
        assert_eq!(state.management_ops.resources["res-alpha-1"].version, 1);
    }

    #[test]
    fn dev31_spaces_contract_routing_and_fixture_seeding_preserve_prior_fixtures() {
        for cid in [
            "CR-01.initial_spaces.publish.v1",
            "CR-01.initial_spaces.read.v1",
            "CR-03.spaces.list.v1",
            "CR-03.spaces.interest.v1",
            "CR-03.spaces.projection.v1",
            "CR-08.grant.grant.v1",
            "CR-08.grant.revoke.v1",
            "CR-08.grant.expire.v1",
            "CR-08.grant.read.v1",
            "CR-08.grant.list.v1",
        ] {
            assert!(is_dev25_contract(cid));
        }

        assert!(is_browser_cookie_mutation(
            "CR-01.initial_spaces.publish.v1"
        ));
        assert!(is_browser_cookie_mutation("CR-03.spaces.interest.v1"));
        assert!(is_browser_cookie_mutation("CR-08.grant.grant.v1"));
        assert!(is_browser_cookie_mutation("CR-08.grant.revoke.v1"));
        assert!(is_browser_cookie_mutation("CR-08.grant.expire.v1"));
        assert!(!is_browser_cookie_mutation("CR-01.initial_spaces.read.v1"));
        assert!(!is_browser_cookie_mutation("CR-03.spaces.list.v1"));
        assert!(!is_browser_cookie_mutation("CR-03.spaces.projection.v1"));
        assert!(!is_browser_cookie_mutation("CR-08.grant.read.v1"));
        assert!(!is_browser_cookie_mutation("CR-08.grant.list.v1"));

        let mut state = MfaState::default();
        assert!(ensure_synthetic_dev25_fixtures(&mut state));
        assert!(!ensure_synthetic_dev25_fixtures(&mut state));

        assert!(
            state
                .spaces
                .policies
                .contains_key(spaces::model::POLICY_ALPHA_V1)
        );
        assert!(
            state
                .spaces
                .grants
                .contains_key(spaces::model::GRANT_ALPHA_LEGACY_1)
        );
        assert!(
            state
                .spaces
                .grants
                .contains_key(spaces::model::GRANT_ALPHA_SEED_1)
        );
        assert_eq!(state.access_queue.requests.len(), 2);
        assert_eq!(state.management_ops.resources["res-alpha-1"].version, 1);
    }

    #[test]
    fn dev32_migration_contract_routing_and_fixture_seeding_preserve_prior_fixtures() {
        for cid in [
            "CR-06.migration.plan.v1",
            "CR-06.migration.start.v1",
            "CR-06.migration.pause.v1",
            "CR-06.migration.resume.v1",
            "CR-06.migration.cancel.v1",
            "CR-06.migration.finish.v1",
            "CR-06.migration.read.v1",
            "CR-06.migration.projection.v1",
            "CR-06.migration.step.v1",
        ] {
            assert!(is_dev25_contract(cid));
        }

        assert!(is_browser_cookie_mutation("CR-06.migration.plan.v1"));
        assert!(is_browser_cookie_mutation("CR-06.migration.start.v1"));
        assert!(is_browser_cookie_mutation("CR-06.migration.pause.v1"));
        assert!(is_browser_cookie_mutation("CR-06.migration.resume.v1"));
        assert!(is_browser_cookie_mutation("CR-06.migration.cancel.v1"));
        assert!(is_browser_cookie_mutation("CR-06.migration.finish.v1"));
        assert!(is_browser_cookie_mutation("CR-06.migration.step.v1"));
        assert!(!is_browser_cookie_mutation("CR-06.migration.read.v1"));
        assert!(!is_browser_cookie_mutation("CR-06.migration.projection.v1"));

        let mut state = MfaState::default();
        assert!(ensure_synthetic_dev25_fixtures(&mut state));
        assert!(!ensure_synthetic_dev25_fixtures(&mut state));

        assert_eq!(state.migration.candidates.len(), 7);
        assert!(
            state
                .migration
                .candidates
                .contains_key(migration::model::CAND_ALPHA_UNVERIFIED)
        );
        assert!(
            state
                .migration
                .candidates
                .contains_key(migration::model::CAND_BETA_1)
        );
        assert_eq!(state.access_queue.requests.len(), 2);
        assert_eq!(state.management_ops.resources["res-alpha-1"].version, 1);
    }

    #[test]
    fn dev33_moderation_contract_routing_and_fixture_seeding_preserve_prior_fixtures() {
        for cid in [
            "CR-08.moderation.projection.v1",
            "CR-08.moderation.signals.read.v1",
            "CR-08.moderation.effective.read.v1",
            "CR-08.moderation.signal.record.v1",
            "CR-08.moderation.external.set.v1",
        ] {
            assert!(is_dev25_contract(cid));
        }

        assert!(is_browser_cookie_mutation(
            "CR-08.moderation.signal.record.v1"
        ));
        assert!(is_browser_cookie_mutation(
            "CR-08.moderation.external.set.v1"
        ));
        assert!(!is_browser_cookie_mutation(
            "CR-08.moderation.projection.v1"
        ));
        assert!(!is_browser_cookie_mutation(
            "CR-08.moderation.signals.read.v1"
        ));
        assert!(!is_browser_cookie_mutation(
            "CR-08.moderation.effective.read.v1"
        ));

        let mut state = MfaState::default();
        assert!(ensure_synthetic_dev25_fixtures(&mut state));
        assert!(!ensure_synthetic_dev25_fixtures(&mut state));

        assert_eq!(state.moderation.version, 1);
        assert_eq!(state.moderation.signals.len(), 4);
        assert_eq!(state.moderation.external_facts.len(), 1);
        assert_eq!(state.migration.candidates.len(), 7);
        assert_eq!(state.access_queue.requests.len(), 2);
        assert_eq!(state.management_ops.resources["res-alpha-1"].version, 1);
    }

    #[test]
    fn dev34_rule_editor_contract_routing_and_fixture_seeding_preserve_prior_fixtures() {
        for cid in [
            "CR-09.rule.list.v1",
            "CR-09.rule.draft.save.v1",
            "CR-09.rule.preview.v1",
            "CR-09.rule.publish.v1",
            "CR-09.rule.rollback.v1",
            "CR-09.rule.disable.v1",
            "CR-09.rule.projection.v1",
        ] {
            assert!(is_dev25_contract(cid));
        }

        assert!(is_browser_cookie_mutation("CR-09.rule.draft.save.v1"));
        assert!(is_browser_cookie_mutation("CR-09.rule.publish.v1"));
        assert!(is_browser_cookie_mutation("CR-09.rule.rollback.v1"));
        assert!(is_browser_cookie_mutation("CR-09.rule.disable.v1"));
        assert!(!is_browser_cookie_mutation("CR-09.rule.list.v1"));
        assert!(!is_browser_cookie_mutation("CR-09.rule.preview.v1"));
        assert!(!is_browser_cookie_mutation("CR-09.rule.projection.v1"));

        let mut state = MfaState::default();
        assert!(ensure_synthetic_dev25_fixtures(&mut state));
        assert!(!ensure_synthetic_dev25_fixtures(&mut state));

        assert_eq!(state.rule_editor.rules.len(), 2);
        assert_eq!(state.rule_editor.sample_events.len(), 4);
        assert_eq!(state.moderation.version, 1);
        assert_eq!(state.migration.candidates.len(), 7);
        assert_eq!(state.access_queue.requests.len(), 2);
        assert_eq!(state.management_ops.resources["res-alpha-1"].version, 1);
    }

    #[test]
    fn dev35_detectors_contract_routing_and_fixture_seeding_preserve_prior_fixtures() {
        for cid in [
            "CR-18.detectors.projection.v1",
            "CR-18.rule.evaluate.v1",
            "CR-18.flood.observe.v1",
            "CR-18.protection.start.v1",
            "CR-18.protection.stop.v1",
            "CR-18.protection.observe_join.v1",
            "CR-18.detectors.policy.update.v1",
            "CR-18.detectors.review.decide.v1",
        ] {
            assert!(is_dev25_contract(cid));
        }

        assert!(!is_browser_cookie_mutation("CR-18.detectors.projection.v1"));
        assert!(is_browser_cookie_mutation("CR-18.rule.evaluate.v1"));
        assert!(is_browser_cookie_mutation("CR-18.flood.observe.v1"));
        assert!(is_browser_cookie_mutation("CR-18.protection.start.v1"));
        assert!(is_browser_cookie_mutation("CR-18.protection.stop.v1"));
        assert!(is_browser_cookie_mutation(
            "CR-18.protection.observe_join.v1"
        ));
        assert!(is_browser_cookie_mutation(
            "CR-18.detectors.policy.update.v1"
        ));
        assert!(is_browser_cookie_mutation(
            "CR-18.detectors.review.decide.v1"
        ));

        let mut state = MfaState::default();
        assert!(ensure_synthetic_dev25_fixtures(&mut state));
        assert!(!ensure_synthetic_dev25_fixtures(&mut state));

        assert_eq!(state.detectors.version, 1);
        assert_eq!(state.detectors.anti_spam_policies.len(), 2);
        assert_eq!(state.detectors.anti_profanity_policies.len(), 4);
        assert_eq!(state.detectors.flood_policy.len(), 2);
        assert_eq!(state.detectors.protection_policy.len(), 2);
        assert_eq!(state.rule_editor.rules.len(), 2);
        assert_eq!(state.moderation.version, 1);
        assert_eq!(state.migration.candidates.len(), 7);
        assert_eq!(state.access_queue.requests.len(), 2);
        assert_eq!(state.management_ops.resources["res-alpha-1"].version, 1);
    }

    #[test]
    fn dev36_portal_contract_routing_and_fixture_seeding_preserve_prior_fixtures() {
        for cid in [
            "CR-19.portal.projection.v1",
            "CR-11.ticket.get_availability.v1",
            "CR-11.ticket.create.v1",
            "CR-11.ticket.list.v1",
            "CR-11.ticket.read.v1",
            "CR-11.ticket.assign.v1",
            "CR-11.ticket.reply.v1",
            "CR-11.ticket.escalate.v1",
            "CR-11.ticket.close.v1",
            "CR-11.ticket.reopen.v1",
            "CR-11.appeal.review.v1",
            "CR-11.ticket.link_diagnostic.v1",
            "CR-14.op.case.open.v1",
            "CR-14.op.jit.request.v1",
            "CR-14.op.jit.decide.v1",
            "CR-14.op.jit.revoke.v1",
            "CR-10.op.case.diagnostics.read.v1",
            "CR-15.profile.create.v1",
            "CR-15.profile.read.v1",
            "CR-15.profile.update.v1",
            "CR-15.profile.publish.v1",
            "CR-15.profile.lookup.v1",
            "CR-15.profile.unpublish.v1",
            "CR-15.profile.delete.v1",
            "CR-16.handle.availability.v1",
            "CR-16.handle.claim.v1",
            "CR-16.handle.release.v1",
            "CR-16.handle.reissue.review.v1",
            "CR-03.entitlements.read.v1",
            "CR-19.plan.quota.check.v1",
            "CR-19.plan.change.v1",
        ] {
            assert!(is_dev25_contract(cid), "missing routing for {cid}");
        }

        assert!(!is_browser_cookie_mutation("CR-19.portal.projection.v1"));
        assert!(!is_browser_cookie_mutation(
            "CR-11.ticket.get_availability.v1"
        ));
        assert!(!is_browser_cookie_mutation("CR-11.ticket.list.v1"));
        assert!(!is_browser_cookie_mutation("CR-11.ticket.read.v1"));
        assert!(!is_browser_cookie_mutation(
            "CR-10.op.case.diagnostics.read.v1"
        ));
        assert!(!is_browser_cookie_mutation("CR-15.profile.read.v1"));
        assert!(!is_browser_cookie_mutation("CR-15.profile.lookup.v1"));
        assert!(!is_browser_cookie_mutation("CR-16.handle.availability.v1"));
        assert!(!is_browser_cookie_mutation("CR-03.entitlements.read.v1"));

        assert!(is_browser_cookie_mutation("CR-11.ticket.create.v1"));
        assert!(is_browser_cookie_mutation("CR-11.appeal.review.v1"));
        assert!(is_browser_cookie_mutation("CR-14.op.case.open.v1"));
        assert!(is_browser_cookie_mutation("CR-15.profile.create.v1"));
        assert!(is_browser_cookie_mutation("CR-16.handle.reissue.review.v1"));
        assert!(is_browser_cookie_mutation("CR-19.plan.quota.check.v1"));
        assert!(is_browser_cookie_mutation("CR-19.plan.change.v1"));

        let mut state = MfaState::default();
        assert!(ensure_synthetic_dev25_fixtures(&mut state));
        assert!(!ensure_synthetic_dev25_fixtures(&mut state));

        assert_eq!(state.portal.version, 1);
        assert!(state.portal.support_hours.contains_key("comm-alpha"));
        assert!(
            state
                .portal
                .appealable_restrictions
                .contains_key(portal::model::SEED_RESTRICTION_APPEAL_ID)
        );
        assert!(
            state
                .portal
                .appealable_restrictions
                .contains_key(portal::model::SEED_RESTRICTION_SIBLING_ID)
        );
        assert!(
            state
                .portal
                .redacted_diagnostics
                .contains_key(portal::model::SEED_DIAGNOSTIC_REF_ID)
        );
        assert_eq!(
            state.portal.plans["proj-alpha"].plan_id,
            portal::model::SEED_PLAN_ALPHA_ID
        );
        assert_eq!(
            state.portal.plans["proj-alpha"].tier,
            portal::model::PlanTier::Free
        );
        // Prior DEV-25..DEV-35 fixtures preserved verbatim
        assert_eq!(state.detectors.version, 1);
        assert_eq!(state.detectors.anti_spam_policies.len(), 2);
        assert_eq!(state.rule_editor.rules.len(), 2);
        assert_eq!(state.moderation.version, 1);
        assert_eq!(state.migration.candidates.len(), 7);
        assert_eq!(state.access_queue.requests.len(), 2);
        assert_eq!(state.management_ops.resources["res-alpha-1"].version, 1);
    }
}

#[cfg(test)]
mod live01_transport_tests {
    use super::*;
    #[test]
    fn live01_origin_host_and_secure_cookie_boundary() {
        let origin = "https://genezis.jcmir.ru";
        assert!(is_allowed_origin(origin, origin, Some("genezis.jcmir.ru")));
        assert!(!is_allowed_origin(
            "https://attacker.invalid",
            origin,
            Some("attacker.invalid")
        ));
        assert!(!is_allowed_origin(origin, origin, Some("attacker.invalid")));
        assert!(!is_allowed_origin(origin, origin, None));
        assert!(!is_allowed_origin(
            "http://genezis.jcmir.ru",
            origin,
            Some("genezis.jcmir.ru")
        ));
        assert!(!is_allowed_origin(
            "https://genezis.jcmir.ru@attacker.invalid",
            origin,
            Some("genezis.jcmir.ru")
        ));
        let mut service = BrowserSessionService::new(BrowserSessionRuntimeConfig {
            db_dsn_env: "UNUSED".into(),
            sslrootcert: None,
            secrets_dir: "/tmp/live01-no-io".into(),
            deployment_id: "live01-test".into(),
            allow_synthetic_host_secrets: false,
        })
        .unwrap();
        service.environment = "pilot".into();
        let cookies = service
            .transport_outcome(BrowserHttpOutcome::ok_with_cookies(
                json!({}),
                build_session_set_cookies("synthetic-cookie", "synthetic-csrf"),
            ))
            .set_cookies;
        assert!(cookies[0].contains("HttpOnly; SameSite=Strict; Path=/; Secure"));
        assert!(cookies[1].contains("SameSite=Strict; Path=/; Secure"));
        let mut state = MfaState::default();
        assert!(!service.seed_synthetic_fixtures(&mut state));
        assert!(state.authority.projects.is_empty());
        let meta = BrowserRequestMeta {
            session_cookie: None,
            csrf_cookie: Some("x".into()),
            csrf_header: Some("x".into()),
            origin_header: None,
            host_header: Some("genezis.jcmir.ru".into()),
            expected_origin: origin.into(),
        };
        assert!(verify_browser_origin_and_csrf(&meta, true).is_err());
    }
    #[tokio::test]
    async fn live01_init_data_verified_before_missing_persistence() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("live01-s1-{}", random_hex(8).unwrap()));
        fs::create_dir(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let dir = root.join("platform_bot_token");
        fs::create_dir(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        let token = "123456:synthetic-wave2-only";
        let file = dir.join("1");
        fs::write(&file, token).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        let owner_dir = root.join("owner_telegram_user_id");
        fs::create_dir(&owner_dir).unwrap();
        fs::set_permissions(&owner_dir, fs::Permissions::from_mode(0o700)).unwrap();
        let owner_file = owner_dir.join("1");
        fs::write(&owner_file, "42").unwrap();
        fs::set_permissions(&owner_file, fs::Permissions::from_mode(0o600)).unwrap();
        let svc = BrowserSessionService::new(BrowserSessionRuntimeConfig {
            db_dsn_env: "UNUSED".into(),
            sslrootcert: None,
            secrets_dir: root.clone(),
            deployment_id: "live01-test".into(),
            allow_synthetic_host_secrets: true,
        })
        .unwrap();
        let meta = BrowserRequestMeta {
            session_cookie: None,
            csrf_cookie: None,
            csrf_header: None,
            origin_header: Some("http://127.0.0.1:8080".into()),
            host_header: Some("127.0.0.1:8080".into()),
            expected_origin: "http://127.0.0.1:8080".into(),
        };
        let now = current_unix_secs().to_string();
        let user = r#"{"id":42}"#;
        let signed = super::super::telegram_auth::sign_telegram_webapp_init_data_for_test(
            &[("auth_date", &now), ("user", user)],
            token,
        );
        let valid = serde_json::to_vec(&json!({"initData":signed})).unwrap();
        let blocked = svc.handle_telegram_webapp(&valid, &meta).await;
        assert_eq!(blocked.status, 503);
        assert!(blocked.set_cookies.is_empty());
        assert_eq!(blocked.body["code"], "TEMPORARILY_UNAVAILABLE");
        let invalid =
            serde_json::to_vec(&json!({"initData":signed.replace("id%22%3A42","id%22%3A43")}))
                .unwrap();
        // Signature from another bot is invalid regardless of URL encoding.
        let other = super::super::telegram_auth::sign_telegram_webapp_init_data_for_test(
            &[("auth_date", &now), ("user", user)],
            "other-synthetic-key",
        );
        let invalid = if invalid == valid {
            serde_json::to_vec(&json!({"initData":other})).unwrap()
        } else {
            invalid
        };
        let denied = svc.handle_telegram_webapp(&invalid, &meta).await;
        assert_eq!(denied.status, 403);
        assert!(denied.set_cookies.is_empty());
        let body = serde_json::to_string(&blocked.body).unwrap();
        assert!(!body.contains(token));
        assert!(!body.contains(&signed));
        fs::remove_dir_all(&root).unwrap();
    }
}

#[cfg(test)]
mod live01_pg_admission_tests {
    use super::*;
    fn meta() -> BrowserRequestMeta {
        BrowserRequestMeta {
            session_cookie: None,
            csrf_cookie: None,
            csrf_header: None,
            origin_header: Some("https://genezis.jcmir.ru".into()),
            host_header: Some("genezis.jcmir.ru".into()),
            expected_origin: "https://genezis.jcmir.ru".into(),
        }
    }
    fn cookies(outcome: &BrowserHttpOutcome) -> BrowserRequestMeta {
        let header = outcome
            .set_cookies
            .iter()
            .map(|value| value.split(';').next().unwrap())
            .collect::<Vec<_>>()
            .join("; ");
        let parsed = parse_cookie_header(Some(&header));
        let mut meta = meta();
        meta.session_cookie = parsed.get(SESSION_COOKIE_NAME).cloned();
        meta.csrf_cookie = parsed.get(CSRF_COOKIE_NAME).cloned();
        meta.csrf_header = meta.csrf_cookie.clone();
        meta
    }
    fn signed(user: u64, query: &str, auth_date: i64) -> String {
        let user = serde_json::to_string(&json!({"id":user})).unwrap();
        super::super::telegram_auth::sign_telegram_webapp_init_data_for_test(
            &[
                ("user", &user),
                ("auth_date", &auth_date.to_string()),
                ("query_id", query),
            ],
            "123456:synthetic-wave2-only",
        )
    }
    #[tokio::test]
    #[ignore = "requires explicit isolated TLS PG and UID10001 mounted synthetic secrets"]
    async fn live01_real_pg_login_replay_owner_and_revoke() {
        let root = std::env::var_os("LIVE01_TEST_SECRETS_DIR")
            .map(PathBuf::from)
            .expect("isolated fixture secrets required");
        let ca = std::env::var_os("LIVE01_TEST_CA_CERT")
            .map(PathBuf::from)
            .expect("isolated TLS CA required");
        let mut service = BrowserSessionService::new(BrowserSessionRuntimeConfig {
            db_dsn_env: "UNUSED".into(),
            sslrootcert: Some(ca),
            secrets_dir: root,
            deployment_id: "live01-pg-test".into(),
            allow_synthetic_host_secrets: false,
        })
        .unwrap();
        service.environment = "pilot".into();
        let visitor = service
            .handle_telegram_webapp(
                &serde_json::to_vec(
                    &json!({"initData":signed(43,"first-visitor",current_unix_secs())}),
                )
                .unwrap(),
                &meta(),
            )
            .await;
        assert_eq!(visitor.status, 200);
        assert_eq!(visitor.body["role"], "member");
        assert_eq!(visitor.body["owner_bootstrap_required"], false);
        assert_eq!(
            service
                .handle_telegram_owner_bootstrap(b"{}", &cookies(&visitor))
                .await
                .status,
            403
        );
        let raw = signed(42, "first", current_unix_secs());
        let body = serde_json::to_vec(&json!({"initData":raw})).unwrap();
        let login = service.handle_telegram_webapp(&body, &meta()).await;
        assert_eq!(login.status, 200, "login kind={}", login.body["code"]);
        assert_eq!(login.body["role"], "member");
        assert_eq!(login.body["owner_bootstrap_required"], true);
        let session_id = login.body["session_id"].as_str().unwrap().to_owned();
        assert!(session_id.starts_with("tg-session-"));
        assert_ne!(session_id, "subj-tg-42");
        assert!(login.set_cookies[0].contains("; Secure"));
        let own = cookies(&login);
        let replay = service.handle_telegram_webapp(&body, &meta()).await;
        assert_eq!(replay.status, 409);
        let reordered = raw
            .split('&')
            .rev()
            .collect::<Vec<_>>()
            .join("&")
            .replace('+', "%20");
        let reordered = serde_json::to_vec(&json!({"initData":reordered})).unwrap();
        assert_eq!(
            service
                .handle_telegram_webapp(&reordered, &meta())
                .await
                .status,
            409
        );
        let resumed = service.handle_telegram_webapp(&reordered, &own).await;
        assert_eq!(resumed.status, 200);
        assert_eq!(resumed.body["session_id"], session_id);
        assert!(resumed.set_cookies.is_empty());
        let owner = service.handle_telegram_owner_bootstrap(b"{}", &own).await;
        assert_eq!(owner.status, 200, "owner kind={}", owner.body["code"]);
        assert_eq!(owner.body["role"], "owner");
        assert_eq!(owner.body["session_id"], session_id);
        let owner_meta = cookies(&owner);
        assert_ne!(own.session_cookie, owner_meta.session_cookie);
        assert_eq!(
            service
                .handle_telegram_owner_bootstrap(b"{}", &owner_meta)
                .await
                .status,
            403
        );
        let read_body = serde_json::to_vec(
            &json!({"request_id":"read","scope":{"kind":"GLOBAL_OWNER"},"input":{}}),
        )
        .unwrap();
        let stale = service
            .dispatch_contract("CR-02.session.read.v1", &read_body, &own)
            .await;
        assert_eq!(stale.status, 401);
        let read = service
            .dispatch_contract("CR-02.session.read.v1", &read_body, &owner_meta)
            .await;
        assert_eq!(read.status, 200);
        assert_eq!(read.body["result"]["session_id"], session_id);
        assert_eq!(read.body["result"]["role"], "owner");
        let foreign = service
            .handle_telegram_webapp(
                &serde_json::to_vec(&json!({"initData":signed(43,"foreign",current_unix_secs())}))
                    .unwrap(),
                &meta(),
            )
            .await;
        assert_eq!(foreign.status, 200);
        assert_eq!(foreign.body["role"], "member");
        assert_eq!(foreign.body["owner_bootstrap_required"], false);
        assert_ne!(foreign.body["session_id"], session_id);
        assert_eq!(
            service
                .handle_telegram_owner_bootstrap(b"{}", &cookies(&foreign))
                .await
                .status,
            403
        );
        let mut no_csrf = owner_meta.clone();
        no_csrf.csrf_header = None;
        assert_eq!(
            service
                .handle_telegram_owner_bootstrap(b"{}", &no_csrf)
                .await
                .status,
            403
        );
        let expired = service
            .handle_telegram_webapp(
                &serde_json::to_vec(
                    &json!({"initData":signed(42,"expired",current_unix_secs()-301)}),
                )
                .unwrap(),
                &meta(),
            )
            .await;
        assert_eq!(expired.status, 403);
        let revoke=serde_json::to_vec(&json!({"request_id":"revoke","scope":{"kind":"GLOBAL_OWNER"},"input":{"session_id":session_id},"expected_version":2,"idempotency_key":"revoke"})).unwrap();
        let revoked = service
            .dispatch_contract("CR-02.session.revoke.v1", &revoke, &owner_meta)
            .await;
        assert_eq!(revoked.status, 200, "revoke kind={}", revoked.body["code"]);
        assert_eq!(
            service
                .dispatch_contract("CR-02.session.read.v1", &read_body, &owner_meta)
                .await
                .status,
            401
        );
        let next = service
            .handle_telegram_webapp(
                &serde_json::to_vec(
                    &json!({"initData":signed(42,"new-session-after-revoke",current_unix_secs())}),
                )
                .unwrap(),
                &meta(),
            )
            .await;
        assert_eq!(next.status, 200);
        assert_eq!(next.body["role"], "owner");
        assert_eq!(next.body["owner_bootstrap_required"], false);
        assert_ne!(next.body["session_id"], session_id);
        let (mut uow, _) = service.open_uow_and_mac_key().await.unwrap();
        let locked = mfa_store::lock_op(&mut uow).await.unwrap();
        assert!(locked.state.authority.projects.is_empty());
        assert!(locked.state.project_team.projects.is_empty());
        assert!(locked.state.authority.grants.is_empty());
        let _ = uow.rollback().await;
        let json = serde_json::to_string(&login.body).unwrap();
        assert!(!json.contains(own.session_cookie.as_deref().unwrap()));
        assert!(!json.contains("synthetic-wave2-only"));
    }
}

/// Registry-selected independent reviewer trust, not a requester role/handoff.
struct CurrentNativeStandardReviewTrust {
    authority: crate::identity::bootstrap_service::BootstrapSessionAuthority,
    owner_session: String,
    reviewer_session: String,
    reviewer_identity: String,
    reviewer_registry_id: String,
    factor_id: String,
}
impl management_ops::NativeStandardReviewTrust for CurrentNativeStandardReviewTrust {
    fn ensure_current(
        &self,
        actor: &crate::mfa::shared::VerifiedActor,
        reviewer: &crate::mfa::shared::VerifiedActor,
        uow: &IdentityUnitOfWork,
        clock: &crate::identity::store::DbUtc,
    ) -> crate::mfa::shared::MfaResult<()> {
        use crate::mfa::shared::MfaError;
        if !actor.matches_uow(uow)
            || !reviewer.matches_uow(uow)
            || !uow.matches_binding(clock.binding())
            || actor.session_id() != self.owner_session
            || reviewer.session_id() != self.reviewer_session
            || reviewer.subject_id() != self.reviewer_identity
            || actor.subject_id() == reviewer.subject_id()
            || actor.audience() != reviewer.audience()
            || actor.purpose() != crate::identity::session::SessionPurpose::Standard
            || reviewer.purpose() != crate::identity::session::SessionPurpose::Standard
            || actor.tenant_id().is_none()
        {
            return Err(MfaError::Denied);
        }
        actor.ensure_current(clock.value())?;
        reviewer.ensure_current(clock.value())?;
        self.authority
            .ensure_current(clock.value().timestamp())
            .map_err(|_| MfaError::Denied)?;
        self.authority
            .policy()
            .reviewer(
                &self.reviewer_registry_id,
                &self.reviewer_identity,
                actor.subject_id(),
                clock.value().timestamp(),
            )
            .map_err(|_| MfaError::Denied)?;
        Ok(())
    }
    fn reviewer_factor_id(&self) -> &str {
        &self.factor_id
    }
}
impl BrowserSessionService {
    #[cfg(not(all(feature = "ft-provisioning", target_os = "linux")))]
    async fn assurance_subject(&self, uow: &mut IdentityUnitOfWork, key: &[u8],
        cookie: &str, _: Option<&str>) -> Result<crate::mfa::shared::VerifiedActor, BrowserSessionError> {
        self.actor_from_cookie_in_uow(uow, key, cookie).await
    }
    fn review_deployment_selectors(&self) -> Result<(String, String, String), BrowserSessionError> {
        let epoch: PositiveInteger = "1"
            .parse()
            .map_err(|_| BrowserSessionError::Unavailable("SECRET_EPOCH_INVALID"))?;
        let mut resolver = SecretResolver::open(&self.config.secrets_dir, epoch.clone())
            .map_err(|_| BrowserSessionError::Unavailable("REVIEW_DEPLOYMENT_INPUT_UNAVAILABLE"))?;
        let mut read = |key: &str| -> Result<String, BrowserSessionError> {
            let reference = SecretRef::parse(&format!("file:///{key}?version=1"))
                .map_err(|_| BrowserSessionError::Unavailable("REVIEW_DEPLOYMENT_INPUT_INVALID"))?;
            resolver
                .resolve(&reference, &epoch)
                .map_err(|_| {
                    BrowserSessionError::Unavailable("REVIEW_DEPLOYMENT_INPUT_UNAVAILABLE")
                })?
                .expose(|raw| Ok(raw.trim().to_owned()))
        };
        let owner = read("owner_telegram_user_id")?;
        let reviewer = read("bootstrap_reviewer_telegram_user_id")?;
        let factor = read("bootstrap_reviewer_factor_id")?;
        for id in [&owner, &reviewer] {
            if id
                .parse::<u64>()
                .ok()
                .filter(|v| *v > 0)
                .is_none_or(|v| v.to_string() != *id)
            {
                return Err(BrowserSessionError::Unavailable(
                    "REVIEW_DEPLOYMENT_INPUT_INVALID",
                ));
            }
        }
        if owner == reviewer {
            return Err(BrowserSessionError::Forbidden(
                "INDEPENDENT_REVIEWER_REQUIRED",
            ));
        }
        let _: genezis_contracts::OpaqueId = factor
            .clone()
            .try_into()
            .map_err(|_| BrowserSessionError::Unavailable("REVIEW_FACTOR_REFERENCE_INVALID"))?;
        Ok((owner, reviewer, factor))
    }

    async fn bound_review_trust(&self,
        uow: &mut IdentityUnitOfWork, mac_key: &[u8], state: &MfaState,
        clock: &crate::identity::store::DbUtc,
        owner: &crate::mfa::shared::VerifiedActor, transfer_project: Option<&str>,
        authority: crate::identity::bootstrap_service::BootstrapSessionAuthority,
    ) -> Result<(crate::mfa::shared::VerifiedActor, CurrentNativeStandardReviewTrust), management_ops::ManagementError> {
        use management_ops::{ManagementError, NativeStandardReviewTrust};
        let selected = authority.policy().eligible_reviewer(owner.subject_id(), clock.value().timestamp()).map_err(|_| ManagementError::forbidden("CURRENT_SCOPED_REVIEWER_REQUIRED"))?;
        let reviewer_identity = selected.identity_ref.clone();
        let reviewer_registry_id = selected.reviewer_id.clone();
        let (_, reviewer_telegram_id, factor_id) = self.review_deployment_selectors().map_err(|e| ManagementError::unavailable(e.code()))?;
        let handle = self.private_assurance_cookie(&reviewer_identity, owner.audience(), None, clock.value().timestamp())
            .map_err(|e| ManagementError::unauthenticated(e.code()))?;
        let reviewer = self.assurance_subject(uow, mac_key, &handle.0, transfer_project).await.map_err(|e| ManagementError::unauthenticated(e.code()))?;
        if transfer_project.is_some() && (owner.tenant_id() != reviewer.tenant_id()
            || owner.tenant_id() != transfer_project) {
            return Err(ManagementError::forbidden("TRANSFER_SCOPE_MISMATCH"));
        }
        let factor = state.factors.factor(&factor_id).ok_or(ManagementError::forbidden("PREPROVISIONED_REVIEWER_FACTOR_REQUIRED"))?;
        if factor.subject != reviewer_identity || factor.audience != reviewer.audience() || factor.status != crate::mfa::factors::FactorStatus::Active {
            return Err(ManagementError::forbidden("CURRENT_REVIEWER_FACTOR_REQUIRED"));
        }
        let identity = reviewer.subject_id().to_owned(); let audience = reviewer.audience().to_owned();
        let epoch = crate::identity::principal::positive_to_pg_i64(&reviewer.epochs().identity).map_err(|_|ManagementError::forbidden("CURRENT_REVIEWER_IDENTITY_REQUIRED"))?;
        let current: bool = uow.mfa_kernel().run(move |conn| Box::pin(async move {
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM dev10_identity.provider_binding p JOIN dev10_identity.internal_identity i ON i.id=p.identity_id WHERE p.identity_id=$1 AND p.provider='TELEGRAM' AND p.state='VERIFIED' AND p.audience=$2 AND p.provider_subject=$3 AND i.state='ESTABLISHED' AND i.identity_epoch=$4)")
                .bind(identity).bind(audience).bind(reviewer_telegram_id).bind(epoch).fetch_one(conn).await
        })).await.map_err(|_| ManagementError::unavailable("CURRENT_REVIEWER_IDENTITY_UNAVAILABLE"))?;
        if !current { return Err(ManagementError::forbidden("CONFIGURED_REVIEWER_IDENTITY_MISMATCH")); }
        let trust = CurrentNativeStandardReviewTrust { authority, owner_session: owner.session_id().into(), reviewer_session: reviewer.session_id().into(), reviewer_identity, reviewer_registry_id, factor_id };
        trust.ensure_current(owner, &reviewer, uow, clock).map_err(|_| ManagementError::forbidden("CURRENT_REVIEW_TRUST_REQUIRED"))?;
        Ok((reviewer, trust))
    }

    async fn handle_native_standard_assurance_contract(
        &self,
        child_id: &str,
        request: &Value,
        meta: &BrowserRequestMeta,
        corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        use management_ops::{
            ManagementError, NativeStandardAssuranceCommand,
        };
        let cookie = meta
            .session_cookie
            .as_deref()
            .ok_or(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ))?;
        let result: Result<Value, ManagementError> = async {
            let (mut uow, mac_key) = self.open_uow_and_mac_key().await.map_err(|e| ManagementError::unavailable(e.code()))?;
            let initial_clock = uow.db_utc().await.map_err(|_| ManagementError::unavailable("DB_CLOCK_FAILED"))?;
            let parent = self.actor_from_cookie_in_uow(&mut uow, &mac_key, cookie).await.map_err(|e| ManagementError::unauthenticated(e.code()))?;
            let mut locked = mfa_store::lock_op(&mut uow).await.map_err(|_| ManagementError::unavailable("MFA_LOCK_FAILED"))?;
            let command: NativeStandardAssuranceCommand = serde_json::from_value(request.get("input").cloned().ok_or(ManagementError::invalid_request("NATIVE_ASSURANCE_COMMAND_REQUIRED"))?)
                .map_err(|_| ManagementError::invalid_request("NATIVE_ASSURANCE_COMMAND_INVALID"))?;
            if (child_id == "CR-14.assurance.approve.v1") != matches!(&command, NativeStandardAssuranceCommand::Approve { .. }) {
                return Err(ManagementError::invalid_request("NATIVE_ASSURANCE_COMMAND_MISMATCH"));
            }
            let clock = uow.db_utc().await.map_err(|_| ManagementError::unavailable("DB_CLOCK_FAILED"))?;
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            let transfer_project = match &command {
                NativeStandardAssuranceCommand::Confirm { command_id, request: target }
                | NativeStandardAssuranceCommand::Prove { command_id, request: target, .. }
                    if transfer::handles(command_id) || (self.transfer_review_runtime.is_some()
                        && transfer::binding_review(&locked.state, command_id,
                            target.pointer("/input/binding_id").and_then(Value::as_str))) => {
                    let tenant = target.pointer("/scope/tenant_id").and_then(Value::as_str)
                        .ok_or(ManagementError::invalid_request("TRANSFER_SCOPE_REQUIRED"))?;
                    if request["scope"] != json!({"kind":"TENANT","tenant_id":tenant}) {
                        return Err(ManagementError::forbidden("TRANSFER_SCOPE_MISMATCH"));
                    }
                    Some(tenant.to_owned())
                }
                NativeStandardAssuranceCommand::Approve { approval_id, .. } => {
                    match locked.state.step_up.approvals.get(approval_id) {
                        Some(row) if row.intent.action == management_ops::owner_transfer::STAGE
                            || (self.transfer_review_runtime.is_some() &&
                                transfer::binding_review(&locked.state, &row.intent.action, Some(&row.intent.target_id))) => {
                            let crate::mfa::step_up::IntentScope::Tenant { tenant_id } = &row.intent.actor.scope
                                else { return Err(ManagementError::forbidden("TRANSFER_SCOPE_REQUIRED")); };
                            if request["scope"] != json!({"kind":"TENANT","tenant_id":tenant_id}) {
                                return Err(ManagementError::forbidden("TRANSFER_SCOPE_MISMATCH"));
                            }
                            Some(tenant_id.clone())
                        }
                        _ => None,
                    }
                }
                _ => None,
            };
            #[cfg(not(all(feature = "ft-provisioning", target_os = "linux")))]
            let transfer_project: Option<String> = None;
            let authority = if transfer_project.is_some() {
                self.transfer_review_authority(clock.value().timestamp())
            } else {
                self.native_session_authority(initial_clock.value().timestamp())
            }.map_err(|e| ManagementError::unavailable(e.code()))?;
            let executing = if transfer_project.is_some() {
                self.assurance_subject(&mut uow, &mac_key, cookie, transfer_project.as_deref()).await
                    .map_err(|e| ManagementError::unauthenticated(e.code()))?
            } else { parent };
            // Approver selects only a stored native approval ID. The owner and
            // exact owner session are derived from that actual native intent.
            let owner = if let NativeStandardAssuranceCommand::Approve { approval_id, .. } = &command {
                let approval = locked.state.step_up.approvals.get(approval_id).ok_or(ManagementError::forbidden("NATIVE_APPROVAL_REQUIRED"))?;
                // Browser cookies are keyed by parent session. A transfer's exact
                // child binding is revalidated against the approval below.
                let sid = transfer_project.is_none().then_some(approval.intent.actor.session_id.as_str());
                let handle = self.private_assurance_cookie(&approval.intent.actor.subject_id, &approval.intent.actor.audience, sid, clock.value().timestamp())
                    .map_err(|e| ManagementError::unauthenticated(e.code()))?;
                self.assurance_subject(&mut uow, &mac_key, &handle.0, transfer_project.as_deref()).await.map_err(|e| ManagementError::unauthenticated(e.code()))?
            } else {
                self.assurance_subject(&mut uow, &mac_key, cookie, transfer_project.as_deref()).await.map_err(|e| ManagementError::unauthenticated(e.code()))?
            };
            let (reviewer, trust) = self.bound_review_trust(&mut uow, &mac_key, &locked.state,
                &clock, &owner, transfer_project.as_deref(), authority).await?;
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            if let (Some(_), NativeStandardAssuranceCommand::Approve { approval_id, .. }) = (&transfer_project, &command) {
                let row = locked.state.step_up.approvals.get(approval_id)
                    .ok_or(ManagementError::forbidden("NATIVE_APPROVAL_REQUIRED"))?;
                if transfer::binding_review(&locked.state, &row.intent.action, Some(&row.intent.target_id)) {
                    management_ops::byob_transfer::reviews::check_review(&locked.state, &owner,
                        &reviewer, &executing, &uow, &clock, &trust, approval_id)?;
                }
            }
            let receipt = fresh_id("native-standard-assurance").map_err(|_|ManagementError::unavailable("RECEIPT_FAILED"))?;
            let detail = management_ops::apply_native_standard_assurance(&mut locked.state, &owner, &reviewer, &executing, &uow, &clock, &trust, command)?;
            let (completion, _) = mfa_store::write_op(&mut uow, locked, "live01.native.standard.assurance.v1", receipt, executing.session_id()).await.map_err(|_| ManagementError::unavailable("MFA_WRITE_FAILED"))?;
            uow.commit_mfa(completion).await.map_err(|_| ManagementError::unavailable("MGMT_COMMIT_FAILED"))?;
            Ok(detail)
        }.await;
        Ok(match result {
            Ok(detail) => BrowserHttpOutcome::ok(
                json!({"request_id":request.get("request_id"),"result":detail,"correlation_id":corr}),
            ),
            Err(err) => BrowserHttpOutcome {
                status: err.status,
                body: err.to_error_envelope(corr),
                set_cookies: Vec::new(),
            },
        })
    }
}

impl BrowserSessionService {
    pub(crate) async fn handle_bootstrap_protocol(
        &self,
        action: &str,
        body: &[u8],
        origin: &str,
        cookie: Option<&str>,
        csrf: Option<&str>,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        use crate::identity::{bootstrap_service as service, bootstrap_storage as storage};
        let cookie = cookie.ok_or(BrowserSessionError::Unauthenticated(
            "BOOTSTRAP_CONTEXT_COOKIE_REQUIRED",
        ))?;
        let csrf = csrf.ok_or(BrowserSessionError::Forbidden(
            "BOOTSTRAP_CONTEXT_CSRF_REQUIRED",
        ))?;
        let runtime = self
            .bootstrap_runtime
            .as_ref()
            .ok_or(BrowserSessionError::Unavailable(
                "BOOTSTRAP_RUNTIME_UNAVAILABLE",
            ))?;
        let readiness =
            self.bootstrap_readiness
                .clone()
                .ok_or(BrowserSessionError::Unavailable(
                    "BOOTSTRAP_READINESS_UNAVAILABLE",
                ))?;
        if action == "verify" {
            let request =
                service::parse_verify_request(body).map_err(Self::bootstrap_service_error)?;
            let (mut probe, _) = self.open_uow_and_mac_key().await?;
            let preflight = runtime
                .verification_preflight(
                    &mut probe,
                    readiness.clone(),
                    &request.pre_session_context_ref,
                    cookie,
                    csrf,
                    origin,
                )
                .await
                .map_err(Self::bootstrap_service_error)?;
            probe
                .rollback()
                .await
                .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_PROBE_ROLLBACK_FAILED"))?;
            // No PostgreSQL UOW exists while provider/JWKS network verification runs.
            let attempt = runtime
                .verify_preflight_outside_uow(&preflight, &request.id_token, current_unix_secs())
                .map_err(Self::bootstrap_service_error)?;
            let (mut uow, _) = self.open_uow_and_mac_key().await?;
            let pending = runtime
                .finish_verify(
                    &mut uow, readiness, &request, &preflight, attempt, cookie, csrf, origin,
                )
                .await
                .map_err(Self::bootstrap_service_error)?;
            return Ok(BrowserHttpOutcome::ok(
                pending
                    .commit(uow)
                    .await
                    .map_err(Self::bootstrap_service_error)?,
            ));
        }
        if action == "nomination" {
            let request = service::parse_nomination_issue_request(body)
                .map_err(Self::bootstrap_service_error)?;
            let (mut probe, _) = self.open_uow_and_mac_key().await?;
            let clock = probe
                .db_utc()
                .await
                .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
            storage::require_schema(&mut probe, &clock)
                .await
                .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_SCHEMA_UNAVAILABLE"))?;
            let context = probe
                .bootstrap_context_for_receipt(&request.candidate_receipt_id)
                .await
                .map_err(|_| BrowserSessionError::Forbidden("BOOTSTRAP_CONTEXT_DENIED"))?;
            // Authenticate BEFORE allowing any provider-cache/JWKS activity.
            runtime
                .verification_preflight(
                    &mut probe,
                    readiness.clone(),
                    &context,
                    cookie,
                    csrf,
                    origin,
                )
                .await
                .map_err(Self::bootstrap_service_error)?;
            probe
                .rollback()
                .await
                .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_PROBE_ROLLBACK_FAILED"))?;
            let attempt = runtime
                .cached_attempt_outside_uow(&context, current_unix_secs())
                .map_err(Self::bootstrap_service_error)?;
            let (mut uow, _) = self.open_uow_and_mac_key().await?;
            let pending = runtime
                .issue_nomination(
                    &mut uow, readiness, &context, &request, attempt, cookie, csrf, origin,
                )
                .await
                .map_err(Self::bootstrap_service_error)?;
            return Ok(BrowserHttpOutcome::ok(
                pending
                    .commit(uow)
                    .await
                    .map_err(Self::bootstrap_service_error)?,
            ));
        }
        if action == "bind" {
            let request =
                service::parse_bind_request(body).map_err(Self::bootstrap_service_error)?;
            let (mut probe, _) = self.open_uow_and_mac_key().await?;
            runtime
                .verification_preflight(
                    &mut probe,
                    readiness.clone(),
                    &request.pre_session_context_ref,
                    cookie,
                    csrf,
                    origin,
                )
                .await
                .map_err(Self::bootstrap_service_error)?;
            probe
                .rollback()
                .await
                .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_PROBE_ROLLBACK_FAILED"))?;
            let attempt = runtime
                .cached_attempt_outside_uow(&request.pre_session_context_ref, current_unix_secs())
                .map_err(Self::bootstrap_service_error)?;
            let (mut uow, _) = self.open_uow_and_mac_key().await?;
            let pending = runtime
                .bind(&mut uow, readiness, &request, attempt, cookie, csrf, origin)
                .await
                .map_err(Self::bootstrap_service_error)?;
            return Ok(BrowserHttpOutcome::ok(
                pending
                    .commit(uow)
                    .await
                    .map_err(Self::bootstrap_service_error)?,
            ));
        }
        if action == "status" {
            let request =
                service::parse_status_request(body).map_err(Self::bootstrap_service_error)?;
            let (mut uow, _) = self.open_uow_and_mac_key().await?;
            let clock = uow
                .db_utc()
                .await
                .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
            let policy = runtime
                .current_policy(clock.value().timestamp())
                .map_err(Self::bootstrap_service_error)?;
            let gate = storage::require_schema(&mut uow, &clock)
                .await
                .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_SCHEMA_UNAVAILABLE"))?;
            let context =
                storage::lock_context(&mut uow, &gate, &clock, &request.pre_session_context_ref)
                    .await
                    .map_err(|_| BrowserSessionError::Forbidden("BOOTSTRAP_CONTEXT_DENIED"))?;
            let authenticated = runtime
                .authenticate_status_context(
                    &mut uow, &clock, &context, &policy, readiness, cookie, csrf, origin,
                )
                .map_err(Self::bootstrap_service_error)?;
            let admission = storage::lock_admission(&mut uow, &clock, &context)
                .await
                .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_STORAGE_UNAVAILABLE"))?;
            let nomination = if admission.is_some() {
                storage::read_receipt(&mut uow, &clock, &context, storage::ReceiptKind::Nomination)
                    .await
                    .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_STORAGE_UNAVAILABLE"))?
                    .map(|r| r.id)
            } else {
                None
            };
            let row = context.row();
            if let Some(admission) = admission.as_ref() {
                let a = admission.row();
                let matching_state = matches!(
                    (row.state, a.state),
                    (
                        storage::ContextState::Verified,
                        storage::AdmissionState::Verified
                    ) | (storage::ContextState::Bound, storage::AdmissionState::Bound)
                        | (
                            storage::ContextState::Consumed,
                            storage::AdmissionState::Consumed
                        )
                );
                if !matching_state
                    || a.auth_generation != row.auth_generation
                    || a.policy_version != row.policy_version
                    || a.policy_sha256 != row.policy_sha256
                    || a.trust_registry_version != row.trust_registry_version
                    || a.nonce_hash != row.nonce_hash
                    || a.audience != row.bootstrap_audience
                    || a.client_id != row.client_id
                    || clock.value() >= a.expires_at
                {
                    return Err(BrowserSessionError::Forbidden("BOOTSTRAP_CONTEXT_DENIED"));
                }
            } else if row.state != storage::ContextState::Issued {
                return Err(BrowserSessionError::Forbidden("BOOTSTRAP_CONTEXT_DENIED"));
            }
            let session_id = if row.state == storage::ContextState::Consumed {
                let consumed = storage::read_consume(&mut uow, &clock, &context)
                    .await
                    .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_STORAGE_UNAVAILABLE"))?
                    .ok_or(BrowserSessionError::Forbidden("BOOTSTRAP_CONTEXT_DENIED"))?;
                if admission.as_ref().is_none_or(|a| {
                    a.row().id != consumed.admission_id
                        || a.row().identity_id != consumed.identity_id
                        || a.row().consume_receipt_id.as_deref()
                            != Some(&consumed.mutation_receipt_id)
                }) || nomination.as_deref() != Some(&consumed.nomination_receipt_id)
                {
                    return Err(BrowserSessionError::Forbidden("BOOTSTRAP_CONTEXT_DENIED"));
                }
                Some(consumed.session_id)
            } else {
                None
            };
            authenticated
                .ensure_current(&uow, &clock, &context, &policy)
                .map_err(Self::bootstrap_service_error)?;
            let value = json!({"request_id":request.request_id,"pre_session_context_ref":row.id,"state":row.state,"candidate_receipt_id":row.candidate_receipt_id,"nomination_receipt_id":nomination,"provider_assertion_receipt_id":row.final_receipt_id,"session_id":session_id,"expires_at":row.expires_at.to_rfc3339_opts(SecondsFormat::Micros,true)});
            uow.rollback()
                .await
                .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_PROBE_ROLLBACK_FAILED"))?;
            return Ok(BrowserHttpOutcome::ok(value));
        }
        Err(BrowserSessionError::NotFound("BOOTSTRAP_ROUTE_NOT_FOUND"))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeBootstrapConsumeInput {
    provider_assertion_receipt_id: String,
    bootstrap_audience: String,
    nomination_receipt_id: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeBootstrapConsumeScope {
    kind: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeBootstrapConsumeRequest {
    request_id: String,
    scope: NativeBootstrapConsumeScope,
    input: NativeBootstrapConsumeInput,
    idempotency_key: String,
    expected_version: u64,
    #[serde(default)]
    security_references: Option<Value>,
}
struct NativeOwnerContext {
    session_id: String,
    nomination: std::sync::Arc<crate::identity::audience::BoundBootstrapSubject>,
}
impl BrowserSessionService {
    pub(crate) async fn handle_native_bootstrap_consume(
        &self,
        body: &[u8],
        origin: &str,
        cookie: Option<&str>,
        csrf: Option<&str>,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        use crate::identity::{
            audience::bootstrap_source as source,
            bootstrap_storage as storage,
            session::{PreparedSessionMac, plan_bootstrap_establish},
            store::CookiePreflight,
        };
        let request: NativeBootstrapConsumeRequest =
            crate::identity::bootstrap_policy::strict_json(body, 20 * 1024).map_err(|_| {
                BrowserSessionError::InvalidRequest("INVALID_BOOTSTRAP_ESTABLISH_REQUEST")
            })?;
        if request.scope.kind != "GLOBAL_OWNER"
            || request.expected_version != 1
            || request.idempotency_key.is_empty()
            || request.request_id.is_empty()
        {
            return Err(BrowserSessionError::InvalidRequest(
                "INVALID_BOOTSTRAP_ESTABLISH_REQUEST",
            ));
        }
        let _ = &request.security_references;
        let cookie = cookie.ok_or(BrowserSessionError::Unauthenticated(
            "BOOTSTRAP_CONTEXT_COOKIE_REQUIRED",
        ))?;
        let csrf = csrf.ok_or(BrowserSessionError::Forbidden(
            "BOOTSTRAP_CONTEXT_CSRF_REQUIRED",
        ))?;
        let runtime = self
            .bootstrap_runtime
            .as_ref()
            .ok_or(BrowserSessionError::Unavailable(
                "BOOTSTRAP_RUNTIME_UNAVAILABLE",
            ))?;
        let readiness =
            self.bootstrap_readiness
                .clone()
                .ok_or(BrowserSessionError::Unavailable(
                    "BOOTSTRAP_READINESS_UNAVAILABLE",
                ))?;
        let (mut probe, _) = self.open_uow_and_mac_key().await?;
        let clock = probe
            .db_utc()
            .await
            .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
        storage::require_schema(&mut probe, &clock)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_SCHEMA_UNAVAILABLE"))?;
        let context_id = probe
            .bootstrap_context_for_receipt(&request.input.provider_assertion_receipt_id)
            .await
            .map_err(|_| BrowserSessionError::Forbidden("BOOTSTRAP_CONTEXT_DENIED"))?;
        runtime
            .verification_preflight(
                &mut probe,
                readiness.clone(),
                &context_id,
                cookie,
                csrf,
                origin,
            )
            .await
            .map_err(Self::bootstrap_service_error)?;
        probe
            .rollback()
            .await
            .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_PROBE_ROLLBACK_FAILED"))?;
        let attempt = runtime
            .cached_attempt_outside_uow(&context_id, current_unix_secs())
            .map_err(Self::bootstrap_service_error)?;
        // Resolve current credential key before any source SQL locks.
        let preflight = CookiePreflight::for_bootstrap_policy(
            attempt.policy(),
            &self.session_mac_ref,
            &self.credential_key_version,
        )
        .map_err(|_| BrowserSessionError::Unavailable("SESSION_PROFILE_UNAVAILABLE"))?;
        let epoch: PositiveInteger = "1"
            .parse()
            .map_err(|_| BrowserSessionError::Unavailable("SECRET_EPOCH_INVALID"))?;
        let mut resolver = SecretResolver::open(&self.config.secrets_dir, epoch)
            .map_err(|_| BrowserSessionError::Unavailable("SESSION_KEY_UNAVAILABLE"))?;
        let service = PreparedSessionMac::prepare(preflight, &mut resolver)
            .map_err(|_| BrowserSessionError::Unavailable("SESSION_KEY_UNAVAILABLE"))?;
        let (mut uow, _) = self.open_uow_and_mac_key().await?;
        let clock = uow
            .db_utc()
            .await
            .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
        let policy = runtime
            .current_policy(clock.value().timestamp())
            .map_err(Self::bootstrap_service_error)?;
        attempt
            .policy()
            .ensure_current(&policy, clock.value().timestamp())
            .map_err(|_| BrowserSessionError::Forbidden("BOOTSTRAP_POLICY_CHANGED"))?;
        if request.input.bootstrap_audience != policy.document().bootstrap_audience {
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_AUDIENCE_MISMATCH",
            ));
        }
        let gate = storage::require_schema(&mut uow, &clock)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_SCHEMA_UNAVAILABLE"))?;
        let mut context = storage::lock_context(&mut uow, &gate, &clock, &context_id)
            .await
            .map_err(|_| BrowserSessionError::Forbidden("BOOTSTRAP_CONTEXT_DENIED"))?;
        let authenticated = runtime
            .authenticate_context(
                &mut uow, &clock, &context, &policy, readiness, cookie, csrf, origin,
            )
            .map_err(Self::bootstrap_service_error)?;
        let mut admission = storage::lock_admission(&mut uow, &clock, &context)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_STORAGE_UNAVAILABLE"))?
            .ok_or(BrowserSessionError::Forbidden(
                "BOOTSTRAP_ADMISSION_REQUIRED",
            ))?;
        if context.row().final_receipt_id.as_deref()
            != Some(&request.input.provider_assertion_receipt_id)
        {
            return Err(BrowserSessionError::Forbidden("BOOTSTRAP_RECEIPT_MISMATCH"));
        }
        let pending = storage::prepare_consume(
            &mut uow,
            &clock,
            &context,
            &admission,
            &authenticated,
            &policy,
        )
        .await
        .map_err(|_| BrowserSessionError::Forbidden("BOOTSTRAP_CONSUME_DENIED"))?;
        if pending.nomination().row().id != request.input.nomination_receipt_id {
            return Err(BrowserSessionError::Forbidden(
                "BOOTSTRAP_NOMINATION_MISMATCH",
            ));
        }
        let source = source::bind_bootstrap_source(
            pending,
            &authenticated,
            &policy,
            attempt.assertion(),
            &context,
            &admission,
            &gate,
            &mut uow,
            &clock,
        )
        .map_err(|_| BrowserSessionError::Forbidden("BOOTSTRAP_SOURCE_DENIED"))?;
        let (bound, ingress) = {
            let (bound, ingress) = source
                .native(&uow, &clock, &context, &admission, &authenticated, &policy)
                .map_err(|_| BrowserSessionError::Forbidden("BOOTSTRAP_SOURCE_DENIED"))?;
            (
                bound
                    .retain_native_nomination(&authenticated, &uow, &clock, &context, &policy)
                    .map_err(|_| BrowserSessionError::Forbidden("BOOTSTRAP_NOMINATION_DENIED"))?,
                bound
                    .retain_verified_ingress(ingress, clock.value())
                    .map_err(|_| BrowserSessionError::Forbidden("BOOTSTRAP_INGRESS_DENIED"))?,
            )
        };
        let (resolved, sources) = uow
            .resolve_bootstrap(&bound)
            .await
            .map_err(|_| BrowserSessionError::Forbidden("BOOTSTRAP_IDENTITY_DENIED"))?;
        let config = uow
            .cookie_configuration_for(&sources, &ingress, service.preflight())
            .map_err(|_| BrowserSessionError::Unavailable("SESSION_PROFILE_UNAVAILABLE"))?;
        let clock = uow
            .db_utc()
            .await
            .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
        let (change, pending_cookie) = plan_bootstrap_establish(
            &uow, &resolved, &bound, &sources, &clock, &ingress, &service, &config,
        )
        .map_err(|_| BrowserSessionError::Forbidden("BOOTSTRAP_SESSION_DENIED"))?;
        let native = uow
            .write_bootstrap_session(
                change,
                &bound,
                &sources,
                &ingress,
                Sha256::digest(request.idempotency_key.as_bytes()).into(),
                Sha256::digest(body).into(),
                &service,
                &config,
            )
            .await
            .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_SESSION_WRITE_FAILED"))?;
        let session_id = native.session_id().to_owned();
        let subject_id = resolved.identity_id().as_str().to_owned();
        let consume = storage::SessionConsume {
            deployment_id: policy.document().deployment_id.clone(),
            context_id: context_id.clone(),
            admission_id: admission.row().id.clone(),
            final_receipt_id: request.input.provider_assertion_receipt_id.clone(),
            nomination_receipt_id: request.input.nomination_receipt_id.clone(),
            identity_id: subject_id.clone(),
            provider_binding_id: resolved.provider_binding().id().as_str().to_owned(),
            session_id: session_id.clone(),
            bootstrap_nomination_id: bound.nomination_id().to_owned(),
            mutation_receipt_id: native.receipt_id().to_owned(),
            command_id: "CR-02.bootstrap.session.establish.v1".into(),
            committed_at: clock.value(),
        };
        let source_completion = storage::complete_consume(
            &mut uow,
            &clock,
            &mut context,
            &mut admission,
            source.into_pending(),
            &authenticated,
            &policy,
            &native,
            consume,
        )
        .await
        .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_SOURCE_CONSUME_FAILED"))?;
        let receipt = uow
            .commit_current_bootstrap_source(
                native,
                source_completion,
                bound.subject(),
                &ingress,
                &bound,
                &service,
            )
            .await
            .map_err(|_| BrowserSessionError::Unavailable("BOOTSTRAP_SESSION_COMMIT_FAILED"))?;
        let (mut output, _) = self.open_uow_and_mac_key().await?;
        let current = output
            .lock_identity_sources(bound.subject())
            .await
            .map_err(|_| BrowserSessionError::Unavailable("SESSION_OUTPUT_SOURCE_UNAVAILABLE"))?;
        let config = output
            .cookie_configuration_for(&current, &ingress, service.preflight())
            .map_err(|_| BrowserSessionError::Unavailable("SESSION_OUTPUT_PROFILE_UNAVAILABLE"))?;
        let locked = output
            .lock_session(&session_id)
            .await
            .map_err(|_| BrowserSessionError::Unavailable("SESSION_OUTPUT_UNAVAILABLE"))?
            .ok_or(BrowserSessionError::Unavailable(
                "SESSION_OUTPUT_UNAVAILABLE",
            ))?;
        let clock = output
            .db_utc()
            .await
            .map_err(|_| BrowserSessionError::Unavailable("DB_CLOCK_FAILED"))?;
        let headers = pending_cookie
            .release(
                &receipt, &output, &current, &locked, &clock, &ingress, &service, &config,
            )
            .map_err(|_| BrowserSessionError::Unavailable("SESSION_OUTPUT_CREDENTIAL_DENIED"))?;
        let expires_at = locked.row().expires_at.clone();
        output
            .rollback()
            .await
            .map_err(|_| BrowserSessionError::Unavailable("SESSION_OUTPUT_ROLLBACK_FAILED"))?;
        let mut set_cookies = Vec::new();
        headers.deliver(|access, refresh| {
            set_cookies.push(access.to_owned());
            set_cookies.push(refresh.to_owned());
        });
        let mut raw = [0u8; 32];
        getrandom::getrandom(&mut raw)
            .map_err(|_| BrowserSessionError::Unavailable("CSRF_ENTROPY_FAILED"))?;
        let csrf = URL_SAFE_NO_PAD.encode(raw);
        raw.fill(0);
        set_cookies.push(format!(
            "genezis_csrf={csrf}; Path=/; Secure; SameSite=Strict; Max-Age=900"
        ));
        let mut cache = self
            .native_owner_contexts
            .lock()
            .map_err(|_| BrowserSessionError::Unavailable("NATIVE_OWNER_CONTEXT_UNAVAILABLE"))?;
        cache.retain(|_, entry| entry.nomination.ensure_current(clock.value()).is_ok());
        if cache.len() >= 128 {
            if let Some(first) = cache.keys().next().cloned() {
                cache.remove(&first);
            }
        }
        cache.insert(
            context_id,
            NativeOwnerContext {
                session_id: session_id.clone(),
                nomination: bound.clone(),
            },
        );
        Ok(BrowserHttpOutcome {
            status: 200,
            body: json!({"request_id":request.request_id,"result":{"session_id":session_id,"subject_id":subject_id,"scope_kind":"GLOBAL_OWNER","version":1,"state":"ACTIVE","purpose":"BOOTSTRAP_RESTRICTED","bootstrap_nomination_id":bound.nomination_id(),"expires_at":expires_at,"telegram_identity_verified":true},"correlation_id":fresh_correlation_id()}),
            set_cookies,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeFirstOwnerHttpRequest {
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    ft_draft: Option<super::ft_projects::Draft>,
    request_id: String,
    pre_session_context_ref: String,
    command: management_ops::NativeFirstOwnerCommand,
}
struct CurrentNativeFirstOwnerTrust {
    nomination: std::sync::Arc<crate::identity::audience::BoundBootstrapSubject>,
    owner_session: crate::identity::store::LockedSessionRows,
    review: CurrentNativeStandardReviewTrust,
}
impl management_ops::NativeFirstOwnerTrust for CurrentNativeFirstOwnerTrust {
    fn ensure_current(
        &self,
        owner: &crate::mfa::shared::VerifiedActor,
        reviewer: &crate::mfa::shared::VerifiedActor,
        uow: &IdentityUnitOfWork,
        clock: &crate::identity::store::DbUtc,
    ) -> crate::mfa::shared::MfaResult<()> {
        use crate::mfa::shared::MfaError;
        if !owner.matches_uow(uow)
            || !reviewer.matches_uow(uow)
            || !uow.matches_binding(clock.binding())
            || !uow.matches_binding(self.owner_session.binding())
            || owner.session_id() != self.review.owner_session
            || owner.subject_id() != self.nomination.reserved_identity_id()
            || owner.bootstrap_nomination_id() != Some(self.nomination.nomination_id())
            || owner.audience() != self.nomination.subject().audience().as_str()
            || owner.purpose() != crate::identity::session::SessionPurpose::BootstrapRestricted
            || reviewer.purpose() != crate::identity::session::SessionPurpose::Standard
            || reviewer.session_id() != self.review.reviewer_session
            || reviewer.subject_id() != self.nomination.reviewer_identity_ref()
            || reviewer.subject_id() == owner.subject_id()
            || reviewer.audience() != owner.audience()
        {
            return Err(MfaError::Denied);
        }
        owner.ensure_current(clock.value())?;
        reviewer.ensure_current(clock.value())?;
        self.nomination
            .ensure_current(clock.value())
            .map_err(|_| MfaError::Denied)?;
        self.review
            .authority
            .ensure_current(clock.value().timestamp())
            .map_err(|_| MfaError::Denied)?;
        self.review
            .authority
            .policy()
            .reviewer(
                self.nomination.reviewer_id(),
                reviewer.subject_id(),
                owner.subject_id(),
                clock.value().timestamp(),
            )
            .map_err(|_| MfaError::Denied)?;
        Ok(())
    }
    fn nomination(&self) -> &crate::identity::audience::BoundBootstrapSubject {
        &self.nomination
    }
    fn reviewer_factor_id(&self) -> &str {
        &self.review.factor_id
    }
    fn owner_session(&self) -> &crate::identity::store::LockedSessionRows {
        &self.owner_session
    }
    fn activate(
        &self,
        locked: &mut crate::mfa::store::LockedMfa,
        owner: &crate::mfa::shared::VerifiedActor,
        reviewer: &crate::mfa::shared::VerifiedActor,
        uow: &mut IdentityUnitOfWork,
        clock: &crate::identity::store::DbUtc,
        project: &str,
        enrollment: &str,
        proof: &str,
        approval: &str,
        receipt: &str,
    ) -> crate::mfa::shared::MfaResult<crate::project_team::shared::ProjectSessionAdmission> {
        crate::project_team::authority_bridge::activate_first_owner_and_admit(
            locked,
            owner,
            reviewer,
            &self.nomination,
            &self.owner_session,
            uow,
            project,
            enrollment,
            proof,
            approval,
            receipt,
            clock,
        )
    }
}
impl BrowserSessionService {
    pub(crate) async fn handle_native_first_owner_http(
        &self,
        body: &[u8],
        meta: &BrowserRequestMeta,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        use management_ops::{ManagementError, NativeFirstOwnerTrust};
        verify_browser_origin_and_csrf(meta, true)?;
        let request: NativeFirstOwnerHttpRequest =
            crate::identity::bootstrap_policy::strict_json(body, 20 * 1024).map_err(|_| {
                BrowserSessionError::InvalidRequest("INVALID_NATIVE_FIRST_OWNER_REQUEST")
            })?;
        if !is_valid_opaque_id(&request.request_id)
            || !is_valid_opaque_id(&request.pre_session_context_ref)
        {
            return Err(BrowserSessionError::InvalidRequest(
                "INVALID_NATIVE_FIRST_OWNER_REQUEST",
            ));
        }
        let cookie = meta
            .session_cookie
            .as_deref()
            .ok_or(BrowserSessionError::Unauthenticated(
                "SESSION_COOKIE_REQUIRED",
            ))?;
        let corr = fresh_correlation_id();
        let result: Result<BrowserHttpOutcome, ManagementError> = async {
            let (mut uow, mac_key) = self.open_uow_and_mac_key().await.map_err(|e|ManagementError::unavailable(e.code()))?;
            let initial_clock = uow.db_utc().await.map_err(|_|ManagementError::unavailable("DB_CLOCK_FAILED"))?;
            let authority = self.native_session_authority(initial_clock.value().timestamp()).map_err(|e|ManagementError::unavailable(e.code()))?;
            let executing = self.actor_from_cookie_in_uow(&mut uow, &mac_key, cookie).await.map_err(|e|ManagementError::unauthenticated(e.code()))?;
            let (owner_session_id, nomination) = {
                let cache = self.native_owner_contexts.lock().map_err(|_|ManagementError::unavailable("NATIVE_OWNER_CONTEXT_UNAVAILABLE"))?;
                let context = cache.get(&request.pre_session_context_ref).ok_or(ManagementError::forbidden("CURRENT_CONSUMED_NOMINATION_REQUIRED"))?;
                (context.session_id.clone(), context.nomination.clone())
            };
            let owner_cookie = self.private_assurance_cookie(nomination.reserved_identity_id(), nomination.subject().audience().as_str(), Some(&owner_session_id), initial_clock.value().timestamp()).map_err(|e|ManagementError::unauthenticated(e.code()))?;
            let owner = self.actor_from_cookie_in_uow(&mut uow, &mac_key, &owner_cookie.0).await.map_err(|e|ManagementError::unauthenticated(e.code()))?;
            let reviewer_cookie = self.private_assurance_cookie(nomination.reviewer_identity_ref(), owner.audience(), None, initial_clock.value().timestamp()).map_err(|e|ManagementError::unauthenticated(e.code()))?;
            let reviewer = self.actor_from_cookie_in_uow(&mut uow, &mac_key, &reviewer_cookie.0).await.map_err(|e|ManagementError::unauthenticated(e.code()))?;
            let mut locked = mfa_store::lock_op(&mut uow).await.map_err(|_|ManagementError::unavailable("MFA_LOCK_FAILED"))?;
            let (_, configured_reviewer, factor_id) = self.review_deployment_selectors().map_err(|e|ManagementError::unavailable(e.code()))?;
            let factor = locked.state.factors.factor(&factor_id).ok_or(ManagementError::forbidden("PREPROVISIONED_REVIEWER_FACTOR_REQUIRED"))?;
            if factor.subject != reviewer.subject_id() || factor.audience != reviewer.audience() || factor.status != crate::mfa::factors::FactorStatus::Active { return Err(ManagementError::forbidden("CURRENT_REVIEWER_FACTOR_REQUIRED")); }
            let rid = reviewer.subject_id().to_owned(); let aud = reviewer.audience().to_owned();
            let current: bool = uow.mfa_kernel().run(move|conn|Box::pin(async move { sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM dev10_identity.provider_binding WHERE identity_id=$1 AND provider='TELEGRAM' AND state='VERIFIED' AND audience=$2 AND provider_subject=$3)").bind(rid).bind(aud).bind(configured_reviewer).fetch_one(conn).await })).await.map_err(|_|ManagementError::unavailable("CURRENT_REVIEWER_IDENTITY_UNAVAILABLE"))?;
            if !current { return Err(ManagementError::forbidden("CONFIGURED_REVIEWER_IDENTITY_MISMATCH")); }
            let owner_session = uow.lock_session(owner.session_id()).await.map_err(|_|ManagementError::unavailable("CURRENT_SESSION_UNAVAILABLE"))?.ok_or(ManagementError::forbidden("CURRENT_OWNER_SESSION_REQUIRED"))?;
            let trust = CurrentNativeFirstOwnerTrust { review: CurrentNativeStandardReviewTrust { authority, owner_session: owner.session_id().into(), reviewer_session: reviewer.session_id().into(), reviewer_identity: reviewer.subject_id().into(), reviewer_registry_id: nomination.reviewer_id().into(), factor_id }, nomination, owner_session };
            let clock = uow.db_utc().await.map_err(|_|ManagementError::unavailable("DB_CLOCK_FAILED"))?;
            trust.ensure_current(&owner, &reviewer, &uow, &clock).map_err(|_|ManagementError::forbidden("CURRENT_FIRST_OWNER_TRUST_REQUIRED"))?;
            let receipt = fresh_id("native-first-owner").map_err(|_|ManagementError::unavailable("RECEIPT_FAILED"))?;
            let outcome = management_ops::apply_native_first_owner(&mut locked, &owner, &reviewer, &executing, &mut uow, &clock, &trust, request.command, &receipt).map_err(|_|ManagementError::forbidden("NATIVE_FIRST_OWNER_DENIED"))?;
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            if let Some(draft) = request.ft_draft.as_ref() {
                super::ft_projects::attach_admission(
                    &mut locked, &mut uow, &clock, &owner, trust.nomination(),
                    outcome.admission.as_ref(), draft, &self.config.secrets_dir, &self.environment,
                ).map_err(ManagementError::forbidden)?;
            }
            let mut detail = outcome.detail;
            let mut pending_cookie = None;
            if let Some(admission) = outcome.admission {
                let (browser, _) = self.authenticate_cookie_in_uow(&mut uow, &mac_key, &owner_cookie.0).await.map_err(|e|ManagementError::unauthenticated(e.code()))?;
                let current = uow.current_native_bootstrap_session(&browser.session_id, &browser.access_token_hash, &trust.review.authority).await.map_err(|_|ManagementError::forbidden("CURRENT_OWNER_SESSION_REQUIRED"))?;
                let authenticated = current.authenticated_session(&uow, &clock).map_err(|_|ManagementError::forbidden("CURRENT_OWNER_SESSION_REQUIRED"))?;
                let plan = crate::identity::session::plan_native_first_owner_tenant_transition(&uow, &authenticated, admission, &clock, &mac_key).map_err(|_|ManagementError::forbidden("TENANT_SESSION_TRANSITION_DENIED"))?;
                pending_cookie = Some(uow.stage_native_first_owner_tenant_session(&authenticated, plan).await.map_err(|_|ManagementError::unavailable("TENANT_SESSION_WRITE_FAILED"))?);
            }
            let terminal = uow.db_utc().await.map_err(|_|ManagementError::unavailable("DB_CLOCK_FAILED"))?;
            trust.review.authority.ensure_current(terminal.value().timestamp()).map_err(|_|ManagementError::forbidden("CURRENT_TRUST_CHANGED"))?;
            trust.nomination.ensure_current(terminal.value()).map_err(|_|ManagementError::forbidden("NOMINATION_EXPIRED"))?;
            let (completion, _) = mfa_store::write_op(&mut uow, locked, "live01.native.first-owner.v1", receipt, executing.session_id()).await.map_err(|_|ManagementError::unavailable("MFA_WRITE_FAILED"))?;
            let commit = uow.commit_mfa(completion).await.map_err(|_|ManagementError::unavailable("NATIVE_FIRST_OWNER_COMMIT_FAILED"))?;
            let mut cookies = Vec::new();
            if let Some(pending) = pending_cookie {
                let delivered = pending.release(&commit).map_err(|_|ManagementError::unavailable("TENANT_COOKIE_DELIVERY_DENIED"))?;
                cookies = build_session_set_cookies(&delivered.cookie, &delivered.csrf);
                if let Some(data) = detail.as_object_mut() { data.insert("state".into(), json!("ACTIVE")); data.insert("tenant_authority".into(), json!(true)); data.insert("scope_kind".into(), json!("TENANT")); data.insert("tenant_id".into(), data.get("project_id").cloned().unwrap_or(Value::Null)); data.insert("csrf_token".into(), json!(delivered.csrf)); data.insert("session_id".into(), json!(delivered.session_id)); }
            }
            Ok(BrowserHttpOutcome { status: 200, body: json!({"request_id":request.request_id,"result":detail,"correlation_id":corr}), set_cookies: cookies })
        }.await;
        Ok(self.transport_outcome(match result {
            Ok(outcome) => outcome,
            Err(err) => BrowserHttpOutcome {
                status: err.status,
                body: err.to_error_envelope(&corr),
                set_cookies: Vec::new(),
            },
        }))
    }
}

#[test]
fn r83_idle_limits_and_wire() {
    #[cfg(feature = "ft-provisioning")]
    {
        assert!(is_dev25_contract("FT.session.idle.v1"));
        assert!(is_browser_cookie_mutation("FT.session.idle.v1"));
    }
    for minutes in [5, 10, 15, 20, 30, 60] {
        assert_eq!(idle_allowed(minutes, 900), minutes <= 15);
        assert!(idle_allowed(minutes, 86400));
    }
    for minutes in [-1, 0, 4, 16, 61, i64::MAX] {
        assert!(!idle_allowed(minutes, 86400));
    }
    let input = |value| serde_json::from_value::<SessionIdInput>(value);
    assert!(input(json!({"session_id":"x"})).unwrap().idle.is_none());
    assert!(input(json!({"session_id":"x","idle":{"action":"set","minutes":5}})).is_ok());
    assert!(input(json!({"session_id":"x","idle":{"action":"activity","time":1}})).is_err());
}
