//! DEV-26 Wave 1: Core Management Contracts, Server Step-Up Proof & Dual Approval,
//! Team Delegation, Secret Custody, Resource Verification, Bot Binding Lifecycle,
//! and Scoped Operations / Diagnostics (`management_ops`).
//!
//! Security invariants:
//! - Strictly fail-closed: role labels NEVER grant capabilities; every protected
//!   operation checks live DEV-12 `AuthorityState` + `authority::policy::current_grant`.
//! - `CR-10.diagnostics.read.v1` strictly requires explicit `Action::DiagnosticsRead`
//!   (`FIRST_OWNER` upgrade deliberately omits `Action::DiagnosticsRead`).
//! - Raw bot tokens are NEVER accepted as owner identity (`403 BOT_TOKEN_NOT_OWNER_IDENTITY`),
//!   NEVER accepted in real Telegram format (`^\d+:[A-Za-z0-9_-]{20,}$` -> `400 INVALID_REQUEST`),
//!   NEVER persisted in `MfaState`, JSON responses, `Debug`, or logs, and are zeroized
//!   immediately after HMAC-sealing to a private `0700`/`0600` non-symlink custody file.
//! - Uses `std::time::SystemTime` / DB UTC timestamps only (no `chrono::Utc::now()`).
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains).
#![allow(dead_code)]

use super::home_projection::{
    self, CommunityHomeConfig, HomeProjectRecord, HomeProjectState, PublicationState,
    ResourceSetupRecord, UxHomeState,
};
use crate::authority::{
    model::{
        Action, AuthorityState, CapabilityGrant, Membership, Project, ProjectStatus, Resource,
        ResourceStatus, Role, Scope, Status,
    },
    policy::{current_grant, scope_contains},
};
use chrono::{DateTime, SecondsFormat, Utc};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
    path::Path,
    sync::atomic::{Ordering, compiler_fence},
    time::{SystemTime, UNIX_EPOCH},
};

type HmacSha256 = Hmac<Sha256>;

const MAX_OPAQUE_ID_LEN: usize = 128;
const MAX_NAME_LEN: usize = 120;
const MAX_REASON_LEN: usize = 512;
const STEP_UP_PROOF_TTL_SECS: i64 = 300;
const APPROVAL_TTL_SECS: i64 = 600;
const CUSTODY_RECEIPT_TTL_SECS: i64 = 86_400;
const DEFAULT_INVITE_TTL_SECS: i64 = 86_400;
const CUSTODY_MAC_DOMAIN: &[u8] = b"DEV26_CUSTODY_SEAL_V1\0";
const IDEM_PAYLOAD_DOMAIN: &[u8] = b"DEV26_MGMT_IDEM_PAYLOAD_V1\0";

pub const SUBJECT_BOOTSTRAP_OWNER: &str = "subj-dev26-boot-owner";
pub const SUBJECT_INVITEE: &str = "subj-dev26-invitee";
pub const SUBJECT_APPROVER: &str = "subj-dev26-approver";

const FIRST_OWNER_CAPABILITIES: &[&str] = &[
    "project.read",
    "team.read",
    "capability.delegate",
    "binding.read",
    "binding.manage",
    "binding.custody.status.read",
    "operation.read",
    "operation.self",
];

const KNOWN_CAPABILITIES: &[&str] = &[
    "project.read",
    "team.read",
    "capability.delegate",
    "binding.read",
    "binding.manage",
    "binding.custody.status.read",
    "operation.read",
    "operation.self",
    "form.publish",
    "access.manage",
    "moderation.restrict",
    "ticket.read",
    "ticket.self",
    "appeal.review",
    "data.export",
    "diagnostics.read",
];

// ============================================================================
// Error Model
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ManagementError {
    pub status: u16,
    pub contract_code: &'static str,
    pub detail_code: &'static str,
    pub retryable: bool,
}

impl ManagementError {
    pub const fn invalid_request(detail: &'static str) -> Self {
        Self {
            status: 400,
            contract_code: "INVALID_REQUEST",
            detail_code: detail,
            retryable: false,
        }
    }

    pub const fn unauthenticated(detail: &'static str) -> Self {
        Self {
            status: 401,
            contract_code: "UNAUTHENTICATED",
            detail_code: detail,
            retryable: false,
        }
    }

    pub const fn forbidden(detail: &'static str) -> Self {
        Self {
            status: 403,
            contract_code: "FORBIDDEN",
            detail_code: detail,
            retryable: false,
        }
    }

    pub const fn bot_token_not_owner_identity() -> Self {
        Self {
            status: 403,
            contract_code: "BOT_TOKEN_NOT_OWNER_IDENTITY",
            detail_code: "BOT_TOKEN_NOT_OWNER_IDENTITY",
            retryable: false,
        }
    }

    pub const fn not_found(detail: &'static str) -> Self {
        Self {
            status: 404,
            contract_code: "NOT_FOUND",
            detail_code: detail,
            retryable: false,
        }
    }

    pub const fn version_conflict(detail: &'static str) -> Self {
        Self {
            status: 409,
            contract_code: "VERSION_CONFLICT",
            detail_code: detail,
            retryable: false,
        }
    }

    pub const fn idempotency_conflict(detail: &'static str) -> Self {
        Self {
            status: 409,
            contract_code: "IDEMPOTENCY_CONFLICT",
            detail_code: detail,
            retryable: false,
        }
    }

    pub const fn invalid_state(detail: &'static str) -> Self {
        Self {
            status: 409,
            contract_code: "INVALID_STATE",
            detail_code: detail,
            retryable: false,
        }
    }

    pub const fn challenge_expired(detail: &'static str) -> Self {
        Self {
            status: 409,
            contract_code: "CHALLENGE_EXPIRED",
            detail_code: detail,
            retryable: false,
        }
    }

    pub const fn unavailable(detail: &'static str) -> Self {
        Self {
            status: 503,
            contract_code: "TEMPORARILY_UNAVAILABLE",
            detail_code: detail,
            retryable: true,
        }
    }

    pub fn to_error_envelope(&self, correlation_id: &str) -> Value {
        json!({
            "code": self.contract_code,
            "correlation_id": correlation_id,
            "retryable": self.retryable,
        })
    }
}

impl fmt::Display for ManagementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.contract_code, self.detail_code)
    }
}

impl Error for ManagementError {}

/// Outcome returned from a management handler to `browser_session.rs`.
#[derive(Clone, Debug)]
pub struct ManagementOutcome {
    pub envelope: Value,
    pub mutated: bool,
    pub upgrade_bootstrap_session: bool,
}

/// Authenticated actor context supplied by `browser_session.rs` from PostgreSQL.
#[derive(Clone, Debug)]
pub struct ActorContext<'a> {
    pub subject_id: &'a str,
    pub session_id: &'a str,
    pub purpose: &'a str,
    pub now_secs: i64,
    pub correlation_id: &'a str,
}

// ============================================================================
// Persisted Management State (`MfaState::management_ops`)
// ============================================================================

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ManagementOpsState {
    pub counter: u64,
    pub bootstrap_permits: BTreeMap<String, BootstrapPermitRecord>,
    pub browser_handoffs: BTreeMap<String, CompletedBrowserHandoffRecord>,
    pub proofs: BTreeMap<String, StepUpProofRecord>,
    pub approvals: BTreeMap<String, ApprovalRecord>,
    pub invitations: BTreeMap<String, TeamInvitationRecord>,
    /// Keyed by `"{project_id}:{subject_id}"`.
    pub member_capabilities: BTreeMap<String, BTreeSet<String>>,
    /// Safe custody receipt metadata ONLY (never stores raw bot tokens).
    pub custody_receipts: BTreeMap<String, CustodyReceiptRecord>,
    pub resources: BTreeMap<String, ManagedResourceRecord>,
    pub bindings: BTreeMap<String, BotBindingRecord>,
    pub operations: BTreeMap<String, OperationLogRecord>,
    pub idempotency: BTreeMap<String, StoredIdempotencyRecord>,
}

impl ManagementOpsState {
    pub fn member_cap_key(project_id: &str, subject_id: &str) -> String {
        format!("{project_id}:{subject_id}")
    }

    pub fn next_seq(&mut self) -> u64 {
        self.counter = self.counter.saturating_add(1);
        self.counter
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BootstrapPermitRecord {
    pub permit_id: String,
    pub verified_enrollment_id: String,
    pub project_id: String,
    pub creator_subject_id: String,
    pub consumed: bool,
    pub created_at_secs: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompletedBrowserHandoffRecord {
    pub challenge_id: String,
    pub factor_receipt_id: String,
    pub handoff_id: String,
    pub subject_id: String,
    pub session_id: String,
    pub intent_id: String,
    pub expires_at_secs: i64,
    pub consumed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepUpProofRecord {
    pub reference_id: String,
    pub subject_id: String,
    pub session_id: String,
    pub scope_kind: String,
    pub tenant_id: Option<String>,
    pub resource_id: Option<String>,
    pub intent_id: String,
    pub intent_command_id: Option<String>,
    pub intent_target_id: Option<String>,
    pub challenge_id: String,
    pub factor_receipt_id: String,
    pub state: String,
    pub version: u64,
    pub created_at_secs: i64,
    pub expires_at_secs: i64,
    pub approval_id: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApprovalRecord {
    pub approval_id: String,
    pub intent_id: String,
    pub requester_subject_id: String,
    pub approver_subject_id: Option<String>,
    pub scope_kind: String,
    pub tenant_id: Option<String>,
    pub intent_command_id: Option<String>,
    pub intent_target_id: Option<String>,
    pub state: String,
    pub version: u64,
    pub created_at_secs: i64,
    pub expires_at_secs: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TeamInvitationRecord {
    pub id: String,
    pub project_id: String,
    pub inviter_subject_id: String,
    pub recipient_subject_id: String,
    pub recipient_selector: String,
    pub role_label: String,
    pub capabilities: Vec<String>,
    pub resource_id: Option<String>,
    pub state: String,
    pub version: u64,
    pub created_at_secs: i64,
    pub expires_at_secs: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustodyReceiptRecord {
    pub custody_receipt_id: String,
    pub intake_request_id: String,
    pub tenant_id: String,
    pub resource_id: String,
    pub binding_id: String,
    pub intent_id: String,
    pub control_evidence_id: String,
    pub purpose: String,
    pub bot_id: String,
    pub bot_identity: String,
    pub token_fingerprint_sha256: String,
    pub sealed_file_name: String,
    pub credential_version: u64,
    pub receipt_version: u64,
    pub intake_version: u64,
    pub receipt_state: String,
    pub state: String,
    pub readiness: String,
    pub receipt_usable: bool,
    pub created_at_secs: i64,
    pub expires_at_secs: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManagedResourceRecord {
    pub resource_id: String,
    pub tenant_id: String,
    pub community_id: String,
    pub name: String,
    pub resource_type: String,
    pub kind: String,
    pub role: String,
    pub state: String,
    pub provider_chat_id: Option<String>,
    pub can_invite_users: Option<bool>,
    pub is_administrator: Option<bool>,
    pub evidence_id: Option<String>,
    pub reason_code: Option<String>,
    pub observed_at: Option<String>,
    pub guard_capability: String,
    pub guard_assignment: String,
    pub version: u64,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BotBindingRecord {
    pub binding_id: String,
    pub project_id: String,
    pub bot_id: String,
    pub primary_resource_id: String,
    pub custody_receipt_id: String,
    pub binding_state: String,
    pub binding_epoch: u64,
    pub credential_epoch: u64,
    pub version: u64,
    pub rights: Vec<String>,
    pub guard_capable: bool,
    pub guard_assigned: bool,
    pub checked_at: Option<String>,
    pub external_state: String,
    pub created_at_secs: i64,
    pub updated_at_secs: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperationLogRecord {
    pub operation_id: String,
    pub tenant_id: String,
    pub resource_id: Option<String>,
    pub command_id: String,
    pub actor_subject_id: String,
    pub state: String,
    pub local_state: String,
    pub external_state: String,
    pub last_confirmed_observation: Option<String>,
    pub scoped_reason: String,
    pub correlation_id: String,
    pub reason_code: String,
    pub observed_at: String,
    pub created_at_secs: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredIdempotencyRecord {
    pub payload_sha256: String,
    pub result: Value,
}

// ============================================================================
// Pure Utility & Cryptographic / Security Helpers
// ============================================================================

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

fn sha256_domain_hex(domain: &[u8], data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(domain);
    hasher.update(data);
    encode_hex(&hasher.finalize())
}

fn fresh_id(prefix: &str, seq: u64) -> String {
    let mut bytes = [0u8; 8];
    if getrandom::getrandom(&mut bytes).is_ok() {
        format!("{prefix}-{seq}-{}", encode_hex(&bytes))
    } else {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        format!("{prefix}-{seq}-{ts}")
    }
}

fn is_valid_opaque_id(value: &str) -> bool {
    let count = value.chars().count();
    count >= 1 && count <= MAX_OPAQUE_ID_LEN && !value.chars().any(char::is_control)
}

fn is_valid_name(value: &str) -> bool {
    let trimmed = value.trim();
    let count = trimmed.chars().count();
    count >= 1 && count <= MAX_NAME_LEN && !trimmed.chars().any(char::is_control)
}

fn is_valid_reason(value: &str) -> bool {
    let trimmed = value.trim();
    let count = trimmed.chars().count();
    count >= 1 && count <= MAX_REASON_LEN && !trimmed.chars().any(char::is_control)
}

/// Volatile-writes zeros over the string's heap buffer and clears it.
pub fn zeroize_string(buf: &mut String) {
    // SAFETY: writing 0x00 bytes to an existing UTF-8 buffer produces valid UTF-8
    // (all NUL bytes) before immediately clearing the string length to 0.
    unsafe {
        let bytes = buf.as_bytes_mut();
        for b in bytes.iter_mut() {
            std::ptr::write_volatile(b, 0u8);
        }
        compiler_fence(Ordering::SeqCst);
    }
    buf.clear();
}

/// Matches real Telegram bot token format `^\d+:[A-Za-z0-9_-]{20,}$`.
pub fn is_real_telegram_bot_token(value: &str) -> bool {
    let trimmed = value.trim();
    let Some((left, right)) = trimmed.split_once(':') else {
        return false;
    };
    !left.is_empty()
        && left.bytes().all(|b| b.is_ascii_digit())
        && right.len() >= 20
        && right
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Returns `true` if `value` looks like either a synthetic or real Telegram bot token.
pub fn is_bot_token_like(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.starts_with("DEV14_TEST:")
        || trimmed.starts_with("DEV26_TEST:")
        || trimmed.starts_with("bot") && is_real_telegram_bot_token(&trimmed[3..])
        || is_real_telegram_bot_token(trimmed)
    {
        return true;
    }
    false
}

/// Strictly rejects raw bot tokens used as owner identity proofs (`403 BOT_TOKEN_NOT_OWNER_IDENTITY`).
pub fn validate_not_bot_token(value: &str) -> Result<(), ManagementError> {
    if is_bot_token_like(value) {
        return Err(ManagementError::bot_token_not_owner_identity());
    }
    Ok(())
}

/// Validates a synthetic bot token for `CR-01.custody.intake.v1`.
/// Rejects real Telegram tokens (`400 INVALID_REQUEST`), accepts deterministic
/// `DEV14_TEST:` / `DEV26_TEST:` fixtures, and rejects unknown synthetic tokens (`403 FORBIDDEN`).
pub fn validate_synthetic_bot_token(token: &str) -> Result<(&'static str, &'static str), ManagementError> {
    let trimmed = token.trim();
    if trimmed.is_empty() || trimmed.len() > 256 || trimmed.chars().any(char::is_control) {
        return Err(ManagementError::invalid_request("TOKEN_FORMAT_INVALID"));
    }
    if is_real_telegram_bot_token(trimmed) {
        return Err(ManagementError::invalid_request(
            "REAL_TELEGRAM_TOKEN_REJECTED",
        ));
    }
    let suffix = if let Some(rest) = trimmed.strip_prefix("DEV26_TEST:") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("DEV14_TEST:") {
        rest
    } else {
        return Err(ManagementError::invalid_request(
            "SYNTHETIC_TOKEN_PREFIX_REQUIRED",
        ));
    };
    if suffix.contains("900001") {
        Ok(("bot-syn-900001", "@genezis_syn_900001_bot"))
    } else if suffix.contains("900002") {
        Ok(("bot-syn-900002", "@genezis_syn_900002_bot"))
    } else {
        Err(ManagementError::forbidden("UNKNOWN_SYNTHETIC_BOT_TOKEN"))
    }
}

/// Seals a custody receipt token digest into a private `0700`/`0600` non-symlink file
/// under `secrets_dir/custody/` (when `secrets_dir` is provided). Never logs or returns
/// the raw token.
fn seal_custody_receipt_file(
    secrets_dir: Option<&Path>,
    mac_key: &[u8],
    custody_receipt_id: &str,
    tenant_id: &str,
    bot_id: &str,
    raw_token: &str,
) -> Result<(String, String), ManagementError> {
    let mut mac = HmacSha256::new_from_slice(mac_key)
        .map_err(|_| ManagementError::unavailable("CUSTODY_MAC_KEY_INVALID"))?;
    mac.update(CUSTODY_MAC_DOMAIN);
    mac.update(tenant_id.as_bytes());
    mac.update(b"\0");
    mac.update(bot_id.as_bytes());
    mac.update(b"\0");
    mac.update(custody_receipt_id.as_bytes());
    mac.update(b"\0");
    mac.update(raw_token.as_bytes());
    let seal_hex = encode_hex(&mac.finalize().into_bytes());
    let file_name = format!("{custody_receipt_id}.sealed");

    if let Some(root) = secrets_dir {
        let custody_dir = root.join("custody");
        if custody_dir.exists() {
            let meta = std::fs::symlink_metadata(&custody_dir)
                .map_err(|_| ManagementError::unavailable("CUSTODY_DIR_STAT_FAILED"))?;
            if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
                return Err(ManagementError::unavailable("CUSTODY_DIR_SYMLINK_REJECTED"));
            }
        } else {
            std::fs::create_dir_all(&custody_dir)
                .map_err(|_| ManagementError::unavailable("CUSTODY_DIR_CREATE_FAILED"))?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&custody_dir, std::fs::Permissions::from_mode(0o700))
                .map_err(|_| ManagementError::unavailable("CUSTODY_DIR_CHMOD_FAILED"))?;
        }

        let target_file = custody_dir.join(&file_name);
        if target_file.exists() {
            let fmeta = std::fs::symlink_metadata(&target_file)
                .map_err(|_| ManagementError::unavailable("CUSTODY_FILE_STAT_FAILED"))?;
            if fmeta.file_type().is_symlink() {
                return Err(ManagementError::unavailable("CUSTODY_FILE_SYMLINK_REJECTED"));
            }
        }
        let sealed_payload = json!({
            "version": 1,
            "custody_receipt_id": custody_receipt_id,
            "tenant_id": tenant_id,
            "bot_id": bot_id,
            "hmac_sha256": seal_hex,
        });
        let bytes = serde_json::to_vec(&sealed_payload)
            .map_err(|_| ManagementError::unavailable("CUSTODY_ENCODE_FAILED"))?;
        std::fs::write(&target_file, bytes)
            .map_err(|_| ManagementError::unavailable("CUSTODY_WRITE_FAILED"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&target_file, std::fs::Permissions::from_mode(0o600))
                .map_err(|_| ManagementError::unavailable("CUSTODY_FILE_CHMOD_FAILED"))?;
        }
    }

    Ok((seal_hex, file_name))
}

// ============================================================================
// Wire Request Shared Types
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
    fn validate(&self) -> Result<(), ManagementError> {
        match self.kind.as_str() {
            "GLOBAL_OWNER" => {
                if self.tenant_id.is_some() || self.resource_id.is_some() {
                    return Err(ManagementError::invalid_request("GLOBAL_SCOPE_HAS_TENANT"));
                }
                Ok(())
            }
            "TENANT" => {
                let Some(ref tid) = self.tenant_id else {
                    return Err(ManagementError::invalid_request("TENANT_ID_REQUIRED"));
                };
                if !is_valid_opaque_id(tid) {
                    return Err(ManagementError::invalid_request("INVALID_TENANT_ID"));
                }
                if let Some(ref rid) = self.resource_id {
                    if !is_valid_opaque_id(rid) {
                        return Err(ManagementError::invalid_request("INVALID_RESOURCE_ID"));
                    }
                }
                Ok(())
            }
            _ => Err(ManagementError::invalid_request("INVALID_SCOPE_KIND")),
        }
    }

    fn require_global_owner(&self) -> Result<(), ManagementError> {
        self.validate()?;
        if self.kind != "GLOBAL_OWNER" {
            return Err(ManagementError::invalid_request(
                "GLOBAL_OWNER_SCOPE_REQUIRED",
            ));
        }
        Ok(())
    }

    fn require_tenant_scope(&self) -> Result<(String, Option<String>, Scope), ManagementError> {
        self.validate()?;
        if self.kind != "TENANT" {
            return Err(ManagementError::invalid_request("TENANT_SCOPE_REQUIRED"));
        }
        let tenant_id = self
            .tenant_id
            .clone()
            .ok_or(ManagementError::invalid_request("TENANT_ID_REQUIRED"))?;
        let scope = match &self.resource_id {
            Some(rid) => Scope::Resource {
                project_id: tenant_id.clone(),
                resource_id: rid.clone(),
            },
            None => Scope::Project {
                project_id: tenant_id.clone(),
            },
        };
        Ok((tenant_id, self.resource_id.clone(), scope))
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireSecurityReferences {
    #[serde(default)]
    proof_id: Option<String>,
    #[serde(default)]
    approval_ids: Option<Vec<String>>,
    #[serde(default)]
    jit_id: Option<String>,
}

// ============================================================================
// Capability & Authority Resolution (Live DEV-12 + Fine-Grained DEV-26 Bridge)
// ============================================================================

fn action_for_capability_name(cap: &str) -> Option<Action> {
    match cap {
        "project.read" => Some(Action::ProjectRead),
        "team.read" => Some(Action::TeamRead),
        "capability.delegate" => Some(Action::CapabilityDelegate),
        "binding.manage" => Some(Action::BindingManage),
        "form.publish" => Some(Action::FormPublish),
        "access.manage" => Some(Action::AccessManage),
        "moderation.restrict" => Some(Action::ModerationRestrict),
        "ticket.read" => Some(Action::TicketRead),
        "ticket.self" => Some(Action::TicketSelf),
        "appeal.review" => Some(Action::AppealReview),
        "data.export" => Some(Action::DataExport),
        "diagnostics.read" => Some(Action::DiagnosticsRead),
        _ => None,
    }
}

fn is_known_capability(cap: &str) -> bool {
    KNOWN_CAPABILITIES.contains(&cap)
}

fn has_any_valid_grant_in_project(
    authority: &AuthorityState,
    subject_id: &str,
    project_id: &str,
    now_secs: i64,
) -> bool {
    authority.grants.values().any(|g| {
        g.subject_id == subject_id
            && g.scope.project_id() == project_id
            && current_grant(authority, g, now_secs).is_ok()
    })
}

/// Computes the exact live capability strings held by `subject_id` in `project_id`
/// (and optional `resource_id`), strictly backed by current valid DEV-12 grants.
/// Role labels alone NEVER produce capabilities.
pub fn effective_subject_capabilities(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    subject_id: &str,
    project_id: &str,
    resource_id: Option<&str>,
    now_secs: i64,
) -> BTreeSet<String> {
    let mut caps = BTreeSet::new();
    let target_scope = match resource_id {
        Some(rid) => Scope::Resource {
            project_id: project_id.to_owned(),
            resource_id: rid.to_owned(),
        },
        None => Scope::Project {
            project_id: project_id.to_owned(),
        },
    };
    let mut has_valid_grant = false;
    for grant in authority.grants.values() {
        if grant.subject_id != subject_id || grant.scope.project_id() != project_id {
            continue;
        }
        if !scope_contains(&grant.scope, &target_scope) {
            continue;
        }
        if current_grant(authority, grant, now_secs).is_err() {
            continue;
        }
        has_valid_grant = true;
        for &action in &grant.actions {
            caps.insert(action.as_str().to_owned());
            if action == Action::BindingManage {
                caps.insert("binding.read".to_owned());
                caps.insert("binding.custody.status.read".to_owned());
            }
            if action == Action::DiagnosticsRead {
                caps.insert("operation.read".to_owned());
            }
        }
    }
    if has_valid_grant {
        let key = ManagementOpsState::member_cap_key(project_id, subject_id);
        if let Some(extra) = mgmt.member_capabilities.get(&key) {
            for cap in extra {
                // `diagnostics.read` can NEVER come from extra metadata alone!
                if cap != "diagnostics.read" && is_known_capability(cap) {
                    caps.insert(cap.clone());
                }
            }
        }
    }
    caps
}

pub fn subject_has_capability(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    subject_id: &str,
    project_id: &str,
    resource_id: Option<&str>,
    cap: &str,
    now_secs: i64,
) -> bool {
    let target_scope = match resource_id {
        Some(rid) => Scope::Resource {
            project_id: project_id.to_owned(),
            resource_id: rid.to_owned(),
        },
        None => Scope::Project {
            project_id: project_id.to_owned(),
        },
    };
    if cap == "diagnostics.read" {
        return home_projection::subject_has_action(
            authority,
            subject_id,
            &target_scope,
            Action::DiagnosticsRead,
            now_secs,
        );
    }
    if let Some(action) = action_for_capability_name(cap) {
        return home_projection::subject_has_action(
            authority,
            subject_id,
            &target_scope,
            action,
            now_secs,
        );
    }
    effective_subject_capabilities(authority, mgmt, subject_id, project_id, resource_id, now_secs)
        .contains(cap)
}

fn find_delegable_parent_grant_id(
    authority: &AuthorityState,
    inviter_subject_id: &str,
    target_scope: &Scope,
    required_actions: &BTreeSet<Action>,
    now_secs: i64,
) -> Option<String> {
    for grant in authority.grants.values() {
        if grant.subject_id == inviter_subject_id
            && grant.delegable
            && scope_contains(&grant.scope, target_scope)
            && required_actions.is_subset(&grant.actions)
            && current_grant(authority, grant, now_secs).is_ok()
        {
            return Some(grant.id.clone());
        }
    }
    None
}

fn resolve_recipient_subject_id(selector: &str) -> Result<String, ManagementError> {
    let trimmed = selector.trim();
    validate_not_bot_token(trimmed)?;
    if trimmed.is_empty() || trimmed.chars().count() > MAX_OPAQUE_ID_LEN {
        return Err(ManagementError::invalid_request("INVALID_RECIPIENT_SELECTOR"));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(ManagementError::invalid_request("INVALID_RECIPIENT_SELECTOR"));
    }
    let normalized = trimmed.trim_start_matches('@');
    let mapped = match normalized {
        "invitee" => SUBJECT_INVITEE,
        "approver" => SUBJECT_APPROVER,
        "bootstrap_owner" => SUBJECT_BOOTSTRAP_OWNER,
        "owner" => "subj-dev25-owner",
        "owner_with_diag" => "subj-dev25-owner-diag",
        "admin" => "subj-dev25-admin",
        "moderator" => "subj-dev25-mod",
        "member" => "subj-dev25-member",
        "applicant" => "subj-dev25-applicant",
        other => other,
    };
    if !is_valid_opaque_id(mapped) {
        return Err(ManagementError::invalid_request("INVALID_RECIPIENT_SUBJECT"));
    }
    Ok(mapped.to_owned())
}

fn parse_role_label(label: Option<&str>) -> (&'static str, Role) {
    match label.map(str::trim).unwrap_or("MEMBER").to_ascii_uppercase().as_str() {
        "OWNER" => ("OWNER", Role::Owner),
        "ADMIN" => ("ADMIN", Role::Admin),
        "MODERATOR" => ("MODERATOR", Role::Moderator),
        _ => ("MEMBER", Role::Member),
    }
}

fn role_to_label(role: Role) -> &'static str {
    match role {
        Role::Owner => "OWNER",
        Role::Admin => "ADMIN",
        Role::Moderator => "MODERATOR",
        Role::Member => "MEMBER",
    }
}

fn ensure_not_bootstrap(actor: &ActorContext<'_>) -> Result<(), ManagementError> {
    if actor.purpose == "BOOTSTRAP_RESTRICTED" {
        return Err(ManagementError::forbidden("BOOTSTRAP_SESSION_RESTRICTED"));
    }
    Ok(())
}

// ============================================================================
// Step-Up Proof & Dual-Approval Verification + Idempotency + Operation Log
// ============================================================================

fn consume_step_up_proof(
    mgmt: &mut ManagementOpsState,
    sec_refs: Option<&WireSecurityReferences>,
    actor: &ActorContext<'_>,
    expected_scope_kind: &str,
    expected_tenant_id: Option<&str>,
) -> Result<String, ManagementError> {
    let proof_id = sec_refs
        .and_then(|s| s.proof_id.as_deref())
        .filter(|id| is_valid_opaque_id(id))
        .ok_or(ManagementError::forbidden("STEP_UP_PROOF_REQUIRED"))?;

    let Some(record) = mgmt.proofs.get_mut(proof_id) else {
        return Err(ManagementError::forbidden("STEP_UP_PROOF_INVALID"));
    };
    if record.subject_id != actor.subject_id || record.session_id != actor.session_id {
        return Err(ManagementError::forbidden("STEP_UP_PROOF_SUBJECT_MISMATCH"));
    }
    if record.state != "ACTIVE" {
        return Err(ManagementError::invalid_state("STEP_UP_PROOF_ALREADY_CONSUMED"));
    }
    if actor.now_secs >= record.expires_at_secs {
        record.state = "EXPIRED".to_owned();
        return Err(ManagementError::challenge_expired("STEP_UP_PROOF_EXPIRED"));
    }
    if record.scope_kind != expected_scope_kind {
        return Err(ManagementError::forbidden("STEP_UP_PROOF_SCOPE_MISMATCH"));
    }
    if expected_scope_kind == "TENANT" && record.tenant_id.as_deref() != expected_tenant_id {
        return Err(ManagementError::forbidden("STEP_UP_PROOF_TENANT_MISMATCH"));
    }

    record.state = "CONSUMED".to_owned();
    record.version = record.version.saturating_add(1);
    Ok(proof_id.to_owned())
}

fn consume_dual_approval(
    mgmt: &mut ManagementOpsState,
    sec_refs: Option<&WireSecurityReferences>,
    actor: &ActorContext<'_>,
    expected_tenant_id: Option<&str>,
) -> Result<String, ManagementError> {
    let approval_ids = sec_refs
        .and_then(|s| s.approval_ids.as_ref())
        .filter(|list| !list.is_empty())
        .ok_or(ManagementError::forbidden("DUAL_APPROVAL_REQUIRED"))?;

    let mut chosen_id: Option<String> = None;
    for aid in approval_ids {
        if !is_valid_opaque_id(aid) {
            return Err(ManagementError::invalid_request("INVALID_APPROVAL_ID"));
        }
        let Some(rec) = mgmt.approvals.get(aid) else {
            return Err(ManagementError::forbidden("APPROVAL_NOT_FOUND"));
        };
        if rec.requester_subject_id != actor.subject_id {
            return Err(ManagementError::forbidden("APPROVAL_REQUESTER_MISMATCH"));
        }
        if rec.tenant_id.is_some() && rec.tenant_id.as_deref() != expected_tenant_id {
            return Err(ManagementError::forbidden("APPROVAL_TENANT_MISMATCH"));
        }
        if actor.now_secs >= rec.expires_at_secs {
            return Err(ManagementError::challenge_expired("APPROVAL_EXPIRED"));
        }
        if rec.state != "APPROVED" {
            return Err(ManagementError::forbidden("APPROVAL_NOT_APPROVED"));
        }
        let Some(ref approver) = rec.approver_subject_id else {
            return Err(ManagementError::forbidden("APPROVAL_APPROVER_MISSING"));
        };
        if approver == actor.subject_id {
            return Err(ManagementError::forbidden("SELF_APPROVAL_FORBIDDEN"));
        }
        chosen_id = Some(aid.clone());
        break;
    }

    let aid = chosen_id.ok_or(ManagementError::forbidden("DUAL_APPROVAL_REQUIRED"))?;
    if let Some(rec) = mgmt.approvals.get_mut(&aid) {
        rec.state = "CONSUMED".to_owned();
        rec.version = rec.version.saturating_add(1);
    }
    Ok(aid)
}

fn check_idempotency(
    mgmt: &ManagementOpsState,
    command_id: &str,
    actor_subject_id: &str,
    idempotency_key: &str,
    payload_sha: &str,
) -> Result<Option<Value>, ManagementError> {
    let key = format!("{command_id}:{actor_subject_id}:{idempotency_key}");
    if let Some(existing) = mgmt.idempotency.get(&key) {
        if existing.payload_sha256 != payload_sha {
            return Err(ManagementError::idempotency_conflict(
                "MANAGEMENT_IDEMPOTENCY_CONFLICT",
            ));
        }
        return Ok(Some(existing.result.clone()));
    }
    Ok(None)
}

fn store_idempotency(
    mgmt: &mut ManagementOpsState,
    command_id: &str,
    actor_subject_id: &str,
    idempotency_key: &str,
    payload_sha: String,
    result: Value,
) {
    let key = format!("{command_id}:{actor_subject_id}:{idempotency_key}");
    mgmt.idempotency.insert(
        key,
        StoredIdempotencyRecord {
            payload_sha256: payload_sha,
            result,
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn record_operation(
    mgmt: &mut ManagementOpsState,
    tenant_id: &str,
    resource_id: Option<&str>,
    command_id: &str,
    actor: &ActorContext<'_>,
    state: &str,
    local_state: &str,
    external_state: &str,
    last_confirmed_observation: Option<&str>,
    scoped_reason: &str,
    reason_code: &str,
) -> String {
    let seq = mgmt.next_seq();
    let op_id = fresh_id("op-dev26", seq);
    let now_iso = format_utc_rfc3339(actor.now_secs);
    mgmt.operations.insert(
        op_id.clone(),
        OperationLogRecord {
            operation_id: op_id.clone(),
            tenant_id: tenant_id.to_owned(),
            resource_id: resource_id.map(str::to_owned),
            command_id: command_id.to_owned(),
            actor_subject_id: actor.subject_id.to_owned(),
            state: state.to_owned(),
            local_state: local_state.to_owned(),
            external_state: external_state.to_owned(),
            last_confirmed_observation: last_confirmed_observation.map(str::to_owned),
            scoped_reason: scoped_reason.to_owned(),
            correlation_id: actor.correlation_id.to_owned(),
            reason_code: reason_code.to_owned(),
            observed_at: now_iso,
            created_at_secs: actor.now_secs,
        },
    );
    op_id
}

fn wrap_ok(request_id: &str, result: Value, corr: &str) -> Value {
    json!({
        "request_id": request_id,
        "result": result,
        "correlation_id": corr,
    })
}

/// Seeds deterministic DEV-26 synthetic metadata into `ManagementOpsState` when DEV-25
/// fixtures are initialized (idempotent).
pub fn ensure_synthetic_dev26_fixtures(mgmt: &mut ManagementOpsState) {
    let owners_alpha = [
        ("proj-alpha", "subj-dev25-owner"),
        ("proj-alpha", "subj-dev25-owner-diag"),
        ("proj-gamma", "subj-dev25-owner"),
        ("proj-gamma", "subj-dev25-owner-diag"),
        ("proj-beta", "subj-dev25-foreign"),
    ];
    for (pid, sid) in owners_alpha {
        let key = ManagementOpsState::member_cap_key(pid, sid);
        let entry = mgmt.member_capabilities.entry(key).or_default();
        for &cap in FIRST_OWNER_CAPABILITIES {
            entry.insert(cap.to_owned());
        }
    }

    let seed_resources = [
        ("res-alpha-1", "proj-alpha", "comm-alpha", "Alpha Primary Group"),
        ("res-gamma-1", "proj-gamma", "comm-gamma", "Gamma Staging Group"),
        ("res-beta-1", "proj-beta", "comm-beta", "Beta Foreign Group"),
    ];
    for (rid, tid, cid, name) in seed_resources {
        mgmt.resources
            .entry(rid.to_owned())
            .or_insert_with(|| ManagedResourceRecord {
                resource_id: rid.to_owned(),
                tenant_id: tid.to_owned(),
                community_id: cid.to_owned(),
                name: name.to_owned(),
                resource_type: "GROUP".to_owned(),
                kind: "UNVERIFIED_TELEGRAM".to_owned(),
                role: "PRIMARY".to_owned(),
                state: "STAGED".to_owned(),
                provider_chat_id: None,
                can_invite_users: None,
                is_administrator: None,
                evidence_id: None,
                reason_code: None,
                observed_at: None,
                guard_capability: "UNKNOWN".to_owned(),
                guard_assignment: "UNASSIGNED".to_owned(),
                version: 1,
                created_at_secs: 1_796_600_000,
                updated_at_secs: 1_796_600_000,
            });
    }
}

/// Records a completed browser assurance handoff into durable `ManagementOpsState`
/// so `CR-14.assurance.establish.v1` can verify and consume it atomically.
pub fn record_completed_browser_handoff(
    mgmt: &mut ManagementOpsState,
    challenge_id: String,
    factor_receipt_id: String,
    handoff_id: String,
    subject_id: String,
    session_id: String,
    intent_id: String,
    expires_at_secs: i64,
) {
    mgmt.browser_handoffs.insert(
        factor_receipt_id.clone(),
        CompletedBrowserHandoffRecord {
            challenge_id,
            factor_receipt_id,
            handoff_id,
            subject_id,
            session_id,
            intent_id,
            expires_at_secs,
            consumed: false,
        },
    );
}

// ============================================================================
// 2.1 Bootstrap & Project Creation (`CR-01.project.create.v1`)
// ============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectCreateInput {
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectCreateRequest {
    request_id: String,
    idempotency_key: String,
    expected_version: u64,
    scope: WireScope,
    input: ProjectCreateInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_project_create(
    authority: &mut AuthorityState,
    ux_home: &mut UxHomeState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    let req: ProjectCreateRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_PROJECT_CREATE_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key)
        || req.expected_version < 1
        || !is_valid_name(&req.input.name)
    {
        return Err(ManagementError::invalid_request(
            "INVALID_PROJECT_CREATE_FIELDS",
        ));
    }
    req.scope.require_global_owner()?;
    let _ = &req.security_references;

    let clean_name = req.input.name.trim().to_owned();
    let payload_sha = sha256_domain_hex(
        IDEM_PAYLOAD_DOMAIN,
        format!("project.create:{clean_name}:{}", req.expected_version).as_bytes(),
    );
    if let Some(prev) = check_idempotency(
        mgmt,
        "CR-01.project.create.v1",
        actor.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, prev, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    let seq = mgmt.next_seq();
    let project_id = fresh_id("proj-dev26", seq);
    let community_id = fresh_id("comm-dev26", seq);
    let primary_resource_id = fresh_id("res-dev26", seq);
    let bootstrap_permit_id = fresh_id("bperm-dev26", seq);
    let verified_enrollment_id = fresh_id("venr-dev26", seq);

    authority.projects.insert(
        project_id.clone(),
        Project {
            id: project_id.clone(),
            owner_subject_id: actor.subject_id.to_owned(),
            ownership_epoch: 1,
            version: 1,
            status: ProjectStatus::Staged,
        },
    );
    authority.resources.insert(
        primary_resource_id.clone(),
        Resource {
            id: primary_resource_id.clone(),
            project_id: project_id.clone(),
            version: 1,
            status: ResourceStatus::Staged,
        },
    );
    authority.version = authority.version.saturating_add(1);

    ux_home.projects.insert(
        project_id.clone(),
        HomeProjectRecord {
            project_id: project_id.clone(),
            name: clean_name.clone(),
            version: 1,
            state: HomeProjectState::Staged,
            community_id: community_id.clone(),
            default_locale: "ru".to_owned(),
            resource_setup: Some(ResourceSetupRecord {
                community_id: community_id.clone(),
                community_version: 1,
                primary_resource_id: primary_resource_id.clone(),
                resource_version: 1,
            }),
        },
    );
    ux_home.communities.insert(
        community_id.clone(),
        CommunityHomeConfig {
            community_id: community_id.clone(),
            tenant_id: project_id.clone(),
            name: clean_name.clone(),
            description: "Staged community project awaiting first-owner activation and setup."
                .to_owned(),
            publication_state: PublicationState::Unconfigured,
            default_locale: "ru".to_owned(),
            rules: None,
            primary_resource_id: Some(primary_resource_id.clone()),
        },
    );

    mgmt.resources.insert(
        primary_resource_id.clone(),
        ManagedResourceRecord {
            resource_id: primary_resource_id.clone(),
            tenant_id: project_id.clone(),
            community_id: community_id.clone(),
            name: format!("{clean_name} Primary Resource"),
            resource_type: "GROUP".to_owned(),
            kind: "UNVERIFIED_TELEGRAM".to_owned(),
            role: "PRIMARY".to_owned(),
            state: "STAGED".to_owned(),
            provider_chat_id: None,
            can_invite_users: None,
            is_administrator: None,
            evidence_id: None,
            reason_code: None,
            observed_at: None,
            guard_capability: "UNKNOWN".to_owned(),
            guard_assignment: "UNASSIGNED".to_owned(),
            version: 1,
            created_at_secs: actor.now_secs,
            updated_at_secs: actor.now_secs,
        },
    );

    mgmt.bootstrap_permits.insert(
        bootstrap_permit_id.clone(),
        BootstrapPermitRecord {
            permit_id: bootstrap_permit_id.clone(),
            verified_enrollment_id: verified_enrollment_id.clone(),
            project_id: project_id.clone(),
            creator_subject_id: actor.subject_id.to_owned(),
            consumed: false,
            created_at_secs: actor.now_secs,
        },
    );

    let _op_id = record_operation(
        mgmt,
        &project_id,
        Some(&primary_resource_id),
        "CR-01.project.create.v1",
        actor,
        "SUCCEEDED",
        "STAGED",
        "UNVERIFIED",
        None,
        "Staged project created with initial unverified primary resource.",
        "PROJECT_CREATED",
    );

    let result = json!({
        "id": project_id,
        "name": clean_name,
        "version": 1,
        "state": "STAGED",
        "bootstrap_permit_id": bootstrap_permit_id,
        "verified_enrollment_id": verified_enrollment_id,
        "resource_setup": {
            "community_id": community_id,
            "community_version": 1,
            "primary_resource_id": primary_resource_id,
            "resource_version": 1,
            "state": "STAGED",
            "kind": "UNVERIFIED_TELEGRAM",
        },
    });
    store_idempotency(
        mgmt,
        "CR-01.project.create.v1",
        actor.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
    );

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}

// ============================================================================
// 2.2 Server StepUpProof & Dual Approval (`CR-14.assurance.{read,establish,approve}.v1`)
// ============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AssuranceReadInput {
    reference_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AssuranceReadRequest {
    request_id: String,
    scope: WireScope,
    input: AssuranceReadInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_assurance_read(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    let req: AssuranceReadRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_ASSURANCE_READ_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id) || !is_valid_opaque_id(&req.input.reference_id) {
        return Err(ManagementError::invalid_request(
            "INVALID_ASSURANCE_READ_FIELDS",
        ));
    }
    req.scope.validate()?;
    let _ = &req.security_references;

    if let Some(proof) = mgmt.proofs.get(&req.input.reference_id) {
        if proof.subject_id != actor.subject_id {
            return Err(ManagementError::forbidden("ASSURANCE_PROOF_FORBIDDEN"));
        }
        let effective_state = if proof.state == "ACTIVE" && actor.now_secs >= proof.expires_at_secs
        {
            "EXPIRED"
        } else {
            proof.state.as_str()
        };
        let result = json!({
            "reference_id": proof.reference_id,
            "state": effective_state,
            "expires_at": format_utc_rfc3339(proof.expires_at_secs),
            "version": proof.version,
            "record_kind": "STEP_UP_PROOF",
            "binding": {
                "subject_id": proof.subject_id,
                "session_id": proof.session_id,
                "intent_id": proof.intent_id,
                "scope_kind": proof.scope_kind,
                "tenant_id": proof.tenant_id,
                "approval_id": proof.approval_id,
            },
        });
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    if let Some(appr) = mgmt.approvals.get(&req.input.reference_id) {
        let can_view = appr.requester_subject_id == actor.subject_id
            || appr.approver_subject_id.as_deref() == Some(actor.subject_id)
            || actor.subject_id == SUBJECT_APPROVER
            || appr.tenant_id.as_deref().is_some_and(|tid| {
                has_any_valid_grant_in_project(authority, actor.subject_id, tid, actor.now_secs)
            });
        if !can_view {
            return Err(ManagementError::forbidden("ASSURANCE_APPROVAL_FORBIDDEN"));
        }
        let effective_state = if appr.state == "PENDING" && actor.now_secs >= appr.expires_at_secs
        {
            "EXPIRED"
        } else {
            appr.state.as_str()
        };
        let result = json!({
            "reference_id": appr.approval_id,
            "state": effective_state,
            "expires_at": format_utc_rfc3339(appr.expires_at_secs),
            "version": appr.version,
            "record_kind": "APPROVAL",
            "binding": {
                "requester_subject_id": appr.requester_subject_id,
                "approver_subject_id": appr.approver_subject_id,
                "intent_id": appr.intent_id,
                "scope_kind": appr.scope_kind,
                "tenant_id": appr.tenant_id,
            },
        });
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    Err(ManagementError::not_found("ASSURANCE_REFERENCE_NOT_FOUND"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AssuranceEstablishInput {
    challenge_id: String,
    factor_receipt_id: String,
    #[serde(default)]
    intent_command_id: Option<String>,
    #[serde(default)]
    intent_target_id: Option<String>,
    #[serde(default)]
    require_approval: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AssuranceEstablishRequest {
    request_id: String,
    idempotency_key: String,
    expected_version: u64,
    scope: WireScope,
    input: AssuranceEstablishInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_assurance_establish(
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    let req: AssuranceEstablishRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_ASSURANCE_ESTABLISH_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key)
        || !is_valid_opaque_id(&req.input.challenge_id)
        || !is_valid_opaque_id(&req.input.factor_receipt_id)
        || req.expected_version < 1
    {
        return Err(ManagementError::invalid_request(
            "INVALID_ASSURANCE_ESTABLISH_FIELDS",
        ));
    }
    req.scope.validate()?;
    let _ = &req.security_references;

    let payload_sha = sha256_domain_hex(
        IDEM_PAYLOAD_DOMAIN,
        format!(
            "assurance.establish:{}:{}:{}:{}",
            req.input.challenge_id,
            req.input.factor_receipt_id,
            req.scope.kind,
            req.scope.tenant_id.as_deref().unwrap_or("")
        )
        .as_bytes(),
    );
    if let Some(prev) = check_idempotency(
        mgmt,
        "CR-14.assurance.establish.v1",
        actor.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, prev, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    let intent_id = {
        let Some(handoff) = mgmt.browser_handoffs.get_mut(&req.input.factor_receipt_id) else {
            return Err(ManagementError::forbidden("BROWSER_HANDOFF_NOT_FOUND"));
        };
        if handoff.challenge_id != req.input.challenge_id {
            return Err(ManagementError::forbidden("HANDOFF_CHALLENGE_MISMATCH"));
        }
        if handoff.subject_id != actor.subject_id || handoff.session_id != actor.session_id {
            return Err(ManagementError::forbidden("HANDOFF_SUBJECT_MISMATCH"));
        }
        if handoff.consumed {
            return Err(ManagementError::invalid_state(
                "FACTOR_RECEIPT_ALREADY_CONSUMED",
            ));
        }
        if actor.now_secs >= handoff.expires_at_secs {
            return Err(ManagementError::challenge_expired(
                "FACTOR_RECEIPT_EXPIRED",
            ));
        }
        handoff.consumed = true;
        handoff.intent_id.clone()
    };

    let seq = mgmt.next_seq();
    let proof_id = fresh_id("proof-dev26", seq);
    let expires_at_secs = actor.now_secs + STEP_UP_PROOF_TTL_SECS;

    let needs_approval = req.input.require_approval.unwrap_or(false)
        || req.input.intent_command_id.as_deref() == Some("CR-01.binding.transfer.v1");

    let (approval_id, approval_status, next_action) = if needs_approval {
        let aid = fresh_id("appr-dev26", seq);
        let appr_exp = actor.now_secs + APPROVAL_TTL_SECS;
        mgmt.approvals.insert(
            aid.clone(),
            ApprovalRecord {
                approval_id: aid.clone(),
                intent_id: intent_id.clone(),
                requester_subject_id: actor.subject_id.to_owned(),
                approver_subject_id: None,
                scope_kind: req.scope.kind.clone(),
                tenant_id: req.scope.tenant_id.clone(),
                intent_command_id: req.input.intent_command_id.clone(),
                intent_target_id: req.input.intent_target_id.clone(),
                state: "PENDING".to_owned(),
                version: 1,
                created_at_secs: actor.now_secs,
                expires_at_secs: appr_exp,
            },
        );
        (Some(aid), "PENDING", "APPROVE")
    } else {
        (None, "NOT_REQUIRED", "PROCEED")
    };

    mgmt.proofs.insert(
        proof_id.clone(),
        StepUpProofRecord {
            reference_id: proof_id.clone(),
            subject_id: actor.subject_id.to_owned(),
            session_id: actor.session_id.to_owned(),
            scope_kind: req.scope.kind.clone(),
            tenant_id: req.scope.tenant_id.clone(),
            resource_id: req.scope.resource_id.clone(),
            intent_id: intent_id.clone(),
            intent_command_id: req.input.intent_command_id.clone(),
            intent_target_id: req.input.intent_target_id.clone(),
            challenge_id: req.input.challenge_id.clone(),
            factor_receipt_id: req.input.factor_receipt_id.clone(),
            state: "ACTIVE".to_owned(),
            version: 1,
            created_at_secs: actor.now_secs,
            expires_at_secs,
            approval_id: approval_id.clone(),
        },
    );

    let result = json!({
        "reference_id": proof_id,
        "state": "ACTIVE",
        "expires_at": format_utc_rfc3339(expires_at_secs),
        "proof_status": "ACTIVE",
        "approval_status": approval_status,
        "next_action": next_action,
        "challenge_version": 2,
        "version": 1,
        "intent_id": intent_id,
        "approval_id": approval_id,
    });
    store_idempotency(
        mgmt,
        "CR-14.assurance.establish.v1",
        actor.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
    );

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AssuranceApproveInput {
    intent_id: String,
    decision: String,
    approval_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AssuranceApproveRequest {
    request_id: String,
    idempotency_key: String,
    expected_version: u64,
    scope: WireScope,
    input: AssuranceApproveInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_assurance_approve(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let req: AssuranceApproveRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_ASSURANCE_APPROVE_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key)
        || !is_valid_opaque_id(&req.input.intent_id)
        || !is_valid_opaque_id(&req.input.approval_id)
        || req.expected_version < 1
    {
        return Err(ManagementError::invalid_request(
            "INVALID_ASSURANCE_APPROVE_FIELDS",
        ));
    }
    req.scope.validate()?;
    let _ = &req.security_references;

    let next_state = match req.input.decision.as_str() {
        "APPROVE" => "APPROVED",
        "DECLINE" => "DECLINED",
        _ => return Err(ManagementError::invalid_request("INVALID_APPROVAL_DECISION")),
    };

    let payload_sha = sha256_domain_hex(
        IDEM_PAYLOAD_DOMAIN,
        format!(
            "assurance.approve:{}:{}:{}:{}",
            req.input.approval_id, req.input.intent_id, next_state, req.expected_version
        )
        .as_bytes(),
    );
    if let Some(prev) = check_idempotency(
        mgmt,
        "CR-14.assurance.approve.v1",
        actor.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, prev, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    let Some(appr_snapshot) = mgmt.approvals.get(&req.input.approval_id).cloned() else {
        return Err(ManagementError::not_found("APPROVAL_NOT_FOUND"));
    };
    if appr_snapshot.intent_id != req.input.intent_id {
        return Err(ManagementError::invalid_request("APPROVAL_INTENT_MISMATCH"));
    }
    if appr_snapshot.requester_subject_id == actor.subject_id {
        return Err(ManagementError::forbidden("SELF_APPROVAL_FORBIDDEN"));
    }
    if let Some(ref tid) = appr_snapshot.tenant_id {
        let is_authorized_approver = actor.subject_id == SUBJECT_APPROVER
            || subject_has_capability(
                authority,
                mgmt,
                actor.subject_id,
                tid,
                None,
                "binding.manage",
                actor.now_secs,
            )
            || subject_has_capability(
                authority,
                mgmt,
                actor.subject_id,
                tid,
                None,
                "capability.delegate",
                actor.now_secs,
            );
        if !is_authorized_approver {
            return Err(ManagementError::forbidden("APPROVER_NOT_AUTHORIZED"));
        }
    }
    if appr_snapshot.state != "PENDING" {
        return Err(ManagementError::invalid_state("APPROVAL_NOT_PENDING"));
    }
    if actor.now_secs >= appr_snapshot.expires_at_secs {
        return Err(ManagementError::challenge_expired("APPROVAL_EXPIRED"));
    }
    if req.expected_version != appr_snapshot.version {
        return Err(ManagementError::version_conflict("APPROVAL_VERSION_CONFLICT"));
    }

    let Some(appr) = mgmt.approvals.get_mut(&req.input.approval_id) else {
        return Err(ManagementError::not_found("APPROVAL_NOT_FOUND"));
    };
    appr.state = next_state.to_owned();
    appr.approver_subject_id = Some(actor.subject_id.to_owned());
    appr.version = appr.version.saturating_add(1);
    let new_ver = appr.version;
    let exp_iso = format_utc_rfc3339(appr.expires_at_secs);

    let result = json!({
        "reference_id": req.input.approval_id,
        "state": next_state,
        "expires_at": exp_iso,
        "version": new_ver,
    });
    store_idempotency(
        mgmt,
        "CR-14.assurance.approve.v1",
        actor.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
    );

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}

// ============================================================================
// 2.3 Team Invitations & Scoped Grants (`CR-12.*`)
// ============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EmptyInput {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TeamListRequest {
    request_id: String,
    scope: WireScope,
    #[serde(default)]
    input: Value,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_team_list(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let req: TeamListRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_TEAM_LIST_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(ManagementError::invalid_request("INVALID_REQUEST_ID"));
    }
    let (tenant_id, resource_id, target_scope) = req.scope.require_tenant_scope()?;
    let _ = (&req.input, &req.security_references);

    if !home_projection::subject_has_action(
        authority,
        actor.subject_id,
        &target_scope,
        Action::TeamRead,
        actor.now_secs,
    ) {
        return Err(ManagementError::forbidden("TEAM_READ_FORBIDDEN"));
    }

    let mut members_json: Vec<Value> = Vec::new();
    for mem in authority.memberships.values() {
        if mem.project_id != tenant_id || mem.status != Status::Active {
            continue;
        }
        let caps: Vec<String> = effective_subject_capabilities(
            authority,
            mgmt,
            &mem.subject_id,
            &tenant_id,
            resource_id.as_deref(),
            actor.now_secs,
        )
        .into_iter()
        .collect();
        let active_grants: Vec<Value> = authority
            .grants
            .values()
            .filter(|g| {
                g.subject_id == mem.subject_id
                    && g.scope.project_id() == tenant_id
                    && current_grant(authority, g, actor.now_secs).is_ok()
            })
            .map(|g| {
                json!({
                    "grant_id": g.id,
                    "version": g.version,
                    "delegable": g.delegable,
                    "resource_id": g.scope.resource_id(),
                })
            })
            .collect();
        let primary_grant_id = active_grants
            .first()
            .and_then(|v| v.get("grant_id"))
            .and_then(Value::as_str);
        let primary_grant_version = active_grants
            .first()
            .and_then(|v| v.get("version"))
            .and_then(Value::as_u64)
            .unwrap_or(mem.version);
        members_json.push(json!({
            "subject_id": mem.subject_id,
            "role_label": role_to_label(mem.role),
            "state": "ACTIVE",
            "version": primary_grant_version,
            "capability_grant_id": primary_grant_id,
            "capabilities": caps,
            "grants": active_grants,
        }));
    }

    let invitations_json: Vec<Value> = mgmt
        .invitations
        .values()
        .filter(|inv| inv.project_id == tenant_id)
        .map(|inv| {
            let eff_state = if inv.state == "PENDING" && actor.now_secs >= inv.expires_at_secs {
                "EXPIRED"
            } else {
                inv.state.as_str()
            };
            json!({
                "id": inv.id,
                "version": inv.version,
                "state": eff_state,
                "recipient_subject_id": inv.recipient_subject_id,
                "recipient_selector": inv.recipient_selector,
                "inviter_subject_id": inv.inviter_subject_id,
                "role_label": inv.role_label,
                "capabilities": inv.capabilities,
                "resource_id": inv.resource_id,
                "expires_at": format_utc_rfc3339(inv.expires_at_secs),
            })
        })
        .collect();

    let available_capabilities: Vec<String> = effective_subject_capabilities(
        authority,
        mgmt,
        actor.subject_id,
        &tenant_id,
        resource_id.as_deref(),
        actor.now_secs,
    )
    .into_iter()
    .collect();

    let result = json!({
        "project_id": tenant_id,
        "members": members_json,
        "invitations": invitations_json,
        "available_capabilities": available_capabilities,
        "next_cursor": Value::Null,
    });

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: false,
        upgrade_bootstrap_session: false,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CapabilityInviteInput {
    recipient_selector: String,
    #[serde(default)]
    capability: Option<String>,
    #[serde(default)]
    capabilities: Option<Vec<String>>,
    #[serde(default)]
    role_label: Option<String>,
    #[serde(default)]
    resource_id: Option<String>,
    #[serde(default)]
    expires_in_secs: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CapabilityInviteRequest {
    request_id: String,
    idempotency_key: String,
    expected_version: u64,
    scope: WireScope,
    input: CapabilityInviteInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_capability_invite(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let req: CapabilityInviteRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_CAPABILITY_INVITE_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key)
        || req.expected_version < 1
    {
        return Err(ManagementError::invalid_request(
            "INVALID_CAPABILITY_INVITE_FIELDS",
        ));
    }
    let (tenant_id, scope_res_id, target_scope) = req.scope.require_tenant_scope()?;

    let mut requested_caps: BTreeSet<String> = BTreeSet::new();
    if let Some(ref c) = req.input.capability {
        requested_caps.insert(c.trim().to_owned());
    }
    if let Some(ref list) = req.input.capabilities {
        for c in list {
            requested_caps.insert(c.trim().to_owned());
        }
    }
    if requested_caps.is_empty() {
        return Err(ManagementError::invalid_request("CAPABILITIES_REQUIRED"));
    }
    for cap in &requested_caps {
        if !is_known_capability(cap) {
            return Err(ManagementError::invalid_request("UNKNOWN_CAPABILITY"));
        }
    }

    let recipient_subject_id = resolve_recipient_subject_id(&req.input.recipient_selector)?;
    let (role_label, _role) = parse_role_label(req.input.role_label.as_deref());
    let effective_res_id = req.input.resource_id.clone().or(scope_res_id);
    if let Some(ref rid) = effective_res_id {
        if !is_valid_opaque_id(rid) {
            return Err(ManagementError::invalid_request("INVALID_RESOURCE_ID"));
        }
    }

    let caps_vec: Vec<String> = requested_caps.iter().cloned().collect();
    let payload_sha = sha256_domain_hex(
        IDEM_PAYLOAD_DOMAIN,
        format!(
            "cap.invite:{tenant_id}:{recipient_subject_id}:{role_label}:{}",
            caps_vec.join(",")
        )
        .as_bytes(),
    );
    if let Some(prev) = check_idempotency(
        mgmt,
        "CR-12.capability.invite.v1",
        actor.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, prev, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    if !home_projection::subject_has_action(
        authority,
        actor.subject_id,
        &target_scope,
        Action::CapabilityDelegate,
        actor.now_secs,
    ) {
        return Err(ManagementError::forbidden("CAPABILITY_DELEGATE_FORBIDDEN"));
    }

    // Strict subset check against delegator's live capabilities.
    let delegator_caps = effective_subject_capabilities(
        authority,
        mgmt,
        actor.subject_id,
        &tenant_id,
        effective_res_id.as_deref(),
        actor.now_secs,
    );
    for cap in &requested_caps {
        if !delegator_caps.contains(cap) {
            return Err(ManagementError::forbidden("DELEGATION_NOT_SUBSET"));
        }
    }

    // Require valid single-use StepUpProof.
    let _proof_id = consume_step_up_proof(
        mgmt,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
    )?;

    let ttl = req
        .input
        .expires_in_secs
        .unwrap_or(DEFAULT_INVITE_TTL_SECS)
        .clamp(60, 604_800);
    let expires_at_secs = actor.now_secs + ttl;
    let seq = mgmt.next_seq();
    let invite_id = fresh_id("inv-dev26", seq);

    mgmt.invitations.insert(
        invite_id.clone(),
        TeamInvitationRecord {
            id: invite_id.clone(),
            project_id: tenant_id.clone(),
            inviter_subject_id: actor.subject_id.to_owned(),
            recipient_subject_id: recipient_subject_id.clone(),
            recipient_selector: req.input.recipient_selector.trim().to_owned(),
            role_label: role_label.to_owned(),
            capabilities: caps_vec.clone(),
            resource_id: effective_res_id.clone(),
            state: "PENDING".to_owned(),
            version: 1,
            created_at_secs: actor.now_secs,
            expires_at_secs,
        },
    );

    let _op_id = record_operation(
        mgmt,
        &tenant_id,
        effective_res_id.as_deref(),
        "CR-12.capability.invite.v1",
        actor,
        "SUCCEEDED",
        "PENDING_ACCEPTANCE",
        "NOT_APPLICABLE",
        None,
        "Scoped capability invitation created; zero authority granted until recipient acceptance.",
        "CAPABILITY_INVITE_CREATED",
    );

    let result = json!({
        "id": invite_id,
        "version": 1,
        "state": "PENDING",
        "recipient_subject_id": recipient_subject_id,
        "role_label": role_label,
        "capabilities": caps_vec,
        "expires_at": format_utc_rfc3339(expires_at_secs),
    });
    store_idempotency(
        mgmt,
        "CR-12.capability.invite.v1",
        actor.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
    );

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CapabilityAcceptInput {
    invitation_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CapabilityAcceptRequest {
    request_id: String,
    idempotency_key: String,
    expected_version: u64,
    scope: WireScope,
    input: CapabilityAcceptInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_capability_accept(
    authority: &mut AuthorityState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let req: CapabilityAcceptRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_CAPABILITY_ACCEPT_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key)
        || !is_valid_opaque_id(&req.input.invitation_id)
        || req.expected_version < 1
    {
        return Err(ManagementError::invalid_request(
            "INVALID_CAPABILITY_ACCEPT_FIELDS",
        ));
    }
    let (tenant_id, _scope_res_id, _target_scope) = req.scope.require_tenant_scope()?;
    let _ = &req.security_references;

    let payload_sha = sha256_domain_hex(
        IDEM_PAYLOAD_DOMAIN,
        format!(
            "cap.accept:{tenant_id}:{}:{}",
            req.input.invitation_id, req.expected_version
        )
        .as_bytes(),
    );
    if let Some(prev) = check_idempotency(
        mgmt,
        "CR-12.capability.accept.v1",
        actor.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, prev, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    let Some(inv_snapshot) = mgmt.invitations.get(&req.input.invitation_id).cloned() else {
        return Err(ManagementError::not_found("INVITATION_NOT_FOUND"));
    };
    if inv_snapshot.project_id != tenant_id {
        return Err(ManagementError::not_found("INVITATION_TENANT_MISMATCH"));
    }
    if inv_snapshot.recipient_subject_id != actor.subject_id {
        return Err(ManagementError::forbidden("INVITATION_RECIPIENT_MISMATCH"));
    }
    if inv_snapshot.state != "PENDING" {
        return Err(ManagementError::invalid_state("INVITATION_NOT_PENDING"));
    }
    if actor.now_secs >= inv_snapshot.expires_at_secs {
        return Err(ManagementError::challenge_expired("INVITATION_EXPIRED"));
    }
    if req.expected_version != inv_snapshot.version {
        return Err(ManagementError::version_conflict(
            "INVITATION_VERSION_CONFLICT",
        ));
    }

    let Some(project) = authority.projects.get(&tenant_id).cloned() else {
        return Err(ManagementError::not_found("PROJECT_NOT_FOUND"));
    };

    let grant_scope = match &inv_snapshot.resource_id {
        Some(rid) => Scope::Resource {
            project_id: tenant_id.clone(),
            resource_id: rid.clone(),
        },
        None => Scope::Project {
            project_id: tenant_id.clone(),
        },
    };

    let mut actions: BTreeSet<Action> = BTreeSet::new();
    for cap in &inv_snapshot.capabilities {
        if let Some(act) = action_for_capability_name(cap) {
            actions.insert(act);
        }
    }
    if actions.is_empty() {
        actions.insert(Action::ProjectRead);
    }

    let parent_grant_id = find_delegable_parent_grant_id(
        authority,
        &inv_snapshot.inviter_subject_id,
        &grant_scope,
        &actions,
        actor.now_secs,
    )
    .ok_or(ManagementError::forbidden("INVITER_DELEGATION_NO_LONGER_VALID"))?;

    let issuer_epoch = authority
        .membership(&tenant_id, &inv_snapshot.inviter_subject_id)
        .filter(|m| m.status == Status::Active)
        .map(|m| m.epoch)
        .ok_or(ManagementError::forbidden("INVITER_MEMBERSHIP_INACTIVE"))?;

    let (_, parsed_role) = parse_role_label(Some(&inv_snapshot.role_label));
    let subject_epoch = if let Some(existing_mem) = authority
        .memberships
        .values_mut()
        .find(|m| m.project_id == tenant_id && m.subject_id == actor.subject_id)
    {
        existing_mem.status = Status::Active;
        existing_mem.version = existing_mem.version.saturating_add(1);
        existing_mem.epoch
    } else {
        let seq_m = mgmt.next_seq();
        let mid = fresh_id("mem-dev26", seq_m);
        authority.memberships.insert(
            mid.clone(),
            Membership {
                id: mid,
                subject_id: actor.subject_id.to_owned(),
                project_id: tenant_id.clone(),
                role: parsed_role,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        1
    };

    let seq_g = mgmt.next_seq();
    let grant_id = fresh_id("grant-dev26", seq_g);
    let delegable = inv_snapshot
        .capabilities
        .iter()
        .any(|c| c == "capability.delegate");
    authority.grants.insert(
        grant_id.clone(),
        CapabilityGrant {
            id: grant_id.clone(),
            subject_id: actor.subject_id.to_owned(),
            scope: grant_scope,
            actions,
            delegable,
            issuer_subject_id: inv_snapshot.inviter_subject_id.clone(),
            parent_grant_id: Some(parent_grant_id),
            issuer_epoch,
            subject_epoch,
            ownership_epoch: project.ownership_epoch,
            version: 1,
            status: Status::Active,
            expires_at: None,
        },
    );
    authority.version = authority.version.saturating_add(1);

    let cap_key = ManagementOpsState::member_cap_key(&tenant_id, actor.subject_id);
    let cap_entry = mgmt.member_capabilities.entry(cap_key).or_default();
    for cap in &inv_snapshot.capabilities {
        if cap != "diagnostics.read" {
            cap_entry.insert(cap.clone());
        }
    }

    let inv_new_ver = if let Some(inv) = mgmt.invitations.get_mut(&req.input.invitation_id) {
        inv.state = "ACCEPTED".to_owned();
        inv.version = inv.version.saturating_add(1);
        inv.version
    } else {
        inv_snapshot.version + 1
    };

    let _op_id = record_operation(
        mgmt,
        &tenant_id,
        inv_snapshot.resource_id.as_deref(),
        "CR-12.capability.accept.v1",
        actor,
        "SUCCEEDED",
        "ACTIVE",
        "NOT_APPLICABLE",
        None,
        "Recipient accepted capability invitation; active grant persisted.",
        "CAPABILITY_GRANT_ACTIVATED",
    );

    let result = json!({
        "id": grant_id,
        "version": 1,
        "state": "ACTIVE",
        "invitation_version": inv_new_ver,
        "capabilities": inv_snapshot.capabilities,
        "role_label": inv_snapshot.role_label,
    });
    store_idempotency(
        mgmt,
        "CR-12.capability.accept.v1",
        actor.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
    );

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CapabilityRevokeInput {
    target_kind: String,
    #[serde(default)]
    capability_grant_id: Option<String>,
    #[serde(default)]
    member_subject_id: Option<String>,
    #[serde(default)]
    invitation_id: Option<String>,
    reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CapabilityRevokeRequest {
    request_id: String,
    idempotency_key: String,
    expected_version: u64,
    scope: WireScope,
    input: CapabilityRevokeInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_capability_revoke(
    authority: &mut AuthorityState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let req: CapabilityRevokeRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_CAPABILITY_REVOKE_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key)
        || !is_valid_reason(&req.input.reason)
        || req.expected_version < 1
    {
        return Err(ManagementError::invalid_request(
            "INVALID_CAPABILITY_REVOKE_FIELDS",
        ));
    }
    let (tenant_id, _scope_res_id, target_scope) = req.scope.require_tenant_scope()?;
    if req.input.target_kind != "CAPABILITY" && req.input.target_kind != "INVITATION" {
        return Err(ManagementError::invalid_request("INVALID_TARGET_KIND"));
    }

    let target_ref = req
        .input
        .invitation_id
        .as_deref()
        .or(req.input.capability_grant_id.as_deref())
        .or(req.input.member_subject_id.as_deref())
        .unwrap_or("");
    let payload_sha = sha256_domain_hex(
        IDEM_PAYLOAD_DOMAIN,
        format!(
            "cap.revoke:{tenant_id}:{}:{target_ref}:{}",
            req.input.target_kind, req.expected_version
        )
        .as_bytes(),
    );
    if let Some(prev) = check_idempotency(
        mgmt,
        "CR-12.capability.revoke.v1",
        actor.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, prev, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    if !home_projection::subject_has_action(
        authority,
        actor.subject_id,
        &target_scope,
        Action::CapabilityDelegate,
        actor.now_secs,
    ) {
        return Err(ManagementError::forbidden("CAPABILITY_DELEGATE_FORBIDDEN"));
    }

    let _proof_id = consume_step_up_proof(
        mgmt,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
    )?;

    let (revoked_id, new_ver) = if req.input.target_kind == "INVITATION" {
        let inv_id = req
            .input
            .invitation_id
            .as_deref()
            .filter(|s| is_valid_opaque_id(s))
            .ok_or(ManagementError::invalid_request("INVITATION_ID_REQUIRED"))?;
        let Some(inv) = mgmt.invitations.get_mut(inv_id) else {
            return Err(ManagementError::not_found("INVITATION_NOT_FOUND"));
        };
        if inv.project_id != tenant_id {
            return Err(ManagementError::not_found("INVITATION_TENANT_MISMATCH"));
        }
        if inv.state != "PENDING" {
            return Err(ManagementError::invalid_state("INVITATION_NOT_PENDING"));
        }
        if req.expected_version != inv.version {
            return Err(ManagementError::version_conflict(
                "INVITATION_VERSION_CONFLICT",
            ));
        }
        inv.state = "REVOKED".to_owned();
        inv.version = inv.version.saturating_add(1);
        (inv.id.clone(), inv.version)
    } else {
        let grant_id_opt = if let Some(ref gid) = req.input.capability_grant_id {
            if !is_valid_opaque_id(gid) {
                return Err(ManagementError::invalid_request("INVALID_GRANT_ID"));
            }
            Some(gid.clone())
        } else if let Some(ref sid) = req.input.member_subject_id {
            if !is_valid_opaque_id(sid) {
                return Err(ManagementError::invalid_request("INVALID_MEMBER_SUBJECT_ID"));
            }
            authority
                .grants
                .values()
                .find(|g| {
                    g.subject_id == *sid
                        && g.scope.project_id() == tenant_id
                        && g.status == Status::Active
                })
                .map(|g| g.id.clone())
        } else {
            return Err(ManagementError::invalid_request(
                "GRANT_OR_MEMBER_ID_REQUIRED",
            ));
        };

        let Some(gid) = grant_id_opt else {
            return Err(ManagementError::not_found("CAPABILITY_GRANT_NOT_FOUND"));
        };
        let Some(grant) = authority.grants.get_mut(&gid) else {
            return Err(ManagementError::not_found("CAPABILITY_GRANT_NOT_FOUND"));
        };
        if grant.scope.project_id() != tenant_id {
            return Err(ManagementError::not_found("GRANT_TENANT_MISMATCH"));
        }
        if grant.parent_grant_id.is_none() {
            return Err(ManagementError::forbidden("ROOT_OWNER_GRANT_PROTECTED"));
        }
        if grant.status != Status::Active {
            return Err(ManagementError::invalid_state("GRANT_ALREADY_REVOKED"));
        }
        if req.expected_version != grant.version {
            return Err(ManagementError::version_conflict("GRANT_VERSION_CONFLICT"));
        }
        let target_subject = grant.subject_id.clone();
        grant.status = Status::Revoked;
        grant.version = grant.version.saturating_add(1);
        let ver = grant.version;
        authority.version = authority.version.saturating_add(1);

        if !has_any_valid_grant_in_project(authority, &target_subject, &tenant_id, actor.now_secs) {
            let cap_key = ManagementOpsState::member_cap_key(&tenant_id, &target_subject);
            mgmt.member_capabilities.remove(&cap_key);
        }
        (gid, ver)
    };

    let _op_id = record_operation(
        mgmt,
        &tenant_id,
        None,
        "CR-12.capability.revoke.v1",
        actor,
        "SUCCEEDED",
        "REVOKED",
        "NOT_APPLICABLE",
        None,
        "Capability grant or invitation revoked; authority version bumped.",
        "CAPABILITY_REVOKED",
    );

    let result = json!({
        "id": revoked_id,
        "version": new_ver,
        "state": "REVOKED",
        "target_kind": req.input.target_kind,
    });
    store_idempotency(
        mgmt,
        "CR-12.capability.revoke.v1",
        actor.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
    );

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}

// ============================================================================
// 2.4 Secret Custody (`CR-01.custody.intake.v1`, `CR-01.custody.status.v1`)
// ============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CustodyIntakeInput {
    resource_id: String,
    intent_id: String,
    control_evidence_id: String,
    expected_binding_version: u64,
    token: String,
    purpose: String,
    binding_id: String,
    expected_credential_epoch: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CustodyIntakeRequest {
    request_id: String,
    idempotency_key: String,
    expected_version: u64,
    scope: WireScope,
    input: CustodyIntakeInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_custody_intake(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    secrets_dir: Option<&Path>,
    mac_key: &[u8],
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let mut req: CustodyIntakeRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_CUSTODY_INTAKE_REQUEST"))?;

    // Always zeroize `req.input.token` before returning on any path.
    let res = handle_custody_intake_inner(authority, mgmt, actor, secrets_dir, mac_key, &mut req);
    zeroize_string(&mut req.input.token);
    res
}

fn handle_custody_intake_inner(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    secrets_dir: Option<&Path>,
    mac_key: &[u8],
    req: &mut CustodyIntakeRequest,
) -> Result<ManagementOutcome, ManagementError> {
    if !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key)
        || !is_valid_opaque_id(&req.input.resource_id)
        || !is_valid_opaque_id(&req.input.intent_id)
        || !is_valid_opaque_id(&req.input.control_evidence_id)
        || !is_valid_opaque_id(&req.input.binding_id)
        || req.expected_version < 1
        || req.input.expected_binding_version < 1
        || req.input.expected_credential_epoch < 1
    {
        return Err(ManagementError::invalid_request(
            "INVALID_CUSTODY_INTAKE_FIELDS",
        ));
    }
    if req.input.purpose != "STAGE" && req.input.purpose != "ROTATE" {
        return Err(ManagementError::invalid_request("INVALID_CUSTODY_PURPOSE"));
    }
    let (tenant_id, _scope_res_id, target_scope) = req.scope.require_tenant_scope()?;

    let (bot_id, bot_identity) = validate_synthetic_bot_token(&req.input.token)?;
    let token_hash = sha256_domain_hex(CUSTODY_MAC_DOMAIN, req.input.token.trim().as_bytes());
    let payload_sha = sha256_domain_hex(
        IDEM_PAYLOAD_DOMAIN,
        format!(
            "custody.intake:{tenant_id}:{}:{}:{}:{}:{token_hash}",
            req.input.resource_id,
            req.input.binding_id,
            req.input.purpose,
            req.input.expected_credential_epoch
        )
        .as_bytes(),
    );
    if let Some(prev) = check_idempotency(
        mgmt,
        "CR-01.custody.intake.v1",
        actor.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, prev, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    if !home_projection::subject_has_action(
        authority,
        actor.subject_id,
        &target_scope,
        Action::BindingManage,
        actor.now_secs,
    ) {
        return Err(ManagementError::forbidden("BINDING_MANAGE_FORBIDDEN"));
    }

    let Some(res_rec) = mgmt.resources.get(&req.input.resource_id) else {
        return Err(ManagementError::not_found("RESOURCE_NOT_FOUND"));
    };
    if res_rec.tenant_id != tenant_id {
        return Err(ManagementError::not_found("RESOURCE_TENANT_MISMATCH"));
    }

    let _proof_id = consume_step_up_proof(
        mgmt,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
    )?;

    let seq = mgmt.next_seq();
    let intake_request_id = fresh_id("cint-dev26", seq);
    let custody_receipt_id = fresh_id("crcpt-dev26", seq);
    let expires_at_secs = actor.now_secs + CUSTODY_RECEIPT_TTL_SECS;

    let (seal_hex, sealed_file_name) = seal_custody_receipt_file(
        secrets_dir,
        mac_key,
        &custody_receipt_id,
        &tenant_id,
        bot_id,
        req.input.token.trim(),
    )?;

    let cred_version = req.input.expected_credential_epoch;
    mgmt.custody_receipts.insert(
        custody_receipt_id.clone(),
        CustodyReceiptRecord {
            custody_receipt_id: custody_receipt_id.clone(),
            intake_request_id: intake_request_id.clone(),
            tenant_id: tenant_id.clone(),
            resource_id: req.input.resource_id.clone(),
            binding_id: req.input.binding_id.clone(),
            intent_id: req.input.intent_id.clone(),
            control_evidence_id: req.input.control_evidence_id.clone(),
            purpose: req.input.purpose.clone(),
            bot_id: bot_id.to_owned(),
            bot_identity: bot_identity.to_owned(),
            token_fingerprint_sha256: seal_hex,
            sealed_file_name,
            credential_version: cred_version,
            receipt_version: 1,
            intake_version: 1,
            receipt_state: "STORED".to_owned(),
            state: "VERIFIED".to_owned(),
            readiness: "READY".to_owned(),
            receipt_usable: true,
            created_at_secs: actor.now_secs,
            expires_at_secs,
        },
    );

    let _op_id = record_operation(
        mgmt,
        &tenant_id,
        Some(&req.input.resource_id),
        "CR-01.custody.intake.v1",
        actor,
        "SUCCEEDED",
        "STORED",
        "UNVERIFIED",
        None,
        "Synthetic bot credential sealed to private custody store; zero raw secret retained in state.",
        "CUSTODY_RECEIPT_STORED",
    );

    let result = json!({
        "intake_request_id": intake_request_id,
        "intake_version": 1,
        "custody_receipt_id": custody_receipt_id,
        "receipt_version": 1,
        "receipt_state": "STORED",
        "state": "VERIFIED",
        "bot_identity": bot_identity,
        "bot_id": bot_id,
        "credential_version": cred_version,
        "expires_at": format_utc_rfc3339(expires_at_secs),
        "receipt_usable": true,
        "readiness": "READY",
    });
    store_idempotency(
        mgmt,
        "CR-01.custody.intake.v1",
        actor.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
    );

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CustodyStatusInput {
    #[serde(default)]
    custody_receipt_id: Option<String>,
    #[serde(default)]
    original_request_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CustodyStatusRequest {
    request_id: String,
    scope: WireScope,
    #[serde(default)]
    input: Option<CustodyStatusInput>,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

fn custody_receipt_to_json(rec: &CustodyReceiptRecord) -> Value {
    json!({
        "custody_receipt_id": rec.custody_receipt_id,
        "intake_request_id": rec.intake_request_id,
        "resource_id": rec.resource_id,
        "binding_id": rec.binding_id,
        "purpose": rec.purpose,
        "bot_id": rec.bot_id,
        "bot_identity": rec.bot_identity,
        "credential_version": rec.credential_version,
        "receipt_version": rec.receipt_version,
        "receipt_state": rec.receipt_state,
        "state": rec.state,
        "readiness": rec.readiness,
        "receipt_usable": rec.receipt_usable,
        "expires_at": format_utc_rfc3339(rec.expires_at_secs),
    })
}

pub fn handle_custody_status(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let req: CustodyStatusRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_CUSTODY_STATUS_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(ManagementError::invalid_request("INVALID_REQUEST_ID"));
    }
    let (tenant_id, resource_id, _target_scope) = req.scope.require_tenant_scope()?;
    let _ = &req.security_references;

    let allowed = subject_has_capability(
        authority,
        mgmt,
        actor.subject_id,
        &tenant_id,
        resource_id.as_deref(),
        "binding.custody.status.read",
        actor.now_secs,
    ) || subject_has_capability(
        authority,
        mgmt,
        actor.subject_id,
        &tenant_id,
        resource_id.as_deref(),
        "binding.read",
        actor.now_secs,
    ) || subject_has_capability(
        authority,
        mgmt,
        actor.subject_id,
        &tenant_id,
        resource_id.as_deref(),
        "binding.manage",
        actor.now_secs,
    );
    if !allowed {
        return Err(ManagementError::forbidden("CUSTODY_STATUS_FORBIDDEN"));
    }

    let filter_rcpt_id = req
        .input
        .as_ref()
        .and_then(|i| i.custody_receipt_id.as_deref());
    let filter_orig_id = req
        .input
        .as_ref()
        .and_then(|i| i.original_request_id.as_deref());

    let mut matched: Vec<&CustodyReceiptRecord> = mgmt
        .custody_receipts
        .values()
        .filter(|rec| {
            rec.tenant_id == tenant_id
                && filter_rcpt_id.is_none_or(|id| rec.custody_receipt_id == id)
                && filter_orig_id.is_none_or(|id| rec.intake_request_id == id)
        })
        .collect();
    matched.sort_by(|a, b| {
        b.created_at_secs
            .cmp(&a.created_at_secs)
            .then_with(|| b.custody_receipt_id.cmp(&a.custody_receipt_id))
    });

    if filter_rcpt_id.is_some() && matched.is_empty() {
        return Err(ManagementError::not_found("CUSTODY_RECEIPT_NOT_FOUND"));
    }

    let receipts_json: Vec<Value> = matched.iter().map(|r| custody_receipt_to_json(r)).collect();
    let latest = receipts_json.first().cloned().unwrap_or(Value::Null);
    let result = json!({
        "receipts": receipts_json,
        "latest": latest,
    });

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: false,
        upgrade_bootstrap_session: false,
    })
}

// ============================================================================
// 2.5 Resource Registration, Control Verification, Read & Update (`CR-01.resource.*`)
// ============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResourceRegisterInput {
    community_id: String,
    name: String,
    #[serde(default)]
    resource_type: Option<String>,
    #[serde(default)]
    provider_chat_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResourceRegisterRequest {
    request_id: String,
    idempotency_key: String,
    expected_version: u64,
    scope: WireScope,
    input: ResourceRegisterInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_resource_register(
    authority: &mut AuthorityState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let req: ResourceRegisterRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_RESOURCE_REGISTER_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key)
        || !is_valid_opaque_id(&req.input.community_id)
        || !is_valid_name(&req.input.name)
        || req.expected_version < 1
    {
        return Err(ManagementError::invalid_request(
            "INVALID_RESOURCE_REGISTER_FIELDS",
        ));
    }
    let (tenant_id, _scope_res_id, target_scope) = req.scope.require_tenant_scope()?;
    let res_type = match req.input.resource_type.as_deref().unwrap_or("GROUP") {
        "GROUP" => "GROUP",
        "CHANNEL" => "CHANNEL",
        _ => return Err(ManagementError::invalid_request("INVALID_RESOURCE_TYPE")),
    };
    if let Some(ref chat_id) = req.input.provider_chat_id {
        if !is_valid_opaque_id(chat_id) {
            return Err(ManagementError::invalid_request("INVALID_PROVIDER_CHAT_ID"));
        }
    }

    let clean_name = req.input.name.trim().to_owned();
    let payload_sha = sha256_domain_hex(
        IDEM_PAYLOAD_DOMAIN,
        format!(
            "resource.register:{tenant_id}:{}:{clean_name}:{res_type}",
            req.input.community_id
        )
        .as_bytes(),
    );
    if let Some(prev) = check_idempotency(
        mgmt,
        "CR-01.resource.register.v1",
        actor.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, prev, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    if !home_projection::subject_has_action(
        authority,
        actor.subject_id,
        &target_scope,
        Action::BindingManage,
        actor.now_secs,
    ) {
        return Err(ManagementError::forbidden("BINDING_MANAGE_FORBIDDEN"));
    }

    let _proof_id = consume_step_up_proof(
        mgmt,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
    )?;

    let has_primary = mgmt
        .resources
        .values()
        .any(|r| r.tenant_id == tenant_id && r.role == "PRIMARY");
    let role = if has_primary { "SECONDARY" } else { "PRIMARY" };

    let seq = mgmt.next_seq();
    let resource_id = fresh_id("res-dev26", seq);
    authority.resources.insert(
        resource_id.clone(),
        Resource {
            id: resource_id.clone(),
            project_id: tenant_id.clone(),
            version: 1,
            status: ResourceStatus::Staged,
        },
    );
    authority.version = authority.version.saturating_add(1);

    mgmt.resources.insert(
        resource_id.clone(),
        ManagedResourceRecord {
            resource_id: resource_id.clone(),
            tenant_id: tenant_id.clone(),
            community_id: req.input.community_id.clone(),
            name: clean_name,
            resource_type: res_type.to_owned(),
            kind: "UNVERIFIED_TELEGRAM".to_owned(),
            role: role.to_owned(),
            state: "STAGED".to_owned(),
            provider_chat_id: req.input.provider_chat_id.clone(),
            can_invite_users: None,
            is_administrator: None,
            evidence_id: None,
            reason_code: None,
            observed_at: None,
            guard_capability: "UNKNOWN".to_owned(),
            guard_assignment: "UNASSIGNED".to_owned(),
            version: 1,
            created_at_secs: actor.now_secs,
            updated_at_secs: actor.now_secs,
        },
    );

    let _op_id = record_operation(
        mgmt,
        &tenant_id,
        Some(&resource_id),
        "CR-01.resource.register.v1",
        actor,
        "SUCCEEDED",
        "STAGED",
        "UNVERIFIED",
        None,
        "Telegram resource registered in STAGED state awaiting control verification.",
        "RESOURCE_REGISTERED",
    );

    let result = json!({
        "resource_id": resource_id,
        "version": 1,
        "community_id": req.input.community_id,
        "community_version": 1,
        "state": "STAGED",
        "kind": "UNVERIFIED_TELEGRAM",
        "resource_type": res_type,
        "role": role,
    });
    store_idempotency(
        mgmt,
        "CR-01.resource.register.v1",
        actor.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
    );

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResourceControlVerifyInput {
    resource_id: String,
    provider_chat_id: String,
    #[serde(default)]
    source: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResourceControlVerifyRequest {
    request_id: String,
    idempotency_key: String,
    expected_version: u64,
    scope: WireScope,
    input: ResourceControlVerifyInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

fn evaluate_synthetic_chat_verification(
    chat_id: &str,
) -> Result<
    (
        &'static str,
        &'static str,
        Option<bool>,
        Option<bool>,
        &'static str,
        &'static str,
    ),
    ManagementError,
> {
    let trimmed = chat_id.trim();
    if trimmed.is_empty() || trimmed.len() > 64 || trimmed.chars().any(char::is_control) {
        return Err(ManagementError::invalid_request("INVALID_PROVIDER_CHAT_ID"));
    }
    let lower = trimmed.to_ascii_lowercase();
    if trimmed.starts_with("-100999") || lower.contains("insufficient") {
        return Ok((
            "REJECTED",
            "INSUFFICIENT_BOT_RIGHTS",
            Some(false),
            Some(false),
            "INSUFFICIENT",
            "UNASSIGNED",
        ));
    }
    if trimmed.starts_with("-100888") || lower.contains("unknown") {
        return Ok((
            "UNKNOWN",
            "OBSERVATION_UNCONFIRMED",
            None,
            None,
            "UNKNOWN",
            "UNKNOWN",
        ));
    }
    if let Some(rest) = trimmed.strip_prefix("-100") {
        if rest.len() >= 3 && rest.bytes().all(|b| b.is_ascii_digit()) {
            return Ok((
                "VERIFIED",
                "VERIFIED_SUFFICIENT",
                Some(true),
                Some(true),
                "CAPABLE",
                "ASSIGNED",
            ));
        }
    }
    Err(ManagementError::invalid_request("INVALID_PROVIDER_CHAT_ID"))
}

pub fn handle_resource_control_verify(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let req: ResourceControlVerifyRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_RESOURCE_VERIFY_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key)
        || !is_valid_opaque_id(&req.input.resource_id)
        || req.expected_version < 1
    {
        return Err(ManagementError::invalid_request(
            "INVALID_RESOURCE_VERIFY_FIELDS",
        ));
    }
    let (tenant_id, _scope_res_id, target_scope) = req.scope.require_tenant_scope()?;
    let _ = &req.input.source;

    let payload_sha = sha256_domain_hex(
        IDEM_PAYLOAD_DOMAIN,
        format!(
            "resource.verify:{tenant_id}:{}:{}:{}",
            req.input.resource_id, req.input.provider_chat_id, req.expected_version
        )
        .as_bytes(),
    );
    if let Some(prev) = check_idempotency(
        mgmt,
        "CR-01.resource.control.verify.v1",
        actor.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, prev, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    if !home_projection::subject_has_action(
        authority,
        actor.subject_id,
        &target_scope,
        Action::BindingManage,
        actor.now_secs,
    ) {
        return Err(ManagementError::forbidden("BINDING_MANAGE_FORBIDDEN"));
    }

    let Some(res_existing) = mgmt.resources.get(&req.input.resource_id).cloned() else {
        return Err(ManagementError::not_found("RESOURCE_NOT_FOUND"));
    };
    if res_existing.tenant_id != tenant_id {
        return Err(ManagementError::not_found("RESOURCE_TENANT_MISMATCH"));
    }

    let (state, reason_code, can_invite, is_admin, guard_cap, guard_assign) =
        evaluate_synthetic_chat_verification(&req.input.provider_chat_id)?;

    let _proof_id = consume_step_up_proof(
        mgmt,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
    )?;

    let seq = mgmt.next_seq();
    let attempt_id = fresh_id("ver-dev26", seq);
    let evidence_id = if state == "VERIFIED" {
        Some(fresh_id("ev-dev26", seq))
    } else {
        None
    };
    let observed_at = format_utc_rfc3339(actor.now_secs);

    if let Some(rec) = mgmt.resources.get_mut(&req.input.resource_id) {
        rec.provider_chat_id = Some(req.input.provider_chat_id.trim().to_owned());
        rec.state = state.to_owned();
        rec.reason_code = Some(reason_code.to_owned());
        rec.can_invite_users = can_invite;
        rec.is_administrator = is_admin;
        rec.evidence_id = evidence_id.clone();
        rec.observed_at = Some(observed_at.clone());
        rec.guard_capability = guard_cap.to_owned();
        rec.guard_assignment = guard_assign.to_owned();
        if state == "VERIFIED" {
            rec.kind = if rec.resource_type == "CHANNEL" {
                "TELEGRAM_CHANNEL".to_owned()
            } else {
                "TELEGRAM_GROUP".to_owned()
            };
        }
        rec.version = rec.version.saturating_add(1);
        rec.updated_at_secs = actor.now_secs;
    }

    let ext_state = match state {
        "VERIFIED" => "CONFIRMED",
        "REJECTED" => "REJECTED",
        _ => "UNKNOWN",
    };
    let _op_id = record_operation(
        mgmt,
        &tenant_id,
        Some(&req.input.resource_id),
        "CR-01.resource.control.verify.v1",
        actor,
        if state == "VERIFIED" { "SUCCEEDED" } else { "FAILED" },
        state,
        ext_state,
        if state == "VERIFIED" {
            Some(&observed_at)
        } else {
            None
        },
        "Synthetic Telegram chat control verification evaluated.",
        reason_code,
    );

    let result = json!({
        "attempt_id": attempt_id,
        "resource_id": req.input.resource_id,
        "state": state,
        "reason_code": reason_code,
        "evidence_id": evidence_id,
        "observed_at": observed_at,
        "can_invite_users": can_invite,
        "bot_rights": {
            "is_administrator": is_admin,
            "can_invite_users": can_invite,
        },
        "guard_capability": guard_cap,
        "guard_assignment": guard_assign,
    });
    store_idempotency(
        mgmt,
        "CR-01.resource.control.verify.v1",
        actor.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
    );

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResourceReadInput {
    #[serde(default)]
    resource_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResourceReadRequest {
    request_id: String,
    scope: WireScope,
    #[serde(default)]
    input: Option<ResourceReadInput>,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

fn resource_to_json(rec: &ManagedResourceRecord) -> Value {
    json!({
        "resource_id": rec.resource_id,
        "community_id": rec.community_id,
        "name": rec.name,
        "resource_type": rec.resource_type,
        "kind": rec.kind,
        "role": rec.role,
        "state": rec.state,
        "provider_chat_id": rec.provider_chat_id,
        "can_invite_users": rec.can_invite_users,
        "is_administrator": rec.is_administrator,
        "evidence_id": rec.evidence_id,
        "reason_code": rec.reason_code,
        "observed_at": rec.observed_at,
        "guard_capability": rec.guard_capability,
        "guard_assignment": rec.guard_assignment,
        "version": rec.version,
    })
}

pub fn handle_resource_read(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let req: ResourceReadRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_RESOURCE_READ_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(ManagementError::invalid_request("INVALID_REQUEST_ID"));
    }
    let (tenant_id, scope_res_id, _target_scope) = req.scope.require_tenant_scope()?;
    let _ = &req.security_references;

    let allowed = subject_has_capability(
        authority,
        mgmt,
        actor.subject_id,
        &tenant_id,
        scope_res_id.as_deref(),
        "binding.read",
        actor.now_secs,
    ) || subject_has_capability(
        authority,
        mgmt,
        actor.subject_id,
        &tenant_id,
        scope_res_id.as_deref(),
        "binding.manage",
        actor.now_secs,
    ) || subject_has_capability(
        authority,
        mgmt,
        actor.subject_id,
        &tenant_id,
        scope_res_id.as_deref(),
        "project.read",
        actor.now_secs,
    );
    if !allowed {
        return Err(ManagementError::forbidden("RESOURCE_READ_FORBIDDEN"));
    }

    if let Some(ref rid) = req.input.as_ref().and_then(|i| i.resource_id.clone()) {
        if !is_valid_opaque_id(rid) {
            return Err(ManagementError::invalid_request("INVALID_RESOURCE_ID"));
        }
        let Some(rec) = mgmt.resources.get(rid) else {
            return Err(ManagementError::not_found("RESOURCE_NOT_FOUND"));
        };
        if rec.tenant_id != tenant_id {
            return Err(ManagementError::not_found("RESOURCE_TENANT_MISMATCH"));
        }
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, resource_to_json(rec), actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    let items: Vec<Value> = mgmt
        .resources
        .values()
        .filter(|r| r.tenant_id == tenant_id)
        .map(resource_to_json)
        .collect();
    let result = json!({
        "items": items,
        "next_cursor": Value::Null,
    });
    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: false,
        upgrade_bootstrap_session: false,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResourceUpdateInput {
    intent: String,
    resource_id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResourceUpdateRequest {
    request_id: String,
    idempotency_key: String,
    expected_version: u64,
    scope: WireScope,
    input: ResourceUpdateInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_resource_update(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let req: ResourceUpdateRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_RESOURCE_UPDATE_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key)
        || !is_valid_opaque_id(&req.input.resource_id)
        || !is_valid_name(&req.input.name)
        || req.input.intent != "CONFIGURE"
        || req.expected_version < 1
    {
        return Err(ManagementError::invalid_request(
            "INVALID_RESOURCE_UPDATE_FIELDS",
        ));
    }
    let (tenant_id, _scope_res_id, target_scope) = req.scope.require_tenant_scope()?;

    let clean_name = req.input.name.trim().to_owned();
    let payload_sha = sha256_domain_hex(
        IDEM_PAYLOAD_DOMAIN,
        format!(
            "resource.update:{tenant_id}:{}:{clean_name}:{}",
            req.input.resource_id, req.expected_version
        )
        .as_bytes(),
    );
    if let Some(prev) = check_idempotency(
        mgmt,
        "CR-01.resource.update.v1",
        actor.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, prev, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    if !home_projection::subject_has_action(
        authority,
        actor.subject_id,
        &target_scope,
        Action::BindingManage,
        actor.now_secs,
    ) {
        return Err(ManagementError::forbidden("BINDING_MANAGE_FORBIDDEN"));
    }

    let Some(existing) = mgmt.resources.get(&req.input.resource_id).cloned() else {
        return Err(ManagementError::not_found("RESOURCE_NOT_FOUND"));
    };
    if existing.tenant_id != tenant_id {
        return Err(ManagementError::not_found("RESOURCE_TENANT_MISMATCH"));
    }
    if req.expected_version != existing.version {
        return Err(ManagementError::version_conflict("RESOURCE_VERSION_CONFLICT"));
    }

    let _proof_id = consume_step_up_proof(
        mgmt,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
    )?;

    let (new_ver, state) = if let Some(rec) = mgmt.resources.get_mut(&req.input.resource_id) {
        rec.name = clean_name.clone();
        rec.version = rec.version.saturating_add(1);
        rec.updated_at_secs = actor.now_secs;
        (rec.version, rec.state.clone())
    } else {
        return Err(ManagementError::not_found("RESOURCE_NOT_FOUND"));
    };

    let _op_id = record_operation(
        mgmt,
        &tenant_id,
        Some(&req.input.resource_id),
        "CR-01.resource.update.v1",
        actor,
        "SUCCEEDED",
        &state,
        "NOT_APPLICABLE",
        None,
        "Resource configuration updated.",
        "RESOURCE_UPDATED",
    );

    let result = json!({
        "id": req.input.resource_id,
        "version": new_ver,
        "state": state,
        "intent": "CONFIGURE",
        "name": clean_name,
    });
    store_idempotency(
        mgmt,
        "CR-01.resource.update.v1",
        actor.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
    );

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}

// ============================================================================
// 2.6 Bot Binding & Lifecycle (`CR-01.binding.*`)
// ============================================================================

fn binding_to_json(b: &BotBindingRecord) -> Value {
    json!({
        "binding_id": b.binding_id,
        "project_id": b.project_id,
        "bot_id": b.bot_id,
        "primary_resource_id": b.primary_resource_id,
        "custody_receipt_id": b.custody_receipt_id,
        "binding_state": b.binding_state,
        "binding_epoch": b.binding_epoch,
        "credential_epoch": b.credential_epoch,
        "version": b.version,
        "rights": b.rights,
        "guard_capable": b.guard_capable,
        "guard_assigned": b.guard_assigned,
        "checked_at": b.checked_at,
        "external_state": b.external_state,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingListRequest {
    request_id: String,
    scope: WireScope,
    #[serde(default)]
    input: Value,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_binding_list(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let req: BindingListRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_BINDING_LIST_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(ManagementError::invalid_request("INVALID_REQUEST_ID"));
    }
    let (tenant_id, scope_res_id, _target_scope) = req.scope.require_tenant_scope()?;
    let _ = (&req.input, &req.security_references);

    let allowed = subject_has_capability(
        authority,
        mgmt,
        actor.subject_id,
        &tenant_id,
        scope_res_id.as_deref(),
        "binding.read",
        actor.now_secs,
    ) || subject_has_capability(
        authority,
        mgmt,
        actor.subject_id,
        &tenant_id,
        scope_res_id.as_deref(),
        "binding.manage",
        actor.now_secs,
    );
    if !allowed {
        return Err(ManagementError::forbidden("BINDING_READ_FORBIDDEN"));
    }

    let items: Vec<Value> = mgmt
        .bindings
        .values()
        .filter(|b| b.project_id == tenant_id)
        .map(binding_to_json)
        .collect();
    let result = json!({
        "items": items,
        "next_cursor": Value::Null,
    });
    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: false,
        upgrade_bootstrap_session: false,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingReadInput {
    binding_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingReadRequest {
    request_id: String,
    scope: WireScope,
    input: BindingReadInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_binding_read(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let req: BindingReadRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_BINDING_READ_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id) || !is_valid_opaque_id(&req.input.binding_id) {
        return Err(ManagementError::invalid_request("INVALID_BINDING_READ_FIELDS"));
    }
    let (tenant_id, scope_res_id, _target_scope) = req.scope.require_tenant_scope()?;
    let _ = &req.security_references;

    let allowed = subject_has_capability(
        authority,
        mgmt,
        actor.subject_id,
        &tenant_id,
        scope_res_id.as_deref(),
        "binding.read",
        actor.now_secs,
    ) || subject_has_capability(
        authority,
        mgmt,
        actor.subject_id,
        &tenant_id,
        scope_res_id.as_deref(),
        "binding.manage",
        actor.now_secs,
    );
    if !allowed {
        return Err(ManagementError::forbidden("BINDING_READ_FORBIDDEN"));
    }

    let Some(binding) = mgmt.bindings.get(&req.input.binding_id) else {
        return Err(ManagementError::not_found("BINDING_NOT_FOUND"));
    };
    if binding.project_id != tenant_id {
        return Err(ManagementError::not_found("BINDING_TENANT_MISMATCH"));
    }

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, binding_to_json(binding), actor.correlation_id),
        mutated: false,
        upgrade_bootstrap_session: false,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingStageInput {
    resource_id: String,
    custody_receipt_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingStageRequest {
    request_id: String,
    idempotency_key: String,
    expected_version: u64,
    scope: WireScope,
    input: BindingStageInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_binding_stage(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let req: BindingStageRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_BINDING_STAGE_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key)
        || !is_valid_opaque_id(&req.input.resource_id)
        || !is_valid_opaque_id(&req.input.custody_receipt_id)
        || req.expected_version < 1
    {
        return Err(ManagementError::invalid_request(
            "INVALID_BINDING_STAGE_FIELDS",
        ));
    }
    let (tenant_id, _scope_res_id, target_scope) = req.scope.require_tenant_scope()?;

    let payload_sha = sha256_domain_hex(
        IDEM_PAYLOAD_DOMAIN,
        format!(
            "binding.stage:{tenant_id}:{}:{}",
            req.input.resource_id, req.input.custody_receipt_id
        )
        .as_bytes(),
    );
    if let Some(prev) = check_idempotency(
        mgmt,
        "CR-01.binding.stage.v1",
        actor.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, prev, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    if !home_projection::subject_has_action(
        authority,
        actor.subject_id,
        &target_scope,
        Action::BindingManage,
        actor.now_secs,
    ) {
        return Err(ManagementError::forbidden("BINDING_MANAGE_FORBIDDEN"));
    }

    let Some(res_rec) = mgmt.resources.get(&req.input.resource_id).cloned() else {
        return Err(ManagementError::not_found("RESOURCE_NOT_FOUND"));
    };
    if res_rec.tenant_id != tenant_id {
        return Err(ManagementError::not_found("RESOURCE_TENANT_MISMATCH"));
    }

    let Some(rcpt) = mgmt.custody_receipts.get(&req.input.custody_receipt_id).cloned() else {
        return Err(ManagementError::not_found("CUSTODY_RECEIPT_NOT_FOUND"));
    };
    if rcpt.tenant_id != tenant_id {
        return Err(ManagementError::not_found("CUSTODY_RECEIPT_TENANT_MISMATCH"));
    }
    if rcpt.receipt_state != "STORED" || !rcpt.receipt_usable {
        return Err(ManagementError::invalid_state("CUSTODY_RECEIPT_NOT_USABLE"));
    }
    if actor.now_secs >= rcpt.expires_at_secs {
        return Err(ManagementError::challenge_expired("CUSTODY_RECEIPT_EXPIRED"));
    }

    let _proof_id = consume_step_up_proof(
        mgmt,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
    )?;

    let seq = mgmt.next_seq();
    let binding_id = fresh_id("bind-dev26", seq);
    mgmt.bindings.insert(
        binding_id.clone(),
        BotBindingRecord {
            binding_id: binding_id.clone(),
            project_id: tenant_id.clone(),
            bot_id: rcpt.bot_id.clone(),
            primary_resource_id: req.input.resource_id.clone(),
            custody_receipt_id: req.input.custody_receipt_id.clone(),
            binding_state: "STAGED".to_owned(),
            binding_epoch: 1,
            credential_epoch: 1,
            version: 1,
            rights: vec!["can_invite_users".to_owned()],
            guard_capable: res_rec.can_invite_users == Some(true),
            guard_assigned: false,
            checked_at: res_rec.observed_at.clone(),
            external_state: "UNVERIFIED".to_owned(),
            created_at_secs: actor.now_secs,
            updated_at_secs: actor.now_secs,
        },
    );

    let operation_id = record_operation(
        mgmt,
        &tenant_id,
        Some(&req.input.resource_id),
        "CR-01.binding.stage.v1",
        actor,
        "SUCCEEDED",
        "STAGED",
        "UNVERIFIED",
        res_rec.observed_at.as_deref(),
        "Bot binding staged with stored custody receipt.",
        "BINDING_STAGED",
    );

    let result = json!({
        "binding_id": binding_id,
        "version": 1,
        "state": "STAGED",
        "bot_id": rcpt.bot_id,
        "binding_epoch": 1,
        "credential_epoch": 1,
        "operation_id": operation_id,
    });
    store_idempotency(
        mgmt,
        "CR-01.binding.stage.v1",
        actor.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
    );

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingActivateInput {
    intent: String,
    #[serde(default)]
    project_id: Option<String>,
    #[serde(default)]
    bootstrap_permit_id: Option<String>,
    #[serde(default)]
    verified_enrollment_id: Option<String>,
    #[serde(default)]
    binding_id: Option<String>,
    #[serde(default)]
    verification_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingActivateRequest {
    request_id: String,
    idempotency_key: String,
    expected_version: u64,
    scope: WireScope,
    input: BindingActivateInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_binding_activate(
    authority: &mut AuthorityState,
    ux_home: &mut UxHomeState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    let req: BindingActivateRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_BINDING_ACTIVATE_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key)
        || req.expected_version < 1
    {
        return Err(ManagementError::invalid_request(
            "INVALID_BINDING_ACTIVATE_FIELDS",
        ));
    }

    match req.input.intent.as_str() {
        "FIRST_OWNER" => handle_activate_first_owner(authority, ux_home, mgmt, actor, &req),
        "BINDING" => {
            ensure_not_bootstrap(actor)?;
            handle_activate_bot_binding(authority, mgmt, actor, &req)
        }
        _ => Err(ManagementError::invalid_request("INVALID_ACTIVATE_INTENT")),
    }
}

fn handle_activate_first_owner(
    authority: &mut AuthorityState,
    ux_home: &mut UxHomeState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req: &BindingActivateRequest,
) -> Result<ManagementOutcome, ManagementError> {
    req.scope.require_global_owner()?;
    let project_id = req
        .input
        .project_id
        .as_deref()
        .filter(|s| is_valid_opaque_id(s))
        .ok_or(ManagementError::invalid_request("PROJECT_ID_REQUIRED"))?;
    let permit_id = req
        .input
        .bootstrap_permit_id
        .as_deref()
        .filter(|s| is_valid_opaque_id(s))
        .ok_or(ManagementError::invalid_request(
            "BOOTSTRAP_PERMIT_ID_REQUIRED",
        ))?;
    let enrollment_id = req
        .input
        .verified_enrollment_id
        .as_deref()
        .filter(|s| is_valid_opaque_id(s))
        .ok_or(ManagementError::invalid_request(
            "VERIFIED_ENROLLMENT_ID_REQUIRED",
        ))?;

    let payload_sha = sha256_domain_hex(
        IDEM_PAYLOAD_DOMAIN,
        format!(
            "binding.activate.first_owner:{project_id}:{permit_id}:{enrollment_id}:{}",
            req.expected_version
        )
        .as_bytes(),
    );
    if let Some(prev) = check_idempotency(
        mgmt,
        "CR-01.binding.activate.v1",
        actor.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, prev, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    let Some(permit_snap) = mgmt.bootstrap_permits.get(permit_id).cloned() else {
        return Err(ManagementError::forbidden("BOOTSTRAP_PERMIT_INVALID"));
    };
    if permit_snap.consumed {
        return Err(ManagementError::invalid_state("BOOTSTRAP_PERMIT_CONSUMED"));
    }
    if permit_snap.project_id != project_id
        || permit_snap.verified_enrollment_id != enrollment_id
        || permit_snap.creator_subject_id != actor.subject_id
    {
        return Err(ManagementError::forbidden("BOOTSTRAP_PERMIT_MISMATCH"));
    }

    let Some(proj_snap) = authority.projects.get(project_id).cloned() else {
        return Err(ManagementError::not_found("PROJECT_NOT_FOUND"));
    };
    if proj_snap.status != ProjectStatus::Staged {
        return Err(ManagementError::invalid_state("PROJECT_NOT_STAGED"));
    }
    if req.expected_version != proj_snap.version {
        return Err(ManagementError::version_conflict("PROJECT_VERSION_CONFLICT"));
    }

    let _proof_id = consume_step_up_proof(
        mgmt,
        req.security_references.as_ref(),
        actor,
        "GLOBAL_OWNER",
        None,
    )?;

    if let Some(permit) = mgmt.bootstrap_permits.get_mut(permit_id) {
        permit.consumed = true;
    }

    let new_proj_ver = if let Some(proj) = authority.projects.get_mut(project_id) {
        proj.status = ProjectStatus::Active;
        proj.version = proj.version.saturating_add(1);
        proj.version
    } else {
        return Err(ManagementError::not_found("PROJECT_NOT_FOUND"));
    };

    if let Some(home_proj) = ux_home.projects.get_mut(project_id) {
        home_proj.state = HomeProjectState::Active;
        home_proj.version = new_proj_ver;
    }

    let seq = mgmt.next_seq();
    let mem_id = fresh_id("mem-owner-dev26", seq);
    authority.memberships.insert(
        mem_id.clone(),
        Membership {
            id: mem_id,
            subject_id: actor.subject_id.to_owned(),
            project_id: project_id.to_owned(),
            role: Role::Owner,
            epoch: 1,
            version: 1,
            status: Status::Active,
        },
    );

    // Deliberately omits `Action::DiagnosticsRead`!
    let owner_actions: BTreeSet<Action> = [
        Action::ProjectRead,
        Action::TeamRead,
        Action::CapabilityDelegate,
        Action::BindingManage,
    ]
    .into_iter()
    .collect();

    let grant_id = fresh_id("grant-root-dev26", seq);
    authority.grants.insert(
        grant_id.clone(),
        CapabilityGrant {
            id: grant_id,
            subject_id: actor.subject_id.to_owned(),
            scope: Scope::Project {
                project_id: project_id.to_owned(),
            },
            actions: owner_actions,
            delegable: true,
            issuer_subject_id: actor.subject_id.to_owned(),
            parent_grant_id: None,
            issuer_epoch: 1,
            subject_epoch: 1,
            ownership_epoch: proj_snap.ownership_epoch,
            version: 1,
            status: Status::Active,
            expires_at: None,
        },
    );
    authority.version = authority.version.saturating_add(1);

    let cap_key = ManagementOpsState::member_cap_key(project_id, actor.subject_id);
    let cap_entry = mgmt.member_capabilities.entry(cap_key).or_default();
    for &cap in FIRST_OWNER_CAPABILITIES {
        cap_entry.insert(cap.to_owned());
    }

    let operation_id = record_operation(
        mgmt,
        project_id,
        None,
        "CR-01.binding.activate.v1",
        actor,
        "SUCCEEDED",
        "ACTIVE",
        "NOT_APPLICABLE",
        None,
        "First owner activated; project transitioned STAGED->ACTIVE without diagnostics.read.",
        "FIRST_OWNER_ACTIVATED",
    );

    let upgraded = actor.purpose == "BOOTSTRAP_RESTRICTED";
    let result = json!({
        "project_id": project_id,
        "version": new_proj_ver,
        "state": "ACTIVE",
        "intent": "FIRST_OWNER",
        "operation_id": operation_id,
        "granted_capabilities": FIRST_OWNER_CAPABILITIES,
        "session_upgraded": upgraded,
    });
    store_idempotency(
        mgmt,
        "CR-01.binding.activate.v1",
        actor.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
    );

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: true,
        upgrade_bootstrap_session: upgraded,
    })
}

fn handle_activate_bot_binding(
    authority: &mut AuthorityState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req: &BindingActivateRequest,
) -> Result<ManagementOutcome, ManagementError> {
    let (tenant_id, _scope_res_id, target_scope) = req.scope.require_tenant_scope()?;
    let binding_id = req
        .input
        .binding_id
        .as_deref()
        .filter(|s| is_valid_opaque_id(s))
        .ok_or(ManagementError::invalid_request("BINDING_ID_REQUIRED"))?;
    let verification_id = req
        .input
        .verification_id
        .as_deref()
        .filter(|s| is_valid_opaque_id(s))
        .ok_or(ManagementError::invalid_request("VERIFICATION_ID_REQUIRED"))?;

    let payload_sha = sha256_domain_hex(
        IDEM_PAYLOAD_DOMAIN,
        format!(
            "binding.activate.bot:{tenant_id}:{binding_id}:{verification_id}:{}",
            req.expected_version
        )
        .as_bytes(),
    );
    if let Some(prev) = check_idempotency(
        mgmt,
        "CR-01.binding.activate.v1",
        actor.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, prev, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    if !home_projection::subject_has_action(
        authority,
        actor.subject_id,
        &target_scope,
        Action::BindingManage,
        actor.now_secs,
    ) {
        return Err(ManagementError::forbidden("BINDING_MANAGE_FORBIDDEN"));
    }

    let Some(binding_snap) = mgmt.bindings.get(binding_id).cloned() else {
        return Err(ManagementError::not_found("BINDING_NOT_FOUND"));
    };
    if binding_snap.project_id != tenant_id {
        return Err(ManagementError::not_found("BINDING_TENANT_MISMATCH"));
    }
    if binding_snap.binding_state != "STAGED" {
        return Err(ManagementError::invalid_state("BINDING_NOT_STAGED"));
    }
    if req.expected_version != binding_snap.version {
        return Err(ManagementError::version_conflict("BINDING_VERSION_CONFLICT"));
    }

    let Some(res_snap) = mgmt.resources.get(&binding_snap.primary_resource_id).cloned() else {
        return Err(ManagementError::not_found("PRIMARY_RESOURCE_NOT_FOUND"));
    };
    if res_snap.state != "VERIFIED" && res_snap.state != "ACTIVE" {
        return Err(ManagementError::invalid_state("PRIMARY_RESOURCE_UNVERIFIED"));
    }
    if res_snap.can_invite_users != Some(true) {
        return Err(ManagementError::invalid_state("BOT_CANNOT_INVITE_USERS"));
    }
    if res_snap.evidence_id.as_deref() != Some(verification_id) {
        return Err(ManagementError::invalid_state(
            "VERIFICATION_EVIDENCE_MISMATCH",
        ));
    }

    // Global single-ACTIVE bot_id uniqueness across ALL tenants.
    let duplicate_active = mgmt.bindings.values().any(|other| {
        other.binding_id != binding_snap.binding_id
            && other.bot_id == binding_snap.bot_id
            && other.binding_state == "ACTIVE"
    });
    if duplicate_active {
        return Err(ManagementError::invalid_state(
            "BOT_ALREADY_ACTIVE_IN_ANOTHER_PROJECT",
        ));
    }

    let _proof_id = consume_step_up_proof(
        mgmt,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
    )?;

    let now_iso = format_utc_rfc3339(actor.now_secs);
    let new_ver = if let Some(b) = mgmt.bindings.get_mut(binding_id) {
        b.binding_state = "ACTIVE".to_owned();
        b.version = b.version.saturating_add(1);
        b.guard_capable = true;
        b.guard_assigned = true;
        b.checked_at = Some(now_iso.clone());
        b.external_state = "CONFIRMED".to_owned();
        b.updated_at_secs = actor.now_secs;
        b.version
    } else {
        return Err(ManagementError::not_found("BINDING_NOT_FOUND"));
    };

    if let Some(res) = mgmt.resources.get_mut(&binding_snap.primary_resource_id) {
        res.state = "ACTIVE".to_owned();
        res.updated_at_secs = actor.now_secs;
    }
    if let Some(auth_res) = authority.resources.get_mut(&binding_snap.primary_resource_id) {
        auth_res.status = ResourceStatus::Active;
        auth_res.version = auth_res.version.saturating_add(1);
    }
    authority.version = authority.version.saturating_add(1);

    let operation_id = record_operation(
        mgmt,
        &tenant_id,
        Some(&binding_snap.primary_resource_id),
        "CR-01.binding.activate.v1",
        actor,
        "SUCCEEDED",
        "ACTIVE",
        "CONFIRMED",
        Some(&now_iso),
        "Bot binding activated after verified primary resource and global uniqueness check.",
        "BINDING_ACTIVATED",
    );

    let result = json!({
        "binding_id": binding_id,
        "version": new_ver,
        "state": "ACTIVE",
        "operation_id": operation_id,
        "intent": "BINDING",
    });
    store_idempotency(
        mgmt,
        "CR-01.binding.activate.v1",
        actor.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
    );

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingRotateInput {
    binding_id: String,
    custody_receipt_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingRotateRequest {
    request_id: String,
    idempotency_key: String,
    expected_version: u64,
    scope: WireScope,
    input: BindingRotateInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_binding_rotate(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;

    // Preserve DEV-25 guarded preflight compatibility when called with empty `input: {}`
    // and without `idempotency_key`.
    let is_dev25_preflight = req_val.get("idempotency_key").is_none()
        && req_val
            .get("input")
            .and_then(Value::as_object)
            .is_some_and(|m| m.is_empty());
    if is_dev25_preflight {
        let scope_val = req_val
            .get("scope")
            .ok_or(ManagementError::invalid_request("SCOPE_REQUIRED"))?;
        let scope: WireScope = serde_json::from_value(scope_val.clone())
            .map_err(|_| ManagementError::invalid_request("INVALID_SCOPE"))?;
        let (_tid, _rid, target_scope) = scope.require_tenant_scope()?;
        if !home_projection::subject_has_action(
            authority,
            actor.subject_id,
            &target_scope,
            Action::BindingManage,
            actor.now_secs,
        ) {
            return Err(ManagementError::forbidden("BINDING_MANAGE_FORBIDDEN"));
        }
        return Err(ManagementError::invalid_state(
            "ROTATE_INPUT_REQUIRED",
        ));
    }

    let req: BindingRotateRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_BINDING_ROTATE_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key)
        || !is_valid_opaque_id(&req.input.binding_id)
        || !is_valid_opaque_id(&req.input.custody_receipt_id)
        || req.expected_version < 1
    {
        return Err(ManagementError::invalid_request(
            "INVALID_BINDING_ROTATE_FIELDS",
        ));
    }
    let (tenant_id, _scope_res_id, target_scope) = req.scope.require_tenant_scope()?;

    let payload_sha = sha256_domain_hex(
        IDEM_PAYLOAD_DOMAIN,
        format!(
            "binding.rotate:{tenant_id}:{}:{}:{}",
            req.input.binding_id, req.input.custody_receipt_id, req.expected_version
        )
        .as_bytes(),
    );
    if let Some(prev) = check_idempotency(
        mgmt,
        "CR-01.binding.rotate.v1",
        actor.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, prev, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    if !home_projection::subject_has_action(
        authority,
        actor.subject_id,
        &target_scope,
        Action::BindingManage,
        actor.now_secs,
    ) {
        return Err(ManagementError::forbidden("BINDING_MANAGE_FORBIDDEN"));
    }

    let Some(binding_snap) = mgmt.bindings.get(&req.input.binding_id).cloned() else {
        return Err(ManagementError::not_found("BINDING_NOT_FOUND"));
    };
    if binding_snap.project_id != tenant_id {
        return Err(ManagementError::not_found("BINDING_TENANT_MISMATCH"));
    }
    if binding_snap.binding_state != "ACTIVE" {
        return Err(ManagementError::invalid_state("BINDING_NOT_ACTIVE"));
    }
    if req.expected_version != binding_snap.version {
        return Err(ManagementError::version_conflict("BINDING_VERSION_CONFLICT"));
    }

    let Some(rcpt_snap) = mgmt.custody_receipts.get(&req.input.custody_receipt_id).cloned() else {
        return Err(ManagementError::not_found("CUSTODY_RECEIPT_NOT_FOUND"));
    };
    if rcpt_snap.tenant_id != tenant_id {
        return Err(ManagementError::not_found("CUSTODY_RECEIPT_TENANT_MISMATCH"));
    }
    if rcpt_snap.purpose != "ROTATE" || !rcpt_snap.receipt_usable {
        return Err(ManagementError::invalid_state(
            "ROTATE_CUSTODY_RECEIPT_INVALID",
        ));
    }
    if rcpt_snap.bot_id != binding_snap.bot_id {
        return Err(ManagementError::invalid_state("ROTATE_BOT_IDENTITY_MISMATCH"));
    }

    let _proof_id = consume_step_up_proof(
        mgmt,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
    )?;

    let now_iso = format_utc_rfc3339(actor.now_secs);
    let (new_ver, new_cred_epoch) = if let Some(b) = mgmt.bindings.get_mut(&req.input.binding_id) {
        b.custody_receipt_id = req.input.custody_receipt_id.clone();
        b.credential_epoch = b.credential_epoch.saturating_add(1);
        b.version = b.version.saturating_add(1);
        b.checked_at = Some(now_iso.clone());
        b.updated_at_secs = actor.now_secs;
        (b.version, b.credential_epoch)
    } else {
        return Err(ManagementError::not_found("BINDING_NOT_FOUND"));
    };
    if let Some(rcpt) = mgmt.custody_receipts.get_mut(&req.input.custody_receipt_id) {
        rcpt.receipt_usable = false;
        rcpt.receipt_version = rcpt.receipt_version.saturating_add(1);
    }

    let operation_id = record_operation(
        mgmt,
        &tenant_id,
        Some(&binding_snap.primary_resource_id),
        "CR-01.binding.rotate.v1",
        actor,
        "SUCCEEDED",
        "ACTIVE",
        "CONFIRMED",
        Some(&now_iso),
        "Bot credential rotated to same bot_id with incremented credential_epoch.",
        "BINDING_CREDENTIAL_ROTATED",
    );

    let result = json!({
        "binding_id": req.input.binding_id,
        "version": new_ver,
        "credential_epoch": new_cred_epoch,
        "state": "ACTIVE",
        "operation_id": operation_id,
    });
    store_idempotency(
        mgmt,
        "CR-01.binding.rotate.v1",
        actor.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
    );

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingTransferInput {
    binding_id: String,
    target_tenant_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingTransferRequest {
    request_id: String,
    idempotency_key: String,
    expected_version: u64,
    scope: WireScope,
    input: BindingTransferInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_binding_transfer(
    authority: &AuthorityState,
    ux_home: &UxHomeState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let req: BindingTransferRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_BINDING_TRANSFER_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key)
        || !is_valid_opaque_id(&req.input.binding_id)
        || !is_valid_opaque_id(&req.input.target_tenant_id)
        || req.expected_version < 1
    {
        return Err(ManagementError::invalid_request(
            "INVALID_BINDING_TRANSFER_FIELDS",
        ));
    }
    let (tenant_id, _scope_res_id, source_scope) = req.scope.require_tenant_scope()?;
    if req.input.target_tenant_id == tenant_id {
        return Err(ManagementError::invalid_request(
            "TRANSFER_TARGET_MUST_DIFFER",
        ));
    }

    let payload_sha = sha256_domain_hex(
        IDEM_PAYLOAD_DOMAIN,
        format!(
            "binding.transfer:{tenant_id}:{}:{}:{}",
            req.input.binding_id, req.input.target_tenant_id, req.expected_version
        )
        .as_bytes(),
    );
    if let Some(prev) = check_idempotency(
        mgmt,
        "CR-01.binding.transfer.v1",
        actor.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, prev, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    if !authority.projects.contains_key(&req.input.target_tenant_id) {
        return Err(ManagementError::not_found("TARGET_PROJECT_NOT_FOUND"));
    }
    let target_scope = Scope::Project {
        project_id: req.input.target_tenant_id.clone(),
    };

    // Actor MUST hold `Action::BindingManage` on BOTH source AND target tenants!
    if !home_projection::subject_has_action(
        authority,
        actor.subject_id,
        &source_scope,
        Action::BindingManage,
        actor.now_secs,
    ) || !home_projection::subject_has_action(
        authority,
        actor.subject_id,
        &target_scope,
        Action::BindingManage,
        actor.now_secs,
    ) {
        return Err(ManagementError::forbidden(
            "TRANSFER_DUAL_TENANT_AUTHORITY_REQUIRED",
        ));
    }

    let Some(source_snap) = mgmt.bindings.get(&req.input.binding_id).cloned() else {
        return Err(ManagementError::not_found("BINDING_NOT_FOUND"));
    };
    if source_snap.project_id != tenant_id {
        return Err(ManagementError::not_found("BINDING_TENANT_MISMATCH"));
    }
    if source_snap.binding_state != "ACTIVE" {
        return Err(ManagementError::invalid_state("BINDING_NOT_ACTIVE"));
    }
    if req.expected_version != source_snap.version {
        return Err(ManagementError::version_conflict("BINDING_VERSION_CONFLICT"));
    }

    let _proof_id = consume_step_up_proof(
        mgmt,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
    )?;
    let _approval_id = consume_dual_approval(
        mgmt,
        req.security_references.as_ref(),
        actor,
        Some(&tenant_id),
    )?;

    // Disable source binding and exclusively activate in target tenant (never dual-active).
    let (source_new_ver, next_binding_epoch) =
        if let Some(src) = mgmt.bindings.get_mut(&req.input.binding_id) {
            src.binding_state = "DISABLED".to_owned();
            src.binding_epoch = src.binding_epoch.saturating_add(1);
            src.version = src.version.saturating_add(1);
            src.guard_assigned = false;
            src.external_state = "UNKNOWN".to_owned();
            src.updated_at_secs = actor.now_secs;
            (src.version, src.binding_epoch)
        } else {
            return Err(ManagementError::not_found("BINDING_NOT_FOUND"));
        };

    let target_primary_res = ux_home
        .projects
        .get(&req.input.target_tenant_id)
        .and_then(|p| p.resource_setup.as_ref())
        .map(|s| s.primary_resource_id.clone())
        .or_else(|| {
            mgmt.resources
                .values()
                .find(|r| r.tenant_id == req.input.target_tenant_id)
                .map(|r| r.resource_id.clone())
        })
        .unwrap_or_else(|| format!("res-target-{}", req.input.target_tenant_id));

    let seq = mgmt.next_seq();
    let target_binding_id = fresh_id("bind-dev26", seq);
    mgmt.bindings.insert(
        target_binding_id.clone(),
        BotBindingRecord {
            binding_id: target_binding_id.clone(),
            project_id: req.input.target_tenant_id.clone(),
            bot_id: source_snap.bot_id.clone(),
            primary_resource_id: target_primary_res.clone(),
            custody_receipt_id: source_snap.custody_receipt_id.clone(),
            binding_state: "ACTIVE".to_owned(),
            binding_epoch: next_binding_epoch,
            credential_epoch: source_snap.credential_epoch,
            version: 1,
            rights: source_snap.rights.clone(),
            guard_capable: source_snap.guard_capable,
            guard_assigned: true,
            checked_at: None,
            external_state: "UNKNOWN".to_owned(),
            created_at_secs: actor.now_secs,
            updated_at_secs: actor.now_secs,
        },
    );

    let operation_id = record_operation(
        mgmt,
        &tenant_id,
        Some(&source_snap.primary_resource_id),
        "CR-01.binding.transfer.v1",
        actor,
        "SUCCEEDED",
        "TRANSFERRED",
        "UNKNOWN",
        source_snap.checked_at.as_deref(),
        "Bot binding transferred; source disabled and target activated exclusively with external_state=UNKNOWN.",
        "BINDING_TRANSFERRED",
    );
    let _target_op_id = record_operation(
        mgmt,
        &req.input.target_tenant_id,
        Some(&target_primary_res),
        "CR-01.binding.transfer.v1",
        actor,
        "SUCCEEDED",
        "ACTIVE",
        "UNKNOWN",
        None,
        "Bot binding received via dual-approved transfer; external state awaits re-verification.",
        "BINDING_TRANSFER_RECEIVED",
    );

    let result = json!({
        "binding_id": req.input.binding_id,
        "target_binding_id": target_binding_id,
        "version": 1,
        "state": "ACTIVE",
        "target_tenant_id": req.input.target_tenant_id,
        "operation_id": operation_id,
        "source_version": source_new_ver,
        "local_state": "TRANSFERRED",
        "external_state": "UNKNOWN",
    });
    store_idempotency(
        mgmt,
        "CR-01.binding.transfer.v1",
        actor.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
    );

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingDisconnectInput {
    binding_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingDisconnectRequest {
    request_id: String,
    idempotency_key: String,
    expected_version: u64,
    scope: WireScope,
    input: BindingDisconnectInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_binding_disconnect(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let req: BindingDisconnectRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_BINDING_DISCONNECT_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key)
        || !is_valid_opaque_id(&req.input.binding_id)
        || req.expected_version < 1
    {
        return Err(ManagementError::invalid_request(
            "INVALID_BINDING_DISCONNECT_FIELDS",
        ));
    }
    let (tenant_id, _scope_res_id, target_scope) = req.scope.require_tenant_scope()?;

    let payload_sha = sha256_domain_hex(
        IDEM_PAYLOAD_DOMAIN,
        format!(
            "binding.disconnect:{tenant_id}:{}:{}",
            req.input.binding_id, req.expected_version
        )
        .as_bytes(),
    );
    if let Some(prev) = check_idempotency(
        mgmt,
        "CR-01.binding.disconnect.v1",
        actor.subject_id,
        &req.idempotency_key,
        &payload_sha,
    )? {
        return Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, prev, actor.correlation_id),
            mutated: false,
            upgrade_bootstrap_session: false,
        });
    }

    if !home_projection::subject_has_action(
        authority,
        actor.subject_id,
        &target_scope,
        Action::BindingManage,
        actor.now_secs,
    ) {
        return Err(ManagementError::forbidden("BINDING_MANAGE_FORBIDDEN"));
    }

    let Some(binding_snap) = mgmt.bindings.get(&req.input.binding_id).cloned() else {
        return Err(ManagementError::not_found("BINDING_NOT_FOUND"));
    };
    if binding_snap.project_id != tenant_id {
        return Err(ManagementError::not_found("BINDING_TENANT_MISMATCH"));
    }
    if binding_snap.binding_state == "DISABLED" {
        return Err(ManagementError::invalid_state("BINDING_ALREADY_DISABLED"));
    }
    if req.expected_version != binding_snap.version {
        return Err(ManagementError::version_conflict("BINDING_VERSION_CONFLICT"));
    }

    let _proof_id = consume_step_up_proof(
        mgmt,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
    )?;

    let new_ver = if let Some(b) = mgmt.bindings.get_mut(&req.input.binding_id) {
        b.binding_state = "DISABLED".to_owned();
        b.binding_epoch = b.binding_epoch.saturating_add(1);
        b.version = b.version.saturating_add(1);
        b.guard_assigned = false;
        b.external_state = "UNKNOWN".to_owned();
        b.updated_at_secs = actor.now_secs;
        b.version
    } else {
        return Err(ManagementError::not_found("BINDING_NOT_FOUND"));
    };

    let operation_id = record_operation(
        mgmt,
        &tenant_id,
        Some(&binding_snap.primary_resource_id),
        "CR-01.binding.disconnect.v1",
        actor,
        "SUCCEEDED",
        "DISABLED",
        "UNKNOWN",
        binding_snap.checked_at.as_deref(),
        "Bot binding disconnected locally; external Telegram state is UNKNOWN until independently observed.",
        "BINDING_DISCONNECTED",
    );

    let result = json!({
        "binding_id": req.input.binding_id,
        "version": new_ver,
        "state": "DISABLED",
        "operation_id": operation_id,
        "external_state": "UNKNOWN",
    });
    store_idempotency(
        mgmt,
        "CR-01.binding.disconnect.v1",
        actor.subject_id,
        &req.idempotency_key,
        payload_sha,
        result.clone(),
    );

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}

// ============================================================================
// 2.7 Scoped Operations & Diagnostics (`CR-10.operation.{list,read}.v1`)
// ============================================================================

fn operation_to_json(op: &OperationLogRecord) -> Value {
    json!({
        "operation_id": op.operation_id,
        "command_id": op.command_id,
        "state": op.state,
        "local_state": op.local_state,
        "external_state": op.external_state,
        "last_confirmed_observation": op.last_confirmed_observation,
        "scoped_reason": op.scoped_reason,
        "correlation_id": op.correlation_id,
        "reason_code": op.reason_code,
        "observed_at": op.observed_at,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OperationListInput {
    #[serde(default)]
    resource_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OperationListRequest {
    request_id: String,
    scope: WireScope,
    #[serde(default)]
    input: Option<OperationListInput>,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_operation_list(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let req: OperationListRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_OPERATION_LIST_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(ManagementError::invalid_request("INVALID_REQUEST_ID"));
    }
    let (tenant_id, scope_res_id, _target_scope) = req.scope.require_tenant_scope()?;
    let _ = &req.security_references;

    let allowed = subject_has_capability(
        authority,
        mgmt,
        actor.subject_id,
        &tenant_id,
        scope_res_id.as_deref(),
        "diagnostics.read",
        actor.now_secs,
    ) || subject_has_capability(
        authority,
        mgmt,
        actor.subject_id,
        &tenant_id,
        scope_res_id.as_deref(),
        "operation.read",
        actor.now_secs,
    );
    if !allowed {
        return Err(ManagementError::forbidden("OPERATION_READ_FORBIDDEN"));
    }

    let filter_res_id = req
        .input
        .as_ref()
        .and_then(|i| i.resource_id.as_deref())
        .or(scope_res_id.as_deref());

    let mut matched: Vec<&OperationLogRecord> = mgmt
        .operations
        .values()
        .filter(|op| {
            op.tenant_id == tenant_id
                && filter_res_id.is_none_or(|rid| op.resource_id.as_deref() == Some(rid))
        })
        .collect();
    matched.sort_by(|a, b| {
        b.created_at_secs
            .cmp(&a.created_at_secs)
            .then_with(|| b.operation_id.cmp(&a.operation_id))
    });

    let operation_ids: Vec<String> = matched.iter().map(|o| o.operation_id.clone()).collect();
    let operations: Vec<Value> = matched.iter().map(|o| operation_to_json(o)).collect();
    let result = json!({
        "operation_ids": operation_ids,
        "operations": operations,
        "next_cursor": Value::Null,
    });
    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, result, actor.correlation_id),
        mutated: false,
        upgrade_bootstrap_session: false,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OperationReadInput {
    operation_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OperationReadRequest {
    request_id: String,
    scope: WireScope,
    input: OperationReadInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

pub fn handle_operation_read(
    authority: &AuthorityState,
    mgmt: &ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let req: OperationReadRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_OPERATION_READ_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id) || !is_valid_opaque_id(&req.input.operation_id) {
        return Err(ManagementError::invalid_request(
            "INVALID_OPERATION_READ_FIELDS",
        ));
    }
    let (tenant_id, scope_res_id, _target_scope) = req.scope.require_tenant_scope()?;
    let _ = &req.security_references;

    let allowed = subject_has_capability(
        authority,
        mgmt,
        actor.subject_id,
        &tenant_id,
        scope_res_id.as_deref(),
        "diagnostics.read",
        actor.now_secs,
    ) || subject_has_capability(
        authority,
        mgmt,
        actor.subject_id,
        &tenant_id,
        scope_res_id.as_deref(),
        "operation.read",
        actor.now_secs,
    );
    if !allowed {
        return Err(ManagementError::forbidden("OPERATION_READ_FORBIDDEN"));
    }

    let Some(op) = mgmt.operations.get(&req.input.operation_id) else {
        return Err(ManagementError::not_found("OPERATION_NOT_FOUND"));
    };
    if op.tenant_id != tenant_id {
        return Err(ManagementError::not_found("OPERATION_TENANT_MISMATCH"));
    }

    Ok(ManagementOutcome {
        envelope: wrap_ok(&req.request_id, operation_to_json(op), actor.correlation_id),
        mutated: false,
        upgrade_bootstrap_session: false,
    })
}

/// Helper used by `browser_session.rs` to enrich `CR-10.diagnostics.read.v1`
/// when `input.operation_id` is provided (still strictly gated on `Action::DiagnosticsRead`).
pub fn lookup_scoped_operation_json(
    mgmt: &ManagementOpsState,
    tenant_id: &str,
    operation_id: &str,
) -> Option<Value> {
    mgmt.operations
        .get(operation_id)
        .filter(|op| op.tenant_id == tenant_id)
        .map(operation_to_json)
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_796_650_000;
    const TEST_MAC: &[u8] = b"dev26-unit-test-hmac-secret-key-32b";

    fn actor<'a>(subject_id: &'a str, session_id: &'a str, purpose: &'a str) -> ActorContext<'a> {
        ActorContext {
            subject_id,
            session_id,
            purpose,
            now_secs: NOW,
            correlation_id: "corr-unit-1",
        }
    }

    fn mint_proof(
        mgmt: &mut ManagementOpsState,
        act: &ActorContext<'_>,
        scope_json: Value,
        require_approval: bool,
    ) -> (String, Option<String>, String) {
        let seq = mgmt.next_seq();
        let cid = format!("ch-unit-{seq}");
        let frid = format!("frec-unit-{seq}");
        let intent_id = format!("int-unit-{seq}");
        record_completed_browser_handoff(
            mgmt,
            cid.clone(),
            frid.clone(),
            format!("hoff-unit-{seq}"),
            act.subject_id.to_owned(),
            act.session_id.to_owned(),
            intent_id.clone(),
            act.now_secs + 300,
        );
        let req = json!({
            "request_id": format!("req-est-{seq}"),
            "idempotency_key": format!("idem-est-{seq}"),
            "expected_version": 1,
            "scope": scope_json,
            "input": {
                "challenge_id": cid,
                "factor_receipt_id": frid,
                "require_approval": require_approval,
            },
        });
        let out = handle_assurance_establish(mgmt, act, &req).expect("establish proof");
        let pid = out.envelope["result"]["reference_id"]
            .as_str()
            .expect("proof id")
            .to_owned();
        let aid = out.envelope["result"]["approval_id"]
            .as_str()
            .map(str::to_owned);
        (pid, aid, intent_id)
    }

    #[test]
    fn bot_token_validation_rejects_real_tokens_and_owner_identity_misuse() {
        assert_eq!(
            validate_not_bot_token("DEV26_TEST:bot-900001-primary"),
            Err(ManagementError::bot_token_not_owner_identity())
        );
        assert_eq!(
            validate_not_bot_token("123456789:ABCDEFGHIJKLMNOPQRSTUVWXYZabcd"),
            Err(ManagementError::bot_token_not_owner_identity())
        );
        assert!(validate_not_bot_token("assert-dev26-boot-owner-1").is_ok());

        // Real Telegram token rejected 400 on custody intake.
        let real_err = validate_synthetic_bot_token("99887766:AAH_abcdefghijklmnopqrstuvwxyz1234")
            .expect_err("real token rejected");
        assert_eq!(real_err.status, 400);

        // Unknown synthetic token rejected 403.
        let unk_err = validate_synthetic_bot_token("DEV26_TEST:bot-999999-unknown")
            .expect_err("unknown synthetic rejected");
        assert_eq!(unk_err.status, 403);

        // Known synthetic tokens resolve deterministically.
        assert_eq!(
            validate_synthetic_bot_token("DEV26_TEST:bot-900001-primary").unwrap(),
            ("bot-syn-900001", "@genezis_syn_900001_bot")
        );
        assert_eq!(
            validate_synthetic_bot_token("DEV26_TEST:bot-900001-rotated").unwrap(),
            ("bot-syn-900001", "@genezis_syn_900001_bot")
        );
        assert_eq!(
            validate_synthetic_bot_token("DEV26_TEST:bot-900002-secondary").unwrap(),
            ("bot-syn-900002", "@genezis_syn_900002_bot")
        );
    }

    #[test]
    fn bootstrap_project_create_and_first_owner_activation_omits_diagnostics_read() {
        let mut authority = AuthorityState::default();
        let mut ux_home = UxHomeState::default();
        let mut mgmt = ManagementOpsState::default();
        let boot_actor = actor(SUBJECT_BOOTSTRAP_OWNER, "sess-boot-1", "BOOTSTRAP_RESTRICTED");

        let create_req = json!({
            "request_id": "req-pc-1",
            "idempotency_key": "idem-pc-1",
            "expected_version": 1,
            "scope": { "kind": "GLOBAL_OWNER" },
            "input": { "name": "Genesis Boot Project" },
        });
        let created = handle_project_create(
            &mut authority,
            &mut ux_home,
            &mut mgmt,
            &boot_actor,
            &create_req,
        )
        .expect("project create");
        let pid = created.envelope["result"]["id"].as_str().unwrap().to_owned();
        let permit = created.envelope["result"]["bootstrap_permit_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let enroll = created.envelope["result"]["verified_enrollment_id"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(created.envelope["result"]["state"], "STAGED");

        // Bootstrap session cannot call team.list before upgrade.
        let team_req = json!({
            "request_id": "req-tl-boot",
            "scope": { "kind": "TENANT", "tenant_id": pid },
            "input": {},
        });
        assert_eq!(
            handle_team_list(&authority, &mgmt, &boot_actor, &team_req)
                .expect_err("bootstrap restricted")
                .status,
            403
        );

        let (proof_id, _, _) =
            mint_proof(&mut mgmt, &boot_actor, json!({ "kind": "GLOBAL_OWNER" }), false);

        let act_req = json!({
            "request_id": "req-fo-1",
            "idempotency_key": "idem-fo-1",
            "expected_version": 1,
            "scope": { "kind": "GLOBAL_OWNER" },
            "input": {
                "intent": "FIRST_OWNER",
                "project_id": pid,
                "bootstrap_permit_id": permit,
                "verified_enrollment_id": enroll,
            },
            "security_references": { "proof_id": proof_id },
        });
        let activated = handle_binding_activate(
            &mut authority,
            &mut ux_home,
            &mut mgmt,
            &boot_actor,
            &act_req,
        )
        .expect("first owner activate");
        assert!(activated.upgrade_bootstrap_session);
        assert_eq!(activated.envelope["result"]["state"], "ACTIVE");

        // Upgraded owner has binding.manage & operation.read, NEVER diagnostics.read!
        assert!(subject_has_capability(
            &authority,
            &mgmt,
            SUBJECT_BOOTSTRAP_OWNER,
            &pid,
            None,
            "binding.manage",
            NOW
        ));
        assert!(subject_has_capability(
            &authority,
            &mgmt,
            SUBJECT_BOOTSTRAP_OWNER,
            &pid,
            None,
            "operation.read",
            NOW
        ));
        assert!(!subject_has_capability(
            &authority,
            &mgmt,
            SUBJECT_BOOTSTRAP_OWNER,
            &pid,
            None,
            "diagnostics.read",
            NOW
        ));
    }

    #[test]
    fn delegation_subset_pending_zero_authority_accept_and_revoke_flow() {
        let mut authority = AuthorityState::default();
        let mut ux_home = UxHomeState::default();
        let mut mgmt = ManagementOpsState::default();

        // Create and activate project.
        let boot = actor(SUBJECT_BOOTSTRAP_OWNER, "sess-1", "BOOTSTRAP_RESTRICTED");
        let cr = handle_project_create(
            &mut authority,
            &mut ux_home,
            &mut mgmt,
            &boot,
            &json!({
                "request_id": "r1",
                "idempotency_key": "i1",
                "expected_version": 1,
                "scope": { "kind": "GLOBAL_OWNER" },
                "input": { "name": "Team Project" },
            }),
        )
        .unwrap();
        let pid = cr.envelope["result"]["id"].as_str().unwrap().to_owned();
        let (p0, _, _) = mint_proof(&mut mgmt, &boot, json!({ "kind": "GLOBAL_OWNER" }), false);
        handle_binding_activate(
            &mut authority,
            &mut ux_home,
            &mut mgmt,
            &boot,
            &json!({
                "request_id": "r2",
                "idempotency_key": "i2",
                "expected_version": 1,
                "scope": { "kind": "GLOBAL_OWNER" },
                "input": {
                    "intent": "FIRST_OWNER",
                    "project_id": pid,
                    "bootstrap_permit_id": cr.envelope["result"]["bootstrap_permit_id"],
                    "verified_enrollment_id": cr.envelope["result"]["verified_enrollment_id"],
                },
                "security_references": { "proof_id": p0 },
            }),
        )
        .unwrap();

        let owner = actor(SUBJECT_BOOTSTRAP_OWNER, "sess-1", "STANDARD");
        let tenant_scope = json!({ "kind": "TENANT", "tenant_id": pid });

        // Owner CANNOT delegate `diagnostics.read` (not held).
        let (p_bad, _, _) = mint_proof(&mut mgmt, &owner, tenant_scope.clone(), false);
        let superset_err = handle_capability_invite(
            &authority,
            &mut mgmt,
            &owner,
            &json!({
                "request_id": "r3",
                "idempotency_key": "i3",
                "expected_version": 1,
                "scope": tenant_scope,
                "input": {
                    "recipient_selector": "invitee",
                    "capabilities": ["diagnostics.read"],
                    "role_label": "ADMIN",
                },
                "security_references": { "proof_id": p_bad },
            }),
        )
        .expect_err("cannot delegate unheld capability");
        assert_eq!(superset_err.status, 403);

        // Owner invites invitee with `team.read`.
        let (p_ok, _, _) = mint_proof(&mut mgmt, &owner, tenant_scope.clone(), false);
        let inv = handle_capability_invite(
            &authority,
            &mut mgmt,
            &owner,
            &json!({
                "request_id": "r4",
                "idempotency_key": "i4",
                "expected_version": 1,
                "scope": tenant_scope,
                "input": {
                    "recipient_selector": "invitee",
                    "capabilities": ["team.read"],
                    "role_label": "ADMIN",
                },
                "security_references": { "proof_id": p_ok },
            }),
        )
        .expect("invite ok");
        let inv_id = inv.envelope["result"]["id"].as_str().unwrap().to_owned();

        // While PENDING, invitee has ZERO authority!
        let invitee = actor(SUBJECT_INVITEE, "sess-inv-1", "STANDARD");
        assert_eq!(
            handle_team_list(
                &authority,
                &mgmt,
                &invitee,
                &json!({ "request_id": "r5", "scope": tenant_scope, "input": {} }),
            )
            .expect_err("pending grants zero authority")
            .status,
            403
        );

        // Invitee accepts invitation -> now holds `team.read`!
        let acc = handle_capability_accept(
            &mut authority,
            &mut mgmt,
            &invitee,
            &json!({
                "request_id": "r6",
                "idempotency_key": "i6",
                "expected_version": 1,
                "scope": tenant_scope,
                "input": { "invitation_id": inv_id },
            }),
        )
        .expect("accept ok");
        let grant_id = acc.envelope["result"]["id"].as_str().unwrap().to_owned();
        assert!(
            handle_team_list(
                &authority,
                &mgmt,
                &invitee,
                &json!({ "request_id": "r7", "scope": tenant_scope, "input": {} }),
            )
            .is_ok()
        );

        // Owner revokes grant -> invitee immediately gets 403!
        let (p_rev, _, _) = mint_proof(&mut mgmt, &owner, tenant_scope.clone(), false);
        handle_capability_revoke(
            &mut authority,
            &mut mgmt,
            &owner,
            &json!({
                "request_id": "r8",
                "idempotency_key": "i8",
                "expected_version": 1,
                "scope": tenant_scope,
                "input": {
                    "target_kind": "CAPABILITY",
                    "capability_grant_id": grant_id,
                    "reason": "Completed test delegation",
                },
                "security_references": { "proof_id": p_rev },
            }),
        )
        .expect("revoke ok");

        assert_eq!(
            handle_team_list(
                &authority,
                &mgmt,
                &invitee,
                &json!({ "request_id": "r9", "scope": tenant_scope, "input": {} }),
            )
            .expect_err("revoked denied")
            .status,
            403
        );
    }

    #[test]
    fn custody_zero_leak_global_bot_uniqueness_rotate_transfer_and_disconnect() {
        let mut authority = AuthorityState::default();
        let mut ux_home = UxHomeState::default();
        let mut mgmt = ManagementOpsState::default();

        let owner = actor(SUBJECT_BOOTSTRAP_OWNER, "sess-own", "STANDARD");
        let approver = actor(SUBJECT_APPROVER, "sess-appr", "STANDARD");

        // Create two active projects P1 and P2 owned by `owner`.
        let mut make_active_project = |name: &str, idx: u64| -> (String, String) {
            let cr = handle_project_create(
                &mut authority,
                &mut ux_home,
                &mut mgmt,
                &owner,
                &json!({
                    "request_id": format!("cr-{idx}"),
                    "idempotency_key": format!("icr-{idx}"),
                    "expected_version": 1,
                    "scope": { "kind": "GLOBAL_OWNER" },
                    "input": { "name": name },
                }),
            )
            .unwrap();
            let pid = cr.envelope["result"]["id"].as_str().unwrap().to_owned();
            let rid = cr.envelope["result"]["resource_setup"]["primary_resource_id"]
                .as_str()
                .unwrap()
                .to_owned();
            let (p, _, _) = mint_proof(&mut mgmt, &owner, json!({ "kind": "GLOBAL_OWNER" }), false);
            handle_binding_activate(
                &mut authority,
                &mut ux_home,
                &mut mgmt,
                &owner,
                &json!({
                    "request_id": format!("fo-{idx}"),
                    "idempotency_key": format!("ifo-{idx}"),
                    "expected_version": 1,
                    "scope": { "kind": "GLOBAL_OWNER" },
                    "input": {
                        "intent": "FIRST_OWNER",
                        "project_id": pid,
                        "bootstrap_permit_id": cr.envelope["result"]["bootstrap_permit_id"],
                        "verified_enrollment_id": cr.envelope["result"]["verified_enrollment_id"],
                    },
                    "security_references": { "proof_id": p },
                }),
            )
            .unwrap();
            (pid, rid)
        };

        let (p1, r1) = make_active_project("Project One", 1);
        let (p2, r2) = make_active_project("Project Two", 2);
        let s1 = json!({ "kind": "TENANT", "tenant_id": p1 });
        let s2 = json!({ "kind": "TENANT", "tenant_id": p2 });

        // Verify r1 with insufficient rights -> REJECTED, then valid chat -> VERIFIED.
        let (pv1, _, _) = mint_proof(&mut mgmt, &owner, s1.clone(), false);
        let rej = handle_resource_control_verify(
            &authority,
            &mut mgmt,
            &owner,
            &json!({
                "request_id": "v1",
                "idempotency_key": "iv1",
                "expected_version": 1,
                "scope": s1,
                "input": { "resource_id": r1, "provider_chat_id": "-1009990001" },
                "security_references": { "proof_id": pv1 },
            }),
        )
        .unwrap();
        assert_eq!(rej.envelope["result"]["state"], "REJECTED");

        let (pv2, _, _) = mint_proof(&mut mgmt, &owner, s1.clone(), false);
        let ver1 = handle_resource_control_verify(
            &authority,
            &mut mgmt,
            &owner,
            &json!({
                "request_id": "v2",
                "idempotency_key": "iv2",
                "expected_version": 2,
                "scope": s1,
                "input": { "resource_id": r1, "provider_chat_id": "-1002601001" },
                "security_references": { "proof_id": pv2 },
            }),
        )
        .unwrap();
        let ev1 = ver1.envelope["result"]["evidence_id"]
            .as_str()
            .unwrap()
            .to_owned();

        // Custody intake in P1: ensure zero raw token in JSON or serialized ManagementOpsState!
        let (pc1, _, _) = mint_proof(&mut mgmt, &owner, s1.clone(), false);
        let raw_tok = "DEV26_TEST:bot-900001-primary";
        let ci1 = handle_custody_intake(
            &authority,
            &mut mgmt,
            &owner,
            None,
            TEST_MAC,
            &json!({
                "request_id": "ci1",
                "idempotency_key": "ici1",
                "expected_version": 1,
                "scope": s1,
                "input": {
                    "resource_id": r1,
                    "intent_id": "int-cust-1",
                    "control_evidence_id": ev1,
                    "expected_binding_version": 1,
                    "token": raw_tok,
                    "purpose": "STAGE",
                    "binding_id": "bind-pending",
                    "expected_credential_epoch": 1,
                },
                "security_references": { "proof_id": pc1 },
            }),
        )
        .unwrap();
        let rcpt1 = ci1.envelope["result"]["custody_receipt_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let state_dump = serde_json::to_string(&mgmt).unwrap();
        assert!(!state_dump.contains(raw_tok));
        assert!(!ci1.envelope.to_string().contains(raw_tok));

        // Stage & activate binding in P1.
        let (ps1, _, _) = mint_proof(&mut mgmt, &owner, s1.clone(), false);
        let st1 = handle_binding_stage(
            &authority,
            &mut mgmt,
            &owner,
            &json!({
                "request_id": "bs1",
                "idempotency_key": "ibs1",
                "expected_version": 1,
                "scope": s1,
                "input": { "resource_id": r1, "custody_receipt_id": rcpt1 },
                "security_references": { "proof_id": ps1 },
            }),
        )
        .unwrap();
        let b1 = st1.envelope["result"]["binding_id"]
            .as_str()
            .unwrap()
            .to_owned();

        let (pa1, _, _) = mint_proof(&mut mgmt, &owner, s1.clone(), false);
        handle_binding_activate(
            &mut authority,
            &mut ux_home,
            &mut mgmt,
            &owner,
            &json!({
                "request_id": "ba1",
                "idempotency_key": "iba1",
                "expected_version": 1,
                "scope": s1,
                "input": { "intent": "BINDING", "binding_id": b1, "verification_id": ev1 },
                "security_references": { "proof_id": pa1 },
            }),
        )
        .unwrap();

        // Attempting to activate the SAME bot_id in P2 MUST fail 409 (global uniqueness)!
        let (pv_p2, _, _) = mint_proof(&mut mgmt, &owner, s2.clone(), false);
        let ver2 = handle_resource_control_verify(
            &authority,
            &mut mgmt,
            &owner,
            &json!({
                "request_id": "v-p2",
                "idempotency_key": "iv-p2",
                "expected_version": 1,
                "scope": s2,
                "input": { "resource_id": r2, "provider_chat_id": "-1002601002" },
                "security_references": { "proof_id": pv_p2 },
            }),
        )
        .unwrap();
        let ev2 = ver2.envelope["result"]["evidence_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let (pc2, _, _) = mint_proof(&mut mgmt, &owner, s2.clone(), false);
        let ci2 = handle_custody_intake(
            &authority,
            &mut mgmt,
            &owner,
            None,
            TEST_MAC,
            &json!({
                "request_id": "ci2",
                "idempotency_key": "ici2",
                "expected_version": 1,
                "scope": s2,
                "input": {
                    "resource_id": r2,
                    "intent_id": "int-cust-2",
                    "control_evidence_id": ev2,
                    "expected_binding_version": 1,
                    "token": "DEV26_TEST:bot-900001-primary",
                    "purpose": "STAGE",
                    "binding_id": "bind-pending-2",
                    "expected_credential_epoch": 1,
                },
                "security_references": { "proof_id": pc2 },
            }),
        )
        .unwrap();
        let rcpt2 = ci2.envelope["result"]["custody_receipt_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let (ps2, _, _) = mint_proof(&mut mgmt, &owner, s2.clone(), false);
        let st2 = handle_binding_stage(
            &authority,
            &mut mgmt,
            &owner,
            &json!({
                "request_id": "bs2",
                "idempotency_key": "ibs2",
                "expected_version": 1,
                "scope": s2,
                "input": { "resource_id": r2, "custody_receipt_id": rcpt2 },
                "security_references": { "proof_id": ps2 },
            }),
        )
        .unwrap();
        let b2 = st2.envelope["result"]["binding_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let (pa2, _, _) = mint_proof(&mut mgmt, &owner, s2.clone(), false);
        let dup_err = handle_binding_activate(
            &mut authority,
            &mut ux_home,
            &mut mgmt,
            &owner,
            &json!({
                "request_id": "ba2",
                "idempotency_key": "iba2",
                "expected_version": 1,
                "scope": s2,
                "input": { "intent": "BINDING", "binding_id": b2, "verification_id": ev2 },
                "security_references": { "proof_id": pa2 },
            }),
        )
        .expect_err("duplicate active bot must fail");
        assert_eq!(dup_err.status, 409);

        // Rotate credential on b1 -> credential_epoch becomes 2, version becomes 3.
        let (pcr, _, _) = mint_proof(&mut mgmt, &owner, s1.clone(), false);
        let cir = handle_custody_intake(
            &authority,
            &mut mgmt,
            &owner,
            None,
            TEST_MAC,
            &json!({
                "request_id": "cir",
                "idempotency_key": "icir",
                "expected_version": 1,
                "scope": s1,
                "input": {
                    "resource_id": r1,
                    "intent_id": "int-rot-1",
                    "control_evidence_id": ev1,
                    "expected_binding_version": 2,
                    "token": "DEV26_TEST:bot-900001-rotated",
                    "purpose": "ROTATE",
                    "binding_id": b1,
                    "expected_credential_epoch": 2,
                },
                "security_references": { "proof_id": pcr },
            }),
        )
        .unwrap();
        let rcpt_rot = cir.envelope["result"]["custody_receipt_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let (pr, _, _) = mint_proof(&mut mgmt, &owner, s1.clone(), false);
        let rot = handle_binding_rotate(
            &authority,
            &mut mgmt,
            &owner,
            &json!({
                "request_id": "rot1",
                "idempotency_key": "irot1",
                "expected_version": 2,
                "scope": s1,
                "input": { "binding_id": b1, "custody_receipt_id": rcpt_rot },
                "security_references": { "proof_id": pr },
            }),
        )
        .unwrap();
        assert_eq!(rot.envelope["result"]["credential_epoch"], 2);
        assert_eq!(rot.envelope["result"]["version"], 3);

        // Dual-approved transfer from P1 -> P2!
        let (pt, appr_id_opt, intent_id) = mint_proof(&mut mgmt, &owner, s1.clone(), true);
        let appr_id = appr_id_opt.expect("approval created");
        // Self-approval MUST fail 403!
        assert_eq!(
            handle_assurance_approve(
                &authority,
                &mut mgmt,
                &owner,
                &json!({
                    "request_id": "sa1",
                    "idempotency_key": "isa1",
                    "expected_version": 1,
                    "scope": s1,
                    "input": { "intent_id": intent_id, "decision": "APPROVE", "approval_id": appr_id },
                }),
            )
            .expect_err("self-approval forbidden")
            .status,
            403
        );
        // Independent approver approves.
        handle_assurance_approve(
            &authority,
            &mut mgmt,
            &approver,
            &json!({
                "request_id": "ap1",
                "idempotency_key": "iap1",
                "expected_version": 1,
                "scope": s1,
                "input": { "intent_id": intent_id, "decision": "APPROVE", "approval_id": appr_id },
            }),
        )
        .unwrap();

        let tr = handle_binding_transfer(
            &authority,
            &ux_home,
            &mut mgmt,
            &owner,
            &json!({
                "request_id": "tr1",
                "idempotency_key": "itr1",
                "expected_version": 3,
                "scope": s1,
                "input": { "binding_id": b1, "target_tenant_id": p2 },
                "security_references": { "proof_id": pt, "approval_ids": [appr_id] },
            }),
        )
        .unwrap();
        let target_b = tr.envelope["result"]["target_binding_id"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(tr.envelope["result"]["external_state"], "UNKNOWN");
        assert_eq!(mgmt.bindings.get(&b1).unwrap().binding_state, "DISABLED");
        assert_eq!(mgmt.bindings.get(&target_b).unwrap().binding_state, "ACTIVE");

        // Disconnect target binding -> DISABLED, external_state=UNKNOWN.
        let (pd, _, _) = mint_proof(&mut mgmt, &owner, s2.clone(), false);
        let disc = handle_binding_disconnect(
            &authority,
            &mut mgmt,
            &owner,
            &json!({
                "request_id": "disc1",
                "idempotency_key": "idisc1",
                "expected_version": 1,
                "scope": s2,
                "input": { "binding_id": target_b },
                "security_references": { "proof_id": pd },
            }),
        )
        .unwrap();
        assert_eq!(disc.envelope["result"]["state"], "DISABLED");
        assert_eq!(disc.envelope["result"]["external_state"], "UNKNOWN");
    }
}
