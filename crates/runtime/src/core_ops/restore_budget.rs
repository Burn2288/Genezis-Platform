//! DEV-23 Operations: Post-Cold Restore Integration (reusing DEV-22-R1
//! `crate::privacy::restore` & preserving `B22-01`/`B22-02`), Ed25519
//! `SignedRecoveryReadyAck`, 6-line 3000 RUB infrastructure budget calculator,
//! and independent operational launch gates evaluator.
//!
//! Does not import `super::readiness` directly (Wave 1 parallel seam); exposes
//! `RecoveryProjection` for trivial conversion in `core_ops::mod`.
use crate::{
    authority::model::{
        Action, AuthorityState, CapabilityGrant, Membership, Project, ProjectStatus, Role, Scope,
        Status,
    },
    privacy::{
        authority::VerifiedPrivacyActor,
        correction,
        model::{
            CorrectionActionKind, GlobalProfileState, PrivacyError, PrivacyState,
            RestoreBarrierStatus, SubmissionState,
        },
        quorum,
        register::ConsumerLane,
        restore,
        store::{self as privacy_store, ExternalControlStore},
    },
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fmt,
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Component, Path, PathBuf},
};

pub const MONTHLY_INFRA_CAP_RUB: u64 = 3000;
const RECOVERY_ACK_DOMAIN: &str = "DEV23_RECOVERY_READY_ACK_V1";
const TARGET_SET_DIGEST_DOMAIN: &[u8] = b"DEV23_MANDATORY_TARGET_SET_V1\0";
const COLD_RECOVERY_TRUST_DOMAIN: &str = "GENEZIS_COLD_RECOVERY_CONTROL_V1";

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "code", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RestoreBudgetError {
    InvalidInput(String),
    StorageUnavailable(String),
    ControlUnavailable(String),
    InvalidSignature(String),
    GenesisResetForbidden,
    AuthorityBoundaryViolation(String),
    RestoreLocked(String),
    ReopenPending(String),
    StaleGeneration(String),
    QuorumIncomplete(String),
    TargetMismatch(String),
    PrivacyDomain(String),
}

impl RestoreBudgetError {
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::InvalidInput(_) => 64,
            Self::StorageUnavailable(_) | Self::ControlUnavailable(_) => 69,
            Self::InvalidSignature(_)
            | Self::GenesisResetForbidden
            | Self::AuthorityBoundaryViolation(_)
            | Self::RestoreLocked(_)
            | Self::ReopenPending(_)
            | Self::StaleGeneration(_)
            | Self::QuorumIncomplete(_)
            | Self::TargetMismatch(_)
            | Self::PrivacyDomain(_) => 78,
        }
    }
}

impl fmt::Display for RestoreBudgetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(c) => write!(f, "INVALID_INPUT:{c}"),
            Self::StorageUnavailable(c) => write!(f, "STORAGE_UNAVAILABLE:{c}"),
            Self::ControlUnavailable(c) => write!(f, "CONTROL_UNAVAILABLE:{c}"),
            Self::InvalidSignature(c) => write!(f, "INVALID_SIGNATURE:{c}"),
            Self::GenesisResetForbidden => write!(f, "GENESIS_RESET_FORBIDDEN"),
            Self::AuthorityBoundaryViolation(c) => write!(f, "AUTHORITY_BOUNDARY_VIOLATION:{c}"),
            Self::RestoreLocked(c) => write!(f, "RESTORE_LOCKED:{c}"),
            Self::ReopenPending(c) => write!(f, "REOPEN_PENDING:{c}"),
            Self::StaleGeneration(c) => write!(f, "STALE_GENERATION:{c}"),
            Self::QuorumIncomplete(c) => write!(f, "QUORUM_INCOMPLETE:{c}"),
            Self::TargetMismatch(c) => write!(f, "TARGET_MISMATCH:{c}"),
            Self::PrivacyDomain(c) => write!(f, "PRIVACY_DOMAIN:{c}"),
        }
    }
}

impl std::error::Error for RestoreBudgetError {}

fn map_privacy_err(err: PrivacyError) -> RestoreBudgetError {
    match err {
        PrivacyError::ControlUnavailable => {
            RestoreBudgetError::ControlUnavailable(err.code().to_owned())
        }
        PrivacyError::StorageUnavailable => {
            RestoreBudgetError::StorageUnavailable(err.code().to_owned())
        }
        PrivacyError::RestoreLocked => RestoreBudgetError::RestoreLocked(err.code().to_owned()),
        PrivacyError::StaleGeneration => RestoreBudgetError::StaleGeneration(err.code().to_owned()),
        PrivacyError::QuorumIncomplete => {
            RestoreBudgetError::QuorumIncomplete(err.code().to_owned())
        }
        PrivacyError::InvalidRequest => RestoreBudgetError::InvalidInput(err.code().to_owned()),
        other => RestoreBudgetError::PrivacyDomain(other.code().to_owned()),
    }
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

fn decode_b64_fixed<const N: usize>(encoded: &str) -> Result<[u8; N], RestoreBudgetError> {
    let raw = STANDARD
        .decode(encoded)
        .or_else(|_| URL_SAFE_NO_PAD.decode(encoded))
        .map_err(|_| RestoreBudgetError::InvalidSignature("BAD_BASE64".into()))?;
    raw.try_into()
        .map_err(|_| RestoreBudgetError::InvalidSignature("BAD_LENGTH".into()))
}

fn validate_safe_path(path: &Path) -> Result<(), RestoreBudgetError> {
    if path.as_os_str().is_empty() {
        return Err(RestoreBudgetError::InvalidInput("EMPTY_PATH".into()));
    }
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(RestoreBudgetError::InvalidInput("PATH_TRAVERSAL".into()));
        }
    }
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            return Err(RestoreBudgetError::StorageUnavailable("SYMLINK_REJECTED".into()));
        }
    }
    Ok(())
}

fn validate_safe_regular_file(path: &Path) -> Result<(), RestoreBudgetError> {
    validate_safe_path(path)?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            if let Ok(pmeta) = fs::symlink_metadata(parent) {
                if pmeta.file_type().is_symlink() {
                    return Err(RestoreBudgetError::StorageUnavailable(
                        "PARENT_SYMLINK_REJECTED".into(),
                    ));
                }
            }
        }
    }
    let meta = fs::symlink_metadata(path)
        .map_err(|_| RestoreBudgetError::ControlUnavailable("FILE_UNAVAILABLE".into()))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(RestoreBudgetError::ControlUnavailable(
            "NOT_REGULAR_FILE".into(),
        ));
    }
    Ok(())
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PinnedColdRecoveryTrust {
    trust_domain: String,
    deployment_id: String,
    issuer_id: String,
    key_id: String,
    public_key_b64: String,
}

fn load_pinned_cold_recovery_trust(path: &Path) -> Result<PinnedColdRecoveryTrust, RestoreBudgetError> {
    validate_safe_regular_file(path)?;
    let bytes = fs::read(path)
        .map_err(|_| RestoreBudgetError::ControlUnavailable("RECOVERY_TRUST_READ".into()))?;
    let trust: PinnedColdRecoveryTrust = serde_json::from_slice(&bytes)
        .map_err(|_| RestoreBudgetError::ControlUnavailable("RECOVERY_TRUST_INVALID".into()))?;
    if trust.trust_domain != COLD_RECOVERY_TRUST_DOMAIN
        || trust.deployment_id.is_empty()
        || trust.issuer_id.is_empty()
        || trust.key_id.is_empty()
        || trust.public_key_b64.is_empty()
    {
        return Err(RestoreBudgetError::ControlUnavailable(
            "RECOVERY_TRUST_SCHEMA_INVALID".into(),
        ));
    }
    let pk_bytes = decode_b64_fixed::<32>(&trust.public_key_b64)?;
    let vk = VerifyingKey::from_bytes(&pk_bytes)
        .map_err(|_| RestoreBudgetError::InvalidSignature("INVALID_TRUST_PUBLIC_KEY".into()))?;
    if vk.is_weak() {
        return Err(RestoreBudgetError::InvalidSignature(
            "WEAK_TRUST_PUBLIC_KEY".into(),
        ));
    }
    Ok(trust)
}

fn atomic_write_private_file(path: &Path, bytes: &[u8]) -> Result<(), RestoreBudgetError> {
    validate_safe_path(path)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| RestoreBudgetError::InvalidInput("MISSING_PARENT".into()))?;
    if !parent.exists() {
        fs::create_dir_all(parent)
            .map_err(|_| RestoreBudgetError::StorageUnavailable("MKDIR_FAILED".into()))?;
        let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
    }
    if let Ok(meta) = fs::symlink_metadata(parent) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(RestoreBudgetError::StorageUnavailable("INVALID_PARENT".into()));
        }
    }
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| RestoreBudgetError::InvalidInput("INVALID_FILENAME".into()))?;
    let nonce = privacy_store::fresh_id("tmp").map_err(map_privacy_err)?;
    let tmp_path: PathBuf = parent.join(format!(".{file_name}.{nonce}.tmp"));
    {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp_path)
            .map_err(|_| RestoreBudgetError::StorageUnavailable("OPEN_TMP_FAILED".into()))?;
        file.write_all(bytes)
            .map_err(|_| RestoreBudgetError::StorageUnavailable("WRITE_TMP_FAILED".into()))?;
        file.sync_all()
            .map_err(|_| RestoreBudgetError::StorageUnavailable("SYNC_TMP_FAILED".into()))?;
    }
    if fs::rename(&tmp_path, path).is_err() {
        let _ = fs::remove_file(&tmp_path);
        return Err(RestoreBudgetError::StorageUnavailable("RENAME_FAILED".into()));
    }
    Ok(())
}

// ============================================================================
// 1. Post-Cold Restore Integration & SignedRecoveryReadyAck
// ============================================================================

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RecoveryStateKind {
    Normal,
    RestoreLocked,
    ReopenPending,
}

/// Independent recovery projection matching `core_ops::readiness::RecoverySnapshot`
/// field-for-field so `core_ops::mod` converts without circular Wave 1 coupling.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecoveryProjection {
    pub state: RecoveryStateKind,
    pub generation: u64,
    pub fence: u64,
    pub case_id: Option<String>,
    pub lease_id: Option<String>,
    pub cold_restore_ever_started: bool,
    pub all_mandatory_targets_verified: bool,
    pub completed_case_stored: bool,
    pub final_receipt_fence_matches: bool,
    pub valid_recovery_ready_ack_generation: Option<u64>,
    pub privacy_and_unknown_barriers_clear: bool,
}

/// Strict authority boundary classifier for post-cold recovery operations.
/// Never accepts primary/tenant Sessions or cold receipts as ConfigApply/OP_CASE/tenant authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RecoveryAuthorityKind {
    ColdRestoreController,
    TenantSession,
    PrimaryOpSession,
    ColdReceiptAsConfigApply,
    ColdReceiptAsOpCase,
    ColdReceiptAsTenant,
}

pub fn validate_recovery_authority(kind: RecoveryAuthorityKind) -> Result<(), RestoreBudgetError> {
    match kind {
        RecoveryAuthorityKind::ColdRestoreController => Ok(()),
        RecoveryAuthorityKind::TenantSession => Err(
            RestoreBudgetError::AuthorityBoundaryViolation("TENANT_SESSION_FORBIDDEN".into()),
        ),
        RecoveryAuthorityKind::PrimaryOpSession => Err(
            RestoreBudgetError::AuthorityBoundaryViolation("PRIMARY_OP_SESSION_FORBIDDEN".into()),
        ),
        RecoveryAuthorityKind::ColdReceiptAsConfigApply => Err(
            RestoreBudgetError::AuthorityBoundaryViolation("COLD_RECEIPT_NOT_CONFIG_APPLY".into()),
        ),
        RecoveryAuthorityKind::ColdReceiptAsOpCase => Err(
            RestoreBudgetError::AuthorityBoundaryViolation("COLD_RECEIPT_NOT_OP_CASE".into()),
        ),
        RecoveryAuthorityKind::ColdReceiptAsTenant => Err(
            RestoreBudgetError::AuthorityBoundaryViolation("COLD_RECEIPT_NOT_TENANT".into()),
        ),
    }
}

/// Explicitly rejects any attempt to promote a cold-restore receipt or
/// `RecoveryReadyAck` into `ConfigApply`, `OP_CASE`, or tenant authority.
pub fn reject_cold_receipt_authority_escalation(action: &str) -> Result<(), RestoreBudgetError> {
    let label = match action {
        "ConfigApply" | "CONFIG_APPLY" => "COLD_RECEIPT_NOT_CONFIG_APPLY",
        "OpCase" | "OP_CASE" => "COLD_RECEIPT_NOT_OP_CASE",
        "Tenant" | "TENANT" => "COLD_RECEIPT_NOT_TENANT",
        _ => "COLD_RECEIPT_NON_TRANSFERABLE",
    };
    Err(RestoreBudgetError::AuthorityBoundaryViolation(label.into()))
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignedRecoveryReadyAck {
    pub generation: u64,
    pub fence: u64,
    pub case_id: String,
    pub target_set_sha256: String,
    pub unknown_effects_preserved: bool,
    pub issued_at: String,
    pub issuer_id: String,
    pub signature_b64: String,
    pub public_key_b64: String,
}

#[derive(Serialize)]
struct RecoveryAckSigningPayload<'a> {
    domain: &'static str,
    generation: u64,
    fence: u64,
    case_id: &'a str,
    target_set_sha256: &'a str,
    unknown_effects_preserved: bool,
    issued_at: &'a str,
    issuer_id: &'a str,
}

fn recovery_ack_signing_bytes(ack: &SignedRecoveryReadyAck) -> Result<Vec<u8>, RestoreBudgetError> {
    let payload = RecoveryAckSigningPayload {
        domain: RECOVERY_ACK_DOMAIN,
        generation: ack.generation,
        fence: ack.fence,
        case_id: &ack.case_id,
        target_set_sha256: &ack.target_set_sha256,
        unknown_effects_preserved: ack.unknown_effects_preserved,
        issued_at: &ack.issued_at,
        issuer_id: &ack.issuer_id,
    };
    serde_json_canonicalizer::to_vec(&payload)
        .map_err(|_| RestoreBudgetError::InvalidInput("CANONICAL_ACK_FAILED".into()))
}

#[allow(clippy::too_many_arguments)]
pub fn sign_recovery_ready_ack(
    generation: u64,
    fence: u64,
    case_id: &str,
    target_set_sha256: &str,
    unknown_effects_preserved: bool,
    issued_at: &str,
    issuer_id: &str,
    signing_seed: [u8; 32],
) -> Result<SignedRecoveryReadyAck, RestoreBudgetError> {
    if generation == 0
        || fence == 0
        || case_id.is_empty()
        || target_set_sha256.len() != 64
        || issued_at.is_empty()
        || issuer_id.is_empty()
    {
        return Err(RestoreBudgetError::InvalidInput("INVALID_ACK_FIELDS".into()));
    }
    let signing_key = SigningKey::from_bytes(&signing_seed);
    let public_key_b64 = STANDARD.encode(signing_key.verifying_key().to_bytes());
    let mut ack = SignedRecoveryReadyAck {
        generation,
        fence,
        case_id: case_id.to_owned(),
        target_set_sha256: target_set_sha256.to_owned(),
        unknown_effects_preserved,
        issued_at: issued_at.to_owned(),
        issuer_id: issuer_id.to_owned(),
        signature_b64: String::new(),
        public_key_b64,
    };
    let message = recovery_ack_signing_bytes(&ack)?;
    let sig: Signature = signing_key.sign(&message);
    ack.signature_b64 = STANDARD.encode(sig.to_bytes());
    Ok(ack)
}

pub fn verify_recovery_ready_ack(
    ack: &SignedRecoveryReadyAck,
    expected_public_key_b64: Option<&str>,
    expected_generation: u64,
    expected_fence: u64,
    expected_case_id: &str,
    expected_target_set_sha256: &str,
) -> Result<(), RestoreBudgetError> {
    if ack.generation == 0 || ack.fence == 0 || ack.case_id.is_empty() || ack.issuer_id.is_empty() {
        return Err(RestoreBudgetError::InvalidSignature("MISSING_ACK_FIELDS".into()));
    }
    if !ack.unknown_effects_preserved {
        return Err(RestoreBudgetError::TargetMismatch(
            "UNKNOWN_EFFECTS_NOT_PRESERVED".into(),
        ));
    }
    if let Some(pinned) = expected_public_key_b64 {
        if ack.public_key_b64 != pinned {
            return Err(RestoreBudgetError::InvalidSignature("UNTRUSTED_ACK_KEY".into()));
        }
    }
    let pk_bytes = decode_b64_fixed::<32>(&ack.public_key_b64)?;
    let sig_bytes = decode_b64_fixed::<64>(&ack.signature_b64)?;
    let vk = VerifyingKey::from_bytes(&pk_bytes)
        .map_err(|_| RestoreBudgetError::InvalidSignature("INVALID_PUBLIC_KEY".into()))?;
    if vk.is_weak() {
        return Err(RestoreBudgetError::InvalidSignature("WEAK_PUBLIC_KEY".into()));
    }
    let sig = Signature::from_bytes(&sig_bytes);
    let message = recovery_ack_signing_bytes(ack)?;
    vk.verify_strict(&message, &sig)
        .map_err(|_| RestoreBudgetError::InvalidSignature("SIGNATURE_VERIFY_FAILED".into()))?;

    if ack.generation != expected_generation {
        return Err(RestoreBudgetError::StaleGeneration(
            "ACK_GENERATION_MISMATCH".into(),
        ));
    }
    if ack.fence != expected_fence {
        return Err(RestoreBudgetError::StaleGeneration("ACK_FENCE_MISMATCH".into()));
    }
    if ack.case_id != expected_case_id {
        return Err(RestoreBudgetError::TargetMismatch("ACK_CASE_MISMATCH".into()));
    }
    if ack.target_set_sha256 != expected_target_set_sha256 {
        return Err(RestoreBudgetError::TargetMismatch(
            "ACK_TARGET_SET_MISMATCH".into(),
        ));
    }
    Ok(())
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MandatoryTargetSummary {
    pub scope_key: String,
    pub target_kind: String,
    pub target_id: String,
    pub action: String,
    pub required_target_revision: u64,
    pub required_restore_generation: u64,
    pub required_watermark_id: String,
}

fn action_label(action: CorrectionActionKind) -> &'static str {
    match action {
        CorrectionActionKind::Correct => "CORRECT",
        CorrectionActionKind::Delete => "DELETE",
        CorrectionActionKind::TenantPurge => "TENANT_PURGE",
        CorrectionActionKind::GlobalProfileDelete => "GLOBAL_PROFILE_DELETE",
    }
}

pub fn compute_target_set_sha256(
    targets: &[MandatoryTargetSummary],
) -> Result<String, RestoreBudgetError> {
    let mut sorted = targets.to_vec();
    sorted.sort();
    let canonical = serde_json_canonicalizer::to_vec(&sorted)
        .map_err(|_| RestoreBudgetError::InvalidInput("CANONICAL_TARGETS_FAILED".into()))?;
    let mut hasher = Sha256::new();
    hasher.update(TARGET_SET_DIGEST_DOMAIN);
    hasher.update(&canonical);
    Ok(encode_hex(&hasher.finalize()))
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestoreDrillFixtureIds {
    pub tenant_id: String,
    pub owner_subject_id: String,
    pub admin_subject_id: String,
    pub revoked_grant_id: String,
    pub live_submission_id: String,
    pub deleted_submission_id: String,
    pub deleted_profile_id: String,
    pub unknown_effect_id: String,
    pub gen1_submission_watermark_id: String,
    pub gen1_profile_watermark_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestoredInvariantsSummary {
    pub state: RecoveryStateKind,
    pub generation: u64,
    pub fence: u64,
    pub cold_restore_ever_started: bool,
    pub revoked_grant_statuses: BTreeMap<String, String>,
    pub submission_states: BTreeMap<String, String>,
    pub deleted_submission_fields_wiped: bool,
    pub profile_states: BTreeMap<String, String>,
    pub profile_fields_wiped: bool,
    pub unknown_effect_ids: Vec<String>,
    pub required_targets: Vec<MandatoryTargetSummary>,
    pub tombstone_count: usize,
}

/// Durable operational recovery control state wrapping DEV-22-R1 `PrivacyState`
/// and `AuthorityState`, enforcing non-resettable `cold_restore_ever_started`,
/// mandatory multi-target verification, and Ed25519 `SignedRecoveryReadyAck`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RecoveryControlStore {
    pub state: RecoveryStateKind,
    pub generation: u64,
    pub fence: u64,
    pub case_id: Option<String>,
    pub lease_id: Option<String>,
    pub cold_restore_ever_started: bool,
    pub active_snapshot_id: Option<String>,
    pub target_set_sha256: Option<String>,
    pub required_targets: Vec<MandatoryTargetSummary>,
    pub all_mandatory_targets_verified: bool,
    pub completed_case_stored: bool,
    pub final_receipt_fence_matches: bool,
    pub privacy_and_unknown_barriers_clear: bool,
    pub unknown_effect_ids: Vec<String>,
    pub pinned_ack_public_key_b64: Option<String>,
    pub verified_ack: Option<SignedRecoveryReadyAck>,
    pub valid_recovery_ready_ack_generation: Option<u64>,
    pub privacy_storage_root: Option<String>,
    pub authority_state: AuthorityState,
    pub(crate) privacy_state: PrivacyState,
}

impl Default for RecoveryControlStore {
    fn default() -> Self {
        Self::genesis()
    }
}

impl RecoveryControlStore {
    pub fn genesis() -> Self {
        Self {
            state: RecoveryStateKind::Normal,
            generation: 0,
            fence: 0,
            case_id: None,
            lease_id: None,
            cold_restore_ever_started: false,
            active_snapshot_id: None,
            target_set_sha256: None,
            required_targets: Vec::new(),
            all_mandatory_targets_verified: false,
            completed_case_stored: false,
            final_receipt_fence_matches: false,
            privacy_and_unknown_barriers_clear: true,
            unknown_effect_ids: Vec::new(),
            pinned_ack_public_key_b64: None,
            verified_ack: None,
            valid_recovery_ready_ack_generation: None,
            privacy_storage_root: None,
            authority_state: AuthorityState::default(),
            privacy_state: PrivacyState::default(),
        }
    }

    pub fn load(path: &Path) -> Result<Self, RestoreBudgetError> {
        validate_safe_path(path)?;
        let bytes = fs::read(path)
            .map_err(|_| RestoreBudgetError::ControlUnavailable("RECOVERY_STATE_READ".into()))?;
        serde_json::from_slice(&bytes)
            .map_err(|_| RestoreBudgetError::ControlUnavailable("RECOVERY_STATE_CORRUPT".into()))
    }

    pub fn save(&self, path: &Path) -> Result<(), RestoreBudgetError> {
        validate_safe_path(path)?;
        if path.exists() {
            let existing = Self::load(path)?;
            if existing.cold_restore_ever_started
                && (!self.cold_restore_ever_started
                    || self.generation < existing.generation
                    || self.fence < existing.fence)
            {
                return Err(RestoreBudgetError::GenesisResetForbidden);
            }
        }
        let bytes = serde_json::to_vec_pretty(self)
            .map_err(|_| RestoreBudgetError::StorageUnavailable("SERIALIZE_FAILED".into()))?;
        atomic_write_private_file(path, &bytes)
    }

    /// Explicitly forbids resetting a post-cold deployment back to Genesis.
    pub fn attempt_reset_to_genesis(&mut self) -> Result<(), RestoreBudgetError> {
        if self.cold_restore_ever_started
            || self.fence > 0
            || self.generation > 0
            || self.case_id.is_some()
            || self.lease_id.is_some()
        {
            return Err(RestoreBudgetError::GenesisResetForbidden);
        }
        Ok(())
    }

    /// Re-verifies cryptographic ACK bindings before producing the readiness projection.
    pub fn projection(&self) -> RecoveryProjection {
        let verified_ack_gen = if !self.cold_restore_ever_started {
            None
        } else {
            match (
                &self.verified_ack,
                self.case_id.as_deref(),
                self.target_set_sha256.as_deref(),
            ) {
                (Some(ack), Some(case_id), Some(target_sha)) => {
                    if verify_recovery_ready_ack(
                        ack,
                        self.pinned_ack_public_key_b64.as_deref(),
                        self.generation,
                        self.fence,
                        case_id,
                        target_sha,
                    )
                    .is_ok()
                    {
                        Some(ack.generation)
                    } else {
                        None
                    }
                }
                _ => None,
            }
        };

        let privacy_barrier_normal =
            self.privacy_state.restore_barrier.status == RestoreBarrierStatus::Normal
                && self.privacy_state.restore_barrier.ready_acknowledged;

        RecoveryProjection {
            state: self.state,
            generation: self.generation,
            fence: self.fence,
            case_id: self.case_id.clone(),
            lease_id: self.lease_id.clone(),
            cold_restore_ever_started: self.cold_restore_ever_started,
            all_mandatory_targets_verified: self.all_mandatory_targets_verified,
            completed_case_stored: self.completed_case_stored,
            final_receipt_fence_matches: self.final_receipt_fence_matches
                && verified_ack_gen == Some(self.generation),
            valid_recovery_ready_ack_generation: verified_ack_gen,
            privacy_and_unknown_barriers_clear: self.privacy_and_unknown_barriers_clear
                && (!self.cold_restore_ever_started || privacy_barrier_normal),
        }
    }

    pub fn capture_snapshot_into(
        &mut self,
        storage_root: &Path,
        snapshot_id: &str,
        now_ts: i64,
    ) -> Result<Value, RestoreBudgetError> {
        let mut ext = ExternalControlStore::load_or_init(storage_root, 1).map_err(map_privacy_err)?;
        let summary = restore::capture_synthetic_snapshot(
            &self.privacy_state,
            &self.authority_state,
            storage_root,
            snapshot_id,
            &mut ext,
            now_ts,
        )
        .map_err(map_privacy_err)?;
        self.privacy_storage_root = Some(storage_root.to_string_lossy().into_owned());
        Ok(summary)
    }

    /// Seeds a deterministic synthetic pre-snapshot + post-snapshot drill state
    /// covering revoked delegated grants, confirmed submission deletion,
    /// unfinished (`B22-01` `DELETION_PENDING`) global profile deletion, and
    /// an unresolved `UNKNOWN` effect ID.
    pub fn seed_restore_drill_fixture(
        &mut self,
        storage_root: &Path,
        snapshot_id: &str,
        now_ts: i64,
    ) -> Result<RestoreDrillFixtureIds, RestoreBudgetError> {
        let mut ext = ExternalControlStore::load_or_init(storage_root, 1).map_err(map_privacy_err)?;
        let tenant_id = "dev23.tenant.restore".to_owned();
        let owner_id = "dev23.subj.owner".to_owned();
        let admin_id = "dev23.subj.admin".to_owned();
        let root_grant_id = "dev23.grant.root".to_owned();
        let delegated_grant_id = "dev23.grant.delegated".to_owned();
        let unknown_effect_id = "eff-dev23-unknown-1".to_owned();

        self.authority_state.projects.insert(
            tenant_id.clone(),
            Project {
                id: tenant_id.clone(),
                owner_subject_id: owner_id.clone(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        self.authority_state.memberships.insert(
            "dev23.mem.owner".into(),
            Membership {
                id: "dev23.mem.owner".into(),
                subject_id: owner_id.clone(),
                project_id: tenant_id.clone(),
                role: Role::Owner,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        self.authority_state.memberships.insert(
            "dev23.mem.admin".into(),
            Membership {
                id: "dev23.mem.admin".into(),
                subject_id: admin_id.clone(),
                project_id: tenant_id.clone(),
                role: Role::Admin,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        self.authority_state.grants.insert(
            root_grant_id.clone(),
            CapabilityGrant {
                id: root_grant_id.clone(),
                subject_id: owner_id.clone(),
                scope: Scope::Project {
                    project_id: tenant_id.clone(),
                },
                actions: [Action::DataExport, Action::SubmissionPrivacy]
                    .into_iter()
                    .collect(),
                delegable: true,
                issuer_subject_id: owner_id.clone(),
                parent_grant_id: None,
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 1,
                status: Status::Active,
                expires_at: Some(now_ts + 86_400),
            },
        );
        self.authority_state.grants.insert(
            delegated_grant_id.clone(),
            CapabilityGrant {
                id: delegated_grant_id.clone(),
                subject_id: admin_id.clone(),
                scope: Scope::Project {
                    project_id: tenant_id.clone(),
                },
                actions: [Action::SubmissionPrivacy].into_iter().collect(),
                delegable: false,
                issuer_subject_id: owner_id.clone(),
                parent_grant_id: Some(root_grant_id),
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 1,
                status: Status::Active,
                expires_at: Some(now_ts + 86_400),
            },
        );

        let sub_live = correction::seed_synthetic_submission(
            &mut self.privacy_state,
            &mut ext,
            &tenant_id,
            &owner_id,
            "choice.live",
            Some("live synthetic answer".into()),
            Some("internal live note".into()),
            now_ts,
            now_ts,
        )
        .map_err(map_privacy_err)?;

        let sub_del = correction::seed_synthetic_submission(
            &mut self.privacy_state,
            &mut ext,
            &tenant_id,
            &owner_id,
            "choice.deleted",
            Some("erased synthetic answer".into()),
            Some("internal erased note".into()),
            now_ts,
            now_ts,
        )
        .map_err(map_privacy_err)?;

        let profile = correction::seed_global_profile(
            &mut self.privacy_state,
            &owner_id,
            Some("Synthetic Owner".into()),
            Some("Synthetic Bio".into()),
            now_ts,
        )
        .map_err(map_privacy_err)?;

        self.privacy_state
            .jobs
            .unknown_effect_ids
            .insert(unknown_effect_id.clone());

        // Capture old snapshot while grants, submissions, and profile are active.
        restore::capture_synthetic_snapshot(
            &self.privacy_state,
            &self.authority_state,
            storage_root,
            snapshot_id,
            &mut ext,
            now_ts,
        )
        .map_err(map_privacy_err)?;

        // Post-snapshot mutations recorded in unrolled external control:
        // 1) Revoke delegated grant externally so it must never resurrect.
        ext.revoked_grant_ids.insert(delegated_grant_id.clone());

        // 2) Confirm 5-lane deletion of `sub_del` at gen 1.
        let tenant_scope = crate::privacy::model::PrivacyScope::Tenant {
            tenant_id: tenant_id.clone(),
        };
        let wm_sub = quorum::seal_watermark_manifest(
            &mut self.privacy_state,
            &mut ext,
            &tenant_scope,
            "ANSWER_SUBMISSION",
            &sub_del.id,
            CorrectionActionKind::Delete,
            2,
            now_ts + 5,
        )
        .map_err(map_privacy_err)?;
        let _ = quorum::run_four_cleanup_consumers(
            &mut self.privacy_state,
            &mut ext,
            &wm_sub.id,
            now_ts + 6,
        )
        .map_err(map_privacy_err)?;
        let _ = quorum::run_restore_consumer_ack(
            &mut self.privacy_state,
            &mut ext,
            &wm_sub.id,
            now_ts + 7,
        )
        .map_err(map_privacy_err)?;

        // 3) Start `delete_global_profile` and leave it DELETION_PENDING (0 lanes)
        //    to prove B22-01 replay never prematurely promotes to DELETED.
        let owner_actor = VerifiedPrivacyActor::from_subject_session(
            &owner_id,
            "dev23.sess.owner",
            1,
            1,
            1,
            "GLOBAL_OWNER",
            &owner_id,
        );
        let del_prof = correction::delete_global_profile(
            &mut self.privacy_state,
            &mut ext,
            &owner_actor,
            profile.version,
            "dev23.idem.prof.del",
            now_ts + 8,
        )
        .map_err(map_privacy_err)?;
        let gen1_profile_watermark_id = del_prof["watermark_id"]
            .as_str()
            .ok_or_else(|| RestoreBudgetError::PrivacyDomain("MISSING_PROFILE_WM".into()))?
            .to_owned();

        ExternalControlStore::save(storage_root, &ext).map_err(map_privacy_err)?;
        self.privacy_storage_root = Some(storage_root.to_string_lossy().into_owned());
        self.unknown_effect_ids = self
            .privacy_state
            .jobs
            .unknown_effect_ids
            .iter()
            .cloned()
            .collect();

        Ok(RestoreDrillFixtureIds {
            tenant_id,
            owner_subject_id: owner_id,
            admin_subject_id: admin_id,
            revoked_grant_id: delegated_grant_id,
            live_submission_id: sub_live.id,
            deleted_submission_id: sub_del.id,
            deleted_profile_id: profile.profile_id,
            unknown_effect_id,
            gen1_submission_watermark_id: wm_sub.id,
            gen1_profile_watermark_id,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn execute_postcold_restore(
        &mut self,
        storage_root: &Path,
        snapshot_id: &str,
        case_id: &str,
        lease_id: &str,
        authority_kind: RecoveryAuthorityKind,
        pinned_ack_public_key_b64: Option<String>,
        now_ts: i64,
    ) -> Result<Value, RestoreBudgetError> {
        validate_recovery_authority(authority_kind)?;
        privacy_store::validate_opaque_id(case_id).map_err(map_privacy_err)?;
        privacy_store::validate_opaque_id(lease_id).map_err(map_privacy_err)?;

        // Immediately seal into post-cold locked mode BEFORE touching external control.
        self.cold_restore_ever_started = true;
        self.state = RecoveryStateKind::RestoreLocked;
        self.all_mandatory_targets_verified = false;
        self.completed_case_stored = false;
        self.final_receipt_fence_matches = false;
        self.privacy_and_unknown_barriers_clear = false;
        self.verified_ack = None;
        self.valid_recovery_ready_ack_generation = None;

        let (ext, privacy_summary) = restore::restore_from_snapshot(
            &mut self.privacy_state,
            &mut self.authority_state,
            storage_root,
            snapshot_id,
            now_ts,
        )
        .map_err(map_privacy_err)?;

        let required_targets: Vec<MandatoryTargetSummary> = self
            .privacy_state
            .restore_barrier
            .required_restore_targets
            .iter()
            .map(|req| MandatoryTargetSummary {
                scope_key: req.scope.scope_key(),
                target_kind: req.target_kind.clone(),
                target_id: req.target_id.clone(),
                action: action_label(req.action).to_owned(),
                required_target_revision: req.required_target_revision,
                required_restore_generation: req.required_restore_generation,
                required_watermark_id: req.required_watermark_id.clone(),
            })
            .collect();
        let target_set_sha256 = compute_target_set_sha256(&required_targets)?;

        self.generation = ext.current_restore_generation;
        self.fence = ext.fence_token;
        self.case_id = Some(case_id.to_owned());
        self.lease_id = Some(lease_id.to_owned());
        self.active_snapshot_id = Some(snapshot_id.to_owned());
        self.required_targets = required_targets.clone();
        self.target_set_sha256 = Some(target_set_sha256.clone());
        self.unknown_effect_ids = self
            .privacy_state
            .jobs
            .unknown_effect_ids
            .iter()
            .cloned()
            .collect();
        self.pinned_ack_public_key_b64 = pinned_ack_public_key_b64;
        self.privacy_storage_root = Some(storage_root.to_string_lossy().into_owned());

        Ok(json!({
            "restored": true,
            "state": self.state,
            "generation": self.generation,
            "fence": self.fence,
            "case_id": self.case_id,
            "lease_id": self.lease_id,
            "cold_restore_ever_started": self.cold_restore_ever_started,
            "target_set_sha256": target_set_sha256,
            "required_targets": required_targets,
            "unknown_effect_ids": self.unknown_effect_ids,
            "privacy_restore": privacy_summary,
            "projection": self.projection(),
        }))
    }

    pub fn run_restore_consumer_lanes(
        &mut self,
        storage_root: &Path,
        watermark_id: &str,
        include_restore_lane: bool,
        now_ts: i64,
    ) -> Result<Value, RestoreBudgetError> {
        let mut ext = ExternalControlStore::load_strict(storage_root).map_err(map_privacy_err)?;
        let _ = quorum::run_four_cleanup_consumers(
            &mut self.privacy_state,
            &mut ext,
            watermark_id,
            now_ts,
        )
        .map_err(map_privacy_err)?;
        if include_restore_lane {
            let _ = quorum::run_restore_consumer_ack(
                &mut self.privacy_state,
                &mut ext,
                watermark_id,
                now_ts + 1,
            )
            .map_err(map_privacy_err)?;
        }
        ExternalControlStore::save(storage_root, &ext).map_err(map_privacy_err)?;
        quorum::evaluate_quorum(&self.privacy_state, &ext, watermark_id, true)
            .map_err(map_privacy_err)
    }

    pub fn seal_arbitrary_watermark_for_negative_test(
        &mut self,
        storage_root: &Path,
        tenant_id: &str,
        target_id: &str,
        now_ts: i64,
    ) -> Result<String, RestoreBudgetError> {
        let mut ext = ExternalControlStore::load_strict(storage_root).map_err(map_privacy_err)?;
        let scope = crate::privacy::model::PrivacyScope::Tenant {
            tenant_id: tenant_id.to_owned(),
        };
        let wm = quorum::seal_watermark_manifest(
            &mut self.privacy_state,
            &mut ext,
            &scope,
            "ANSWER_SUBMISSION",
            target_id,
            CorrectionActionKind::Delete,
            1,
            now_ts,
        )
        .map_err(map_privacy_err)?;
        let _ = quorum::run_four_cleanup_consumers(
            &mut self.privacy_state,
            &mut ext,
            &wm.id,
            now_ts + 1,
        )
        .map_err(map_privacy_err)?;
        let _ = quorum::run_restore_consumer_ack(
            &mut self.privacy_state,
            &mut ext,
            &wm.id,
            now_ts + 2,
        )
        .map_err(map_privacy_err)?;
        ExternalControlStore::save(storage_root, &ext).map_err(map_privacy_err)?;
        Ok(wm.id)
    }

    /// Verifies ALL mandatory DEV-22-R1 restore targets at the current generation
    /// and transitions `RestoreLocked -> ReopenPending`. Readiness stays CLOSED
    /// until `complete_postcold_reopen` verifies a current signed `RecoveryReadyAck`.
    pub fn advance_to_reopen_pending(
        &mut self,
        storage_root: &Path,
        watermark_hint: Option<&str>,
        now_ts: i64,
    ) -> Result<Value, RestoreBudgetError> {
        if !self.cold_restore_ever_started || self.generation == 0 || self.fence == 0 {
            return Err(RestoreBudgetError::RestoreLocked("NOT_IN_POSTCOLD".into()));
        }
        let ext = ExternalControlStore::load_strict(storage_root).map_err(map_privacy_err)?;
        if ext.current_restore_generation != self.generation || ext.fence_token != self.fence {
            self.state = RecoveryStateKind::RestoreLocked;
            return Err(RestoreBudgetError::StaleGeneration(
                "CONTROL_GENERATION_MISMATCH".into(),
            ));
        }

        let privacy_reopen = restore::attempt_restore_reopen(
            &mut self.privacy_state,
            &ext,
            watermark_hint,
            now_ts,
        )
        .map_err(map_privacy_err)?;

        self.state = RecoveryStateKind::ReopenPending;
        self.all_mandatory_targets_verified = true;
        self.completed_case_stored = true;
        self.privacy_and_unknown_barriers_clear = true;
        self.final_receipt_fence_matches = false;
        self.verified_ack = None;
        self.valid_recovery_ready_ack_generation = None;

        Ok(json!({
            "state": self.state,
            "generation": self.generation,
            "fence": self.fence,
            "all_mandatory_targets_verified": true,
            "ready": false,
            "target_set_sha256": self.target_set_sha256,
            "privacy_reopen": privacy_reopen,
            "projection": self.projection(),
        }))
    }

    /// Completes post-cold reopen ONLY when all DEV-22-R1 mandatory targets pass
    /// exact 5-lane quorum for the current generation AND the Ed25519
    /// `SignedRecoveryReadyAck` matches `(generation, fence, case_id, target_set_sha256)`.
    pub fn complete_postcold_reopen(
        &mut self,
        storage_root: &Path,
        ack: SignedRecoveryReadyAck,
        authority_kind: RecoveryAuthorityKind,
        watermark_hint: Option<&str>,
        now_ts: i64,
    ) -> Result<Value, RestoreBudgetError> {
        validate_recovery_authority(authority_kind)?;
        if !self.cold_restore_ever_started || self.generation == 0 || self.fence == 0 {
            return Err(RestoreBudgetError::RestoreLocked("NOT_IN_POSTCOLD".into()));
        }
        let case_id = self
            .case_id
            .clone()
            .ok_or_else(|| RestoreBudgetError::RestoreLocked("MISSING_CASE_ID".into()))?;
        let target_set_sha256 = self
            .target_set_sha256
            .clone()
            .ok_or_else(|| RestoreBudgetError::RestoreLocked("MISSING_TARGET_SET".into()))?;

        let ext = ExternalControlStore::load_strict(storage_root).map_err(map_privacy_err)?;
        if ext.current_restore_generation != self.generation || ext.fence_token != self.fence {
            self.state = RecoveryStateKind::RestoreLocked;
            return Err(RestoreBudgetError::StaleGeneration(
                "CONTROL_GENERATION_MISMATCH".into(),
            ));
        }

        // Re-verify ALL mandatory targets (preserving B22-02) before accepting ACK.
        let privacy_reopen = restore::attempt_restore_reopen(
            &mut self.privacy_state,
            &ext,
            watermark_hint,
            now_ts,
        )
        .map_err(map_privacy_err)?;

        // Verify cryptographic Ed25519 SignedRecoveryReadyAck against exact generation/fence/targets.
        if let Err(err) = verify_recovery_ready_ack(
            &ack,
            self.pinned_ack_public_key_b64.as_deref(),
            self.generation,
            self.fence,
            &case_id,
            &target_set_sha256,
        ) {
            self.state = RecoveryStateKind::ReopenPending;
            self.all_mandatory_targets_verified = true;
            self.completed_case_stored = true;
            self.privacy_and_unknown_barriers_clear = true;
            self.final_receipt_fence_matches = false;
            self.verified_ack = None;
            self.valid_recovery_ready_ack_generation = None;
            return Err(err);
        }

        self.state = RecoveryStateKind::Normal;
        self.all_mandatory_targets_verified = true;
        self.completed_case_stored = true;
        self.final_receipt_fence_matches = true;
        self.privacy_and_unknown_barriers_clear = true;
        self.verified_ack = Some(ack);
        self.valid_recovery_ready_ack_generation = Some(self.generation);

        Ok(json!({
            "reopened": true,
            "state": self.state,
            "generation": self.generation,
            "fence": self.fence,
            "case_id": case_id,
            "target_set_sha256": target_set_sha256,
            "cold_restore_ever_started": true,
            "unknown_effects_preserved": true,
            "privacy_reopen": privacy_reopen,
            "projection": self.projection(),
        }))
    }

    pub fn inspect_restored_invariants(&self) -> RestoredInvariantsSummary {
        let revoked_grant_statuses = self
            .authority_state
            .grants
            .iter()
            .map(|(id, g)| {
                let s = match g.status {
                    Status::Active => "ACTIVE",
                    Status::Revoked => "REVOKED",
                };
                (id.clone(), s.to_owned())
            })
            .collect();

        let submission_states = self
            .privacy_state
            .submissions
            .iter()
            .map(|(id, s)| {
                let label = match s.state {
                    SubmissionState::Current => "CURRENT",
                    SubmissionState::Corrected => "CORRECTED",
                    SubmissionState::DeletionPending => "DELETION_PENDING",
                    SubmissionState::Deleted => "DELETED",
                };
                (id.clone(), label.to_owned())
            })
            .collect();

        let deleted_submission_fields_wiped = self
            .privacy_state
            .submissions
            .values()
            .filter(|s| matches!(s.state, SubmissionState::DeletionPending | SubmissionState::Deleted))
            .all(|s| s.answer_text.is_none() && s.internal_custody_note.is_none());

        let profile_states = self
            .privacy_state
            .global_profiles
            .iter()
            .map(|(id, p)| {
                let label = match p.state {
                    GlobalProfileState::Private => "PRIVATE",
                    GlobalProfileState::Published => "PUBLISHED",
                    GlobalProfileState::DeletionPending => "DELETION_PENDING",
                    GlobalProfileState::Deleted => "DELETED",
                };
                (id.clone(), label.to_owned())
            })
            .collect();

        let profile_fields_wiped = self
            .privacy_state
            .global_profiles
            .values()
            .filter(|p| {
                matches!(
                    p.state,
                    GlobalProfileState::DeletionPending | GlobalProfileState::Deleted
                )
            })
            .all(|p| p.display_name.is_none() && p.bio.is_none() && p.context_ids.is_empty());

        RestoredInvariantsSummary {
            state: self.state,
            generation: self.generation,
            fence: self.fence,
            cold_restore_ever_started: self.cold_restore_ever_started,
            revoked_grant_statuses,
            submission_states,
            deleted_submission_fields_wiped,
            profile_states,
            profile_fields_wiped,
            unknown_effect_ids: self
                .privacy_state
                .jobs
                .unknown_effect_ids
                .iter()
                .cloned()
                .collect(),
            required_targets: self.required_targets.clone(),
            tombstone_count: self.privacy_state.tombstones.len(),
        }
    }
}

const AUTHORITATIVE_RECOVERY_STORE_KEYS: &[&str] = &[
    "state",
    "generation",
    "fence",
    "case_id",
    "lease_id",
    "cold_restore_ever_started",
    "active_snapshot_id",
    "target_set_sha256",
    "required_targets",
    "all_mandatory_targets_verified",
    "completed_case_stored",
    "final_receipt_fence_matches",
    "privacy_and_unknown_barriers_clear",
    "unknown_effect_ids",
    "verified_ack",
    "valid_recovery_ready_ack_generation",
    "privacy_storage_root",
    "authority_state",
    "privacy_state",
];

/// Authoritative server-side verifier for `B23-02` readiness consumption.
///
/// Strictly rejects raw `RecoverySnapshot` / `RecoveryProjection` DTO JSON,
/// requires an independent `ColdRecoveryTrustRegistry` file, validates exact
/// Genesis invariants without `RecoveryReadyAck`, and for ANY post-cold state
/// re-verifies unrolled `ExternalControlStore`, mandatory target digests,
/// 5-lane current-generation quorum, `UNKNOWN` effect preservation, and the
/// Ed25519 `SignedRecoveryReadyAck` pinned to `recovery_trust_path`.
pub fn verify_authoritative_recovery_state(
    state_path: &Path,
    recovery_trust_path: &Path,
) -> Result<RecoveryProjection, RestoreBudgetError> {
    validate_safe_regular_file(state_path)?;
    let trust = load_pinned_cold_recovery_trust(recovery_trust_path)?;

    let bytes = fs::read(state_path)
        .map_err(|_| RestoreBudgetError::ControlUnavailable("RECOVERY_STATE_READ".into()))?;
    let raw_value: Value = serde_json::from_slice(&bytes)
        .map_err(|_| RestoreBudgetError::ControlUnavailable("RECOVERY_STATE_CORRUPT".into()))?;
    let obj = raw_value.as_object().ok_or_else(|| {
        RestoreBudgetError::ControlUnavailable("NON_AUTHORITATIVE_RECOVERY_STATE".into())
    })?;
    for required_key in AUTHORITATIVE_RECOVERY_STORE_KEYS {
        if !obj.contains_key(*required_key) {
            return Err(RestoreBudgetError::ControlUnavailable(
                "NON_AUTHORITATIVE_RECOVERY_STATE".into(),
            ));
        }
    }

    let store: RecoveryControlStore = serde_json::from_slice(&bytes)
        .map_err(|_| RestoreBudgetError::ControlUnavailable("RECOVERY_STATE_CORRUPT".into()))?;

    let any_postcold_indicator = store.cold_restore_ever_started
        || store.generation > 0
        || store.fence > 0
        || store.state != RecoveryStateKind::Normal
        || store.case_id.is_some()
        || store.lease_id.is_some()
        || !store.required_targets.is_empty()
        || store.verified_ack.is_some()
        || store.all_mandatory_targets_verified
        || store.completed_case_stored
        || store.final_receipt_fence_matches
        || !store.unknown_effect_ids.is_empty()
        || store.valid_recovery_ready_ack_generation.is_some()
        || store.active_snapshot_id.is_some()
        || store.target_set_sha256.is_some();

    if !any_postcold_indicator {
        if store.privacy_state.restore_barrier.status != RestoreBarrierStatus::Normal
            || store.privacy_state.restore_barrier.fence_token != 0
            || !store
                .privacy_state
                .restore_barrier
                .required_restore_targets
                .is_empty()
        {
            return Err(RestoreBudgetError::GenesisResetForbidden);
        }
        return Ok(RecoveryProjection {
            state: RecoveryStateKind::Normal,
            generation: 0,
            fence: 0,
            case_id: None,
            lease_id: None,
            cold_restore_ever_started: false,
            all_mandatory_targets_verified: false,
            completed_case_stored: false,
            final_receipt_fence_matches: false,
            valid_recovery_ready_ack_generation: None,
            privacy_and_unknown_barriers_clear: true,
        });
    }

    if !store.cold_restore_ever_started || store.generation == 0 || store.fence == 0 {
        return Err(RestoreBudgetError::ControlUnavailable(
            "CONTRADICTORY_POSTCOLD_HISTORY".into(),
        ));
    }

    let case_id = store
        .case_id
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| RestoreBudgetError::RestoreLocked("MISSING_CASE_ID".into()))?;
    let lease_id = store
        .lease_id
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| RestoreBudgetError::RestoreLocked("MISSING_LEASE_ID".into()))?;
    let expected_target_sha = store
        .target_set_sha256
        .as_deref()
        .filter(|s| s.len() == 64)
        .ok_or_else(|| RestoreBudgetError::TargetMismatch("MISSING_TARGET_SET_SHA".into()))?;
    if store.required_targets.is_empty() {
        return Err(RestoreBudgetError::QuorumIncomplete(
            "EMPTY_REQUIRED_TARGETS".into(),
        ));
    }
    let storage_root_str = store
        .privacy_storage_root
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| RestoreBudgetError::ControlUnavailable("MISSING_STORAGE_ROOT".into()))?;
    let storage_root = Path::new(storage_root_str);
    validate_safe_path(storage_root)?;

    let ext = ExternalControlStore::load_strict(storage_root).map_err(map_privacy_err)?;
    if ext.current_restore_generation != store.generation {
        return Err(RestoreBudgetError::StaleGeneration(
            "EXT_GENERATION_MISMATCH".into(),
        ));
    }
    if ext.fence_token != store.fence {
        return Err(RestoreBudgetError::StaleGeneration(
            "EXT_FENCE_MISMATCH".into(),
        ));
    }
    if store.privacy_state.restore_barrier.restore_generation != store.generation
        || store.privacy_state.restore_barrier.fence_token != store.fence
    {
        return Err(RestoreBudgetError::StaleGeneration(
            "PRIVACY_BARRIER_GEN_MISMATCH".into(),
        ));
    }

    let recomputed_sha = compute_target_set_sha256(&store.required_targets)?;
    if recomputed_sha != expected_target_sha {
        return Err(RestoreBudgetError::TargetMismatch(
            "TARGET_SET_DIGEST_MISMATCH".into(),
        ));
    }

    if store
        .privacy_state
        .restore_barrier
        .required_restore_targets
        .len()
        != store.required_targets.len()
    {
        return Err(RestoreBudgetError::TargetMismatch(
            "REQUIRED_TARGETS_COUNT_MISMATCH".into(),
        ));
    }

    let mut all_targets_confirmed = true;
    for req in &store.required_targets {
        if req.required_restore_generation != store.generation {
            return Err(RestoreBudgetError::StaleGeneration(
                "TARGET_GENERATION_MISMATCH".into(),
            ));
        }
        let matches_barrier = store
            .privacy_state
            .restore_barrier
            .required_restore_targets
            .iter()
            .any(|b| {
                b.required_watermark_id == req.required_watermark_id
                    && b.target_kind == req.target_kind
                    && b.target_id == req.target_id
                    && b.required_target_revision == req.required_target_revision
                    && b.required_restore_generation == store.generation
            });
        if !matches_barrier {
            return Err(RestoreBudgetError::TargetMismatch(
                "TARGET_BARRIER_ENTRY_MISMATCH".into(),
            ));
        }

        let wm = store
            .privacy_state
            .watermarks
            .get(&req.required_watermark_id)
            .or_else(|| {
                ext.watermarks
                    .iter()
                    .rev()
                    .find(|w| w.id == req.required_watermark_id)
            })
            .ok_or_else(|| RestoreBudgetError::TargetMismatch("MISSING_TARGET_WATERMARK".into()))?;

        let summary = quorum::evaluate_quorum(
            &store.privacy_state,
            &ext,
            &req.required_watermark_id,
            true,
        )
        .map_err(map_privacy_err)?;

        let has_current_restore_ack = ext
            .external_acks
            .iter()
            .chain(store.privacy_state.acks.iter())
            .any(|ack| {
                ack.watermark_id == req.required_watermark_id
                    && ack.lane == ConsumerLane::Restore
                    && ack.store_generation == ext.current_restore_generation
                    && ack.manifest_digest == wm.manifest_digest
            });

        if summary["confirmed"].as_bool() != Some(true) || !has_current_restore_ack {
            all_targets_confirmed = false;
        }
    }

    let mut stored_unknowns = store.unknown_effect_ids.clone();
    stored_unknowns.sort();
    stored_unknowns.dedup();
    let privacy_unknowns: Vec<String> = store
        .privacy_state
        .jobs
        .unknown_effect_ids
        .iter()
        .cloned()
        .collect();
    let unknown_effects_intact = stored_unknowns == privacy_unknowns;

    if store.state != RecoveryStateKind::Normal {
        return Ok(RecoveryProjection {
            state: store.state,
            generation: store.generation,
            fence: store.fence,
            case_id: Some(case_id.to_owned()),
            lease_id: Some(lease_id.to_owned()),
            cold_restore_ever_started: true,
            all_mandatory_targets_verified: all_targets_confirmed,
            completed_case_stored: store.completed_case_stored && all_targets_confirmed,
            final_receipt_fence_matches: false,
            valid_recovery_ready_ack_generation: None,
            privacy_and_unknown_barriers_clear: false,
        });
    }

    if !all_targets_confirmed {
        return Err(RestoreBudgetError::QuorumIncomplete(
            "MANDATORY_TARGETS_UNCONFIRMED".into(),
        ));
    }
    if store.privacy_state.restore_barrier.status != RestoreBarrierStatus::Normal
        || !store.privacy_state.restore_barrier.ready_acknowledged
    {
        return Err(RestoreBudgetError::RestoreLocked(
            "PRIVACY_BARRIER_NOT_OPEN".into(),
        ));
    }
    if !store.completed_case_stored
        || !store.final_receipt_fence_matches
        || !store.all_mandatory_targets_verified
        || !store.privacy_and_unknown_barriers_clear
        || !unknown_effects_intact
    {
        return Err(RestoreBudgetError::RestoreLocked(
            "POSTCOLD_INVARIANTS_INCOMPLETE".into(),
        ));
    }

    let ack = store
        .verified_ack
        .as_ref()
        .ok_or_else(|| RestoreBudgetError::InvalidSignature("MISSING_RECOVERY_READY_ACK".into()))?;
    if ack.public_key_b64 != trust.public_key_b64 {
        return Err(RestoreBudgetError::InvalidSignature(
            "UNTRUSTED_ACK_KEY".into(),
        ));
    }
    verify_recovery_ready_ack(
        ack,
        Some(&trust.public_key_b64),
        store.generation,
        store.fence,
        case_id,
        expected_target_sha,
    )?;
    if store.valid_recovery_ready_ack_generation != Some(store.generation) {
        return Err(RestoreBudgetError::StaleGeneration(
            "ACK_GEN_STATE_MISMATCH".into(),
        ));
    }

    Ok(RecoveryProjection {
        state: RecoveryStateKind::Normal,
        generation: store.generation,
        fence: store.fence,
        case_id: Some(case_id.to_owned()),
        lease_id: Some(lease_id.to_owned()),
        cold_restore_ever_started: true,
        all_mandatory_targets_verified: true,
        completed_case_stored: true,
        final_receipt_fence_matches: true,
        valid_recovery_ready_ack_generation: Some(store.generation),
        privacy_and_unknown_barriers_clear: true,
    })
}

// ============================================================================
// 2. Operations Budget Calculator (6 Infra Lines, 3000 RUB Monthly Cap)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InfraBudgetLines {
    pub compute_rub: u64,
    pub storage_rub: u64,
    pub backup_rub: u64,
    pub diagnostics_rub: u64,
    pub domain_rub: u64,
    pub reserve_rub: u64,
}

impl InfraBudgetLines {
    pub fn baseline_proposed() -> Self {
        Self {
            compute_rub: 1400,
            storage_rub: 400,
            backup_rub: 250,
            diagnostics_rub: 200,
            domain_rub: 150,
            reserve_rub: 600,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SeparateNonInfraLines {
    pub ai_api_rub: u64,
    pub taxes_rub: u64,
    pub legal_rub: u64,
}

/// Closed flat input contract for `genezis-core ops budget --input ABS_JSON`.
/// All values are unsigned RUB so separate lines can never offset/reduce infra total.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperationsBudgetInput {
    pub compute_rub: u64,
    pub storage_rub: u64,
    pub backup_rub: u64,
    pub diagnostics_rub: u64,
    pub domain_rub: u64,
    pub reserve_rub: u64,
    #[serde(default)]
    pub ai_api_rub: u64,
    #[serde(default)]
    pub taxes_rub: u64,
    #[serde(default)]
    pub legal_rub: u64,
}

impl OperationsBudgetInput {
    pub fn baseline_3000() -> Self {
        let base = InfraBudgetLines::baseline_proposed();
        Self {
            compute_rub: base.compute_rub,
            storage_rub: base.storage_rub,
            backup_rub: base.backup_rub,
            diagnostics_rub: base.diagnostics_rub,
            domain_rub: base.domain_rub,
            reserve_rub: base.reserve_rub,
            ai_api_rub: 0,
            taxes_rub: 0,
            legal_rub: 0,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct BudgetEvaluationReport {
    pub cap_rub: u64,
    pub infra_line_count: usize,
    pub infra_lines: InfraBudgetLines,
    pub infra_total_rub: u64,
    pub within_cap: bool,
    pub over_cap_by_rub: u64,
    pub remaining_headroom_rub: u64,
    pub separate_lines: SeparateNonInfraLines,
    pub separate_total_rub: u64,
    pub separate_excluded_from_infra_cap: bool,
    pub procurement_authorized: bool,
    pub status: String,
}

pub fn evaluate_budget(
    input: &OperationsBudgetInput,
) -> Result<BudgetEvaluationReport, RestoreBudgetError> {
    let infra_total_rub = input
        .compute_rub
        .checked_add(input.storage_rub)
        .and_then(|v| v.checked_add(input.backup_rub))
        .and_then(|v| v.checked_add(input.diagnostics_rub))
        .and_then(|v| v.checked_add(input.domain_rub))
        .and_then(|v| v.checked_add(input.reserve_rub))
        .ok_or_else(|| RestoreBudgetError::InvalidInput("INFRA_BUDGET_OVERFLOW".into()))?;

    let separate_total_rub = input
        .ai_api_rub
        .checked_add(input.taxes_rub)
        .and_then(|v| v.checked_add(input.legal_rub))
        .ok_or_else(|| RestoreBudgetError::InvalidInput("SEPARATE_BUDGET_OVERFLOW".into()))?;

    let within_cap = infra_total_rub <= MONTHLY_INFRA_CAP_RUB;
    let over_cap_by_rub = infra_total_rub.saturating_sub(MONTHLY_INFRA_CAP_RUB);
    let remaining_headroom_rub = MONTHLY_INFRA_CAP_RUB.saturating_sub(infra_total_rub);

    Ok(BudgetEvaluationReport {
        cap_rub: MONTHLY_INFRA_CAP_RUB,
        infra_line_count: 6,
        infra_lines: InfraBudgetLines {
            compute_rub: input.compute_rub,
            storage_rub: input.storage_rub,
            backup_rub: input.backup_rub,
            diagnostics_rub: input.diagnostics_rub,
            domain_rub: input.domain_rub,
            reserve_rub: input.reserve_rub,
        },
        infra_total_rub,
        within_cap,
        over_cap_by_rub,
        remaining_headroom_rub,
        separate_lines: SeparateNonInfraLines {
            ai_api_rub: input.ai_api_rub,
            taxes_rub: input.taxes_rub,
            legal_rub: input.legal_rub,
        },
        separate_total_rub,
        separate_excluded_from_infra_cap: true,
        procurement_authorized: false,
        status: if within_cap {
            "WITHIN_CAP".to_owned()
        } else {
            "OVER_CAP_EXPANSION_PAUSED".to_owned()
        },
    })
}

pub fn evaluate_budget_json(json_bytes: &[u8]) -> Result<BudgetEvaluationReport, RestoreBudgetError> {
    let input: OperationsBudgetInput = serde_json::from_slice(json_bytes)
        .map_err(|_| RestoreBudgetError::InvalidInput("INVALID_BUDGET_JSON".into()))?;
    evaluate_budget(&input)
}

// ============================================================================
// 3. Operational Launch Gates Evaluator
// ============================================================================

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GateStatus {
    Ready,
    NotReady,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LaunchGateInputs {
    pub functional_checks_passed: bool,
    pub operator_authorized: bool,
    pub region_authorized: bool,
    pub provider_authorized: bool,
    pub real_spend_authorized: bool,
    pub real_data_authorized: bool,
    pub pilot_live_admission_authorized: bool,
    pub external_effects_authorized: bool,
    pub independent_audit_1_passed: bool,
    pub independent_audit_2_passed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct LaunchGateEntry {
    pub gate: String,
    pub status: GateStatus,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct LaunchGatesReport {
    pub gates: Vec<LaunchGateEntry>,
    pub all_pilot_gates_ready: bool,
    pub blocking_gates: Vec<String>,
    /// Includes prerequisites outside the seven authorization gates.
    #[serde(default)]
    pub production_blockers: Vec<String>,
    pub functional_runtime_status: String,
    pub pilot_production_status: String,
    pub achieved_level: String,
    pub production_ready: bool,
    pub external_effects_enabled: bool,
}

pub fn evaluate_launch_gates(inputs: &LaunchGateInputs) -> LaunchGatesReport {
    let specs = [
        (
            "operator",
            inputs.operator_authorized,
            "OPERATOR_NOT_ASSIGNED",
        ),
        ("region", inputs.region_authorized, "REGION_NOT_CONFIRMED"),
        (
            "provider",
            inputs.provider_authorized,
            "PROVIDER_NOT_VERIFIED",
        ),
        (
            "real_spend",
            inputs.real_spend_authorized,
            "SPEND_NOT_AUTHORIZED",
        ),
        (
            "real_data",
            inputs.real_data_authorized,
            "REAL_DATA_NOT_AUTHORIZED",
        ),
        (
            "pilot_live_admission",
            inputs.pilot_live_admission_authorized,
            "PILOT_LIVE_ADMISSION_CLOSED",
        ),
        (
            "external_effects",
            inputs.external_effects_authorized,
            "EXTERNAL_EFFECTS_DISABLED",
        ),
    ];

    let mut gates = Vec::with_capacity(specs.len());
    let mut blocking_gates = Vec::new();
    for (name, ok, not_ready_reason) in specs {
        let status = if ok {
            GateStatus::Ready
        } else {
            blocking_gates.push(name.to_owned());
            GateStatus::NotReady
        };
        gates.push(LaunchGateEntry {
            gate: name.to_owned(),
            status,
            reason: if ok {
                "AUTHORIZED".to_owned()
            } else {
                not_ready_reason.to_owned()
            },
        });
    }

    let all_pilot_gates_ready = blocking_gates.is_empty();
    let mut production_blockers = blocking_gates.clone();
    for (name, passed) in [
        ("functional_checks", inputs.functional_checks_passed),
        ("independent_audit_1", inputs.independent_audit_1_passed),
        ("independent_audit_2", inputs.independent_audit_2_passed),
    ] {
        if !passed {
            production_blockers.push(name.to_owned());
        }
    }
    let production_ready = production_blockers.is_empty();

    let functional_runtime_status = if inputs.functional_checks_passed {
        "FUNCTIONAL_RUNTIME_READY".to_owned()
    } else {
        "FUNCTIONAL_RUNTIME_NOT_READY".to_owned()
    };
    let pilot_production_status = if production_ready {
        "PRODUCTION_OR_PILOT_READY".to_owned()
    } else {
        "PRODUCTION_OR_PILOT_NOT_READY".to_owned()
    };

    LaunchGatesReport {
        gates,
        all_pilot_gates_ready,
        blocking_gates,
        production_blockers,
        functional_runtime_status,
        pilot_production_status,
        achieved_level: "NONE".to_owned(),
        production_ready,
        external_effects_enabled: production_ready && inputs.external_effects_authorized,
    }
}

pub fn evaluate_launch_gates_json(json_bytes: &[u8]) -> Result<LaunchGatesReport, RestoreBudgetError> {
    let inputs: LaunchGateInputs = serde_json::from_slice(json_bytes)
        .map_err(|_| RestoreBudgetError::InvalidInput("INVALID_LAUNCH_GATES_JSON".into()))?;
    Ok(evaluate_launch_gates(&inputs))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "dev23-restore-budget-{tag}-{}-{}",
            std::process::id(),
            privacy_store::fresh_id("dir").unwrap()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn postcold_restore_enforces_b22_01_b22_02_signed_ack_and_no_genesis_reset() {
        let root = temp_dir("postcold");
        let state_path = root.join("recovery-state.json");
        let storage_root = root.join("privacy-storage");
        let now = 1_700_000_000_i64;
        let ack_seed = [0x42u8; 32];
        let ack_pk_b64 = STANDARD.encode(SigningKey::from_bytes(&ack_seed).verifying_key().to_bytes());

        // 1. Genesis starts Normal / fence 0 / cold_restore_ever_started = false.
        let mut store = RecoveryControlStore::genesis();
        let genesis_proj = store.projection();
        assert_eq!(genesis_proj.state, RecoveryStateKind::Normal);
        assert_eq!(genesis_proj.fence, 0);
        assert!(!genesis_proj.cold_restore_ever_started);

        // 2. Seed drill fixture & capture snapshot.
        let ids = store
            .seed_restore_drill_fixture(&storage_root, "snap-dev23-1", now)
            .unwrap();

        // 3. Reject non-cold authorities (Tenant / Primary OP / ColdReceipt escalations).
        assert!(matches!(
            store.execute_postcold_restore(
                &storage_root,
                "snap-dev23-1",
                "case.1",
                "lease.1",
                RecoveryAuthorityKind::TenantSession,
                Some(ack_pk_b64.clone()),
                now + 20,
            ),
            Err(RestoreBudgetError::AuthorityBoundaryViolation(_))
        ));
        assert!(matches!(
            reject_cold_receipt_authority_escalation("ConfigApply"),
            Err(RestoreBudgetError::AuthorityBoundaryViolation(_))
        ));

        // 4. Execute post-cold restore -> RESTORE_LOCKED, gen 2, fence 1, 2 mandatory targets.
        let restored = store
            .execute_postcold_restore(
                &storage_root,
                "snap-dev23-1",
                "case.dev23.1",
                "lease.dev23.1",
                RecoveryAuthorityKind::ColdRestoreController,
                Some(ack_pk_b64.clone()),
                now + 25,
            )
            .unwrap();
        assert_eq!(restored["state"], "RESTORE_LOCKED");
        assert_eq!(store.generation, 2);
        assert_eq!(store.fence, 1);
        assert!(store.cold_restore_ever_started);
        assert_eq!(store.required_targets.len(), 2);
        store.save(&state_path).unwrap();

        // 5. Genesis reset is permanently forbidden (in memory AND on save).
        assert_eq!(
            store.attempt_reset_to_genesis(),
            Err(RestoreBudgetError::GenesisResetForbidden)
        );
        let forged_genesis = RecoveryControlStore::genesis();
        assert_eq!(
            forged_genesis.save(&state_path),
            Err(RestoreBudgetError::GenesisResetForbidden)
        );

        // 6. Verify zero resurrection + B22-01 (profile stays DELETION_PENDING until 5th ACK).
        let inv_locked = store.inspect_restored_invariants();
        assert_eq!(
            inv_locked.revoked_grant_statuses.get(&ids.revoked_grant_id).map(String::as_str),
            Some("REVOKED")
        );
        assert_eq!(
            inv_locked.submission_states.get(&ids.deleted_submission_id).map(String::as_str),
            Some("DELETED")
        );
        assert_eq!(
            inv_locked.profile_states.get(&ids.deleted_profile_id).map(String::as_str),
            Some("DELETION_PENDING")
        );
        assert!(inv_locked.deleted_submission_fields_wiped);
        assert!(inv_locked.profile_fields_wiped);
        assert!(inv_locked.unknown_effect_ids.contains(&ids.unknown_effect_id));

        // 7. Arbitrary watermark substitution fails (B22-02).
        let bogus_wm = store
            .seal_arbitrary_watermark_for_negative_test(
                &storage_root,
                &ids.tenant_id,
                "sub.bogus",
                now + 30,
            )
            .unwrap();
        assert!(store
            .advance_to_reopen_pending(&storage_root, Some(&bogus_wm), now + 31)
            .is_err());

        // 8. Complete 5 lanes on submission target, ONLY 4 lanes on profile target -> denied, profile still DELETION_PENDING.
        let wm_sub = store
            .required_targets
            .iter()
            .find(|t| t.target_kind == "ANSWER_SUBMISSION")
            .unwrap()
            .required_watermark_id
            .clone();
        let wm_prof = store
            .required_targets
            .iter()
            .find(|t| t.target_kind == "GLOBAL_PROFILE")
            .unwrap()
            .required_watermark_id
            .clone();
        store
            .run_restore_consumer_lanes(&storage_root, &wm_sub, true, now + 35)
            .unwrap();
        store
            .run_restore_consumer_lanes(&storage_root, &wm_prof, false, now + 40)
            .unwrap();
        assert_eq!(
            store
                .inspect_restored_invariants()
                .profile_states
                .get(&ids.deleted_profile_id)
                .map(String::as_str),
            Some("DELETION_PENDING")
        );
        assert!(matches!(
            store.advance_to_reopen_pending(&storage_root, Some(&wm_sub), now + 45),
            Err(RestoreBudgetError::QuorumIncomplete(_))
        ));

        // 9. Complete 5th RESTORE lane on profile target -> DELETED + ReopenPending (still NOT ready without signed ACK!).
        store
            .run_restore_consumer_lanes(&storage_root, &wm_prof, true, now + 50)
            .unwrap();
        let inv_after_5 = store.inspect_restored_invariants();
        assert_eq!(
            inv_after_5.profile_states.get(&ids.deleted_profile_id).map(String::as_str),
            Some("DELETED")
        );
        let pending = store
            .advance_to_reopen_pending(&storage_root, None, now + 55)
            .unwrap();
        assert_eq!(pending["state"], "REOPEN_PENDING");
        assert_eq!(pending["ready"], false);
        assert_eq!(store.projection().valid_recovery_ready_ack_generation, None);

        // 10. Stale generation ACK (gen 1) is rejected; wrong key is rejected.
        let target_sha = store.target_set_sha256.clone().unwrap();
        let stale_ack = sign_recovery_ready_ack(
            1,
            store.fence,
            "case.dev23.1",
            &target_sha,
            true,
            "2026-12-06T00:00:00Z",
            "cold-controller-1",
            ack_seed,
        )
        .unwrap();
        assert!(matches!(
            store.complete_postcold_reopen(
                &storage_root,
                stale_ack,
                RecoveryAuthorityKind::ColdRestoreController,
                None,
                now + 60,
            ),
            Err(RestoreBudgetError::StaleGeneration(_))
        ));

        let wrong_key_ack = sign_recovery_ready_ack(
            store.generation,
            store.fence,
            "case.dev23.1",
            &target_sha,
            true,
            "2026-12-06T00:00:00Z",
            "cold-controller-1",
            [0x99u8; 32],
        )
        .unwrap();
        assert!(matches!(
            store.complete_postcold_reopen(
                &storage_root,
                wrong_key_ack,
                RecoveryAuthorityKind::ColdRestoreController,
                None,
                now + 61,
            ),
            Err(RestoreBudgetError::InvalidSignature(_))
        ));

        // 11. Valid current-generation signed RecoveryReadyAck reopens to NORMAL!
        let valid_ack = sign_recovery_ready_ack(
            store.generation,
            store.fence,
            "case.dev23.1",
            &target_sha,
            true,
            "2026-12-06T00:00:00Z",
            "cold-controller-1",
            ack_seed,
        )
        .unwrap();
        let reopened = store
            .complete_postcold_reopen(
                &storage_root,
                valid_ack,
                RecoveryAuthorityKind::ColdRestoreController,
                None,
                now + 65,
            )
            .unwrap();
        assert_eq!(reopened["reopened"], true);
        assert_eq!(reopened["state"], "NORMAL");
        let proj = store.projection();
        assert_eq!(proj.state, RecoveryStateKind::Normal);
        assert!(proj.cold_restore_ever_started);
        assert!(proj.all_mandatory_targets_verified);
        assert!(proj.completed_case_stored);
        assert!(proj.final_receipt_fence_matches);
        assert_eq!(proj.valid_recovery_ready_ack_generation, Some(2));
        assert!(proj.privacy_and_unknown_barriers_clear);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn ft28b_ops_budget_cli_checks_cap_and_arithmetic_before_release() {
        let dir = temp_dir("ft28b");
        let path = dir.join("budget.json");
        let run = |input: &OperationsBudgetInput| {
            fs::write(&path, serde_json::to_vec(input).unwrap()).unwrap();
            crate::core_ops::cli_ops_budget(&path)
        };
        let mut input = OperationsBudgetInput::baseline_3000();
        input.ai_api_rub = 100;
        let ok = run(&input);
        assert_eq!(ok.exit_code, 0);
        let report: BudgetEvaluationReport = serde_json::from_str(&ok.stdout).unwrap();
        assert_eq!(report.infra_total_rub, 3000);
        assert_eq!(report.separate_total_rub, 100);
        assert!(!report.procurement_authorized);
        input.reserve_rub += 1;
        let over = run(&input);
        assert_ne!(over.exit_code, 0);
        let report: BudgetEvaluationReport = serde_json::from_str(&over.stdout).unwrap();
        assert_eq!(report.over_cap_by_rub, 1);
        assert!(!report.within_cap);
        input.compute_rub = u64::MAX;
        let invalid = run(&input);
        assert_ne!(invalid.exit_code, 0);
        assert!(invalid.stdout.is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn budget_calculator_enforces_3000_rub_cap_and_separates_non_infra() {
        let mut base = OperationsBudgetInput::baseline_3000();
        base.ai_api_rub = 1200;
        base.taxes_rub = 500;
        base.legal_rub = 800;
        let ok_report = evaluate_budget(&base).unwrap();
        assert_eq!(ok_report.cap_rub, 3000);
        assert_eq!(ok_report.infra_line_count, 6);
        assert_eq!(ok_report.infra_total_rub, 3000);
        assert!(ok_report.within_cap);
        assert_eq!(ok_report.over_cap_by_rub, 0);
        assert_eq!(ok_report.separate_total_rub, 2500);
        assert!(ok_report.separate_excluded_from_infra_cap);
        assert!(!ok_report.procurement_authorized);
        assert_eq!(ok_report.status, "WITHIN_CAP");

        let mut over = base.clone();
        over.reserve_rub = 601;
        let over_report = evaluate_budget(&over).unwrap();
        assert_eq!(over_report.infra_total_rub, 3001);
        assert!(!over_report.within_cap);
        assert_eq!(over_report.over_cap_by_rub, 1);
        assert_eq!(over_report.status, "OVER_CAP_EXPANSION_PAUSED");
    }

    #[test]
    fn ft28c_launch_cli_reports_missing_audit_even_with_all_permissions() {
        let dir = temp_dir("ft28c");
        let path = dir.join("gates.json");
        let input = LaunchGateInputs {
            functional_checks_passed: true,
            operator_authorized: true,
            region_authorized: true,
            provider_authorized: true,
            real_spend_authorized: true,
            real_data_authorized: true,
            pilot_live_admission_authorized: true,
            external_effects_authorized: true,
            independent_audit_1_passed: true,
            independent_audit_2_passed: false,
        };
        fs::write(&path, serde_json::to_vec(&input).unwrap()).unwrap();
        let out = crate::core_ops::cli_ops_launch_gates(&path);
        fs::remove_dir_all(dir).unwrap();
        assert_eq!(out.exit_code, 0);
        let report: LaunchGatesReport = serde_json::from_str(&out.stdout).unwrap();
        assert!(report.all_pilot_gates_ready);
        assert_eq!(report.production_blockers, ["independent_audit_2"]);
        assert!(!report.production_ready && !report.external_effects_enabled);
    }

    #[test]
    fn launch_gates_stay_not_ready_without_live_authorizations() {
        let report = evaluate_launch_gates(&LaunchGateInputs {
            functional_checks_passed: true,
            ..LaunchGateInputs::default()
        });
        assert_eq!(report.gates.len(), 7);
        assert!(report.gates.iter().all(|g| g.status == GateStatus::NotReady));
        assert!(!report.all_pilot_gates_ready);
        assert_eq!(report.blocking_gates.len(), 7);
        assert_eq!(report.functional_runtime_status, "FUNCTIONAL_RUNTIME_READY");
        assert_eq!(
            report.pilot_production_status,
            "PRODUCTION_OR_PILOT_NOT_READY"
        );
        assert_eq!(report.achieved_level, "NONE");
        assert!(!report.production_ready);
        assert!(!report.external_effects_enabled);
    }

    #[test]
    fn verify_authoritative_recovery_state_rejects_raw_dto_spoofed_booleans_and_wrong_trust() {
        let root = temp_dir("auth-verify");
        let storage_root = root.join("privacy-storage");
        let trust_path = root.join("recovery-trust.json");
        let wrong_trust_path = root.join("wrong-trust.json");
        let genesis_path = root.join("genesis-state.json");
        let raw_dto_path = root.join("raw-dto.json");
        let spoofed_path = root.join("spoofed-state.json");
        let postcold_path = root.join("postcold-state.json");
        let now = 1_700_000_000_i64;

        let ack_seed = [0x51u8; 32];
        let ack_pk_b64 =
            STANDARD.encode(SigningKey::from_bytes(&ack_seed).verifying_key().to_bytes());
        let wrong_pk_b64 =
            STANDARD.encode(SigningKey::from_bytes(&[0x77u8; 32]).verifying_key().to_bytes());

        let trust_doc = json!({
            "trust_domain": COLD_RECOVERY_TRUST_DOMAIN,
            "deployment_id": "dev23.deployment.r1",
            "issuer_id": "cold-controller-1",
            "key_id": "cold-key-1",
            "public_key_b64": ack_pk_b64,
        });
        atomic_write_private_file(&trust_path, &serde_json::to_vec_pretty(&trust_doc).unwrap())
            .unwrap();

        let wrong_trust_doc = json!({
            "trust_domain": COLD_RECOVERY_TRUST_DOMAIN,
            "deployment_id": "dev23.deployment.r1",
            "issuer_id": "cold-controller-other",
            "key_id": "cold-key-2",
            "public_key_b64": wrong_pk_b64,
        });
        atomic_write_private_file(
            &wrong_trust_path,
            &serde_json::to_vec_pretty(&wrong_trust_doc).unwrap(),
        )
        .unwrap();

        // 1. Authoritative Genesis succeeds without RecoveryReadyAck.
        let genesis = RecoveryControlStore::genesis();
        genesis.save(&genesis_path).unwrap();
        let g_proj = verify_authoritative_recovery_state(&genesis_path, &trust_path).unwrap();
        assert_eq!(g_proj.state, RecoveryStateKind::Normal);
        assert_eq!(g_proj.fence, 0);
        assert!(!g_proj.cold_restore_ever_started);
        assert_eq!(g_proj.valid_recovery_ready_ack_generation, None);

        // 2. Raw RecoveryProjection / RecoverySnapshot DTO JSON MUST be rejected!
        atomic_write_private_file(&raw_dto_path, &serde_json::to_vec_pretty(&g_proj).unwrap())
            .unwrap();
        assert!(matches!(
            verify_authoritative_recovery_state(&raw_dto_path, &trust_path),
            Err(RestoreBudgetError::ControlUnavailable(_))
        ));

        // 3. Spoofed post-cold booleans without real ExternalControlStore / quorum MUST fail!
        let mut spoofed = RecoveryControlStore::genesis();
        spoofed.state = RecoveryStateKind::Normal;
        spoofed.generation = 2;
        spoofed.fence = 1;
        spoofed.case_id = Some("case.spoof".into());
        spoofed.lease_id = Some("lease.spoof".into());
        spoofed.cold_restore_ever_started = true;
        spoofed.all_mandatory_targets_verified = true;
        spoofed.completed_case_stored = true;
        spoofed.final_receipt_fence_matches = true;
        spoofed.privacy_and_unknown_barriers_clear = true;
        spoofed.valid_recovery_ready_ack_generation = Some(2);
        spoofed.save(&spoofed_path).unwrap();
        assert!(verify_authoritative_recovery_state(&spoofed_path, &trust_path).is_err());

        // 4. Real post-cold restore: Locked -> ReopenPending -> Normal with independent trust key.
        let mut store = RecoveryControlStore::genesis();
        let _ids = store
            .seed_restore_drill_fixture(&storage_root, "snap-r1-1", now)
            .unwrap();
        store
            .execute_postcold_restore(
                &storage_root,
                "snap-r1-1",
                "case.r1.1",
                "lease.r1.1",
                RecoveryAuthorityKind::ColdRestoreController,
                Some(ack_pk_b64.clone()),
                now + 10,
            )
            .unwrap();
        store.save(&postcold_path).unwrap();

        let locked_proj = verify_authoritative_recovery_state(&postcold_path, &trust_path).unwrap();
        assert_eq!(locked_proj.state, RecoveryStateKind::RestoreLocked);
        assert_eq!(locked_proj.valid_recovery_ready_ack_generation, None);
        assert!(!locked_proj.privacy_and_unknown_barriers_clear);

        let wms: Vec<String> = store
            .required_targets
            .iter()
            .map(|t| t.required_watermark_id.clone())
            .collect();
        for wm in &wms {
            store
                .run_restore_consumer_lanes(&storage_root, wm, true, now + 20)
                .unwrap();
        }
        store
            .advance_to_reopen_pending(&storage_root, None, now + 30)
            .unwrap();
        store.save(&postcold_path).unwrap();

        let pending_proj =
            verify_authoritative_recovery_state(&postcold_path, &trust_path).unwrap();
        assert_eq!(pending_proj.state, RecoveryStateKind::ReopenPending);
        assert_eq!(pending_proj.valid_recovery_ready_ack_generation, None);

        let target_sha = store.target_set_sha256.clone().unwrap();
        let valid_ack = sign_recovery_ready_ack(
            store.generation,
            store.fence,
            "case.r1.1",
            &target_sha,
            true,
            "2026-12-06T08:00:00Z",
            "cold-controller-1",
            ack_seed,
        )
        .unwrap();
        store
            .complete_postcold_reopen(
                &storage_root,
                valid_ack,
                RecoveryAuthorityKind::ColdRestoreController,
                None,
                now + 40,
            )
            .unwrap();
        store.save(&postcold_path).unwrap();

        // Valid independent trust key -> OPEN Normal projection.
        let open_proj = verify_authoritative_recovery_state(&postcold_path, &trust_path).unwrap();
        assert_eq!(open_proj.state, RecoveryStateKind::Normal);
        assert_eq!(open_proj.generation, 2);
        assert_eq!(open_proj.fence, 1);
        assert!(open_proj.cold_restore_ever_started);
        assert!(open_proj.all_mandatory_targets_verified);
        assert!(open_proj.completed_case_stored);
        assert!(open_proj.final_receipt_fence_matches);
        assert_eq!(open_proj.valid_recovery_ready_ack_generation, Some(2));
        assert!(open_proj.privacy_and_unknown_barriers_clear);

        // Wrong independent trust key -> MUST FAIL even though store has its own pinned key!
        assert!(matches!(
            verify_authoritative_recovery_state(&postcold_path, &wrong_trust_path),
            Err(RestoreBudgetError::InvalidSignature(_))
        ));

        // Corrupted signature in saved RecoveryReadyAck -> MUST FAIL!
        let mut tampered = store.clone();
        if let Some(ref mut ack) = tampered.verified_ack {
            ack.signature_b64 = STANDARD.encode([0x11u8; 64]);
        }
        let tampered_path = root.join("tampered-ack.json");
        tampered.save(&tampered_path).unwrap();
        assert!(matches!(
            verify_authoritative_recovery_state(&tampered_path, &trust_path),
            Err(RestoreBudgetError::InvalidSignature(_))
        ));

        let _ = fs::remove_dir_all(&root);
    }
}
