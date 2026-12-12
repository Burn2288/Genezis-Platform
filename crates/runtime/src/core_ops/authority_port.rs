//! Canonical DEV-23 operational authority port (`B23-01` & `B23-03`).
//!
//! Bridges DEV-21 `crate::op_case` (`OpTrustHead`, `OpRosterEntry`, `OpSession`,
//! `OpCase`, `JitGrant`, `OpApproval`, `OpProof`, `OpMutationReceipt`) into
//! persisted `0600` operational deployment authority verification, and enforces
//! separate Ed25519 Cold Recovery control-plane authorization.
//!
//! Zero `chrono::Utc::now()` usage; all freshness checks use caller-supplied
//! authoritative UTC epoch seconds.

use crate::{
    mfa::{MfaState, shared::MfaError},
    op_case::{
        identity::{self, OpProviderAssertion, SYNTHETIC_OP_AUDIENCE},
        jit::{
            self, DecideJitInput, OpenCaseInput, RequestJitInput, RevokeJitInput,
            decide_jit_intent_digest, request_jit_intent_digest, revoke_jit_intent_digest,
        },
        model::{
            ApprovalState, JitGrantState, OP_CASE_MAX_TTL_SECS, OP_JIT_MAX_TTL_SECS,
            OpActionBinding, OpCaseScope, OpCaseState, OpCaseStateKind, OpChallengePurpose,
            OpCommand, OpJitAction, OpProofAction, OpProofPhase, OpRole, OpRosterEntry,
            OpTrustHead, STEP_UP_PROOF_TTL_SECS,
        },
        session::{self, OpSessionHandle},
        store as op_store,
    },
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE_NO_PAD},
};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fmt,
    fs::{self, OpenOptions},
    io::Write,
    path::{Component, Path},
};

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

pub const COLD_RECOVERY_TRUST_DOMAIN: &str = "GENEZIS_COLD_RECOVERY_CONTROL_V1";
pub const COLD_RECOVERY_AUTH_DOMAIN: &str = "GENEZIS_COLD_RECOVERY_AUTH_V1";
pub const DEFAULT_OP_ISSUER_ID: &str = "dev23-op-issuer";
pub const DEFAULT_OP_PROVIDER_KEY_ID: &str = "dev23-op-key-1";
pub const DEFAULT_REQUESTER_ROSTER_ID: &str = "op-deploy-requester-1";
pub const DEFAULT_AUTHORIZER_ROSTER_ID: &str = "op-deploy-authorizer-1";
pub const DEFAULT_REQUESTER_SUBJECT: &str = "op-sub-deploy-requester-1";
pub const DEFAULT_AUTHORIZER_SUBJECT: &str = "op-sub-deploy-authorizer-1";
pub const DEFAULT_REQUESTER_FINGERPRINT: &str = "fp-deploy-requester-key-1";
pub const DEFAULT_AUTHORIZER_FINGERPRINT: &str = "fp-deploy-authorizer-key-1";
pub const DEFAULT_COLD_RECOVERY_ISSUER_ID: &str = "cold-recovery-controller";
pub const DEFAULT_COLD_RECOVERY_KEY_ID: &str = "cold-recovery-key-1";

const OP_STORE_SCHEMA: &str = "GENEZIS_OP_AUTHORITY_STORE_V1";
const COLD_RECOVERY_SIGNING_PREFIX: &[u8] = b"GENEZIS_COLD_RECOVERY_AUTH_V1\0";
const MAX_STORE_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_TRUST_OR_AUTH_BYTES: u64 = 65_536;
const MAX_RECOVERY_AUTH_LIFETIME_SECS: i64 = 3600;
const MAX_CLOCK_SKEW_SECS: i64 = 5;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AuthorityPortError {
    StoreUnavailable(&'static str),
    InvalidInput(&'static str),
    Unauthenticated(&'static str),
    Forbidden(&'static str),
    Expired(&'static str),
    Consumed(&'static str),
    Conflict(&'static str),
    TrustInvalid(&'static str),
    SignatureInvalid(&'static str),
    Internal(&'static str),
}

impl AuthorityPortError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::StoreUnavailable(c)
            | Self::InvalidInput(c)
            | Self::Unauthenticated(c)
            | Self::Forbidden(c)
            | Self::Expired(c)
            | Self::Consumed(c)
            | Self::Conflict(c)
            | Self::TrustInvalid(c)
            | Self::SignatureInvalid(c)
            | Self::Internal(c) => c,
        }
    }

    pub fn exit_code(&self) -> u8 {
        match self {
            Self::StoreUnavailable(_) => 69,
            Self::Internal(_) => 70,
            Self::InvalidInput(_)
            | Self::Unauthenticated(_)
            | Self::Forbidden(_)
            | Self::Expired(_)
            | Self::Consumed(_)
            | Self::Conflict(_)
            | Self::TrustInvalid(_)
            | Self::SignatureInvalid(_) => 78,
        }
    }
}

impl fmt::Display for AuthorityPortError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AUTHORITY_PORT_ERROR:{}", self.code())
    }
}

impl std::error::Error for AuthorityPortError {}

fn map_mfa_err(err: MfaError, context: &'static str) -> AuthorityPortError {
    match err {
        MfaError::InvalidInput => AuthorityPortError::InvalidInput(context),
        MfaError::Denied => AuthorityPortError::Forbidden(context),
        MfaError::Expired => AuthorityPortError::Expired(context),
        MfaError::Consumed => AuthorityPortError::Consumed(context),
        MfaError::NotFound => AuthorityPortError::Forbidden(context),
        MfaError::Conflict => AuthorityPortError::Conflict(context),
        MfaError::StorageUnavailable | MfaError::AuthorityUnavailable => {
            AuthorityPortError::StoreUnavailable(context)
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OpOperationalAction {
    ConfigRead,
    ConfigApply,
    ConfigActivate,
    ConfigMigrate,
    ReleaseSwitch,
}

impl OpOperationalAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ConfigRead => "CONFIG_READ",
            Self::ConfigApply => "CONFIG_APPLY",
            Self::ConfigActivate => "CONFIG_ACTIVATE",
            Self::ConfigMigrate => "CONFIG_MIGRATE",
            Self::ReleaseSwitch => "RELEASE_SWITCH",
        }
    }

    pub(crate) fn to_jit_action(self) -> OpJitAction {
        match self {
            Self::ConfigRead => OpJitAction::ConfigRead,
            Self::ConfigApply => OpJitAction::ConfigApply,
            Self::ConfigActivate => OpJitAction::ConfigActivate,
            Self::ConfigMigrate => OpJitAction::ConfigMigrate,
            Self::ReleaseSwitch => OpJitAction::ReleaseSwitch,
        }
    }

    pub(crate) fn to_proof_action(self) -> Option<OpProofAction> {
        match self {
            Self::ConfigRead => None,
            Self::ConfigApply => Some(OpProofAction::OpConfigApply),
            Self::ConfigActivate => Some(OpProofAction::OpConfigActivate),
            Self::ConfigMigrate => Some(OpProofAction::OpConfigMigrate),
            Self::ReleaseSwitch => Some(OpProofAction::OpReleaseSwitch),
        }
    }

    pub(crate) fn to_proof_phase(self) -> Option<OpProofPhase> {
        match self {
            Self::ConfigRead => None,
            Self::ConfigApply => Some(OpProofPhase::ConfigApply),
            Self::ConfigActivate => Some(OpProofPhase::ConfigActivate),
            Self::ConfigMigrate => Some(OpProofPhase::ConfigMigrate),
            Self::ReleaseSwitch => Some(OpProofPhase::ReleaseSwitch),
        }
    }

    fn from_jit_action(action: OpJitAction) -> Option<Self> {
        match action {
            OpJitAction::DiagnosticsRead => None,
            OpJitAction::ConfigRead => Some(Self::ConfigRead),
            OpJitAction::ConfigApply => Some(Self::ConfigApply),
            OpJitAction::ConfigActivate => Some(Self::ConfigActivate),
            OpJitAction::ConfigMigrate => Some(Self::ConfigMigrate),
            OpJitAction::ReleaseSwitch => Some(Self::ReleaseSwitch),
        }
    }
}

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpSessionHandleWire {
    pub session_id: String,
    pub session_secret: String,
}

impl fmt::Debug for OpSessionHandleWire {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OpSessionHandleWire([REDACTED])")
    }
}

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpOperationalCredentials {
    pub op_session_id: String,
    pub op_session_secret: String,
    pub op_case_id: String,
    pub jit_grant_id: String,
    pub approval_id: String,
    pub proof_id: String,
    pub original_request_receipt_id: String,
}

impl fmt::Debug for OpOperationalCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpOperationalCredentials")
            .field("op_session_id", &self.op_session_id)
            .field("op_session_secret", &"[REDACTED]")
            .field("op_case_id", &self.op_case_id)
            .field("jit_grant_id", &self.jit_grant_id)
            .field("approval_id", &self.approval_id)
            .field("proof_id", &self.proof_id)
            .field(
                "original_request_receipt_id",
                &self.original_request_receipt_id,
            )
            .finish()
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SeededOpDeployment {
    pub deployment_id: String,
    pub issuer_id: String,
    pub requester_roster_id: String,
    pub requester_subject: String,
    pub requester_fingerprint: String,
    pub requester_principal_id: String,
    pub authorizer_roster_id: String,
    pub authorizer_subject: String,
    pub authorizer_fingerprint: String,
    pub authorizer_principal_id: String,
}

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct EstablishedOpSession {
    pub session_id: String,
    pub session_secret: String,
    pub principal_id: String,
    pub roster_id: String,
    pub role: String,
}

impl EstablishedOpSession {
    pub fn handle(&self) -> OpSessionHandleWire {
        OpSessionHandleWire {
            session_id: self.session_id.clone(),
            session_secret: self.session_secret.clone(),
        }
    }
}

impl fmt::Debug for EstablishedOpSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EstablishedOpSession")
            .field("session_id", &self.session_id)
            .field("session_secret", &"[REDACTED]")
            .field("principal_id", &self.principal_id)
            .field("roster_id", &self.roster_id)
            .field("role", &self.role)
            .finish()
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ApprovedOpJitBundle {
    pub case_id: String,
    pub grant_id: String,
    pub approval_id: String,
    pub request_receipt_id: String,
    pub decision_receipt_id: String,
    pub requester_principal_id: String,
    pub approver_principal_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VerifiedOpAuthority {
    pub deployment_id: String,
    pub principal_id: String,
    pub approver_principal_id: String,
    pub session_id: String,
    pub case_id: String,
    pub grant_id: String,
    pub approval_id: String,
    pub proof_id: String,
    pub original_request_receipt_id: String,
    pub action: OpOperationalAction,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VerifiedOpSession {
    pub deployment_id: String,
    pub principal_id: String,
    pub session_id: String,
    pub roster_id: String,
    pub allowed_actions: Vec<OpOperationalAction>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColdRecoveryTrustRegistry {
    pub trust_domain: String,
    pub deployment_id: String,
    pub issuer_id: String,
    pub key_id: String,
    pub public_key_b64: String,
}

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignedRecoveryOperationAuth {
    pub domain: String,
    pub operation: String,
    pub deployment_id: String,
    pub case_id: String,
    pub lease_id: String,
    pub target_binding: String,
    pub issued_at_ts: i64,
    pub expires_at_ts: i64,
    pub issuer_id: String,
    pub key_id: String,
    pub signature_b64: String,
}

impl fmt::Debug for SignedRecoveryOperationAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignedRecoveryOperationAuth")
            .field("domain", &self.domain)
            .field("operation", &self.operation)
            .field("deployment_id", &self.deployment_id)
            .field("case_id", &self.case_id)
            .field("lease_id", &self.lease_id)
            .field("target_binding", &self.target_binding)
            .field("issued_at_ts", &self.issued_at_ts)
            .field("expires_at_ts", &self.expires_at_ts)
            .field("issuer_id", &self.issuer_id)
            .field("key_id", &self.key_id)
            .field("signature_b64", &"[REDACTED]")
            .finish()
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VerifiedRecoveryAuth {
    pub operation: String,
    pub deployment_id: String,
    pub case_id: String,
    pub lease_id: String,
    pub target_binding: String,
    pub issuer_id: String,
    pub key_id: String,
    pub issued_at_ts: i64,
    pub expires_at_ts: i64,
}

/// Persisted `0600` operational authority store backing `MfaState.op_case`.
/// Serializes `op_case: OpCaseState` directly (identical across default and
/// `dev07-isolated-harness` builds) and wraps `MfaState` in memory when
/// invoking `op_case::jit` mutations.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OpAuthorityStoreFile {
    schema: String,
    deployment_id: String,
    server_mac_key_hex: String,
    op_case: OpCaseState,
}

#[derive(Serialize)]
struct RecoveryAuthSigningPayload<'a> {
    domain: &'a str,
    operation: &'a str,
    deployment_id: &'a str,
    case_id: &'a str,
    lease_id: &'a str,
    target_binding: &'a str,
    issued_at_ts: i64,
    expires_at_ts: i64,
    issuer_id: &'a str,
    key_id: &'a str,
}

fn check_safe_path(path: &Path) -> Result<(), AuthorityPortError> {
    if path.as_os_str().is_empty() {
        return Err(AuthorityPortError::InvalidInput("EMPTY_PATH"));
    }
    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err(AuthorityPortError::InvalidInput("PATH_TRAVERSAL_REJECTED"));
        }
    }
    Ok(())
}

#[cfg(unix)]
fn set_mode_0700(path: &Path) -> Result<(), AuthorityPortError> {
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
        .map_err(|_| AuthorityPortError::StoreUnavailable("DIR_CHMOD_FAILED"))
}

#[cfg(not(unix))]
fn set_mode_0700(_path: &Path) -> Result<(), AuthorityPortError> {
    Ok(())
}

#[cfg(unix)]
fn set_mode_0600(path: &Path) -> Result<(), AuthorityPortError> {
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|_| AuthorityPortError::StoreUnavailable("FILE_CHMOD_FAILED"))
}

#[cfg(not(unix))]
fn set_mode_0600(_path: &Path) -> Result<(), AuthorityPortError> {
    Ok(())
}

fn read_non_symlink_file(
    path: &Path,
    max_bytes: u64,
    missing_err: AuthorityPortError,
) -> Result<Vec<u8>, AuthorityPortError> {
    check_safe_path(path)?;
    let meta = fs::symlink_metadata(path).map_err(|_| missing_err)?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(AuthorityPortError::StoreUnavailable(
            "FILE_SYMLINK_OR_NOT_REGULAR",
        ));
    }
    if meta.len() > max_bytes {
        return Err(AuthorityPortError::StoreUnavailable("FILE_TOO_LARGE"));
    }
    fs::read(path).map_err(|_| AuthorityPortError::StoreUnavailable("FILE_READ_FAILED"))
}

fn atomic_write_0600(path: &Path, bytes: &[u8]) -> Result<(), AuthorityPortError> {
    check_safe_path(path)?;
    let parent = path
        .parent()
        .ok_or(AuthorityPortError::InvalidInput("PATH_MISSING_PARENT"))?;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or(AuthorityPortError::InvalidInput("PATH_INVALID_FILENAME"))?;

    if let Ok(meta) = fs::symlink_metadata(parent) {
        if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
            return Err(AuthorityPortError::StoreUnavailable(
                "PARENT_DIR_NOT_REGULAR",
            ));
        }
    } else {
        fs::create_dir_all(parent)
            .map_err(|_| AuthorityPortError::StoreUnavailable("PARENT_DIR_CREATE_FAILED"))?;
        let meta = fs::symlink_metadata(parent)
            .map_err(|_| AuthorityPortError::StoreUnavailable("PARENT_DIR_STAT_FAILED"))?;
        if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
            return Err(AuthorityPortError::StoreUnavailable(
                "PARENT_DIR_NOT_REGULAR",
            ));
        }
        set_mode_0700(parent)?;
    }

    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() || !meta.file_type().is_file() {
            return Err(AuthorityPortError::StoreUnavailable(
                "TARGET_SYMLINK_OR_NOT_FILE",
            ));
        }
    }

    let mut rand_bytes = [0u8; 8];
    getrandom::getrandom(&mut rand_bytes)
        .map_err(|_| AuthorityPortError::Internal("RANDOM_UNAVAILABLE"))?;
    let suffix = encode_hex(&rand_bytes);
    let tmp_path = parent.join(format!(".tmp-{file_name}-{suffix}"));

    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    opts.mode(0o600);

    let mut file = opts
        .open(&tmp_path)
        .map_err(|_| AuthorityPortError::StoreUnavailable("TMP_FILE_OPEN_FAILED"))?;

    let write_outcome = (|| -> Result<(), AuthorityPortError> {
        file.write_all(bytes)
            .map_err(|_| AuthorityPortError::StoreUnavailable("TMP_FILE_WRITE_FAILED"))?;
        file.sync_all()
            .map_err(|_| AuthorityPortError::StoreUnavailable("TMP_FILE_SYNC_FAILED"))?;
        Ok(())
    })();
    drop(file);

    if let Err(err) = write_outcome {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = set_mode_0600(&tmp_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if fs::rename(&tmp_path, path).is_err() {
        let _ = fs::remove_file(&tmp_path);
        return Err(AuthorityPortError::StoreUnavailable("ATOMIC_RENAME_FAILED"));
    }

    Ok(())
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

fn decode_hex_32(hex: &str) -> Result<[u8; 32], AuthorityPortError> {
    if hex.len() != 64 {
        return Err(AuthorityPortError::StoreUnavailable(
            "STORE_MAC_KEY_INVALID_LEN",
        ));
    }
    let bytes = hex.as_bytes();
    let mut out = [0u8; 32];
    for i in 0..32 {
        let hi = hex_nibble(bytes[i * 2])?;
        let lo = hex_nibble(bytes[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Result<u8, AuthorityPortError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(AuthorityPortError::StoreUnavailable(
            "STORE_MAC_KEY_INVALID_HEX",
        )),
    }
}

fn decode_b64_fixed<const N: usize>(
    input: &str,
    err: AuthorityPortError,
) -> Result<[u8; N], AuthorityPortError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(err);
    }
    let decoded = STANDARD
        .decode(trimmed)
        .or_else(|_| STANDARD_NO_PAD.decode(trimmed))
        .or_else(|_| URL_SAFE_NO_PAD.decode(trimmed))
        .map_err(|_| err.clone())?;
    decoded.try_into().map_err(|_| err)
}

fn load_op_store(store_path: &Path) -> Result<(OpAuthorityStoreFile, [u8; 32]), AuthorityPortError> {
    let raw = read_non_symlink_file(
        store_path,
        MAX_STORE_FILE_BYTES,
        AuthorityPortError::StoreUnavailable("OP_AUTHORITY_STORE_MISSING"),
    )?;
    let store: OpAuthorityStoreFile = serde_json::from_slice(&raw)
        .map_err(|_| AuthorityPortError::StoreUnavailable("OP_AUTHORITY_STORE_CORRUPT"))?;
    if store.schema != OP_STORE_SCHEMA {
        return Err(AuthorityPortError::StoreUnavailable(
            "OP_AUTHORITY_STORE_SCHEMA_MISMATCH",
        ));
    }
    op_store::validate_id(&store.deployment_id)
        .map_err(|e| map_mfa_err(e, "OP_STORE_DEPLOYMENT_INVALID"))?;
    let mac_key = decode_hex_32(&store.server_mac_key_hex)?;
    Ok((store, mac_key))
}

fn save_op_store(
    store_path: &Path,
    store: &OpAuthorityStoreFile,
) -> Result<(), AuthorityPortError> {
    let bytes = serde_json::to_vec_pretty(store)
        .map_err(|_| AuthorityPortError::Internal("OP_STORE_SERIALIZE_FAILED"))?;
    atomic_write_0600(store_path, &bytes)
}

fn role_label(role: OpRole) -> &'static str {
    match role {
        OpRole::Requester => "REQUESTER",
        OpRole::Authorizer => "AUTHORIZER",
    }
}

fn build_step_up_assertion(
    head: &OpTrustHead,
    provider_subject: &str,
    fingerprint: &str,
    challenge_id: &str,
    nonce: &str,
    now_secs: i64,
) -> Result<OpProviderAssertion, AuthorityPortError> {
    let assertion_id = op_store::fresh_id("step_assert")
        .map_err(|e| map_mfa_err(e, "STEP_UP_ASSERTION_ID_FAILED"))?;
    let expires_at = now_secs
        .checked_add(60)
        .ok_or(AuthorityPortError::InvalidInput("CLOCK_OVERFLOW"))?;
    Ok(OpProviderAssertion {
        assertion_id,
        issuer_id: head.issuer_id.clone(),
        provider_key_id: head.provider_key_id.clone(),
        issuer_epoch: head.issuer_epoch,
        provider_subject: provider_subject.to_owned(),
        credential_fingerprint: fingerprint.to_owned(),
        challenge_id: challenge_id.to_owned(),
        nonce: nonce.to_owned(),
        purpose: OpChallengePurpose::StepUp,
        audience: SYNTHETIC_OP_AUDIENCE.to_owned(),
        deployment_id: head.deployment_id.clone(),
        uv: true,
        auth_time: now_secs,
        issued_at: now_secs,
        expires_at,
    })
}

fn resolve_actor_subject_and_fingerprint(
    state: &OpCaseState,
    principal_id: &str,
    factor_id: &str,
) -> Result<(OpTrustHead, String, String), AuthorityPortError> {
    let head = state
        .trust_head
        .clone()
        .ok_or(AuthorityPortError::StoreUnavailable("OP_TRUST_HEAD_MISSING"))?;
    let principal = state
        .principals
        .get(principal_id)
        .ok_or(AuthorityPortError::Forbidden("OP_PRINCIPAL_NOT_FOUND"))?;
    let factor = state
        .factors
        .get(factor_id)
        .ok_or(AuthorityPortError::Forbidden("OP_FACTOR_NOT_FOUND"))?;
    if !principal.active || !factor.active || factor.principal_id != principal.id {
        return Err(AuthorityPortError::Forbidden("OP_PRINCIPAL_OR_FACTOR_INACTIVE"));
    }
    Ok((
        head,
        principal.provider_subject.clone(),
        factor.credential_fingerprint.clone(),
    ))
}

/// Seeds a persisted `0600` DEV-21 OP trust head, independent `Requester` & `Authorizer`
/// roster entries, and active principals/factors for deployment operational actions.
pub fn seed_synthetic_deployment_op_trust(
    store_path: &Path,
    deployment_id: &str,
    now_secs: i64,
) -> Result<SeededOpDeployment, AuthorityPortError> {
    op_store::validate_id(deployment_id)
        .map_err(|e| map_mfa_err(e, "DEPLOYMENT_ID_INVALID"))?;

    let server_mac_key_hex = op_store::fresh_secret_hex()
        .map_err(|e| map_mfa_err(e, "SERVER_MAC_KEY_GEN_FAILED"))?;
    let mut op_case = OpCaseState::default();

    let all_deploy_actions = vec![
        OpJitAction::ConfigRead,
        OpJitAction::ConfigApply,
        OpJitAction::ConfigActivate,
        OpJitAction::ConfigMigrate,
        OpJitAction::ReleaseSwitch,
    ];

    let head = OpTrustHead {
        version: 1,
        auth_generation: 1,
        issuer_id: DEFAULT_OP_ISSUER_ID.to_owned(),
        issuer_epoch: 1,
        provider_key_id: DEFAULT_OP_PROVIDER_KEY_ID.to_owned(),
        deployment_id: deployment_id.to_owned(),
    };

    let requester_roster = OpRosterEntry {
        roster_id: DEFAULT_REQUESTER_ROSTER_ID.to_owned(),
        issuer_id: head.issuer_id.clone(),
        provider_subject: DEFAULT_REQUESTER_SUBJECT.to_owned(),
        allowed_fingerprints: vec![DEFAULT_REQUESTER_FINGERPRINT.to_owned()],
        identity_epoch: 1,
        role_epoch: 1,
        role: OpRole::Requester,
        allowed_actions: all_deploy_actions.clone(),
        tenant_scopes: Vec::new(),
        resource_scopes: Vec::new(),
        enabled: true,
    };

    let authorizer_roster = OpRosterEntry {
        roster_id: DEFAULT_AUTHORIZER_ROSTER_ID.to_owned(),
        issuer_id: head.issuer_id.clone(),
        provider_subject: DEFAULT_AUTHORIZER_SUBJECT.to_owned(),
        allowed_fingerprints: vec![DEFAULT_AUTHORIZER_FINGERPRINT.to_owned()],
        identity_epoch: 1,
        role_epoch: 1,
        role: OpRole::Authorizer,
        allowed_actions: all_deploy_actions,
        tenant_scopes: Vec::new(),
        resource_scopes: Vec::new(),
        enabled: true,
    };

    identity::seed_synthetic_trust(
        &mut op_case,
        head.clone(),
        vec![requester_roster.clone(), authorizer_roster.clone()],
    )
    .map_err(|e| map_mfa_err(e, "SEED_OP_TRUST_FAILED"))?;

    let seed_expires = now_secs
        .checked_add(60)
        .ok_or(AuthorityPortError::InvalidInput("CLOCK_OVERFLOW"))?;
    let req_seed_assertion = OpProviderAssertion {
        assertion_id: op_store::fresh_id("seed_req")
            .map_err(|e| map_mfa_err(e, "SEED_ASSERTION_ID_FAILED"))?,
        issuer_id: head.issuer_id.clone(),
        provider_key_id: head.provider_key_id.clone(),
        issuer_epoch: head.issuer_epoch,
        provider_subject: requester_roster.provider_subject.clone(),
        credential_fingerprint: DEFAULT_REQUESTER_FINGERPRINT.to_owned(),
        challenge_id: "seed-chal-req".to_owned(),
        nonce: "seed-nonce-req".to_owned(),
        purpose: OpChallengePurpose::Login,
        audience: SYNTHETIC_OP_AUDIENCE.to_owned(),
        deployment_id: head.deployment_id.clone(),
        uv: true,
        auth_time: now_secs,
        issued_at: now_secs,
        expires_at: seed_expires,
    };
    let (requester_principal_id, _req_factor_id) = identity::import_or_validate_principal_and_factor(
        &mut op_case,
        &head,
        &requester_roster,
        &req_seed_assertion,
        now_secs,
    )
    .map_err(|e| map_mfa_err(e, "IMPORT_REQUESTER_FAILED"))?;

    let auth_seed_assertion = OpProviderAssertion {
        assertion_id: op_store::fresh_id("seed_auth")
            .map_err(|e| map_mfa_err(e, "SEED_ASSERTION_ID_FAILED"))?,
        issuer_id: head.issuer_id.clone(),
        provider_key_id: head.provider_key_id.clone(),
        issuer_epoch: head.issuer_epoch,
        provider_subject: authorizer_roster.provider_subject.clone(),
        credential_fingerprint: DEFAULT_AUTHORIZER_FINGERPRINT.to_owned(),
        challenge_id: "seed-chal-auth".to_owned(),
        nonce: "seed-nonce-auth".to_owned(),
        purpose: OpChallengePurpose::Login,
        audience: SYNTHETIC_OP_AUDIENCE.to_owned(),
        deployment_id: head.deployment_id.clone(),
        uv: true,
        auth_time: now_secs,
        issued_at: now_secs,
        expires_at: seed_expires,
    };
    let (authorizer_principal_id, _auth_factor_id) =
        identity::import_or_validate_principal_and_factor(
            &mut op_case,
            &head,
            &authorizer_roster,
            &auth_seed_assertion,
            now_secs,
        )
        .map_err(|e| map_mfa_err(e, "IMPORT_AUTHORIZER_FAILED"))?;

    let store_file = OpAuthorityStoreFile {
        schema: OP_STORE_SCHEMA.to_owned(),
        deployment_id: deployment_id.to_owned(),
        server_mac_key_hex,
        op_case,
    };
    save_op_store(store_path, &store_file)?;

    Ok(SeededOpDeployment {
        deployment_id: deployment_id.to_owned(),
        issuer_id: head.issuer_id,
        requester_roster_id: requester_roster.roster_id,
        requester_subject: requester_roster.provider_subject,
        requester_fingerprint: DEFAULT_REQUESTER_FINGERPRINT.to_owned(),
        requester_principal_id,
        authorizer_roster_id: authorizer_roster.roster_id,
        authorizer_subject: authorizer_roster.provider_subject,
        authorizer_fingerprint: DEFAULT_AUTHORIZER_FINGERPRINT.to_owned(),
        authorizer_principal_id,
    })
}

/// Establishes a genuine HMAC-protected DEV-21 `OpSession` via `begin_login` +
/// `verify_provider_assertion` + `establish_session`.
pub fn establish_op_session(
    store_path: &Path,
    roster_id: &str,
    provider_subject: &str,
    fingerprint: &str,
    assertion_id: &str,
    now_secs: i64,
) -> Result<EstablishedOpSession, AuthorityPortError> {
    let (mut store, mac_key) = load_op_store(store_path)?;
    // Offline FT initial trust does not authorize synthetic provider login.
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if store.op_case.trust_head.as_ref().is_some_and(|h| h.issuer_id == "ft-initial-issuer") {
        return Err(AuthorityPortError::InvalidInput("FT_OP_REAL_PROVIDER_REQUIRED"));
    }
    let (init_handle, nonce) = session::begin_login(&mut store.op_case, &mac_key, roster_id, now_secs)
        .map_err(|e| map_mfa_err(e, "OP_LOGIN_BEGIN_FAILED"))?;

    let head = store
        .op_case
        .trust_head
        .clone()
        .ok_or(AuthorityPortError::StoreUnavailable("OP_TRUST_HEAD_MISSING"))?;
    let expires_at = now_secs
        .checked_add(60)
        .ok_or(AuthorityPortError::InvalidInput("CLOCK_OVERFLOW"))?;

    let assertion = OpProviderAssertion {
        assertion_id: assertion_id.to_owned(),
        issuer_id: head.issuer_id,
        provider_key_id: head.provider_key_id,
        issuer_epoch: head.issuer_epoch,
        provider_subject: provider_subject.to_owned(),
        credential_fingerprint: fingerprint.to_owned(),
        challenge_id: init_handle.challenge_id.clone(),
        nonce,
        purpose: OpChallengePurpose::Login,
        audience: SYNTHETIC_OP_AUDIENCE.to_owned(),
        deployment_id: head.deployment_id,
        uv: true,
        auth_time: now_secs,
        issued_at: now_secs,
        expires_at,
    };

    let (session_handle, principal) = session::establish_session(
        &mut store.op_case,
        &mac_key,
        &init_handle,
        &assertion,
        now_secs,
    )
    .map_err(|e| map_mfa_err(e, "OP_SESSION_ESTABLISH_FAILED"))?;

    save_op_store(store_path, &store)?;

    Ok(EstablishedOpSession {
        session_id: session_handle.session_id,
        session_secret: session_handle.secret,
        principal_id: principal.id,
        roster_id: principal.roster_id,
        role: role_label(principal.role).to_owned(),
    })
}

/// Opens a deployment-scoped `OpCase`, requests a `JitGrant` with requester step-up proof,
/// and approves it with an independent authorizer step-up proof through genuine DEV-21 `op_case::jit`.
#[allow(clippy::too_many_arguments)]
pub fn open_and_approve_deployment_jit(
    store_path: &Path,
    requester_session: &OpSessionHandleWire,
    authorizer_session: &OpSessionHandleWire,
    actions: &[OpOperationalAction],
    reason_code: &str,
    duration_secs: i64,
    now_secs: i64,
) -> Result<ApprovedOpJitBundle, AuthorityPortError> {
    if actions.is_empty() || !(1..=OP_JIT_MAX_TTL_SECS).contains(&duration_secs) {
        return Err(AuthorityPortError::InvalidInput(
            "INVALID_JIT_ACTIONS_OR_DURATION",
        ));
    }

    let (mut store, mac_key) = load_op_store(store_path)?;
    let deployment_id = store.deployment_id.clone();

    let mut mfa = MfaState {
        op_case: store.op_case,
        ..MfaState::default()
    };

    let req_wire = OpSessionHandle {
        session_id: requester_session.session_id.clone(),
        secret: requester_session.session_secret.clone(),
    };
    let auth_wire = OpSessionHandle {
        session_id: authorizer_session.session_id.clone(),
        secret: authorizer_session.session_secret.clone(),
    };

    let req_ctx =
        session::authenticate_deployment_session(&mut mfa.op_case, &mac_key, &req_wire, now_secs)
            .map_err(|e| match e {
                MfaError::Expired => AuthorityPortError::Expired("REQUESTER_SESSION_EXPIRED"),
                _ => AuthorityPortError::Unauthenticated("REQUESTER_SESSION_INVALID"),
            })?;
    let auth_ctx =
        session::authenticate_deployment_session(&mut mfa.op_case, &mac_key, &auth_wire, now_secs)
            .map_err(|e| match e {
                MfaError::Expired => AuthorityPortError::Expired("AUTHORIZER_SESSION_EXPIRED"),
                _ => AuthorityPortError::Unauthenticated("AUTHORIZER_SESSION_INVALID"),
            })?;

    let jit_actions: Vec<OpJitAction> = actions.iter().map(|a| a.to_jit_action()).collect();
    let case_duration = duration_secs.clamp(1, OP_CASE_MAX_TTL_SECS);
    let open_idem =
        op_store::fresh_id("idem_open").map_err(|e| map_mfa_err(e, "IDEM_KEY_FAILED"))?;
    let op_case_rec = jit::open_case(
        &mut mfa,
        &req_ctx,
        OpenCaseInput {
            scope: OpCaseScope::Deployment { deployment_id },
            reason_code: reason_code.to_owned(),
            requested_actions: jit_actions,
            duration_seconds: case_duration,
            idempotency_key: open_idem,
        },
        now_secs,
    )
    .map_err(|e| map_mfa_err(e, "OP_CASE_OPEN_FAILED"))?;

    // Requester step-up for OpJitRequest.
    let req_digest = request_jit_intent_digest(&op_case_rec.id, duration_secs)
        .map_err(|e| map_mfa_err(e, "JIT_REQUEST_DIGEST_FAILED"))?;
    let (req_step_init, req_step_nonce) = session::begin_step_up(
        &mut mfa.op_case,
        &mac_key,
        &req_ctx,
        OpActionBinding {
            action: OpProofAction::OpJitRequest,
            phase: OpProofPhase::JitRequest,
            case_id: op_case_rec.id.clone(),
            target_id: op_case_rec.id.clone(),
            expected_version: op_case_rec.version,
            intent_digest: req_digest,
        },
        now_secs,
    )
    .map_err(|e| map_mfa_err(e, "REQUESTER_STEP_UP_BEGIN_FAILED"))?;
    let (head, req_subject, req_fp) = resolve_actor_subject_and_fingerprint(
        &mfa.op_case,
        req_ctx.principal_id(),
        req_ctx.factor_id(),
    )?;
    let req_step_assertion = build_step_up_assertion(
        &head,
        &req_subject,
        &req_fp,
        &req_step_init.challenge_id,
        &req_step_nonce,
        now_secs,
    )?;
    let req_proof = session::establish_proof(
        &mut mfa.op_case,
        &mac_key,
        &req_ctx,
        &req_step_init,
        &req_step_assertion,
        now_secs,
    )
    .map_err(|e| map_mfa_err(e, "REQUESTER_PROOF_ESTABLISH_FAILED"))?;

    let req_idem = op_store::fresh_id("idem_req").map_err(|e| map_mfa_err(e, "IDEM_KEY_FAILED"))?;
    let (pending_grant, _pending_approval, req_receipt) = jit::request_jit(
        &mut mfa,
        &req_ctx,
        RequestJitInput {
            case_id: op_case_rec.id.clone(),
            requested_duration_seconds: duration_secs,
            proof_id: req_proof.id,
            idempotency_key: req_idem,
        },
        now_secs,
    )
    .map_err(|e| map_mfa_err(e, "OP_JIT_REQUEST_FAILED"))?;

    // Authorizer independent step-up for OpJitDecide.
    let dec_digest = decide_jit_intent_digest(&pending_grant.id, true, pending_grant.version)
        .map_err(|e| map_mfa_err(e, "JIT_DECIDE_DIGEST_FAILED"))?;
    let (dec_step_init, dec_step_nonce) = session::begin_step_up(
        &mut mfa.op_case,
        &mac_key,
        &auth_ctx,
        OpActionBinding {
            action: OpProofAction::OpJitDecide,
            phase: OpProofPhase::JitDecide,
            case_id: op_case_rec.id.clone(),
            target_id: pending_grant.id.clone(),
            expected_version: pending_grant.version,
            intent_digest: dec_digest,
        },
        now_secs,
    )
    .map_err(|e| map_mfa_err(e, "AUTHORIZER_STEP_UP_BEGIN_FAILED"))?;
    let (head2, auth_subject, auth_fp) = resolve_actor_subject_and_fingerprint(
        &mfa.op_case,
        auth_ctx.principal_id(),
        auth_ctx.factor_id(),
    )?;
    let dec_step_assertion = build_step_up_assertion(
        &head2,
        &auth_subject,
        &auth_fp,
        &dec_step_init.challenge_id,
        &dec_step_nonce,
        now_secs,
    )?;
    let dec_proof = session::establish_proof(
        &mut mfa.op_case,
        &mac_key,
        &auth_ctx,
        &dec_step_init,
        &dec_step_assertion,
        now_secs,
    )
    .map_err(|e| map_mfa_err(e, "AUTHORIZER_PROOF_ESTABLISH_FAILED"))?;

    let dec_idem = op_store::fresh_id("idem_dec").map_err(|e| map_mfa_err(e, "IDEM_KEY_FAILED"))?;
    let (active_grant, approved_rec, dec_receipt) = jit::decide_jit(
        &mut mfa,
        &auth_ctx,
        DecideJitInput {
            grant_id: pending_grant.id,
            approve: true,
            expected_version: pending_grant.version,
            proof_id: dec_proof.id,
            idempotency_key: dec_idem,
        },
        now_secs,
    )
    .map_err(|e| map_mfa_err(e, "OP_JIT_DECIDE_FAILED"))?;

    store.op_case = mfa.op_case;
    save_op_store(store_path, &store)?;

    Ok(ApprovedOpJitBundle {
        case_id: op_case_rec.id,
        grant_id: active_grant.id,
        approval_id: approved_rec.id,
        request_receipt_id: req_receipt.id,
        decision_receipt_id: dec_receipt.id,
        requester_principal_id: req_ctx.principal_id().to_owned(),
        approver_principal_id: auth_ctx.principal_id().to_owned(),
    })
}

/// Issues a fresh single-use step-up `OpProof` bound to exact `(action, phase, case_id, target_id, expected_version, intent_digest)`.
#[allow(clippy::too_many_arguments)]
pub fn issue_operational_proof(
    store_path: &Path,
    requester_session: &OpSessionHandleWire,
    action: OpOperationalAction,
    case_id: &str,
    target_id: &str,
    expected_version: u64,
    intent_digest: &str,
    now_secs: i64,
) -> Result<String, AuthorityPortError> {
    let proof_action = action
        .to_proof_action()
        .ok_or(AuthorityPortError::InvalidInput(
            "ACTION_DOES_NOT_SUPPORT_MUTATION_PROOF",
        ))?;
    let proof_phase = action
        .to_proof_phase()
        .ok_or(AuthorityPortError::InvalidInput(
            "ACTION_DOES_NOT_SUPPORT_MUTATION_PROOF",
        ))?;

    let (mut store, mac_key) = load_op_store(store_path)?;
    let wire = OpSessionHandle {
        session_id: requester_session.session_id.clone(),
        secret: requester_session.session_secret.clone(),
    };
    let ctx =
        session::authenticate_deployment_session(&mut store.op_case, &mac_key, &wire, now_secs)
            .map_err(|e| match e {
                MfaError::Expired => AuthorityPortError::Expired("OP_SESSION_EXPIRED"),
                _ => AuthorityPortError::Unauthenticated("OP_SESSION_INVALID"),
            })?;

    let (init_handle, nonce) = session::begin_step_up(
        &mut store.op_case,
        &mac_key,
        &ctx,
        OpActionBinding {
            action: proof_action,
            phase: proof_phase,
            case_id: case_id.to_owned(),
            target_id: target_id.to_owned(),
            expected_version,
            intent_digest: intent_digest.to_owned(),
        },
        now_secs,
    )
    .map_err(|e| map_mfa_err(e, "OP_STEP_UP_BEGIN_FAILED"))?;

    let (head, subject, fp) =
        resolve_actor_subject_and_fingerprint(&store.op_case, ctx.principal_id(), ctx.factor_id())?;
    let assertion = build_step_up_assertion(
        &head,
        &subject,
        &fp,
        &init_handle.challenge_id,
        &nonce,
        now_secs,
    )?;

    let proof = session::establish_proof(
        &mut store.op_case,
        &mac_key,
        &ctx,
        &init_handle,
        &assertion,
        now_secs,
    )
    .map_err(|e| map_mfa_err(e, "OP_PROOF_ESTABLISH_FAILED"))?;

    save_op_store(store_path, &store)?;
    Ok(proof.id)
}

/// Revokes or closes an existing `JitGrant` via genuine `op_case::jit::revoke_jit`.
pub fn revoke_op_grant(
    store_path: &Path,
    actor_session: &OpSessionHandleWire,
    grant_id: &str,
    now_secs: i64,
) -> Result<(), AuthorityPortError> {
    let (mut store, mac_key) = load_op_store(store_path)?;
    let mut mfa = MfaState {
        op_case: store.op_case,
        ..MfaState::default()
    };
    let wire = OpSessionHandle {
        session_id: actor_session.session_id.clone(),
        secret: actor_session.session_secret.clone(),
    };
    let ctx = session::authenticate_deployment_session(&mut mfa.op_case, &mac_key, &wire, now_secs)
        .map_err(|e| match e {
            MfaError::Expired => AuthorityPortError::Expired("OP_SESSION_EXPIRED"),
            _ => AuthorityPortError::Unauthenticated("OP_SESSION_INVALID"),
        })?;

    let grant = mfa
        .op_case
        .grants
        .get(grant_id)
        .cloned()
        .ok_or(AuthorityPortError::Forbidden("OP_JIT_GRANT_NOT_FOUND"))?;

    let proof_id = if ctx.principal_id() == grant.operator_principal_id {
        None
    } else {
        let rev_digest = revoke_jit_intent_digest(&grant.id, grant.version)
            .map_err(|e| map_mfa_err(e, "JIT_REVOKE_DIGEST_FAILED"))?;
        let (init, nonce) = session::begin_step_up(
            &mut mfa.op_case,
            &mac_key,
            &ctx,
            OpActionBinding {
                action: OpProofAction::OpJitRevoke,
                phase: OpProofPhase::JitRevoke,
                case_id: grant.case_id.clone(),
                target_id: grant.id.clone(),
                expected_version: grant.version,
                intent_digest: rev_digest,
            },
            now_secs,
        )
        .map_err(|e| map_mfa_err(e, "JIT_REVOKE_STEP_UP_FAILED"))?;
        let (head, subject, fp) = resolve_actor_subject_and_fingerprint(
            &mfa.op_case,
            ctx.principal_id(),
            ctx.factor_id(),
        )?;
        let assertion = build_step_up_assertion(
            &head,
            &subject,
            &fp,
            &init.challenge_id,
            &nonce,
            now_secs,
        )?;
        let proof = session::establish_proof(
            &mut mfa.op_case,
            &mac_key,
            &ctx,
            &init,
            &assertion,
            now_secs,
        )
        .map_err(|e| map_mfa_err(e, "JIT_REVOKE_PROOF_FAILED"))?;
        Some(proof.id)
    };

    let idem = op_store::fresh_id("idem_rev").map_err(|e| map_mfa_err(e, "IDEM_KEY_FAILED"))?;
    let _ = jit::revoke_jit(
        &mut mfa,
        &ctx,
        RevokeJitInput {
            grant_id: grant.id,
            expected_version: grant.version,
            proof_id,
            idempotency_key: idem,
        },
        now_secs,
    )
    .map_err(|e| map_mfa_err(e, "OP_JIT_REVOKE_FAILED"))?;

    store.op_case = mfa.op_case;
    save_op_store(store_path, &store)
}

/// Immediately revokes an `OpSession` and cascades revocation to its challenges,
/// step-up proofs, active/pending JIT grants, and linked approvals.
pub fn revoke_op_session(
    store_path: &Path,
    session_id: &str,
    now_secs: i64,
) -> Result<(), AuthorityPortError> {
    op_store::validate_id(session_id)
        .map_err(|e| map_mfa_err(e, "OP_SESSION_ID_INVALID"))?;
    let (mut store, _mac_key) = load_op_store(store_path)?;

    let actor_principal_id = {
        let sess = store
            .op_case
            .sessions
            .get_mut(session_id)
            .ok_or(AuthorityPortError::Unauthenticated("OP_SESSION_NOT_FOUND"))?;
        sess.revoked = true;
        sess.principal_id.clone()
    };

    for challenge in store.op_case.challenges.values_mut() {
        if challenge.session_id.as_deref() == Some(session_id) && !challenge.consumed {
            challenge.consumed = true;
        }
    }
    for proof in store.op_case.proofs.values_mut() {
        if proof.session_id == session_id && !proof.consumed {
            proof.consumed = true;
        }
    }

    let mut revoked_grants: Vec<(String, String, u64)> = Vec::new();
    let mut revoked_grant_ids: BTreeSet<String> = BTreeSet::new();
    for grant in store.op_case.grants.values_mut() {
        if grant.requester_session_id == session_id
            && matches!(grant.state, JitGrantState::Pending | JitGrantState::Active)
        {
            grant.state = JitGrantState::Revoked;
            grant.version = op_store::next_version(grant.version)
                .map_err(|e| map_mfa_err(e, "GRANT_VERSION_OVERFLOW"))?;
            grant.terminated_at = Some(now_secs);
            revoked_grant_ids.insert(grant.id.clone());
            revoked_grants.push((grant.case_id.clone(), grant.id.clone(), grant.version));
        }
    }

    for approval in store.op_case.approvals.values_mut() {
        let tied = approval.approver_session_id.as_deref() == Some(session_id)
            || revoked_grant_ids.contains(&approval.grant_id);
        if tied
            && matches!(
                approval.state,
                ApprovalState::Pending | ApprovalState::Approved
            )
        {
            approval.state = ApprovalState::Revoked;
        }
    }

    for (case_id, grant_id, version) in revoked_grants {
        op_store::record_history(
            &mut store.op_case,
            &case_id,
            Some(&grant_id),
            &actor_principal_id,
            OpCommand::OpSessionRevoke,
            "SESSION_REVOKED",
            version,
            now_secs,
        )
        .map_err(|e| map_mfa_err(e, "OP_HISTORY_RECORD_FAILED"))?;
    }

    let _ = op_store::record_audit(
        &mut store.op_case,
        OpCommand::OpSessionRevoke,
        &actor_principal_id,
        session_id,
        None,
        None,
        "REVOKED",
        now_secs,
    )
    .map_err(|e| map_mfa_err(e, "OP_AUDIT_RECORD_FAILED"))?;

    save_op_store(store_path, &store)
}

/// Canonical server verifier for operational DEV-23 mutations and reads.
/// Re-validates the complete DEV-21 chain (`OpSession` -> `OpCase` -> `JitGrant` ->
/// independent `OpApproval` -> `OpMutationReceipt` -> single-use `OpProof`) against
/// `OpAuthorityStore` and atomically consumes `OpProof` when `consume_proof == true`.
#[allow(clippy::too_many_arguments)]
pub fn verify_and_consume_op_operation(
    store_path: &Path,
    action: OpOperationalAction,
    creds: &OpOperationalCredentials,
    expected_deployment_id: Option<&str>,
    expected_target_id: &str,
    expected_version: u64,
    expected_intent_digest: &str,
    authoritative_now_secs: i64,
    consume_proof: bool,
) -> Result<VerifiedOpAuthority, AuthorityPortError> {
    let (mut store, mac_key) = load_op_store(store_path)?;

    let wire = OpSessionHandle {
        session_id: creds.op_session_id.clone(),
        secret: creds.op_session_secret.clone(),
    };
    let ctx = session::authenticate_deployment_session(
        &mut store.op_case,
        &mac_key,
        &wire,
        authoritative_now_secs,
    )
    .map_err(|e| match e {
        MfaError::Expired => AuthorityPortError::Expired("OP_SESSION_EXPIRED"),
        _ => AuthorityPortError::Unauthenticated("OP_SESSION_INVALID"),
    })?;

    let head = store
        .op_case
        .trust_head
        .clone()
        .ok_or(AuthorityPortError::StoreUnavailable("OP_TRUST_HEAD_MISSING"))?;
    if let Some(expected_dep) = expected_deployment_id {
        if head.deployment_id != expected_dep || store.deployment_id != expected_dep {
            return Err(AuthorityPortError::Forbidden("OP_DEPLOYMENT_MISMATCH"));
        }
    }

    let required_jit_action = action.to_jit_action();

    // Verify OpCase.
    let case = store
        .op_case
        .cases
        .get(&creds.op_case_id)
        .cloned()
        .ok_or(AuthorityPortError::Forbidden("OP_CASE_NOT_FOUND"))?;
    if case.state == OpCaseStateKind::Expired || authoritative_now_secs >= case.expires_at {
        return Err(AuthorityPortError::Expired("OP_CASE_EXPIRED"));
    }
    if case.state != OpCaseStateKind::Open || case.operator_principal_id != ctx.principal_id() {
        return Err(AuthorityPortError::Forbidden("OP_CASE_INVALID_STATE_OR_OWNER"));
    }
    let case_deployment_id = match &case.scope {
        OpCaseScope::Deployment { deployment_id } => deployment_id.as_str(),
        OpCaseScope::TenantCase { .. } => {
            return Err(AuthorityPortError::Forbidden(
                "TENANT_CASE_CANNOT_AUTHORIZE_DEPLOYMENT_OP",
            ));
        }
    };
    if case_deployment_id != head.deployment_id
        || !case.requested_actions.contains(&required_jit_action)
    {
        return Err(AuthorityPortError::Forbidden("OP_CASE_SCOPE_OR_ACTION_DENIED"));
    }

    // Verify JitGrant.
    let grant = store
        .op_case
        .grants
        .get(&creds.jit_grant_id)
        .cloned()
        .ok_or(AuthorityPortError::Forbidden("OP_JIT_GRANT_NOT_FOUND"))?;
    if grant.case_id != case.id
        || grant.operator_principal_id != ctx.principal_id()
        || grant.requester_session_id != ctx.session_id()
        || grant.approval_id != creds.approval_id
        || grant.scope != case.scope
        || !grant.actions.contains(&required_jit_action)
    {
        return Err(AuthorityPortError::Forbidden("OP_JIT_GRANT_MISMATCH"));
    }
    if grant.state == JitGrantState::Expired {
        return Err(AuthorityPortError::Expired("OP_JIT_GRANT_EXPIRED"));
    }
    if grant.state != JitGrantState::Active {
        return Err(AuthorityPortError::Forbidden("OP_JIT_GRANT_NOT_ACTIVE"));
    }
    let grant_exp = grant
        .expires_at
        .ok_or(AuthorityPortError::Forbidden("OP_JIT_GRANT_MISSING_EXPIRY"))?;
    if authoritative_now_secs >= grant_exp {
        return Err(AuthorityPortError::Expired("OP_JIT_GRANT_EXPIRED"));
    }

    // Verify OpApproval & independent authorizer separation.
    let approval = store
        .op_case
        .approvals
        .get(&creds.approval_id)
        .cloned()
        .ok_or(AuthorityPortError::Forbidden("OP_APPROVAL_NOT_FOUND"))?;
    if approval.grant_id != grant.id
        || approval.case_id != case.id
        || approval.state != ApprovalState::Approved
    {
        return Err(AuthorityPortError::Forbidden("OP_APPROVAL_INVALID_OR_REVOKED"));
    }
    identity::assert_distinct_independent_principals(
        &store.op_case,
        ctx.principal_id(),
        &approval.approver_principal_id,
    )
    .map_err(|e| map_mfa_err(e, "OP_INDEPENDENT_APPROVER_CHECK_FAILED"))?;

    let approver_principal = store
        .op_case
        .principals
        .get(&approval.approver_principal_id)
        .ok_or(AuthorityPortError::Forbidden("OP_APPROVER_PRINCIPAL_MISSING"))?;
    let (_approver_head, approver_roster) =
        identity::verify_current_roster_entry(&store.op_case, &approver_principal.roster_id)
            .map_err(|e| map_mfa_err(e, "OP_APPROVER_ROSTER_INVALID"))?;
    if !approver_principal.active
        || approver_principal.role != OpRole::Authorizer
        || approver_roster.role != OpRole::Authorizer
        || !approver_roster.allowed_actions.contains(&required_jit_action)
    {
        return Err(AuthorityPortError::Forbidden("OP_APPROVER_INACTIVE_OR_UNSCOPED"));
    }
    if let Some(app_sess_id) = &approval.approver_session_id {
        if let Some(app_sess) = store.op_case.sessions.get(app_sess_id) {
            if app_sess.revoked {
                return Err(AuthorityPortError::Forbidden("OP_APPROVER_SESSION_REVOKED"));
            }
        }
    }

    // Verify original_request_receipt_id exists in persisted receipts and belongs to this grant.
    if creds.original_request_receipt_id.is_empty()
        || !store
            .op_case
            .receipts
            .contains_key(&creds.original_request_receipt_id)
    {
        return Err(AuthorityPortError::Forbidden("OP_RECEIPT_NOT_FOUND"));
    }
    let receipt_matches_grant = creds.original_request_receipt_id == grant.request_receipt_id
        || grant
            .decision_receipt_id
            .as_deref()
            .is_some_and(|d| d == creds.original_request_receipt_id);
    if !receipt_matches_grant {
        return Err(AuthorityPortError::Forbidden("OP_RECEIPT_GRANT_MISMATCH"));
    }

    // Verify single-use step-up proof for mutating actions (and reject consume_proof on ConfigRead).
    let needs_proof = match (action.to_proof_action(), action.to_proof_phase()) {
        (Some(expected_pa), Some(expected_pp)) => Some((expected_pa, expected_pp)),
        _ => {
            if consume_proof {
                return Err(AuthorityPortError::InvalidInput(
                    "CONFIG_READ_CANNOT_CONSUME_PROOF",
                ));
            }
            None
        }
    };

    if let Some((expected_pa, expected_pp)) = needs_proof {
        op_store::validate_id(&creds.proof_id)
            .map_err(|_| AuthorityPortError::Forbidden("OP_PROOF_ID_INVALID"))?;
        let proof = store
            .op_case
            .proofs
            .get(&creds.proof_id)
            .cloned()
            .ok_or(AuthorityPortError::Forbidden("OP_PROOF_NOT_FOUND"))?;
        if proof.consumed || proof.mutation_receipt_id.is_some() {
            return Err(AuthorityPortError::Consumed("OP_PROOF_ALREADY_CONSUMED"));
        }
        if authoritative_now_secs >= proof.expires_at
            || authoritative_now_secs.saturating_sub(proof.issued_at) > STEP_UP_PROOF_TTL_SECS
            || proof.issued_at > authoritative_now_secs.saturating_add(MAX_CLOCK_SKEW_SECS)
        {
            return Err(AuthorityPortError::Expired("OP_PROOF_EXPIRED"));
        }
        if proof.session_id != ctx.session_id()
            || proof.principal_id != ctx.principal_id()
            || proof.provider_key_id != head.provider_key_id
            || proof.issuer_epoch != head.issuer_epoch
            || proof.identity_epoch != ctx.identity_epoch()
            || proof.role_epoch != ctx.role_epoch()
            || proof.auth_generation != head.auth_generation
        {
            return Err(AuthorityPortError::Forbidden("OP_PROOF_CONTEXT_MISMATCH"));
        }

        let factor = store
            .op_case
            .factors
            .get(&proof.factor_id)
            .ok_or(AuthorityPortError::Forbidden("OP_PROOF_FACTOR_MISSING"))?;
        let (_req_head, req_roster) =
            identity::verify_current_roster_entry(&store.op_case, ctx.roster_id())
                .map_err(|e| map_mfa_err(e, "OP_REQUESTER_ROSTER_INVALID"))?;
        if !factor.active
            || factor.principal_id != ctx.principal_id()
            || !req_roster
                .allowed_fingerprints
                .contains(&factor.credential_fingerprint)
        {
            return Err(AuthorityPortError::Forbidden("OP_PROOF_FACTOR_INACTIVE"));
        }

        let binding = &proof.action_binding;
        if binding.action != expected_pa
            || binding.phase != expected_pp
            || binding.case_id != case.id
            || binding.target_id != expected_target_id
            || binding.expected_version != expected_version
            || !op_store::constant_time_eq_hex(&binding.intent_digest, expected_intent_digest)
        {
            return Err(AuthorityPortError::Forbidden("OP_PROOF_BINDING_MISMATCH"));
        }

        if consume_proof {
            let exec_ref = op_store::fresh_id("op_exec")
                .map_err(|e| map_mfa_err(e, "OP_EXEC_RECEIPT_ID_FAILED"))?;
            let stored_proof = store
                .op_case
                .proofs
                .get_mut(&creds.proof_id)
                .ok_or(AuthorityPortError::Forbidden("OP_PROOF_NOT_FOUND"))?;
            stored_proof.consumed = true;
            stored_proof.mutation_receipt_id = Some(exec_ref);
            let _ = op_store::record_audit(
                &mut store.op_case,
                OpCommand::OpProofEstablish,
                ctx.principal_id(),
                ctx.session_id(),
                Some(&case.id),
                Some(&grant.id),
                action.as_str(),
                authoritative_now_secs,
            )
            .map_err(|e| map_mfa_err(e, "OP_AUDIT_RECORD_FAILED"))?;
            save_op_store(store_path, &store)?;
        }
    }

    Ok(VerifiedOpAuthority {
        deployment_id: head.deployment_id,
        principal_id: ctx.principal_id().to_owned(),
        approver_principal_id: approval.approver_principal_id,
        session_id: ctx.session_id().to_owned(),
        case_id: case.id,
        grant_id: grant.id,
        approval_id: approval.id,
        proof_id: creds.proof_id.clone(),
        original_request_receipt_id: creds.original_request_receipt_id.clone(),
        action,
    })
}

/// Authenticates an active `OP_SESSION` against `OpAuthorityStore` for `OpEntry` admission gates.
pub fn verify_active_op_session(
    store_path: &Path,
    session_id: &str,
    session_secret: &str,
    expected_action: OpOperationalAction,
    authoritative_now_secs: i64,
) -> Result<VerifiedOpSession, AuthorityPortError> {
    let (mut store, mac_key) = load_op_store(store_path)?;
    let wire = OpSessionHandle {
        session_id: session_id.to_owned(),
        secret: session_secret.to_owned(),
    };
    let ctx = session::authenticate_deployment_session(
        &mut store.op_case,
        &mac_key,
        &wire,
        authoritative_now_secs,
    )
    .map_err(|e| match e {
        MfaError::Expired => AuthorityPortError::Expired("OP_SESSION_EXPIRED"),
        _ => AuthorityPortError::Unauthenticated("OP_SESSION_INVALID"),
    })?;

    let (head, roster) = identity::verify_current_roster_entry(&store.op_case, ctx.roster_id())
        .map_err(|e| map_mfa_err(e, "OP_ROSTER_INVALID"))?;
    if !roster.allowed_actions.contains(&expected_action.to_jit_action()) {
        return Err(AuthorityPortError::Forbidden("OP_ACTION_NOT_ALLOWED"));
    }

    let allowed_actions: Vec<OpOperationalAction> = roster
        .allowed_actions
        .iter()
        .filter_map(|a| OpOperationalAction::from_jit_action(*a))
        .collect();

    Ok(VerifiedOpSession {
        deployment_id: head.deployment_id.clone(),
        principal_id: ctx.principal_id().to_owned(),
        session_id: ctx.session_id().to_owned(),
        roster_id: ctx.roster_id().to_owned(),
        allowed_actions,
    })
}

fn recovery_auth_signing_bytes(
    auth: &SignedRecoveryOperationAuth,
) -> Result<Vec<u8>, AuthorityPortError> {
    let payload = RecoveryAuthSigningPayload {
        domain: &auth.domain,
        operation: &auth.operation,
        deployment_id: &auth.deployment_id,
        case_id: &auth.case_id,
        lease_id: &auth.lease_id,
        target_binding: &auth.target_binding,
        issued_at_ts: auth.issued_at_ts,
        expires_at_ts: auth.expires_at_ts,
        issuer_id: &auth.issuer_id,
        key_id: &auth.key_id,
    };
    let canonical = serde_json_canonicalizer::to_vec(&payload)
        .map_err(|_| AuthorityPortError::InvalidInput("RECOVERY_AUTH_CANONICAL_FAILED"))?;
    let mut out = Vec::with_capacity(COLD_RECOVERY_SIGNING_PREFIX.len() + canonical.len());
    out.extend_from_slice(COLD_RECOVERY_SIGNING_PREFIX);
    out.extend_from_slice(&canonical);
    Ok(out)
}

fn parse_verifying_key(public_key_b64: &str) -> Result<VerifyingKey, AuthorityPortError> {
    let pk_bytes: [u8; 32] = decode_b64_fixed(
        public_key_b64,
        AuthorityPortError::TrustInvalid("COLD_RECOVERY_PUBLIC_KEY_INVALID"),
    )?;
    let vk = VerifyingKey::from_bytes(&pk_bytes)
        .map_err(|_| AuthorityPortError::TrustInvalid("COLD_RECOVERY_PUBLIC_KEY_INVALID"))?;
    if vk.is_weak() {
        return Err(AuthorityPortError::TrustInvalid(
            "COLD_RECOVERY_PUBLIC_KEY_WEAK",
        ));
    }
    Ok(vk)
}

/// Persists an independent Cold Recovery trust registry (`0600`, atomic, non-symlink).
pub fn write_cold_recovery_trust(
    trust_path: &Path,
    deployment_id: &str,
    public_key_b64: &str,
) -> Result<ColdRecoveryTrustRegistry, AuthorityPortError> {
    op_store::validate_id(deployment_id)
        .map_err(|e| map_mfa_err(e, "RECOVERY_TRUST_DEPLOYMENT_INVALID"))?;
    let _ = parse_verifying_key(public_key_b64)?;

    let registry = ColdRecoveryTrustRegistry {
        trust_domain: COLD_RECOVERY_TRUST_DOMAIN.to_owned(),
        deployment_id: deployment_id.to_owned(),
        issuer_id: DEFAULT_COLD_RECOVERY_ISSUER_ID.to_owned(),
        key_id: DEFAULT_COLD_RECOVERY_KEY_ID.to_owned(),
        public_key_b64: public_key_b64.trim().to_owned(),
    };
    let bytes = serde_json::to_vec_pretty(&registry)
        .map_err(|_| AuthorityPortError::Internal("RECOVERY_TRUST_SERIALIZE_FAILED"))?;
    atomic_write_0600(trust_path, &bytes)?;
    Ok(registry)
}

/// Strictly loads and validates an independent Cold Recovery trust registry.
pub fn load_cold_recovery_trust(
    trust_path: &Path,
) -> Result<ColdRecoveryTrustRegistry, AuthorityPortError> {
    let raw = read_non_symlink_file(
        trust_path,
        MAX_TRUST_OR_AUTH_BYTES,
        AuthorityPortError::StoreUnavailable("COLD_RECOVERY_TRUST_MISSING"),
    )?;
    let registry: ColdRecoveryTrustRegistry = serde_json::from_slice(&raw)
        .map_err(|_| AuthorityPortError::TrustInvalid("COLD_RECOVERY_TRUST_JSON_INVALID"))?;
    if registry.trust_domain != COLD_RECOVERY_TRUST_DOMAIN {
        return Err(AuthorityPortError::TrustInvalid(
            "COLD_RECOVERY_TRUST_DOMAIN_MISMATCH",
        ));
    }
    op_store::validate_id(&registry.deployment_id)
        .map_err(|_| AuthorityPortError::TrustInvalid("COLD_RECOVERY_DEPLOYMENT_INVALID"))?;
    op_store::validate_id(&registry.issuer_id)
        .map_err(|_| AuthorityPortError::TrustInvalid("COLD_RECOVERY_ISSUER_INVALID"))?;
    op_store::validate_id(&registry.key_id)
        .map_err(|_| AuthorityPortError::TrustInvalid("COLD_RECOVERY_KEY_ID_INVALID"))?;
    let _ = parse_verifying_key(&registry.public_key_b64)?;
    Ok(registry)
}

/// Signs a domain-separated Cold Recovery operation authorization (`"restore"` or `"reopen"`).
#[allow(clippy::too_many_arguments)]
pub fn sign_recovery_operation_auth(
    operation: &str,
    deployment_id: &str,
    case_id: &str,
    lease_id: &str,
    target_binding: &str,
    issued_at_ts: i64,
    expires_at_ts: i64,
    signing_seed: [u8; 32],
) -> Result<SignedRecoveryOperationAuth, AuthorityPortError> {
    if !matches!(operation, "restore" | "reopen") {
        return Err(AuthorityPortError::InvalidInput(
            "RECOVERY_OPERATION_INVALID",
        ));
    }
    op_store::validate_id(deployment_id)
        .map_err(|_| AuthorityPortError::InvalidInput("RECOVERY_DEPLOYMENT_INVALID"))?;
    op_store::validate_id(case_id)
        .map_err(|_| AuthorityPortError::InvalidInput("RECOVERY_CASE_ID_INVALID"))?;
    op_store::validate_id(lease_id)
        .map_err(|_| AuthorityPortError::InvalidInput("RECOVERY_LEASE_ID_INVALID"))?;
    if target_binding.is_empty() || target_binding.len() > 256 {
        return Err(AuthorityPortError::InvalidInput(
            "RECOVERY_TARGET_BINDING_INVALID",
        ));
    }
    let lifetime = expires_at_ts
        .checked_sub(issued_at_ts)
        .ok_or(AuthorityPortError::InvalidInput("RECOVERY_LIFETIME_OVERFLOW"))?;
    if lifetime <= 0 || lifetime > MAX_RECOVERY_AUTH_LIFETIME_SECS {
        return Err(AuthorityPortError::InvalidInput(
            "RECOVERY_LIFETIME_OUT_OF_BOUNDS",
        ));
    }

    let signing_key = SigningKey::from_bytes(&signing_seed);
    let mut auth = SignedRecoveryOperationAuth {
        domain: COLD_RECOVERY_AUTH_DOMAIN.to_owned(),
        operation: operation.to_owned(),
        deployment_id: deployment_id.to_owned(),
        case_id: case_id.to_owned(),
        lease_id: lease_id.to_owned(),
        target_binding: target_binding.to_owned(),
        issued_at_ts,
        expires_at_ts,
        issuer_id: DEFAULT_COLD_RECOVERY_ISSUER_ID.to_owned(),
        key_id: DEFAULT_COLD_RECOVERY_KEY_ID.to_owned(),
        signature_b64: String::new(),
    };
    let signing_bytes = recovery_auth_signing_bytes(&auth)?;
    let sig = signing_key.sign(&signing_bytes);
    auth.signature_b64 = STANDARD.encode(sig.to_bytes());
    Ok(auth)
}

/// Verifies a signed Cold Recovery operation authorization against an independent trust file.
/// Strictly rejects Installation permits, Tenant sessions, OP sessions, expired tokens,
/// wrong operations, wrong trust keys, and invalid Ed25519 signatures.
pub fn verify_recovery_operation_auth(
    auth_bytes: &[u8],
    trust_path: &Path,
    expected_operation: &str,
    expected_deployment_id: Option<&str>,
    expected_target_binding: Option<&str>,
    authoritative_now_secs: i64,
) -> Result<VerifiedRecoveryAuth, AuthorityPortError> {
    if auth_bytes.is_empty() || auth_bytes.len() as u64 > MAX_TRUST_OR_AUTH_BYTES {
        return Err(AuthorityPortError::InvalidInput(
            "RECOVERY_AUTH_BYTES_EMPTY_OR_TOO_LARGE",
        ));
    }
    if !matches!(expected_operation, "restore" | "reopen") {
        return Err(AuthorityPortError::InvalidInput(
            "RECOVERY_EXPECTED_OPERATION_INVALID",
        ));
    }

    let trust = load_cold_recovery_trust(trust_path)?;
    let verifying_key = parse_verifying_key(&trust.public_key_b64)?;

    let auth: SignedRecoveryOperationAuth = serde_json::from_slice(auth_bytes)
        .map_err(|_| AuthorityPortError::Forbidden("RECOVERY_AUTH_SCHEMA_REJECTED"))?;
    if auth.domain != COLD_RECOVERY_AUTH_DOMAIN {
        return Err(AuthorityPortError::Forbidden(
            "RECOVERY_AUTH_DOMAIN_MISMATCH",
        ));
    }
    if auth.operation != expected_operation {
        return Err(AuthorityPortError::Forbidden(
            "RECOVERY_AUTH_OPERATION_MISMATCH",
        ));
    }
    if auth.deployment_id != trust.deployment_id {
        return Err(AuthorityPortError::Forbidden(
            "RECOVERY_AUTH_TRUST_DEPLOYMENT_MISMATCH",
        ));
    }
    if let Some(expected_dep) = expected_deployment_id {
        if auth.deployment_id != expected_dep {
            return Err(AuthorityPortError::Forbidden(
                "RECOVERY_AUTH_DEPLOYMENT_MISMATCH",
            ));
        }
    }
    if let Some(expected_tb) = expected_target_binding {
        if auth.target_binding != expected_tb {
            return Err(AuthorityPortError::Forbidden(
                "RECOVERY_AUTH_TARGET_BINDING_MISMATCH",
            ));
        }
    }
    if auth.issuer_id != trust.issuer_id || auth.key_id != trust.key_id {
        return Err(AuthorityPortError::TrustInvalid(
            "RECOVERY_AUTH_ISSUER_OR_KEY_MISMATCH",
        ));
    }
    op_store::validate_id(&auth.case_id)
        .map_err(|_| AuthorityPortError::InvalidInput("RECOVERY_AUTH_CASE_ID_INVALID"))?;
    op_store::validate_id(&auth.lease_id)
        .map_err(|_| AuthorityPortError::InvalidInput("RECOVERY_AUTH_LEASE_ID_INVALID"))?;
    if auth.target_binding.is_empty() || auth.target_binding.len() > 256 {
        return Err(AuthorityPortError::InvalidInput(
            "RECOVERY_AUTH_TARGET_BINDING_INVALID",
        ));
    }

    let lifetime = auth
        .expires_at_ts
        .checked_sub(auth.issued_at_ts)
        .ok_or(AuthorityPortError::InvalidInput("RECOVERY_LIFETIME_OVERFLOW"))?;
    if lifetime <= 0 || lifetime > MAX_RECOVERY_AUTH_LIFETIME_SECS {
        return Err(AuthorityPortError::Forbidden(
            "RECOVERY_AUTH_LIFETIME_OUT_OF_BOUNDS",
        ));
    }
    if auth.issued_at_ts > authoritative_now_secs.saturating_add(MAX_CLOCK_SKEW_SECS) {
        return Err(AuthorityPortError::Forbidden(
            "RECOVERY_AUTH_ISSUED_IN_FUTURE",
        ));
    }
    if authoritative_now_secs >= auth.expires_at_ts {
        return Err(AuthorityPortError::Expired("RECOVERY_AUTH_EXPIRED"));
    }

    let sig_bytes: [u8; 64] = decode_b64_fixed(
        &auth.signature_b64,
        AuthorityPortError::SignatureInvalid("RECOVERY_AUTH_SIGNATURE_ENCODING_INVALID"),
    )?;
    let signature = Signature::from_bytes(&sig_bytes);
    let signing_bytes = recovery_auth_signing_bytes(&auth)?;
    verifying_key
        .verify_strict(&signing_bytes, &signature)
        .map_err(|_| {
            AuthorityPortError::SignatureInvalid("RECOVERY_AUTH_SIGNATURE_INVALID")
        })?;

    Ok(VerifiedRecoveryAuth {
        operation: auth.operation,
        deployment_id: auth.deployment_id,
        case_id: auth.case_id,
        lease_id: auth.lease_id,
        target_binding: auth.target_binding,
        issuer_id: auth.issuer_id,
        key_id: auth.key_id,
        issued_at_ts: auth.issued_at_ts,
        expires_at_ts: auth.expires_at_ts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_test_dir(tag: &str) -> PathBuf {
        let mut rand = [0u8; 8];
        getrandom::getrandom(&mut rand).expect("random");
        let dir = std::env::temp_dir().join(format!("genezis-authport-{tag}-{}", encode_hex(&rand)));
        fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    #[test]
    fn op_lifecycle_verify_consume_replay_revoke_self_approval_and_expiry() {
        let dir = temp_test_dir("op-life");
        let store_path = dir.join("op_authority.json");
        let now: i64 = 1_796_500_000;
        let dep = "dep-r1-01";

        let seeded = seed_synthetic_deployment_op_trust(&store_path, dep, now).expect("seed");
        assert_ne!(seeded.requester_principal_id, seeded.authorizer_principal_id);

        let req_sess = establish_op_session(
            &store_path,
            &seeded.requester_roster_id,
            &seeded.requester_subject,
            &seeded.requester_fingerprint,
            "assert-login-req-1",
            now,
        )
        .expect("req login");
        let auth_sess = establish_op_session(
            &store_path,
            &seeded.authorizer_roster_id,
            &seeded.authorizer_subject,
            &seeded.authorizer_fingerprint,
            "assert-login-auth-1",
            now,
        )
        .expect("auth login");

        // Self-approval MUST fail closed!
        let self_approve = open_and_approve_deployment_jit(
            &store_path,
            &req_sess.handle(),
            &req_sess.handle(),
            &[OpOperationalAction::ConfigApply],
            "self-approve-denied",
            600,
            now,
        );
        assert!(self_approve.is_err());

        // Independent authorizer approval succeeds.
        let bundle = open_and_approve_deployment_jit(
            &store_path,
            &req_sess.handle(),
            &auth_sess.handle(),
            &[
                OpOperationalAction::ConfigRead,
                OpOperationalAction::ConfigApply,
                OpOperationalAction::ConfigActivate,
                OpOperationalAction::ConfigMigrate,
                OpOperationalAction::ReleaseSwitch,
            ],
            "dev23-r1-ops",
            600,
            now,
        )
        .expect("approve jit");

        // Active OP session check for OpEntry.
        let verified_sess = verify_active_op_session(
            &store_path,
            &req_sess.session_id,
            &req_sess.session_secret,
            OpOperationalAction::ConfigRead,
            now + 10,
        )
        .expect("active session");
        assert_eq!(verified_sess.deployment_id, dep);

        // Wrong session secret fails closed.
        let bad_secret = verify_active_op_session(
            &store_path,
            &req_sess.session_id,
            "wrong-secret",
            OpOperationalAction::ConfigRead,
            now + 10,
        );
        assert!(matches!(
            bad_secret,
            Err(AuthorityPortError::Unauthenticated(_))
        ));

        // Issue single-use proof for ConfigApply, verify & consume once, then reject replay.
        let digest = "a".repeat(64);
        let proof_id = issue_operational_proof(
            &store_path,
            &req_sess.handle(),
            OpOperationalAction::ConfigApply,
            &bundle.case_id,
            "config-rev-2",
            1,
            &digest,
            now + 10,
        )
        .expect("issue proof");

        let creds = OpOperationalCredentials {
            op_session_id: req_sess.session_id.clone(),
            op_session_secret: req_sess.session_secret.clone(),
            op_case_id: bundle.case_id.clone(),
            jit_grant_id: bundle.grant_id.clone(),
            approval_id: bundle.approval_id.clone(),
            proof_id: proof_id.clone(),
            original_request_receipt_id: bundle.request_receipt_id.clone(),
        };

        // Binding mismatch denied before consumption.
        let wrong_digest = "b".repeat(64);
        assert!(matches!(
            verify_and_consume_op_operation(
                &store_path,
                OpOperationalAction::ConfigApply,
                &creds,
                Some(dep),
                "config-rev-2",
                1,
                &wrong_digest,
                now + 15,
                true,
            ),
            Err(AuthorityPortError::Forbidden(_))
        ));

        // Valid consumption succeeds.
        let verified = verify_and_consume_op_operation(
            &store_path,
            OpOperationalAction::ConfigApply,
            &creds,
            Some(dep),
            "config-rev-2",
            1,
            &digest,
            now + 15,
            true,
        )
        .expect("verify and consume");
        assert_eq!(verified.principal_id, seeded.requester_principal_id);
        assert_eq!(verified.approver_principal_id, seeded.authorizer_principal_id);

        // Proof replay MUST fail closed as Consumed!
        assert!(matches!(
            verify_and_consume_op_operation(
                &store_path,
                OpOperationalAction::ConfigApply,
                &creds,
                Some(dep),
                "config-rev-2",
                1,
                &digest,
                now + 16,
                true,
            ),
            Err(AuthorityPortError::Consumed(_))
        ));

        // ConfigRead succeeds without mutation proof while grant active.
        let read_creds = OpOperationalCredentials {
            proof_id: String::new(),
            ..creds.clone()
        };
        assert!(verify_and_consume_op_operation(
            &store_path,
            OpOperationalAction::ConfigRead,
            &read_creds,
            Some(dep),
            "config-read",
            1,
            "",
            now + 20,
            false,
        )
        .is_ok());

        // Expired session fails closed.
        assert!(matches!(
            verify_active_op_session(
                &store_path,
                &req_sess.session_id,
                &req_sess.session_secret,
                OpOperationalAction::ConfigRead,
                now + 9 * 3600,
            ),
            Err(AuthorityPortError::Expired(_))
        ));

        // Revoking grant denies subsequent operations.
        revoke_op_grant(&store_path, &auth_sess.handle(), &bundle.grant_id, now + 25)
            .expect("revoke grant");
        assert!(matches!(
            verify_and_consume_op_operation(
                &store_path,
                OpOperationalAction::ConfigRead,
                &read_creds,
                Some(dep),
                "config-read",
                1,
                "",
                now + 26,
                false,
            ),
            Err(AuthorityPortError::Forbidden(_))
        ));

        // Revoking session denies active session check.
        revoke_op_session(&store_path, &req_sess.session_id, now + 30).expect("revoke session");
        assert!(matches!(
            verify_active_op_session(
                &store_path,
                &req_sess.session_id,
                &req_sess.session_secret,
                OpOperationalAction::ConfigRead,
                now + 31,
            ),
            Err(AuthorityPortError::Unauthenticated(_))
        ));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cold_recovery_auth_verifies_ed25519_and_rejects_non_recovery_tokens() {
        let dir = temp_test_dir("cold-auth");
        let trust_path = dir.join("recovery_trust.json");
        let seed = [0x77u8; 32];
        let sk = SigningKey::from_bytes(&seed);
        let pk_b64 = STANDARD.encode(sk.verifying_key().to_bytes());
        let now: i64 = 1_796_500_000;

        write_cold_recovery_trust(&trust_path, "dep-cold-01", &pk_b64).expect("write trust");
        let loaded = load_cold_recovery_trust(&trust_path).expect("load trust");
        assert_eq!(loaded.trust_domain, COLD_RECOVERY_TRUST_DOMAIN);

        let signed = sign_recovery_operation_auth(
            "restore",
            "dep-cold-01",
            "case-cold-1",
            "lease-cold-1",
            "snap-001",
            now,
            now + 600,
            seed,
        )
        .expect("sign");
        let bytes = serde_json::to_vec(&signed).expect("json");

        // Valid restore auth passes.
        let verified = verify_recovery_operation_auth(
            &bytes,
            &trust_path,
            "restore",
            Some("dep-cold-01"),
            Some("snap-001"),
            now + 30,
        )
        .expect("verify restore");
        assert_eq!(verified.case_id, "case-cold-1");

        // Wrong operation denied.
        assert!(matches!(
            verify_recovery_operation_auth(
                &bytes,
                &trust_path,
                "reopen",
                Some("dep-cold-01"),
                Some("snap-001"),
                now + 30,
            ),
            Err(AuthorityPortError::Forbidden(_))
        ));

        // Expired denied.
        assert!(matches!(
            verify_recovery_operation_auth(
                &bytes,
                &trust_path,
                "restore",
                Some("dep-cold-01"),
                Some("snap-001"),
                now + 600,
            ),
            Err(AuthorityPortError::Expired(_))
        ));

        // Wrong trust key denied.
        let wrong_seed = [0x99u8; 32];
        let wrong_auth = sign_recovery_operation_auth(
            "restore",
            "dep-cold-01",
            "case-cold-1",
            "lease-cold-1",
            "snap-001",
            now,
            now + 600,
            wrong_seed,
        )
        .expect("sign wrong");
        let wrong_bytes = serde_json::to_vec(&wrong_auth).expect("json");
        assert!(matches!(
            verify_recovery_operation_auth(
                &wrong_bytes,
                &trust_path,
                "restore",
                Some("dep-cold-01"),
                Some("snap-001"),
                now + 30,
            ),
            Err(AuthorityPortError::SignatureInvalid(_))
        ));

        // Non-escalation: InstallationPermit, Tenant Session, and OP Credentials MUST fail closed!
        let fake_tenant = br#"{"session_id":"t-1","tenant_id":"ten-1","role":"OWNER"}"#;
        let fake_op = br#"{"op_session_id":"op-1","op_session_secret":"sec","op_case_id":"c1"}"#;
        let fake_permit = br#"{"permit_id":"p1","deployment_id":"dep-cold-01","config_version":1}"#;
        for payload in [&fake_tenant[..], &fake_op[..], &fake_permit[..]] {
            assert!(matches!(
                verify_recovery_operation_auth(
                    payload,
                    &trust_path,
                    "restore",
                    Some("dep-cold-01"),
                    None,
                    now + 30,
                ),
                Err(AuthorityPortError::Forbidden(_))
            ));
        }

        let _ = fs::remove_dir_all(&dir);
    }
}

/// Read-only current external control head for bootstrap fencing. No OP
/// principal, session, factor, grant or mutation is created by this capability.
pub(crate) struct BootstrapExternalHead {
    deployment: String,
    version: u64,
    generation: u64,
    fingerprint: String,
}
impl BootstrapExternalHead {
    pub(crate) fn deployment_id(&self) -> &str { &self.deployment }
    pub(crate) fn version(&self) -> u64 { self.version }
    pub(crate) fn auth_generation(&self) -> u64 { self.generation }
    pub(crate) fn fingerprint(&self) -> &str { &self.fingerprint }
}

/// Uses only the existing external authoritative store loader. Restored primary
/// rows and caller/config generation numbers are never accepted as substitutes.
pub(crate) fn read_current_bootstrap_head(
    store_path: &Path,
    deployment_id: &str,
) -> Result<BootstrapExternalHead, AuthorityPortError> {
    let (store, _) = load_op_store(store_path)?;
    let head = store.op_case.trust_head.as_ref().ok_or(
        AuthorityPortError::StoreUnavailable("OP_TRUST_HEAD_MISSING"),
    )?;
    if store.deployment_id != deployment_id || head.deployment_id != deployment_id
        || head.version == 0 || head.auth_generation == 0 || head.issuer_epoch == 0
        || head.auth_generation > 9_007_199_254_740_991
        || head.version > 9_007_199_254_740_991
    {
        return Err(AuthorityPortError::StoreUnavailable("BOOTSTRAP_CURRENT_HEAD_INVALID"));
    }
    op_store::validate_id(&head.issuer_id).map_err(|e| map_mfa_err(e, "OP_HEAD_ISSUER_INVALID"))?;
    op_store::validate_id(&head.provider_key_id).map_err(|e| map_mfa_err(e, "OP_HEAD_KEY_INVALID"))?;
    use sha2::Digest;
    let bytes = serde_json::to_vec(head).map_err(|_| AuthorityPortError::Internal("OP_HEAD_SERIALIZE_FAILED"))?;
    Ok(BootstrapExternalHead {
        deployment: head.deployment_id.clone(), version: head.version,
        generation: head.auth_generation, fingerprint: format!("{:x}", sha2::Sha256::digest(bytes)),
    })
}

#[cfg(test)]
mod bootstrap_head_reader_tests {
    use super::*;
    use std::os::unix::fs::OpenOptionsExt;
    use std::io::Write;

    #[test]
    fn bootstrap_head_reader_fences_deployment_and_current_generation() {
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let directory = std::env::temp_dir().join(format!("live01-head-reader-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("synthetic-external-head.json");
        assert!(read_current_bootstrap_head(&path, "test-deployment").is_err());
        let mut state = OpCaseState::default();
        state.trust_head = Some(OpTrustHead { version: 3, auth_generation: 8, issuer_id: "test-issuer".into(), issuer_epoch: 2, provider_key_id: "test-key".into(), deployment_id: "test-deployment".into() });
        let mut fixture = OpAuthorityStoreFile { schema: OP_STORE_SCHEMA.into(), deployment_id: "test-deployment".into(), server_mac_key_hex: "00".repeat(32), op_case: state };
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).unwrap();
        file.write_all(&serde_json::to_vec(&fixture).unwrap()).unwrap();
        drop(file);
        let first = read_current_bootstrap_head(&path, "test-deployment").unwrap();
        assert_eq!(first.auth_generation(), 8);
        assert!(read_current_bootstrap_head(&path, "wrong-deployment").is_err());
        fixture.op_case.trust_head.as_mut().unwrap().auth_generation = 9;
        std::fs::write(&path, serde_json::to_vec(&fixture).unwrap()).unwrap();
        let current = read_current_bootstrap_head(&path, "test-deployment").unwrap();
        assert_eq!(current.auth_generation(), 9);
        assert_ne!(first.fingerprint(), current.fingerprint());
        fixture.op_case.trust_head.as_mut().unwrap().auth_generation = 0;
        std::fs::write(&path, serde_json::to_vec(&fixture).unwrap()).unwrap();
        assert!(read_current_bootstrap_head(&path, "test-deployment").is_err());
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(directory).unwrap();
    }
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
#[path = "ft_op.rs"]
pub mod ft_op;
