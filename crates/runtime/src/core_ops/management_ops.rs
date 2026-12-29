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
use crate::{
    authority::{
        model::{
            Action, AuthorityState, CapabilityGrant, Membership, Project, ProjectStatus, Resource,
            ResourceStatus, Role, Scope, Status,
        },
        policy::{current_grant, scope_contains},
    },
    byob::{
        custody::ReceiptView as ByobReceiptView,
        model::{
            BindingStatus as ByobBindingStatus, BotBinding as ByobBotBinding, ByobState,
            CustodyReceiptRecord as ByobCustodyReceiptRecord,
        },
    },
    mfa::step_up::{
        ActorBinding as StepUpActorBinding, ApprovalRecord as StepUpApprovalRow,
        ApprovalStatus as StepUpApprovalStatus, EpochBinding as StepUpEpochBinding,
        IntentBinding as StepUpIntentBinding, IntentScope as StepUpIntentScope,
        ProofRecord as StepUpProofRow, ProofStatus as StepUpProofStatus, StepUpState,
    },
    project_team::model::{
        ActivationRecord as PtActivationRecord, InvitationRecord as PtInvitationRecord,
        InvitationStatus as PtInvitationStatus, MemberRecord as PtMemberRecord,
        MemberStatus as PtMemberStatus, ProjectRecord as PtProjectRecord,
        ProjectStatus as PtProjectStatus, ProjectTeamState,
    },
};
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
    path::Path,
    sync::atomic::{Ordering, compiler_fence},
    time::{SystemTime, UNIX_EPOCH},
};

mod member_work;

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

#[cfg(all(test, feature = "ft-provisioning", target_os = "linux"))]
mod staff_invite_tests;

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
    pub session_expires_at_secs: i64,
    pub correlation_id: &'a str,
}

/// Returns `true` if `cmd` is a supported sensitive command that accepts server-bound Step-Up assurance.
pub fn is_supported_assurance_command(cmd: &str) -> bool {
    matches!(
        cmd,
        "CR-01.binding.activate.v1"
            | "CR-12.capability.invite.v1"
            | "CR-12.capability.revoke.v1"
            | "CR-01.custody.intake.v1"
            | "CR-01.resource.register.v1"
            | "CR-01.resource.control.verify.v1"
            | "CR-01.resource.update.v1"
            | "CR-01.binding.stage.v1"
            | "CR-01.binding.rotate.v1"
            | "CR-01.binding.transfer.v1"
            | "CR-01.binding.disconnect.v1"
            | "CR-04.form.publish.v1"
            | "CR-01.settings.update.v1"
            | "CR-01.initial_spaces.publish.v1"
            | "CR-06.migration.plan.v1"
            | "CR-06.migration.start.v1"
            | "CR-06.migration.pause.v1"
            | "CR-06.migration.resume.v1"
            | "CR-06.migration.cancel.v1"
            | "CR-06.migration.finish.v1"
            | "CR-09.rule.publish.v1"
            | "CR-09.rule.rollback.v1"
            | "CR-09.rule.disable.v1"
            | "CR-18.protection.start.v1"
            | "CR-18.protection.stop.v1"
            | "CR-16.handle.reissue.review.v1"
            | "CR-19.plan.change.v1"
    )
}

/// Server policy determining which sensitive commands unconditionally require independent dual approval.
pub fn server_requires_dual_approval(cmd: &str) -> bool {
    cmd == "CR-01.binding.transfer.v1"
}

// ============================================================================
// Persisted Management State (`MfaState::management_ops`)
// ============================================================================

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ManagementOpsState {
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) owner_transfers: BTreeMap<String, owner_transfer::Transfer>,
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) byob_review_links: BTreeMap<String, byob_transfer::details::ReviewLink>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) pending_byob_transfers: BTreeSet<String>,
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
    /// Local edits advance management CAS independently of signed BYOB observations.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub group_config_edits: BTreeMap<String, u64>,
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
    #[serde(default)]
    pub scope_kind: String,
    #[serde(default)]
    pub tenant_id: Option<String>,
    #[serde(default)]
    pub resource_id: Option<String>,
    #[serde(default)]
    pub intent_command_id: Option<String>,
    #[serde(default)]
    pub intent_target_id: Option<String>,
    #[serde(default)]
    pub session_expires_at_secs: i64,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_base: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_grant_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support_grant_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_at_secs: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_at_secs: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_grant_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces_invitation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_version: Option<u64>,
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
pub fn validate_synthetic_bot_token(
    token: &str,
) -> Result<(&'static str, &'static str), ManagementError> {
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
                return Err(ManagementError::unavailable(
                    "CUSTODY_FILE_SYMLINK_REJECTED",
                ));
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

// These actions are grant-only. Keep them out of KNOWN_CAPABILITIES, which
// also accepts metadata, and out of the generic CR-12 invitation path.
fn invitation_action(
    cap: &str, tenant: &str, role: &str, resource: Option<&str>, caps: &[String],
) -> Option<Action> {
    if cfg!(all(feature = "ft-provisioning", target_os = "linux"))
        && tenant.starts_with("ft-project-") && role == "MODERATOR" && resource.is_none()
        && caps.iter().any(|c| c == "ticket.read")
    {
        for action in [
            Action::TicketAssign, Action::TicketReview, Action::TicketReply,
            Action::TicketEscalate, Action::TicketResolve, Action::TicketClose, Action::TicketReopen,
        ] {
            if action.as_str() == cap {
                return Some(action);
            }
        }
    }
    action_for_capability_name(cap)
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
    effective_subject_capabilities(
        authority,
        mgmt,
        subject_id,
        project_id,
        resource_id,
        now_secs,
    )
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
        return Err(ManagementError::invalid_request(
            "INVALID_RECIPIENT_SELECTOR",
        ));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(ManagementError::invalid_request(
            "INVALID_RECIPIENT_SELECTOR",
        ));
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
        return Err(ManagementError::invalid_request(
            "INVALID_RECIPIENT_SUBJECT",
        ));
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

fn utc_from_secs(secs: i64) -> DateTime<Utc> {
    DateTime::<Utc>::from_timestamp(secs, 0)
        .unwrap_or_else(|| DateTime::<Utc>::from(SystemTime::now()))
}

fn positive_u64(v: u64) -> PositiveInteger {
    v.max(1)
        .to_string()
        .parse::<PositiveInteger>()
        .unwrap_or_else(|_| "1".parse::<PositiveInteger>().expect("1 is positive"))
}

fn sha256_bytes(domain: &[u8], data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(domain);
    hasher.update(data);
    let digest = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

fn build_step_up_intent_binding(
    actor: &ActorContext<'_>,
    scope_kind: &str,
    tenant_id: Option<&str>,
    action: &str,
    target_id: &str,
    intent_id: &str,
) -> StepUpIntentBinding {
    let scope = if scope_kind == "TENANT" {
        StepUpIntentScope::Tenant {
            tenant_id: tenant_id.unwrap_or("").to_owned(),
        }
    } else {
        StepUpIntentScope::GlobalOwner {
            owner_subject_id: actor.subject_id.to_owned(),
        }
    };
    let one = positive_u64(1);
    StepUpIntentBinding {
        restricted_nomination_id: None,
        project_control_nomination_id: None,
        actor: StepUpActorBinding {
            subject_id: actor.subject_id.to_owned(),
            session_id: actor.session_id.to_owned(),
            audience: "dev26-browser-session".to_owned(),
            scope,
            epochs: StepUpEpochBinding {
                identity: one.clone(),
                session: one.clone(),
                membership: None,
                binding: None,
            },
        },
        action: action.to_owned(),
        target_id: target_id.to_owned(),
        target_version: one,
        payload_digest: sha256_bytes(
            IDEM_PAYLOAD_DOMAIN,
            format!("{intent_id}:{action}:{target_id}:{scope_kind}").as_bytes(),
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn consume_step_up_proof(
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    sec_refs: Option<&WireSecurityReferences>,
    actor: &ActorContext<'_>,
    expected_scope_kind: &str,
    expected_tenant_id: Option<&str>,
    expected_command_id: &str,
    expected_target_id: Option<&str>,
    require_target_match: bool,
) -> Result<StepUpProofRecord, ManagementError> {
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
        return Err(ManagementError::invalid_state(
            "STEP_UP_PROOF_ALREADY_CONSUMED",
        ));
    }
    if actor.now_secs >= record.expires_at_secs || actor.now_secs >= actor.session_expires_at_secs {
        record.state = "EXPIRED".to_owned();
        if let Some(su) = step_up.proofs.get_mut(proof_id) {
            su.state = StepUpProofStatus::Expired;
        }
        return Err(ManagementError::challenge_expired("STEP_UP_PROOF_EXPIRED"));
    }
    if record.scope_kind != expected_scope_kind {
        return Err(ManagementError::forbidden("STEP_UP_PROOF_SCOPE_MISMATCH"));
    }
    if expected_scope_kind == "TENANT" && record.tenant_id.as_deref() != expected_tenant_id {
        return Err(ManagementError::forbidden("STEP_UP_PROOF_TENANT_MISMATCH"));
    }
    if record.intent_command_id.as_deref() != Some(expected_command_id) {
        return Err(ManagementError::forbidden("STEP_UP_PROOF_COMMAND_MISMATCH"));
    }
    if require_target_match || record.intent_target_id.is_some() {
        if record.intent_target_id.as_deref() != expected_target_id {
            return Err(ManagementError::forbidden("STEP_UP_PROOF_TARGET_MISMATCH"));
        }
    }

    record.state = "CONSUMED".to_owned();
    record.version = record.version.saturating_add(1);
    let consumed = record.clone();

    if let Some(su) = step_up.proofs.get_mut(proof_id) {
        su.state = StepUpProofStatus::Bound;
        su.bound_at = Some(utc_from_secs(actor.now_secs));
        su.mutation_receipt_id = Some(actor.correlation_id.to_owned());
    }
    Ok(consumed)
}

/// Narrow `pub(crate)` bridge reusing accepted DEV-26 `consume_step_up_proof`
/// directly so DEV-27 sensitive onboarding mutations synchronize both
/// `ManagementOpsState::proofs` and `StepUpState::proofs` atomically with zero
/// duplicated proof lifecycle logic.
#[allow(clippy::too_many_arguments)]
pub(crate) fn consume_step_up_proof_shared(
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    proof_id: Option<&str>,
    subject_id: &str,
    session_id: &str,
    session_purpose: &str,
    now_secs: i64,
    session_expires_at_secs: i64,
    correlation_id: &str,
    expected_scope_kind: &str,
    expected_tenant_id: Option<&str>,
    expected_command_id: &str,
    expected_target_id: Option<&str>,
    require_target_match: bool,
) -> Result<StepUpProofRecord, ManagementError> {
    let sec_refs = proof_id.map(|id| WireSecurityReferences {
        proof_id: Some(id.to_owned()),
        approval_ids: None,
        jit_id: None,
    });
    let actor = ActorContext {
        subject_id,
        session_id,
        purpose: session_purpose,
        now_secs,
        session_expires_at_secs,
        correlation_id,
    };
    consume_step_up_proof(
        mgmt,
        step_up,
        sec_refs.as_ref(),
        &actor,
        expected_scope_kind,
        expected_tenant_id,
        expected_command_id,
        expected_target_id,
        require_target_match,
    )
}

#[allow(clippy::too_many_arguments)]
fn consume_dual_approval(
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    sec_refs: Option<&WireSecurityReferences>,
    actor: &ActorContext<'_>,
    consumed_proof: &StepUpProofRecord,
    expected_scope_kind: &str,
    expected_tenant_id: Option<&str>,
    expected_command_id: &str,
    expected_target_id: Option<&str>,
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
        if consumed_proof.approval_id.as_deref() != Some(aid.as_str()) {
            return Err(ManagementError::forbidden("APPROVAL_PROOF_MISMATCH"));
        }
        let Some(rec) = mgmt.approvals.get(aid) else {
            return Err(ManagementError::forbidden("APPROVAL_NOT_FOUND"));
        };
        if rec.requester_subject_id != actor.subject_id {
            return Err(ManagementError::forbidden("APPROVAL_REQUESTER_MISMATCH"));
        }
        if rec.intent_id != consumed_proof.intent_id {
            return Err(ManagementError::forbidden("APPROVAL_INTENT_MISMATCH"));
        }
        if rec.scope_kind != expected_scope_kind {
            return Err(ManagementError::forbidden("APPROVAL_SCOPE_MISMATCH"));
        }
        if rec.tenant_id.as_deref() != expected_tenant_id {
            return Err(ManagementError::forbidden("APPROVAL_TENANT_MISMATCH"));
        }
        if rec.intent_command_id.as_deref() != Some(expected_command_id) {
            return Err(ManagementError::forbidden("APPROVAL_COMMAND_MISMATCH"));
        }
        if rec.intent_target_id.as_deref() != expected_target_id {
            return Err(ManagementError::forbidden("APPROVAL_TARGET_MISMATCH"));
        }
        if actor.now_secs >= rec.expires_at_secs || actor.now_secs >= actor.session_expires_at_secs
        {
            return Err(ManagementError::challenge_expired("APPROVAL_EXPIRED"));
        }
        if rec.state != "APPROVED" {
            return Err(ManagementError::forbidden("APPROVAL_NOT_APPROVED"));
        }
        if let Some(su_appr) = step_up.approvals.get(aid) {
            if su_appr.state != StepUpApprovalStatus::Approved {
                return Err(ManagementError::forbidden("APPROVAL_NOT_APPROVED"));
            }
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
        (
            "res-alpha-1",
            "proj-alpha",
            "comm-alpha",
            "Alpha Primary Group",
        ),
        (
            "res-gamma-1",
            "proj-gamma",
            "comm-gamma",
            "Gamma Staging Group",
        ),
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

/// Seeds canonical DEV-25/DEV-26 projects into `ProjectTeamState` (idempotent).
pub fn ensure_synthetic_dev26_project_team_fixtures(project_team: &mut ProjectTeamState) {
    let seeds = [
        (
            "proj-alpha",
            "GENEZIS Alpha Community",
            "subj-dev25-root",
            PtProjectStatus::Active,
        ),
        (
            "proj-gamma",
            "GENEZIS Staging Hub",
            "subj-dev25-root",
            PtProjectStatus::Active,
        ),
        (
            "proj-beta",
            "Foreign Tenant Beta",
            "subj-dev25-foreign",
            PtProjectStatus::Active,
        ),
    ];
    for (pid, name, owner_sid, status) in seeds {
        project_team
            .projects
            .entry(pid.to_owned())
            .or_insert_with(|| PtProjectRecord {
                id: pid.to_owned(),
                name: name.to_owned(),
                version: 1,
                status,
                candidate_owner_subject_id: owner_sid.to_owned(),
                bootstrap_session_id: format!("sess-seed-{pid}"),
                audience: "bot-dev25-alpha".to_owned(),
                nomination_id: format!("nom-seed-{pid}"),
                nomination_expires_at: 1_900_000_000,
                owner_subject_id: Some(owner_sid.to_owned()),
                ownership_epoch: 1,
                created_at: 1_796_600_000,
                activated_at: Some(1_796_600_000),
            });
    }
}

/// Records a completed browser assurance handoff into durable `ManagementOpsState`
/// so `CR-14.assurance.establish.v1` can verify and consume it atomically.
#[allow(clippy::too_many_arguments)]
pub fn record_completed_browser_handoff(
    mgmt: &mut ManagementOpsState,
    challenge_id: String,
    factor_receipt_id: String,
    handoff_id: String,
    subject_id: String,
    session_id: String,
    intent_id: String,
    expires_at_secs: i64,
    scope_kind: String,
    tenant_id: Option<String>,
    resource_id: Option<String>,
    intent_command_id: Option<String>,
    intent_target_id: Option<String>,
    session_expires_at_secs: i64,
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
            scope_kind,
            tenant_id,
            resource_id,
            intent_command_id,
            intent_target_id,
            session_expires_at_secs,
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

pub(crate) fn handle_project_create(
    authority: &mut AuthorityState,
    ux_home: &mut UxHomeState,
    project_team: &mut ProjectTeamState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    if actor.subject_id.starts_with("subj-tg-") {
        return Err(ManagementError::unavailable(
            "NATIVE_FIRST_OWNER_DISPATCH_REQUIRED",
        ));
    }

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

    project_team.projects.insert(
        project_id.clone(),
        PtProjectRecord {
            id: project_id.clone(),
            name: clean_name.clone(),
            version: 1,
            status: PtProjectStatus::Staged,
            candidate_owner_subject_id: actor.subject_id.to_owned(),
            bootstrap_session_id: actor.session_id.to_owned(),
            audience: "dev26-bootstrap".to_owned(),
            nomination_id: bootstrap_permit_id.clone(),
            nomination_expires_at: actor.session_expires_at_secs.max(actor.now_secs + 300),
            owner_subject_id: None,
            ownership_epoch: 1,
            created_at: actor.now_secs,
            activated_at: None,
        },
    );
    project_team.version = project_team.version.saturating_add(1);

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

pub(crate) fn handle_assurance_establish(
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    if actor.subject_id.starts_with("subj-tg-") {return Err(ManagementError::unavailable("NATIVE_FACTOR_ASSURANCE_REQUIRED"));}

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
            "assurance.establish:{}:{}:{}:{}:{}:{}",
            req.input.challenge_id,
            req.input.factor_receipt_id,
            req.scope.kind,
            req.scope.tenant_id.as_deref().unwrap_or(""),
            req.input.intent_command_id.as_deref().unwrap_or(""),
            req.input.intent_target_id.as_deref().unwrap_or("")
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

    let (intent_id, bound_cmd, bound_target, handoff_session_exp) = {
        let Some(handoff) = mgmt.browser_handoffs.get_mut(&req.input.factor_receipt_id) else {
            return Err(ManagementError::forbidden("BROWSER_HANDOFF_NOT_FOUND"));
        };
        if handoff.challenge_id != req.input.challenge_id {
            return Err(ManagementError::forbidden("HANDOFF_CHALLENGE_MISMATCH"));
        }
        if handoff.subject_id != actor.subject_id || handoff.session_id != actor.session_id {
            return Err(ManagementError::forbidden("HANDOFF_SUBJECT_MISMATCH"));
        }
        if handoff.scope_kind != req.scope.kind
            || handoff.tenant_id != req.scope.tenant_id
            || handoff.resource_id != req.scope.resource_id
        {
            return Err(ManagementError::forbidden("HANDOFF_SCOPE_MISMATCH"));
        }
        let Some(ref h_cmd) = handoff.intent_command_id else {
            return Err(ManagementError::forbidden("INTENT_COMMAND_REQUIRED"));
        };
        if !is_supported_assurance_command(h_cmd) {
            return Err(ManagementError::forbidden("INTENT_COMMAND_UNSUPPORTED"));
        }
        if let Some(ref req_cmd) = req.input.intent_command_id {
            if req_cmd != h_cmd {
                return Err(ManagementError::forbidden("INTENT_COMMAND_MISMATCH"));
            }
        }
        if req.input.intent_target_id != handoff.intent_target_id {
            return Err(ManagementError::forbidden("INTENT_TARGET_MISMATCH"));
        }
        if handoff.consumed {
            return Err(ManagementError::invalid_state(
                "FACTOR_RECEIPT_ALREADY_CONSUMED",
            ));
        }
        if actor.now_secs >= handoff.expires_at_secs {
            return Err(ManagementError::challenge_expired("FACTOR_RECEIPT_EXPIRED"));
        }
        handoff.consumed = true;
        (
            handoff.intent_id.clone(),
            h_cmd.clone(),
            handoff.intent_target_id.clone(),
            handoff.session_expires_at_secs,
        )
    };

    let session_cap = if handoff_session_exp > 0 {
        handoff_session_exp.min(actor.session_expires_at_secs)
    } else {
        actor.session_expires_at_secs
    };
    let expires_at_secs = (actor.now_secs + STEP_UP_PROOF_TTL_SECS).min(session_cap);
    if expires_at_secs <= actor.now_secs {
        return Err(ManagementError::challenge_expired(
            "SESSION_EXPIRED_FOR_STEP_UP",
        ));
    }

    let seq = mgmt.next_seq();
    let proof_id = fresh_id("proof-dev26", seq);

    // Server policy unconditionally enforces dual approval for sensitive commands (e.g. transfer);
    // client `require_approval: false` can NEVER suppress it.
    let needs_approval =
        server_requires_dual_approval(&bound_cmd) || req.input.require_approval.unwrap_or(false);

    let step_up_target = bound_target
        .clone()
        .unwrap_or_else(|| intent_id.clone());
    let intent_binding = build_step_up_intent_binding(
        actor,
        &req.scope.kind,
        req.scope.tenant_id.as_deref(),
        &bound_cmd,
        &step_up_target,
        &intent_id,
    );

    let (approval_id, approval_status, next_action) = if needs_approval {
        let aid = fresh_id("appr-dev26", seq);
        let appr_exp = (actor.now_secs + APPROVAL_TTL_SECS).min(session_cap);
        if appr_exp <= actor.now_secs {
            return Err(ManagementError::challenge_expired(
                "SESSION_EXPIRED_FOR_APPROVAL",
            ));
        }
        mgmt.approvals.insert(
            aid.clone(),
            ApprovalRecord {
                approval_id: aid.clone(),
                intent_id: intent_id.clone(),
                requester_subject_id: actor.subject_id.to_owned(),
                approver_subject_id: None,
                scope_kind: req.scope.kind.clone(),
                tenant_id: req.scope.tenant_id.clone(),
                intent_command_id: Some(bound_cmd.clone()),
                intent_target_id: bound_target.clone(),
                state: "PENDING".to_owned(),
                version: 1,
                created_at_secs: actor.now_secs,
                expires_at_secs: appr_exp,
            },
        );
        step_up.approvals.insert(
            aid.clone(),
            StepUpApprovalRow {
                id: aid.clone(),
                intent: intent_binding.clone(),
                approver_subject_id: None,
                approved_by: None,
                approver_factor_id: None,
                state: StepUpApprovalStatus::Pending,
                issued_at: utc_from_secs(actor.now_secs),
                expires_at: utc_from_secs(appr_exp),
                decided_at: None,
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
            intent_command_id: Some(bound_cmd),
            intent_target_id: bound_target,
            challenge_id: req.input.challenge_id.clone(),
            factor_receipt_id: req.input.factor_receipt_id.clone(),
            state: "ACTIVE".to_owned(),
            version: 1,
            created_at_secs: actor.now_secs,
            expires_at_secs,
            approval_id: approval_id.clone(),
        },
    );
    step_up.proofs.insert(
        proof_id.clone(),
        StepUpProofRow {
            id: proof_id.clone(),
            challenge_id: req.input.challenge_id.clone(),
            confirmation_id: intent_id.clone(),
            factor_id: req.input.factor_receipt_id.clone(),
            intent: intent_binding,
            state: StepUpProofStatus::Active,
            issued_at: utc_from_secs(actor.now_secs),
            expires_at: utc_from_secs(expires_at_secs),
            mutation_receipt_id: None,
            bound_at: None,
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

pub(crate) fn handle_assurance_approve(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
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
        _ => {
            return Err(ManagementError::invalid_request(
                "INVALID_APPROVAL_DECISION",
            ));
        }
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
        return Err(ManagementError::version_conflict(
            "APPROVAL_VERSION_CONFLICT",
        ));
    }

    let Some(appr) = mgmt.approvals.get_mut(&req.input.approval_id) else {
        return Err(ManagementError::not_found("APPROVAL_NOT_FOUND"));
    };
    appr.state = next_state.to_owned();
    appr.approver_subject_id = Some(actor.subject_id.to_owned());
    appr.version = appr.version.saturating_add(1);
    let new_ver = appr.version;
    let exp_iso = format_utc_rfc3339(appr.expires_at_secs);

    if let Some(su_appr) = step_up.approvals.get_mut(&req.input.approval_id) {
        su_appr.state = if next_state == "APPROVED" {
            StepUpApprovalStatus::Approved
        } else {
            StepUpApprovalStatus::Declined
        };
        su_appr.approver_subject_id = Some(actor.subject_id.to_owned());
        su_appr.decided_at = Some(utc_from_secs(actor.now_secs));
    }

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

// FT replaces a revoked membership only when the new invitation is accepted.
// Preserve that single decision and its original timestamp in the activity feed.
fn previous_team_role<'a>(mgmt: &'a ManagementOpsState, inv: &TeamInvitationRecord) -> Option<&'a str> {
    let source = inv.replaces_invitation_id.as_deref()?;
    let prior = mgmt.invitations.get(source)?;
    if inv.state != "ACCEPTED" || prior.state != "ACCEPTED"
        || prior.id != source || prior.id == inv.id
        || prior.project_id != inv.project_id
        || prior.recipient_subject_id != inv.recipient_subject_id
        || prior.inviter_subject_id != inv.inviter_subject_id
        || !prior.revoked_grant_id.as_deref().is_some_and(is_valid_opaque_id)
        || !matches!((prior.role_label.as_str(), inv.role_label.as_str()),
            ("MEMBER", "MODERATOR") | ("MODERATOR", "MEMBER"))
    {
        return None;
    }
    Some(&prior.role_label)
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
        let mut active_grants: Vec<Value> = authority
            .grants
            .values()
            .filter(|g| {
                g.subject_id == mem.subject_id
                    && g.scope.project_id() == tenant_id
                    && current_grant(authority, g, actor.now_secs).is_ok()
            })
            .map(|g| {
                let mut item = json!({
                    "grant_id": g.id,
                    "version": g.version,
                    "delegable": g.delegable,
                    "resource_id": g.scope.resource_id(),
                });
                if member_work::source(mgmt, &tenant_id, g).is_some() {
                    item["work_access"] = json!(true);
                }
                item
            })
            .collect();
        active_grants.sort_by_key(|g| g.get("work_access").is_some());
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

    let show_activity = tenant_id.starts_with("ft-project-") && resource_id.is_none();
    let mut activity = Vec::new();
    let invitations_json: Vec<Value> = mgmt
        .invitations
        .values()
        .filter(|inv| inv.project_id == tenant_id && (resource_id.is_none() || inv.resource_id == resource_id))
        .map(|inv| {
            let eff_state = if inv.state == "PENDING" && actor.now_secs >= inv.expires_at_secs {
                "EXPIRED"
            } else {
                inv.state.as_str()
            };
            if show_activity {
                let mut push = |action: &str, seconds: Option<i64>| {
                    let at = seconds.filter(|s| *s > 0).and_then(|s| DateTime::<Utc>::from_timestamp(s, 0));
                    let mut row = json!({
                        "action": action,
                        "at": at.map(|d| d.to_rfc3339_opts(SecondsFormat::Secs, true)),
                        "recipient_subject_id": inv.recipient_subject_id,
                        "role_label": inv.role_label,
                        "resource_id": inv.resource_id,
                    });
                    if action == "ACCEPTED" {
                        if let Some(previous) = previous_team_role(mgmt, inv) {
                            row["previous_role_label"] = json!(previous);
                        }
                    }
                    activity.push((at, row));
                };
                push(if inv.replaces_invitation_id.is_some() { "REINVITED" } else { "INVITED" },
                    Some(inv.created_at_secs));
                match eff_state {
                    "ACCEPTED" => push("ACCEPTED", inv.accepted_at_secs),
                    "REVOKED" => push("CANCELLED", inv.revoked_at_secs),
                    "EXPIRED" => push("EXPIRED", Some(inv.expires_at_secs)),
                    _ => {}
                }
                if inv.revoked_grant_id.is_some() {
                    push("ACCESS_REVOKED", inv.revoked_at_secs);
                }
            }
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

    let mut result = json!({
        "project_id": tenant_id,
        "members": members_json,
        "invitations": invitations_json,
        "available_capabilities": available_capabilities,
        "next_cursor": Value::Null,
    });
    if show_activity {
        activity.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        result["team_activity"] = Value::Array(activity.into_iter().map(|(_, row)| row).collect());
    }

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

pub(crate) fn handle_capability_invite(
    authority: &AuthorityState,
    project_team: &mut ProjectTeamState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    invite(authority, project_team, mgmt, actor, req_val, None, |mgmt, req, tenant| {
        consume_step_up_proof(
            mgmt, step_up, req.security_references.as_ref(), actor, "TENANT",
            Some(tenant), "CR-12.capability.invite.v1", None, false,
        ).map(|_| ())
    })
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn invite_personal(
    state: &mut crate::mfa::MfaState, actor: &ActorContext<'_>, request: &Value,
    proof: super::ft_connection::Invitation,
) -> Result<ManagementOutcome, ManagementError> {
    let audience = proof.audience().to_owned();
    invite(&state.authority, &mut state.project_team, &mut state.management_ops,
        actor, request, Some(&audience), |_, _, tenant| {
            proof.consume(&mut state.ft_projects.connection, actor.subject_id, tenant, request)
                .map_err(|_| ManagementError::forbidden("FT_INVITE_PROOF_REQUIRED"))
        })
}

fn invite(
    authority: &AuthorityState,
    project_team: &mut ProjectTeamState,
    mgmt: &mut ManagementOpsState,
    actor: &ActorContext<'_>,
    req_val: &Value,
    audience: Option<&str>,
    consume: impl FnOnce(&mut ManagementOpsState, &CapabilityInviteRequest, &str) -> Result<(), ManagementError>,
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
    let caps_vec: Vec<String> = requested_caps.iter().cloned().collect();
    let mut pt_actions = BTreeSet::new();
    for cap in &caps_vec {
        let action = if audience.is_some() && scope_res_id.is_none() {
            invitation_action(cap, &tenant_id, req.input.role_label.as_deref().unwrap_or_default(),
                req.input.resource_id.as_deref(), &caps_vec)
        } else {
            action_for_capability_name(cap)
        };
        if !is_known_capability(cap) && (audience.is_none() || action.is_none()) {
            return Err(ManagementError::invalid_request("UNKNOWN_CAPABILITY"));
        }
        if let Some(action) = action {
            pt_actions.insert(action);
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

    let payload_sha = if let Some(audience) = audience {
        let mut domain = req_val.clone();
        let body = domain.as_object_mut().ok_or(ManagementError::invalid_request("INVALID_INVITE"))?;
        body.remove("security_references");
        body.remove("request_id");
        sha256_domain_hex(IDEM_PAYLOAD_DOMAIN, json!([audience, domain]).to_string().as_bytes())
    } else {
        sha256_domain_hex(
        IDEM_PAYLOAD_DOMAIN,
        format!(
            "cap.invite:{tenant_id}:{recipient_subject_id}:{role_label}:{}",
            caps_vec.join(",")
        )
        .as_bytes(),
    )
    };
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

    let work_base = if let Some(aud) = audience {
        member_work::pin(authority, project_team, mgmt, &tenant_id, &recipient_subject_id,
            actor.subject_id, aud, actor.now_secs, role_label, effective_res_id.as_deref(), &caps_vec, None)?
    } else { None };
    let replaces_invitation_id = if let Some(aud) = audience.filter(|_| work_base.is_none()) {
        ft_recipient_slot(authority, project_team, mgmt, &tenant_id,
            &recipient_subject_id, actor.subject_id, aud)?
    } else { None };
    if audience.is_some() && mgmt.invitations.values().any(|inv| inv.project_id == tenant_id
        && inv.recipient_subject_id == recipient_subject_id && inv.state == "PENDING"
        && inv.expires_at_secs > actor.now_secs)
    {
        return Err(ManagementError::invalid_state("TEAM_RECIPIENT_ALREADY_PRESENT"));
    }
    let (_, parsed_role) = parse_role_label(Some(role_label));
    let inv_scope = match &effective_res_id {
        Some(rid) => Scope::Resource {
            project_id: tenant_id.clone(),
            resource_id: rid.clone(),
        },
        None => Scope::Project {
            project_id: tenant_id.clone(),
        },
    };
    if pt_actions.is_empty() {
        pt_actions.insert(Action::ProjectRead);
    }
    let parent_gid = find_delegable_parent_grant_id(
        authority,
        actor.subject_id,
        &inv_scope,
        &pt_actions,
        actor.now_secs,
    );
    let parent_gid = match parent_gid {
        Some(id) => id,
        None if audience.is_some() => return Err(ManagementError::forbidden("FT_INVITE_DENIED")),
        None => format!("grant-parent-{tenant_id}"),
    };
    consume(mgmt, &req, &tenant_id)?;

    let ttl = req
        .input
        .expires_in_secs
        .unwrap_or(DEFAULT_INVITE_TTL_SECS)
        .clamp(60, 604_800);
    let expires_at_secs = actor.now_secs + ttl;
    let seq = mgmt.next_seq();
    let invite_id = fresh_id("inv-dev26", seq);

    let issuer_epoch = authority
        .membership(&tenant_id, actor.subject_id)
        .map(|m| m.epoch)
        .unwrap_or(1);
    let ownership_epoch = authority
        .projects
        .get(&tenant_id)
        .map(|p| p.ownership_epoch)
        .unwrap_or(1);

    mgmt.invitations.insert(
        invite_id.clone(),
        TeamInvitationRecord {
            work_base,
            work_grant_id: None,
            support_grant_id: None,
            accepted_at_secs: None,
            revoked_at_secs: None,
            revoked_grant_id: None,
            replaces_invitation_id,
            resource_version: effective_res_id.as_ref().and_then(|id| authority.resources.get(id)).map(|r| r.version),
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
    project_team.invitations.insert(
        invite_id.clone(),
        PtInvitationRecord {
            id: invite_id.clone(),
            project_id: tenant_id.clone(),
            issuer_subject_id: actor.subject_id.to_owned(),
            recipient_subject_id: recipient_subject_id.clone(),
            audience: audience.unwrap_or("dev26-browser-session").to_owned(),
            role: parsed_role,
            scope: inv_scope,
            actions: pt_actions,
            delegable: caps_vec.iter().any(|c| c == "capability.delegate"),
            parent_grant_id: parent_gid,
            issuer_epoch,
            ownership_epoch,
            version: 1,
            expires_at: expires_at_secs,
            status: PtInvitationStatus::Invited,
            enrollment_admission_id: None,
            accepted_at: None,
            membership_id: None,
        },
    );
    project_team.version = project_team.version.saturating_add(1);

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

pub(crate) fn handle_capability_accept(
    authority: &mut AuthorityState,
    project_team: &mut ProjectTeamState,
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

    let resolve = |cap: &str| invitation_action(cap, &tenant_id, &inv_snapshot.role_label,
        inv_snapshot.resource_id.as_deref().or(_scope_res_id.as_deref()), &inv_snapshot.capabilities);
    let mut actions: BTreeSet<Action> = BTreeSet::new();
    for cap in &inv_snapshot.capabilities {
        if let Some(act) = resolve(cap) {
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
    .ok_or(ManagementError::forbidden(
        "INVITER_DELEGATION_NO_LONGER_VALID",
    ))?;

    let issuer_epoch = authority
        .membership(&tenant_id, &inv_snapshot.inviter_subject_id)
        .filter(|m| m.status == Status::Active)
        .map(|m| m.epoch)
        .ok_or(ManagementError::forbidden("INVITER_MEMBERSHIP_INACTIVE"))?;

    let (_, parsed_role) = parse_role_label(Some(&inv_snapshot.role_label));
    let work = inv_snapshot.work_base.is_some();
    if work && (!cfg!(all(feature = "ft-provisioning", target_os = "linux"))
        || !tenant_id.starts_with("ft-project-") || _scope_res_id.is_some()
        || inv_snapshot.id != req.input.invitation_id || inv_snapshot.recipient_selector != actor.subject_id
        || inv_snapshot.replaces_invitation_id.is_some() || inv_snapshot.resource_version.is_some()
        || inv_snapshot.revoked_grant_id.is_some() || inv_snapshot.revoked_at_secs.is_some()
        || inv_snapshot.support_grant_id.is_some() || inv_snapshot.accepted_at_secs.is_some()
        || inv_snapshot.created_at_secs > actor.now_secs || inv_snapshot.version != 1)
        || inv_snapshot.work_grant_id.is_some()
    { return Err(ManagementError::forbidden("FT_INVITE_STALE")); }
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if tenant_id.starts_with("ft-project-") {
        let denied = || ManagementError::forbidden("FT_INVITE_STALE");
        let stored = project_team.invitations.get(&req.input.invitation_id).ok_or_else(denied)?;
        let parent = authority.grants.get(&parent_grant_id).ok_or_else(denied)?;
        if let Some(id) = &inv_snapshot.resource_id {
            let resource = mgmt.resources.get(id).ok_or_else(denied)?;
            if resource.tenant_id != tenant_id || resource.resource_id != *id || resource.state != "ACTIVE"
                || Some(active_invite_resource(authority, &tenant_id, id)?) != inv_snapshot.resource_version
            {
                return Err(denied());
            }
        }
        if stored.status != PtInvitationStatus::Invited || stored.id != inv_snapshot.id
            || stored.project_id != tenant_id || stored.scope != grant_scope
            || stored.recipient_subject_id != actor.subject_id || stored.issuer_subject_id != inv_snapshot.inviter_subject_id
            || project.owner_subject_id != stored.issuer_subject_id || stored.ownership_epoch != project.ownership_epoch
            || stored.issuer_epoch != issuer_epoch || stored.parent_grant_id != parent_grant_id
            || parent.expires_at.is_some() || !parent.actions.contains(&Action::CapabilityDelegate)
            || stored.version != inv_snapshot.version || stored.expires_at != inv_snapshot.expires_at_secs
            || stored.role != parsed_role || !matches!(parsed_role, Role::Member | Role::Moderator)
            || stored.delegable || stored.actions != actions || actions.contains(&Action::CapabilityDelegate)
            || inv_snapshot.capabilities.iter().any(|c| resolve(c).is_none())
            || (work && (stored.accepted_at.is_some() || stored.membership_id.is_some()
                || member_work::pin(authority, project_team, mgmt, &tenant_id, actor.subject_id,
                    &stored.issuer_subject_id, &stored.audience, actor.now_secs, &inv_snapshot.role_label,
                    inv_snapshot.resource_id.as_deref(), &inv_snapshot.capabilities, None)? != inv_snapshot.work_base))
            || (!work && ft_recipient_slot(authority, project_team, mgmt, &tenant_id, actor.subject_id,
                &stored.issuer_subject_id, &stored.audience)? != inv_snapshot.replaces_invitation_id)
        {
            return Err(denied());
        }
    }
    let (membership_id, subject_epoch) = if work {
        let existing = authority.membership(&tenant_id, actor.subject_id)
            .ok_or_else(|| ManagementError::forbidden("FT_INVITE_STALE"))?;
        (existing.id.clone(), existing.epoch)
    } else if let Some(existing_mem) = authority
        .memberships
        .values_mut()
        .find(|m| m.project_id == tenant_id && m.subject_id == actor.subject_id)
    {
        if inv_snapshot.replaces_invitation_id.is_some() {
            existing_mem.role = parsed_role;
        }
        existing_mem.status = Status::Active;
        existing_mem.version = existing_mem.version.saturating_add(1);
        (existing_mem.id.clone(), existing_mem.epoch)
    } else {
        let seq_m = mgmt.next_seq();
        let mid = fresh_id("mem-dev26", seq_m);
        authority.memberships.insert(
            mid.clone(),
            Membership {
                id: mid.clone(),
                subject_id: actor.subject_id.to_owned(),
                project_id: tenant_id.clone(),
                role: parsed_role,
                epoch: 1,
                version: 1,
                status: Status::Active,
            },
        );
        (mid, 1)
    };

    // The work leaf has no membership of its own.
    if !work {
        if let Some(pt_mem) = project_team.members.get_mut(&membership_id) {
            if inv_snapshot.replaces_invitation_id.is_some() {
                pt_mem.role = parsed_role;
                pt_mem.source_invitation_id = Some(req.input.invitation_id.clone());
                pt_mem.joined_at = actor.now_secs;
            }
            pt_mem.status = PtMemberStatus::Active;
            pt_mem.version = pt_mem.version.saturating_add(1);
        } else {
            project_team.members.insert(
                membership_id.clone(),
                PtMemberRecord {
                    id: membership_id.clone(),
                    project_id: tenant_id.clone(),
                    subject_id: actor.subject_id.to_owned(),
                    role: parsed_role,
                    epoch: subject_epoch,
                    version: 1,
                    status: PtMemberStatus::Active,
                    source_invitation_id: Some(req.input.invitation_id.clone()),
                    joined_at: actor.now_secs,
                },
            );
        }
    }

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

    // Project-wide metadata must never promote a scoped grant to all resources.
    // Work permissions live solely on the leaf. Metadata would survive its revocation.
    if !work && inv_snapshot.resource_id.is_none() {
        let cap_key = ManagementOpsState::member_cap_key(&tenant_id, actor.subject_id);
        let cap_entry = mgmt.member_capabilities.entry(cap_key).or_default();
        for cap in &inv_snapshot.capabilities {
            if cap != "diagnostics.read" && (is_known_capability(cap) || resolve(cap).is_none()) {
                cap_entry.insert(cap.clone());
            }
        }
    }

    let inv_new_ver = if let Some(inv) = mgmt.invitations.get_mut(&req.input.invitation_id) {
        inv.state = "ACCEPTED".to_owned();
        inv.accepted_at_secs = Some(actor.now_secs);
        if work { inv.work_grant_id = Some(grant_id.clone()); }
        inv.version = inv.version.saturating_add(1);
        inv.version
    } else {
        inv_snapshot.version + 1
    };
    if let Some(pt_inv) = project_team.invitations.get_mut(&req.input.invitation_id) {
        pt_inv.status = PtInvitationStatus::Accepted;
        pt_inv.version = inv_new_ver;
        pt_inv.accepted_at = Some(actor.now_secs);
        pt_inv.membership_id = Some(membership_id);
    }
    project_team.version = project_team.version.saturating_add(1);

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

pub(crate) fn handle_capability_revoke(
    authority: &mut AuthorityState,
    project_team: &mut ProjectTeamState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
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

    let (revoked_id, new_ver) = if req.input.target_kind == "INVITATION" {
        let inv_id = req
            .input
            .invitation_id
            .as_deref()
            .filter(|s| is_valid_opaque_id(s))
            .ok_or(ManagementError::invalid_request("INVITATION_ID_REQUIRED"))?;
        let Some(inv_snap) = mgmt.invitations.get(inv_id).cloned() else {
            return Err(ManagementError::not_found("INVITATION_NOT_FOUND"));
        };
        if inv_snap.project_id != tenant_id {
            return Err(ManagementError::not_found("INVITATION_TENANT_MISMATCH"));
        }
        if inv_snap.state != "PENDING" {
            return Err(ManagementError::invalid_state("INVITATION_NOT_PENDING"));
        }
        if req.expected_version != inv_snap.version {
            return Err(ManagementError::version_conflict(
                "INVITATION_VERSION_CONFLICT",
            ));
        }

        let _proof = consume_step_up_proof(
            mgmt,
            step_up,
            req.security_references.as_ref(),
            actor,
            "TENANT",
            Some(&tenant_id),
            "CR-12.capability.revoke.v1",
            Some(inv_id),
            true,
        )?;

        revoke_pending(project_team, mgmt, inv_id)?
    } else {
        let grant_id_opt = if let Some(ref gid) = req.input.capability_grant_id {
            if !is_valid_opaque_id(gid) {
                return Err(ManagementError::invalid_request("INVALID_GRANT_ID"));
            }
            Some(gid.clone())
        } else if let Some(ref sid) = req.input.member_subject_id {
            if !is_valid_opaque_id(sid) {
                return Err(ManagementError::invalid_request(
                    "INVALID_MEMBER_SUBJECT_ID",
                ));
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
        let Some(grant_snap) = authority.grants.get(&gid).cloned() else {
            return Err(ManagementError::not_found("CAPABILITY_GRANT_NOT_FOUND"));
        };
        if grant_snap.scope.project_id() != tenant_id {
            return Err(ManagementError::not_found("GRANT_TENANT_MISMATCH"));
        }
        if grant_snap.parent_grant_id.is_none() {
            return Err(ManagementError::forbidden("ROOT_OWNER_GRANT_PROTECTED"));
        }
        if grant_snap.status != Status::Active {
            return Err(ManagementError::invalid_state("GRANT_ALREADY_REVOKED"));
        }
        if req.expected_version != grant_snap.version {
            return Err(ManagementError::version_conflict("GRANT_VERSION_CONFLICT"));
        }

        let _proof = consume_step_up_proof(
            mgmt,
            step_up,
            req.security_references.as_ref(),
            actor,
            "TENANT",
            Some(&tenant_id),
            "CR-12.capability.revoke.v1",
            Some(&gid),
            true,
        )?;

        let Some(grant) = authority.grants.get_mut(&gid) else {
            return Err(ManagementError::not_found("CAPABILITY_GRANT_NOT_FOUND"));
        };
        let target_subject = grant.subject_id.clone();
        grant.status = Status::Revoked;
        grant.version = grant.version.saturating_add(1);
        let ver = grant.version;
        authority.version = authority.version.saturating_add(1);

        let cap_key = ManagementOpsState::member_cap_key(&tenant_id, &target_subject);
        if !has_any_valid_grant_in_project(authority, &target_subject, &tenant_id, actor.now_secs) {
            mgmt.member_capabilities.remove(&cap_key);
            for pt_mem in project_team.members.values_mut() {
                if pt_mem.project_id == tenant_id
                    && pt_mem.subject_id == target_subject
                    && pt_mem.status == PtMemberStatus::Active
                {
                    pt_mem.status = PtMemberStatus::Removed;
                    pt_mem.version = pt_mem.version.saturating_add(1);
                }
            }
            project_team.version = project_team.version.saturating_add(1);
        } else {
            let remaining: BTreeSet<String> = authority
                .grants
                .values()
                .filter(|g| {
                    g.subject_id == target_subject
                        && g.scope.project_id() == tenant_id
                        && current_grant(authority, g, actor.now_secs).is_ok()
                })
                .flat_map(|g| g.actions.iter().map(|a| a.as_str().to_owned()))
                .collect();
            if let Some(extra) = mgmt.member_capabilities.get_mut(&cap_key) {
                extra.retain(|c| action_for_capability_name(c).is_none() || remaining.contains(c));
            }
        }
        (gid, ver)
    };

    finish_revocation(mgmt, actor, &req, &tenant_id, revoked_id, new_ver, payload_sha)
}

fn revoke_pending(
    project_team: &mut ProjectTeamState, mgmt: &mut ManagementOpsState, inv_id: &str,
) -> Result<(String, u64), ManagementError> {
    let ver = if let Some(inv) = mgmt.invitations.get_mut(inv_id) {
        inv.state = "REVOKED".to_owned();
        inv.version = inv.version.saturating_add(1);
        inv.version
    } else {
        return Err(ManagementError::not_found("INVITATION_NOT_FOUND"));
    };
    if let Some(pt_inv) = project_team.invitations.get_mut(inv_id) {
        pt_inv.status = PtInvitationStatus::Revoked;
        pt_inv.version = ver;
    }
    project_team.version = project_team.version.saturating_add(1);
    Ok((inv_id.to_owned(), ver))
}

fn finish_revocation(
    mgmt: &mut ManagementOpsState, actor: &ActorContext<'_>, req: &CapabilityRevokeRequest,
    tenant_id: &str, revoked_id: String, new_ver: u64, payload_sha: String,
) -> Result<ManagementOutcome, ManagementError> {
    let source = if req.input.target_kind == "INVITATION" {
        mgmt.invitations.get_mut(&revoked_id)
    } else {
        mgmt.invitations.values_mut().find(|inv| {
            inv.project_id == tenant_id && inv.revoked_grant_id.as_deref() == Some(revoked_id.as_str())
        })
    };
    if let Some(inv) = source {
        inv.revoked_at_secs = Some(actor.now_secs);
    }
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

pub(crate) fn handle_custody_intake(
    authority: &AuthorityState,
    byob: &mut ByobState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    actor: &ActorContext<'_>,
    secrets_dir: Option<&Path>,
    mac_key: &[u8],
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    if actor.subject_id.starts_with("subj-tg-") {
        return Err(ManagementError::unavailable(
            "LIVE_WIZARD_STAGED_DISPATCH_REQUIRED",
        ));
    }
    ensure_not_bootstrap(actor)?;
    let mut req: CustodyIntakeRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_CUSTODY_INTAKE_REQUEST"))?;

    // Always zeroize `req.input.token` before returning on any path.
    let res = handle_custody_intake_inner(
        authority,
        byob,
        mgmt,
        step_up,
        actor,
        secrets_dir,
        mac_key,
        &mut req,
    );
    zeroize_string(&mut req.input.token);
    res
}

#[allow(clippy::too_many_arguments)]
fn handle_custody_intake_inner(
    authority: &AuthorityState,
    byob: &mut ByobState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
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

    let _proof = consume_step_up_proof(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
        "CR-01.custody.intake.v1",
        Some(&req.input.resource_id),
        false,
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

    byob.custody_receipts.insert(
        custody_receipt_id.clone(),
        ByobCustodyReceiptRecord {
            view: ByobReceiptView {
                receipt_id: custody_receipt_id.clone(),
                tenant_id: tenant_id.clone(),
                actor_subject_id: actor.subject_id.to_owned(),
                actor_session_id: actor.session_id.to_owned(),
                audience: "dev26-browser-session".to_owned(),
                bot_id: bot_id.to_owned(),
                identity_epoch: "1".to_owned(),
                session_epoch: "1".to_owned(),
                version: 1,
                issued_at: actor.now_secs,
                expires_at: expires_at_secs,
            },
            version: 1,
            binding_id: None,
        },
    );
    byob.version = byob.version.saturating_add(1);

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

/// Use the existing read authorization first. The browser supplies the selected
/// child session from its authenticated parent, never a request parameter.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn handle_ft_custody_status(
    state: &crate::mfa::MfaState,
    actor: &ActorContext<'_>,
    req_val: &Value,
    project_session: Option<&str>,
) -> Result<ManagementOutcome, ManagementError> {
    let mut outcome = handle_custody_status(&state.authority, &state.management_ops, actor, req_val)?;
    let result = &mut outcome.envelope["result"];
    let receipts = result["receipts"].as_array_mut()
        .ok_or(ManagementError::invalid_state("CUSTODY_STATUS_INVALID"))?;
    let hidden = || ManagementError::not_found("CUSTODY_RECEIPT_NOT_FOUND");
    let tenant = req_val["scope"]["tenant_id"].as_str().ok_or_else(hidden)?;
    let input = &req_val["input"];
    let detail = input.get("custody_receipt_id").is_some() || input.get("original_request_id").is_some();
    if detail && !input.as_object().is_some_and(|obj| obj.len()==1 &&
        obj.values().all(|v|v.as_str().is_some_and(is_valid_opaque_id))) {
        return Err(ManagementError::invalid_request("ONE_CUSTODY_SELECTOR_REQUIRED"));
    }
    receipts.retain(|item| {
        let Some(id) = item["custody_receipt_id"].as_str() else { return false };
        let Some(saved) = state.byob.custody_receipts.get(id) else { return false };
        let view = &saved.view;
        view.receipt_id == id && view.tenant_id == tenant && view.actor_subject_id == actor.subject_id
            && project_session == Some(view.actor_session_id.as_str())
            && state.project_team.projects.get(tenant).is_some_and(|p| p.audience == view.audience)
            && item["bot_id"] == view.bot_id
            && req_val["scope"].get("resource_id").is_none_or(|rid| rid == &item["resource_id"])
    });
    for item in receipts.iter_mut() {
        let usable = item["custody_receipt_id"].as_str().is_some_and(|id| {
            let Some(saved) = state.byob.custody_receipts.get(id) else { return false };
            let view = &saved.view;
            let stage = item["purpose"] == "STAGE" && item["binding_id"] == "";
            let rotate = item["purpose"] == "ROTATE" && item["binding_id"].as_str()
                .and_then(|bid| state.management_ops.bindings.get(bid)).is_some_and(|b|
                    b.project_id == view.tenant_id && b.binding_state == "ACTIVE" && b.bot_id == view.bot_id
                    && item["resource_id"] == b.primary_resource_id && item["credential_version"] == b.credential_epoch);
            item["receipt_usable"] == true && (stage || rotate)
                && item["receipt_state"] == "STORED"
                && saved.binding_id.is_none() && Some(saved.version) == item["receipt_version"].as_u64()
                && view.receipt_id == id && item["bot_id"].as_str() == Some(view.bot_id.as_str())
                && req_val.pointer("/scope/tenant_id").and_then(Value::as_str) == Some(view.tenant_id.as_str())
                && view.actor_subject_id == actor.subject_id
                && project_session == Some(view.actor_session_id.as_str())
                && view.issued_at <= actor.now_secs && actor.now_secs < view.expires_at
        });
        item["receipt_usable"] = Value::Bool(usable);
    }
    if detail {
        if receipts.len()!=1 {return Err(hidden());}
        let row = &receipts[0];
        let id = row["custody_receipt_id"].as_str().ok_or_else(hidden)?;
        let r = state.management_ops.custody_receipts.get(id).ok_or_else(hidden)?;
        let consumed = state.byob.custody_receipts.get(id).is_some_and(|v| v.binding_id.is_some());
        *result = byob_status::detail(r,row["receipt_usable"]==true,consumed,actor.now_secs);
    } else {
        let latest = receipts.first().cloned().unwrap_or(Value::Null);
        result["latest"] = latest;
    }
    Ok(outcome)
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

pub(crate) fn handle_resource_register(
    authority: &mut AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    handle_resource_register_inner(authority, mgmt, step_up, actor, req_val, None, Ok(()))
}
fn handle_resource_register_inner(
    authority: &mut AuthorityState, mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState, actor: &ActorContext<'_>, req_val: &Value,
    native: Option<&NativeManagementConsumption>,
    growth: Result<(), ManagementError>,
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

    if let Some(native) = native {
        native.check(actor, "CR-01.resource.register.v1", &tenant_id)?;
    } else {
    let _proof = consume_step_up_proof(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
        "CR-01.resource.register.v1",
        None,
        false,
    )?;
    }

    // Replay and authorization precede quota enforcement. Allocate no ID on denial.
    growth?;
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

pub(crate) fn handle_resource_control_verify(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    actor: &ActorContext<'_>,
    req_val: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    if actor.subject_id.starts_with("subj-tg-") {
        return Err(ManagementError::unavailable(
            "LIVE_WIZARD_STAGED_DISPATCH_REQUIRED",
        ));
    }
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

    let _proof = consume_step_up_proof(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
        "CR-01.resource.control.verify.v1",
        Some(&req.input.resource_id),
        true,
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

pub(crate) fn handle_resource_update(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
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
        return Err(ManagementError::version_conflict(
            "RESOURCE_VERSION_CONFLICT",
        ));
    }

    let _proof = consume_step_up_proof(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
        "CR-01.resource.update.v1",
        Some(&req.input.resource_id),
        true,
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
        .map(|b| {
            let mut row = binding_to_json(b);
            if mgmt.pending_byob_transfers.contains(&b.binding_id) {
                row["transfer_pending"] = json!(true);
            }
            row
        })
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
        return Err(ManagementError::invalid_request(
            "INVALID_BINDING_READ_FIELDS",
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
        envelope: wrap_ok(
            &req.request_id,
            binding_to_json(binding),
            actor.correlation_id,
        ),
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

pub(crate) fn handle_binding_stage(
    authority: &AuthorityState,
    byob: &mut ByobState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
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
        return Err(ManagementError::not_found(
            "CUSTODY_RECEIPT_TENANT_MISMATCH",
        ));
    }
    if rcpt.receipt_state != "STORED" || !rcpt.receipt_usable {
        return Err(ManagementError::invalid_state("CUSTODY_RECEIPT_NOT_USABLE"));
    }
    if actor.now_secs >= rcpt.expires_at_secs {
        return Err(ManagementError::challenge_expired(
            "CUSTODY_RECEIPT_EXPIRED",
        ));
    }

    let _proof = consume_step_up_proof(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
        "CR-01.binding.stage.v1",
        None,
        false,
    )?;

    let seq = mgmt.next_seq();
    let binding_id = fresh_id("bind-dev26", seq);
    let ownership_epoch = authority
        .projects
        .get(&tenant_id)
        .map(|p| p.ownership_epoch)
        .unwrap_or(1);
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
    byob.bindings.insert(
        binding_id.clone(),
        ByobBotBinding {
            id: binding_id.clone(),
            project_id: tenant_id.clone(),
            bot_id: rcpt.bot_id.clone(),
            primary_resource_id: req.input.resource_id.clone(),
            version: 1,
            epoch: 1,
            credential_epoch: 1,
            status: ByobBindingStatus::Staged,
            custody_receipt_id: req.input.custody_receipt_id.clone(),
            staged_by: actor.subject_id.to_owned(),
            audience: byob
                .custody_receipts
                .get(&req.input.custody_receipt_id)
                .map(|r| r.view.audience.clone())
                .unwrap_or_else(|| "dev26-browser-session".into()),
            ownership_epoch,
            created_at: actor.now_secs,
            activated_at: None,
            control_evidence_id: None,
        },
    );
    if let Some(byob_rcpt) = byob.custody_receipts.get_mut(&req.input.custody_receipt_id) {
        byob_rcpt.binding_id = Some(binding_id.clone());
        byob_rcpt.version = byob_rcpt.version.saturating_add(1);
    }
    byob.version = byob.version.saturating_add(1);
    byob.validate_bindings()
        .map_err(|_| ManagementError::invalid_state("BYOB_BINDINGS_INVARIANT_FAILED"))?;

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

#[allow(clippy::too_many_arguments)]
pub(crate) fn handle_binding_activate(
    authority: &mut AuthorityState,
    ux_home: &mut UxHomeState,
    byob: &mut ByobState,
    project_team: &mut ProjectTeamState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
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

    if actor.subject_id.starts_with("subj-tg-") && req.input.intent == "BINDING" {
        return Err(ManagementError::unavailable(
            "LIVE_ACTIVATION_TYPED_DISPATCH_REQUIRED",
        ));
    }
    match req.input.intent.as_str() {
        "FIRST_OWNER" => handle_activate_first_owner(
            authority,
            ux_home,
            project_team,
            mgmt,
            step_up,
            actor,
            &req,
        ),
        "BINDING" => {
            ensure_not_bootstrap(actor)?;
            handle_activate_bot_binding(authority, byob, mgmt, step_up, actor, &req)
        }
        _ => Err(ManagementError::invalid_request("INVALID_ACTIVATE_INTENT")),
    }
}

fn handle_activate_first_owner(
    authority: &mut AuthorityState,
    ux_home: &mut UxHomeState,
    project_team: &mut ProjectTeamState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    actor: &ActorContext<'_>,
    req: &BindingActivateRequest,
) -> Result<ManagementOutcome, ManagementError> {
    if actor.subject_id.starts_with("subj-tg-") {
        return Err(ManagementError::unavailable(
            "NATIVE_FIRST_OWNER_DISPATCH_REQUIRED",
        ));
    }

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
        return Err(ManagementError::version_conflict(
            "PROJECT_VERSION_CONFLICT",
        ));
    }

    let consumed_proof = consume_step_up_proof(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        actor,
        "GLOBAL_OWNER",
        None,
        "CR-01.binding.activate.v1",
        Some(project_id),
        true,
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
            id: mem_id.clone(),
            subject_id: actor.subject_id.to_owned(),
            project_id: project_id.to_owned(),
            role: Role::Owner,
            epoch: 1,
            version: 1,
            status: Status::Active,
        },
    );

    if let Some(pt_proj) = project_team.projects.get_mut(project_id) {
        pt_proj.status = PtProjectStatus::Active;
        pt_proj.owner_subject_id = Some(actor.subject_id.to_owned());
        pt_proj.activated_at = Some(actor.now_secs);
        pt_proj.version = new_proj_ver;
    } else {
        let proj_name = ux_home
            .projects
            .get(project_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| project_id.to_owned());
        project_team.projects.insert(
            project_id.to_owned(),
            PtProjectRecord {
                id: project_id.to_owned(),
                name: proj_name,
                version: new_proj_ver,
                status: PtProjectStatus::Active,
                candidate_owner_subject_id: actor.subject_id.to_owned(),
                bootstrap_session_id: actor.session_id.to_owned(),
                audience: "dev26-bootstrap".to_owned(),
                nomination_id: permit_id.to_owned(),
                nomination_expires_at: actor.session_expires_at_secs.max(actor.now_secs + 300),
                owner_subject_id: Some(actor.subject_id.to_owned()),
                ownership_epoch: proj_snap.ownership_epoch,
                created_at: actor.now_secs,
                activated_at: Some(actor.now_secs),
            },
        );
    }
    project_team.members.insert(
        mem_id.clone(),
        PtMemberRecord {
            id: mem_id,
            project_id: project_id.to_owned(),
            subject_id: actor.subject_id.to_owned(),
            role: Role::Owner,
            epoch: 1,
            version: 1,
            status: PtMemberStatus::Active,
            source_invitation_id: None,
            joined_at: actor.now_secs,
        },
    );
    project_team.activations.insert(
        project_id.to_owned(),
        PtActivationRecord {
            project_id: project_id.to_owned(),
            owner_subject_id: actor.subject_id.to_owned(),
            bootstrap_session_id: actor.session_id.to_owned(),
            proof_id: consumed_proof.reference_id.clone(),
            approval_id: consumed_proof
                .approval_id
                .clone()
                .unwrap_or_else(|| format!("fo-permit-{permit_id}")),
            mutation_receipt_id: actor.correlation_id.to_owned(),
            activated_at: actor.now_secs,
        },
    );
    project_team.version = project_team.version.saturating_add(1);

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
    byob: &mut ByobState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    actor: &ActorContext<'_>,
    req: &BindingActivateRequest,
) -> Result<ManagementOutcome, ManagementError> {
    handle_activate_bot_binding_inner(authority, byob, mgmt, step_up, actor, req, None)
}
fn handle_activate_bot_binding_inner(
    authority: &mut AuthorityState, byob: &mut ByobState,
    mgmt: &mut ManagementOpsState, step_up: &mut StepUpState,
    actor: &ActorContext<'_>, req: &BindingActivateRequest,
    native: Option<&NativeManagementConsumption>,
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
        return Err(ManagementError::version_conflict(
            "BINDING_VERSION_CONFLICT",
        ));
    }

    let Some(res_snap) = mgmt.resources.get(&binding_snap.primary_resource_id).cloned() else {
        return Err(ManagementError::not_found("PRIMARY_RESOURCE_NOT_FOUND"));
    };
    if res_snap.state != "VERIFIED" && res_snap.state != "ACTIVE" {
        return Err(ManagementError::invalid_state(
            "PRIMARY_RESOURCE_UNVERIFIED",
        ));
    }
    if res_snap.can_invite_users != Some(true) {
        return Err(ManagementError::invalid_state("BOT_CANNOT_INVITE_USERS"));
    }
    if res_snap.evidence_id.as_deref() != Some(verification_id) {
        return Err(ManagementError::invalid_state(
            "VERIFICATION_EVIDENCE_MISMATCH",
        ));
    }

    // Global single-ACTIVE bot_id uniqueness across ALL tenants (mgmt + accepted ByobState).
    let duplicate_active = mgmt.bindings.values().any(|other| {
        other.binding_id != binding_snap.binding_id
            && other.bot_id == binding_snap.bot_id
            && other.binding_state == "ACTIVE"
    }) || byob.bindings.values().any(|other| {
        other.id != binding_snap.binding_id
            && other.bot_id == binding_snap.bot_id
            && other.status == ByobBindingStatus::Active
    });
    if duplicate_active {
        return Err(ManagementError::invalid_state(
            "BOT_ALREADY_ACTIVE_IN_ANOTHER_PROJECT",
        ));
    }

    if let Some(native) = native {
        native.check(actor, "CR-01.binding.activate.v1", &tenant_id)?;
    } else {
    let _proof = consume_step_up_proof(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
        "CR-01.binding.activate.v1",
        Some(binding_id),
        true,
    )?;
    }

    let now_iso = format_utc_rfc3339(actor.now_secs);
    let new_ver = if let Some(b) = mgmt.bindings.get_mut(binding_id) {
        b.binding_state = "ACTIVE".to_owned();
        b.version = b.version.saturating_add(1);
        b.guard_capable = true;
        b.guard_assigned = native.is_none() && !actor.subject_id.starts_with("subj-tg-");
        b.checked_at = Some(now_iso.clone());
        b.external_state = if native.is_some() || actor.subject_id.starts_with("subj-tg-") {
            "OBSERVED_ONLY"
        } else {
            "CONFIRMED"
        }
        .to_owned();
        b.updated_at_secs = actor.now_secs;
        b.version
    } else {
        return Err(ManagementError::not_found("BINDING_NOT_FOUND"));
    };

    let ownership_epoch = authority
        .projects
        .get(&tenant_id)
        .map(|p| p.ownership_epoch)
        .unwrap_or(1);
    if let Some(bb) = byob.bindings.get_mut(binding_id) {
        bb.status = ByobBindingStatus::Active;
        bb.version = new_ver;
        bb.activated_at = Some(actor.now_secs);
        bb.control_evidence_id = Some(verification_id.to_owned());
    } else {
        byob.bindings.insert(
            binding_id.to_owned(),
            ByobBotBinding {
                id: binding_id.to_owned(),
                project_id: tenant_id.clone(),
                bot_id: binding_snap.bot_id.clone(),
                primary_resource_id: binding_snap.primary_resource_id.clone(),
                version: new_ver,
                epoch: binding_snap.binding_epoch.max(1),
                credential_epoch: binding_snap.credential_epoch.max(1),
                status: ByobBindingStatus::Active,
                custody_receipt_id: binding_snap.custody_receipt_id.clone(),
                staged_by: actor.subject_id.to_owned(),
                audience: "dev26-browser-session".to_owned(),
                ownership_epoch,
                created_at: binding_snap.created_at_secs,
                activated_at: Some(actor.now_secs),
                control_evidence_id: Some(verification_id.to_owned()),
            },
        );
    }
    byob.version = byob.version.saturating_add(1);
    byob.validate_bindings()
        .map_err(|_| ManagementError::invalid_state("BYOB_BINDINGS_INVARIANT_FAILED"))?;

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
        if native.is_some() || actor.subject_id.starts_with("subj-tg-") {
            "OBSERVED_ONLY"
        } else {
            "CONFIRMED"
        },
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

pub(crate) fn handle_binding_rotate(
    authority: &AuthorityState,
    byob: &mut ByobState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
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
        return Err(ManagementError::invalid_state("ROTATE_INPUT_REQUIRED"));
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

    if tenant_id.starts_with("ft-project-") {
        return Err(ManagementError::forbidden("NATIVE_BYOB_LIFECYCLE_REQUIRED"));
    }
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
        return Err(ManagementError::version_conflict(
            "BINDING_VERSION_CONFLICT",
        ));
    }

    let Some(rcpt_snap) = mgmt.custody_receipts.get(&req.input.custody_receipt_id).cloned() else {
        return Err(ManagementError::not_found("CUSTODY_RECEIPT_NOT_FOUND"));
    };
    if rcpt_snap.tenant_id != tenant_id {
        return Err(ManagementError::not_found(
            "CUSTODY_RECEIPT_TENANT_MISMATCH",
        ));
    }
    if rcpt_snap.purpose != "ROTATE" || !rcpt_snap.receipt_usable {
        return Err(ManagementError::invalid_state(
            "ROTATE_CUSTODY_RECEIPT_INVALID",
        ));
    }
    if rcpt_snap.bot_id != binding_snap.bot_id {
        return Err(ManagementError::invalid_state(
            "ROTATE_BOT_IDENTITY_MISMATCH",
        ));
    }

    let _proof = consume_step_up_proof(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
        "CR-01.binding.rotate.v1",
        Some(&req.input.binding_id),
        true,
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
    if let Some(bb) = byob.bindings.get_mut(&req.input.binding_id) {
        bb.custody_receipt_id = req.input.custody_receipt_id.clone();
        bb.credential_epoch = new_cred_epoch;
        bb.version = new_ver;
    }
    if let Some(byob_rcpt) = byob.custody_receipts.get_mut(&req.input.custody_receipt_id) {
        byob_rcpt.binding_id = Some(req.input.binding_id.clone());
        byob_rcpt.version = byob_rcpt.version.saturating_add(1);
    }
    byob.version = byob.version.saturating_add(1);
    byob.validate_bindings()
        .map_err(|_| ManagementError::invalid_state("BYOB_BINDINGS_INVARIANT_FAILED"))?;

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

pub(crate) fn handle_binding_transfer(
    authority: &AuthorityState,
    ux_home: &UxHomeState,
    byob: &mut ByobState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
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
    if tenant_id.starts_with("ft-project-") || req.input.target_tenant_id.starts_with("ft-project-") {
        return Err(ManagementError::forbidden("NATIVE_BYOB_TRANSFER_REQUIRED"));
    }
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
        return Err(ManagementError::version_conflict(
            "BINDING_VERSION_CONFLICT",
        ));
    }

    let consumed_proof = consume_step_up_proof(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
        "CR-01.binding.transfer.v1",
        Some(&req.input.binding_id),
        true,
    )?;
    let _approval_id = consume_dual_approval(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        actor,
        &consumed_proof,
        "TENANT",
        Some(&tenant_id),
        "CR-01.binding.transfer.v1",
        Some(&req.input.binding_id),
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

    let carried_evidence_id = byob
        .bindings
        .get(&req.input.binding_id)
        .and_then(|b| b.control_evidence_id.clone())
        .unwrap_or_else(|| format!("ev-transfer-{}", req.input.binding_id));

    if let Some(src_bb) = byob.bindings.get_mut(&req.input.binding_id) {
        src_bb.status = ByobBindingStatus::Disabled;
        src_bb.epoch = next_binding_epoch;
        src_bb.version = source_new_ver;
    }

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
    let target_ownership_epoch = authority
        .projects
        .get(&req.input.target_tenant_id)
        .map(|p| p.ownership_epoch)
        .unwrap_or(1);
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
    byob.bindings.insert(
        target_binding_id.clone(),
        ByobBotBinding {
            id: target_binding_id.clone(),
            project_id: req.input.target_tenant_id.clone(),
            bot_id: source_snap.bot_id.clone(),
            primary_resource_id: target_primary_res.clone(),
            version: 1,
            epoch: next_binding_epoch,
            credential_epoch: source_snap.credential_epoch.max(1),
            status: ByobBindingStatus::Active,
            custody_receipt_id: source_snap.custody_receipt_id.clone(),
            staged_by: actor.subject_id.to_owned(),
            audience: "dev26-browser-session".to_owned(),
            ownership_epoch: target_ownership_epoch,
            created_at: actor.now_secs,
            activated_at: Some(actor.now_secs),
            control_evidence_id: Some(carried_evidence_id),
        },
    );
    byob.version = byob.version.saturating_add(1);
    byob.validate_bindings()
        .map_err(|_| ManagementError::invalid_state("BYOB_BINDINGS_INVARIANT_FAILED"))?;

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

pub(crate) fn handle_binding_disconnect(
    authority: &AuthorityState,
    byob: &mut ByobState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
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

    if tenant_id.starts_with("ft-project-") {
        return Err(ManagementError::forbidden("NATIVE_BYOB_LIFECYCLE_REQUIRED"));
    }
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
        return Err(ManagementError::version_conflict(
            "BINDING_VERSION_CONFLICT",
        ));
    }

    let _proof = consume_step_up_proof(
        mgmt,
        step_up,
        req.security_references.as_ref(),
        actor,
        "TENANT",
        Some(&tenant_id),
        "CR-01.binding.disconnect.v1",
        Some(&req.input.binding_id),
        true,
    )?;

    let (new_ver, new_epoch) = if let Some(b) = mgmt.bindings.get_mut(&req.input.binding_id) {
        b.binding_state = "DISABLED".to_owned();
        b.binding_epoch = b.binding_epoch.saturating_add(1);
        b.version = b.version.saturating_add(1);
        b.guard_assigned = false;
        b.external_state = "UNKNOWN".to_owned();
        b.updated_at_secs = actor.now_secs;
        (b.version, b.binding_epoch)
    } else {
        return Err(ManagementError::not_found("BINDING_NOT_FOUND"));
    };
    if let Some(bb) = byob.bindings.get_mut(&req.input.binding_id) {
        bb.status = ByobBindingStatus::Disabled;
        bb.epoch = new_epoch;
        bb.version = new_ver;
    }
    byob.version = byob.version.saturating_add(1);
    byob.validate_bindings()
        .map_err(|_| ManagementError::invalid_state("BYOB_BINDINGS_INVARIANT_FAILED"))?;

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
            session_expires_at_secs: NOW + 900,
            correlation_id: "corr-unit-1",
        }
    }

    fn mint_proof(
        mgmt: &mut ManagementOpsState,
        step_up: &mut StepUpState,
        act: &ActorContext<'_>,
        scope_json: Value,
        command_id: &str,
        target_id: Option<&str>,
        require_approval: bool,
    ) -> (String, Option<String>, String) {
        let seq = mgmt.next_seq();
        let cid = format!("ch-unit-{seq}");
        let frid = format!("frec-unit-{seq}");
        let intent_id = format!("intent-srv-{seq}");
        let scope_kind = scope_json["kind"].as_str().unwrap_or("GLOBAL_OWNER").to_owned();
        let tenant_id = scope_json["tenant_id"].as_str().map(str::to_owned);
        let resource_id = scope_json["resource_id"].as_str().map(str::to_owned);
        record_completed_browser_handoff(
            mgmt,
            cid.clone(),
            frid.clone(),
            format!("hoff-unit-{seq}"),
            act.subject_id.to_owned(),
            act.session_id.to_owned(),
            intent_id.clone(),
            act.now_secs + 300,
            scope_kind,
            tenant_id,
            resource_id,
            Some(command_id.to_owned()),
            target_id.map(str::to_owned),
            act.session_expires_at_secs,
        );
        let mut input = json!({
            "challenge_id": cid,
            "factor_receipt_id": frid,
            "intent_command_id": command_id,
            "require_approval": require_approval,
        });
        if let Some(tid) = target_id {
            input["intent_target_id"] = json!(tid);
        }
        let req = json!({
            "request_id": format!("req-est-{seq}"),
            "idempotency_key": format!("idem-est-{seq}"),
            "expected_version": 1,
            "scope": scope_json,
            "input": input,
        });
        let out = handle_assurance_establish(mgmt, step_up, act, &req).expect("establish proof");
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
        let mut byob = ByobState::default();
        let mut project_team = ProjectTeamState::default();
        let mut step_up = StepUpState::default();
        let mut mgmt = ManagementOpsState::default();
        let boot_actor = actor(
            SUBJECT_BOOTSTRAP_OWNER,
            "sess-boot-1",
            "BOOTSTRAP_RESTRICTED",
        );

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
            &mut project_team,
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
        assert_eq!(project_team.projects.get(&pid).unwrap().status, PtProjectStatus::Staged);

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

        let (proof_id, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &boot_actor,
            json!({ "kind": "GLOBAL_OWNER" }),
            "CR-01.binding.activate.v1",
            Some(&pid),
            false,
        );
        assert_eq!(step_up.proofs.get(&proof_id).unwrap().state, StepUpProofStatus::Active);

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
            &mut byob,
            &mut project_team,
            &mut mgmt,
            &mut step_up,
            &boot_actor,
            &act_req,
        )
        .expect("first owner activate");
        assert!(activated.upgrade_bootstrap_session);
        assert_eq!(activated.envelope["result"]["state"], "ACTIVE");
        assert_eq!(project_team.projects.get(&pid).unwrap().status, PtProjectStatus::Active);
        assert!(project_team.activations.contains_key(&pid));
        assert!(project_team.member(&pid, SUBJECT_BOOTSTRAP_OWNER).is_some());
        assert_eq!(step_up.proofs.get(&proof_id).unwrap().state, StepUpProofStatus::Bound);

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

    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    #[test]
    fn scoped_invitation_accept_and_cancel() {
        let tenant = "ft-project-test";
        let owner = actor("owner", "owner-session", "STANDARD");
        let member = actor("subj-tg-222", "member-session", "STANDARD");
        let mut state = crate::mfa::MfaState::default();
        let auth = &mut state.authority;
        auth.projects.insert(tenant.into(), Project {
            id: tenant.into(), owner_subject_id: "owner".into(), ownership_epoch: 1,
            version: 1, status: ProjectStatus::Active,
        });
        auth.memberships.insert("owner".into(), Membership {
            id: "owner".into(), project_id: tenant.into(), subject_id: "owner".into(),
            role: Role::Owner, epoch: 1, version: 1, status: Status::Active,
        });
        auth.grants.insert("grant".into(), CapabilityGrant {
            id: "grant".into(), subject_id: "owner".into(), scope: Scope::Project { project_id: tenant.into() },
            actions: [Action::CapabilityDelegate, Action::TeamRead].into_iter().collect(),
            delegable: true, issuer_subject_id: "owner".into(), parent_grant_id: None, issuer_epoch: 1,
            subject_epoch: 1, ownership_epoch: 1, version: 1, status: Status::Active, expires_at: None,
        });
        auth.resources.insert("group".into(), Resource {
            id: "group".into(), project_id: tenant.into(), version: 4, status: ResourceStatus::Active,
        });
        assert!(active_invite_resource(auth, "other", "group").is_err());
        let mgmt = &mut state.management_ops;
        mgmt.resources.insert("group".into(), serde_json::from_value(json!({
            "tenant_id":tenant,"resource_id":"group","community_id":"community","name":"Group",
            "resource_type":"GROUP","kind":"TELEGRAM_GROUP","role":"PRIMARY","state":"ACTIVE",
            "guard_capability":"UNKNOWN","guard_assignment":"UNASSIGNED","version":4,
            "created_at_secs":NOW,"updated_at_secs":NOW
        })).unwrap());
        let team = &mut state.project_team;
        let scope = json!({"kind":"TENANT","tenant_id":tenant});
        let (proof, _, _) = mint_proof(mgmt, &mut state.step_up, &owner, scope.clone(),
            "CR-12.capability.invite.v1", None, false);
        let issued = handle_capability_invite(auth, team, mgmt, &mut state.step_up, &owner, &json!({
            "request_id":"invite","idempotency_key":"issue","expected_version":1,"scope":scope,
            "input":{"recipient_selector":member.subject_id,"capabilities":["team.read"],
                "role_label":"MEMBER","resource_id":"group"},"security_references":{"proof_id":proof}
        })).unwrap();
        let id = issued.envelope["result"]["id"].as_str().unwrap();
        let acceptance = json!({"request_id":"accept","idempotency_key":"join","expected_version":1,
            "scope":scope,"input":{"invitation_id":id}});
        let mut cancelled = mgmt.clone();
        let mut cancelled_team = team.clone();
        let (proof, _, _) = mint_proof(&mut cancelled, &mut state.step_up, &owner, scope.clone(),
            "CR-12.capability.revoke.v1", Some(id), false);
        handle_capability_revoke(auth, &mut cancelled_team, &mut cancelled, &mut state.step_up,
            &owner, &json!({"request_id":"cancel","idempotency_key":"cancel","expected_version":1,
                "scope":scope,"input":{"target_kind":"INVITATION","invitation_id":id,"reason":"Cancelled"},
                "security_references":{"proof_id":proof}})).unwrap();
        assert!(handle_capability_accept(auth, &mut cancelled_team, &mut cancelled, &member, &acceptance).is_err());
        let query = json!({"request_id":"history","scope":scope,"input":{}});
        assert!(handle_team_list(auth, &cancelled, &member, &query).is_err());
        let list = handle_team_list(auth, &cancelled, &owner, &query).unwrap();
        let events = &list.envelope["result"]["team_activity"];
        assert_eq!(events[0]["action"], "INVITED");
        assert_eq!(events[1]["action"], "CANCELLED");
        assert_eq!(events[1]["at"], format_utc_rfc3339(owner.now_secs));
        cancelled.invitations.get_mut(id).unwrap().revoked_at_secs = None;
        let legacy = handle_team_list(auth, &cancelled, &owner, &query).unwrap();
        assert!(legacy.envelope["result"]["team_activity"][1]["at"].is_null());
        auth.resources.get_mut("group").unwrap().version += 1;
        assert!(handle_capability_accept(auth, team, mgmt, &member, &acceptance).is_err());
        auth.resources.get_mut("group").unwrap().version = 4;
        handle_capability_accept(auth, team, mgmt, &member, &acceptance).unwrap();
        let restored: crate::mfa::MfaState = serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        for (resource, allowed) in [(None, false), (Some("other"), false), (Some("group"), true)] {
            assert_eq!(effective_subject_capabilities(&restored.authority, &restored.management_ops,
                member.subject_id, tenant, resource, NOW).contains("team.read"), allowed);
        }
        let mut state = restored;
        let grant = state.authority.grants.values().find(|g| g.subject_id == member.subject_id).unwrap().clone();
        let gid = grant.id.clone();
        let mid = state.authority.membership(tenant,member.subject_id).unwrap().id.clone();
        let mut revoke = json!({"request_id":"revoke","scope":scope,"expected_version":grant.version,
            "idempotency_key":"remove-member","input":{"target_kind":"CAPABILITY",
            "capability_grant_id":gid,"reason":"Replace role"}});
        let binding = StepUpActorBinding {
            subject_id:owner.subject_id.into(), session_id:"project-session".into(),
            audience:"dev26-browser-session".into(), scope:StepUpIntentScope::Tenant{tenant_id:tenant.into()},
            epochs:StepUpEpochBinding {identity:"1".parse().unwrap(),session:"1".parse().unwrap(),
                membership:Some("1".parse().unwrap()),binding:None},
        };
        let intent = |s:&crate::mfa::MfaState, r:&Value| ft_leaf_binding(s,binding.clone(),tenant,r,NOW);
        let initial = intent(&state,&revoke).unwrap();
        for (path,value) in [("/expected_version",json!(2)),("/scope/tenant_id",json!("foreign")),
            ("/input/target_kind",json!("INVITATION")),("/input/capability_grant_id",json!("grant"))] {
            let mut invalid = revoke.clone();
            *invalid.pointer_mut(path).unwrap() = value;
            assert!(intent(&state,&invalid).is_err());
        }
        state.authority.resources.get_mut("group").unwrap().version += 1;
        let drifted = intent(&state,&revoke).unwrap();
        state.authority.resources.get_mut("group").unwrap().version -= 1;
        let mut extra = grant.clone();
        extra.id = "independent".into();
        state.authority.grants.insert(extra.id.clone(),extra);
        assert!(intent(&state,&revoke).is_err());
        state.authority.grants.remove("independent");
        state.project_team.members.get_mut(&mid).unwrap().subject_id = "other".into();
        assert!(intent(&state,&revoke).is_err());
        state.project_team.members.get_mut(&mid).unwrap().subject_id = member.subject_id.into();
        let proof = crate::core_ops::ft_connection::tests::exercise_leaf_proof(
            &mut state.ft_projects.connection,tenant,&initial,&drifted,&revoke,NOW);
        revoke["security_references"]=json!({"proof_id":proof});
        assert_eq!(intent(&state,&revoke).unwrap(),initial);
        let root = state.authority.grants["grant"].clone();
        revoke_personal_leaf(&mut state,tenant,&gid).unwrap();
        assert!(intent(&state,&revoke).is_err());
        assert_eq!(state.authority.memberships[&mid].status,Status::Revoked);
        assert_eq!(state.authority.grants["grant"],root);
        assert_eq!(state.authority.grants[&gid].status,Status::Revoked);
        let request=json!({"request_id":"replace","idempotency_key":"new","scope":scope,"expected_version":1,
            "input":{"role_label":"MODERATOR","recipient_selector":member.subject_id,
                "capabilities":["team.read"],"resource_id":"group"}});
        let renewed = invite(&state.authority,&mut state.project_team,&mut state.management_ops,
            &owner,&request,Some(&binding.audience),|_,_,_| Ok(())).unwrap();
        assert_eq!(state.authority.memberships[&mid].status,Status::Revoked);
        assert!(!has_any_valid_grant_in_project(&state.authority,member.subject_id,tenant,NOW));
        let before = handle_team_list(&state.authority, &state.management_ops, &owner, &query).unwrap();
        let events = before.envelope["result"]["team_activity"].as_array().unwrap();
        assert!(events.iter().any(|e| e["action"] == "ACCESS_REVOKED"));
        assert!(events.iter().any(|e| e["action"] == "REINVITED"));
        assert!(events.iter().all(|e| e.get("previous_role_label").is_none()));
        let next=json!({"request_id":"join2","idempotency_key":"accept2","scope":scope,"expected_version":1,
            "input":{"invitation_id":renewed.envelope["result"]["id"]}});
        handle_capability_accept(&mut state.authority,&mut state.project_team,&mut state.management_ops,&member,&next).unwrap();
        let after = handle_team_list(&state.authority, &state.management_ops, &owner, &query).unwrap();
        let updated = after.envelope["result"]["team_activity"].as_array().unwrap();
        assert_eq!(updated.len(), events.len() + 1);
        let changes: Vec<_> = updated.iter().filter(|e| e.get("previous_role_label").is_some()).collect();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0]["action"], "ACCEPTED");
        assert_eq!(changes[0]["previous_role_label"], "MEMBER");
        assert_eq!(changes[0]["role_label"], "MODERATOR");
        assert_eq!(state.authority.memberships[&mid].role,Role::Moderator);
        assert_eq!(state.project_team.members[&mid].role,Role::Moderator);
        assert_eq!(state.authority.memberships[&mid].epoch,grant.subject_epoch+1);
        assert_eq!(state.authority.grants[&gid].status,Status::Revoked);
        assert_eq!(state.authority.grants["grant"],root);
        assert!(!effective_subject_capabilities(&state.authority,&state.management_ops,member.subject_id,tenant,None,NOW).contains("team.read"));
        assert!(effective_subject_capabilities(&state.authority,&state.management_ops,member.subject_id,tenant,Some("group"),NOW).contains("team.read"));
    }

    #[test]
    fn delegation_subset_pending_zero_authority_accept_and_revoke_flow() {
        let mut authority = AuthorityState::default();
        let mut ux_home = UxHomeState::default();
        let mut byob = ByobState::default();
        let mut project_team = ProjectTeamState::default();
        let mut step_up = StepUpState::default();
        let mut mgmt = ManagementOpsState::default();

        // Create and activate project.
        let boot = actor(SUBJECT_BOOTSTRAP_OWNER, "sess-1", "BOOTSTRAP_RESTRICTED");
        let cr = handle_project_create(
            &mut authority,
            &mut ux_home,
            &mut project_team,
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
        let (p0, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &boot,
            json!({ "kind": "GLOBAL_OWNER" }),
            "CR-01.binding.activate.v1",
            Some(&pid),
            false,
        );
        handle_binding_activate(
            &mut authority,
            &mut ux_home,
            &mut byob,
            &mut project_team,
            &mut mgmt,
            &mut step_up,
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
        let (p_bad, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            tenant_scope.clone(),
            "CR-12.capability.invite.v1",
            None,
            false,
        );
        let superset_err = handle_capability_invite(
            &authority,
            &mut project_team,
            &mut mgmt,
            &mut step_up,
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
        let (p_ok, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            tenant_scope.clone(),
            "CR-12.capability.invite.v1",
            None,
            false,
        );
        let inv = handle_capability_invite(
            &authority,
            &mut project_team,
            &mut mgmt,
            &mut step_up,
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
        assert_eq!(
            project_team.invitations.get(&inv_id).unwrap().status,
            PtInvitationStatus::Invited
        );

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

        // Invitee accepts invitation -> now holds `team.read` & synced to `project_team`!
        let acc = handle_capability_accept(
            &mut authority,
            &mut project_team,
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
        assert_eq!(
            project_team.invitations.get(&inv_id).unwrap().status,
            PtInvitationStatus::Accepted
        );
        assert!(project_team.member(&pid, SUBJECT_INVITEE).is_some());
        assert!(
            handle_team_list(
                &authority,
                &mgmt,
                &invitee,
                &json!({ "request_id": "r7", "scope": tenant_scope, "input": {} }),
            )
            .is_ok()
        );

        // Owner revokes grant -> invitee immediately gets 403 & `project_team.members` marked Removed!
        let (p_rev, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            tenant_scope.clone(),
            "CR-12.capability.revoke.v1",
            Some(&grant_id),
            false,
        );
        handle_capability_revoke(
            &mut authority,
            &mut project_team,
            &mut mgmt,
            &mut step_up,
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
        assert!(project_team.member(&pid, SUBJECT_INVITEE).is_none());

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
        let mut byob = ByobState::default();
        let mut project_team = ProjectTeamState::default();
        let mut step_up = StepUpState::default();
        let mut mgmt = ManagementOpsState::default();

        let owner = actor(SUBJECT_BOOTSTRAP_OWNER, "sess-own", "STANDARD");
        let approver = actor(SUBJECT_APPROVER, "sess-appr", "STANDARD");

        // Create two active projects P1 and P2 owned by `owner`.
        let mut make_active_project = |name: &str, idx: u64| -> (String, String) {
            let cr = handle_project_create(
                &mut authority,
                &mut ux_home,
                &mut project_team,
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
            let (p, _, _) = mint_proof(
                &mut mgmt,
                &mut step_up,
                &owner,
                json!({ "kind": "GLOBAL_OWNER" }),
                "CR-01.binding.activate.v1",
                Some(&pid),
                false,
            );
            handle_binding_activate(
                &mut authority,
                &mut ux_home,
                &mut byob,
                &mut project_team,
                &mut mgmt,
                &mut step_up,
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
        let (pv1, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            s1.clone(),
            "CR-01.resource.control.verify.v1",
            Some(&r1),
            false,
        );
        let rej = handle_resource_control_verify(
            &authority,
            &mut mgmt,
            &mut step_up,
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

        let (pv2, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            s1.clone(),
            "CR-01.resource.control.verify.v1",
            Some(&r1),
            false,
        );
        let ver1 = handle_resource_control_verify(
            &authority,
            &mut mgmt,
            &mut step_up,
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

        // Custody intake in P1: ensure zero raw token in JSON, ManagementOpsState, or ByobState!
        let (pc1, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            s1.clone(),
            "CR-01.custody.intake.v1",
            Some(&r1),
            false,
        );
        let raw_tok = "DEV26_TEST:bot-900001-primary";
        let ci1 = handle_custody_intake(
            &authority,
            &mut byob,
            &mut mgmt,
            &mut step_up,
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
        assert!(byob.custody_receipts.contains_key(&rcpt1));
        let state_dump = serde_json::to_string(&mgmt).unwrap();
        let byob_dump = serde_json::to_string(&byob).unwrap();
        assert!(!state_dump.contains(raw_tok));
        assert!(!byob_dump.contains(raw_tok));
        assert!(!ci1.envelope.to_string().contains(raw_tok));

        // Stage & activate binding in P1.
        let (ps1, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            s1.clone(),
            "CR-01.binding.stage.v1",
            None,
            false,
        );
        let st1 = handle_binding_stage(
            &authority,
            &mut byob,
            &mut mgmt,
            &mut step_up,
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
        assert_eq!(byob.bindings.get(&b1).unwrap().status, ByobBindingStatus::Staged);
        assert_eq!(byob.custody_receipts.get(&rcpt1).unwrap().binding_id.as_deref(), Some(b1.as_str()));

        let (pa1, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            s1.clone(),
            "CR-01.binding.activate.v1",
            Some(&b1),
            false,
        );
        handle_binding_activate(
            &mut authority,
            &mut ux_home,
            &mut byob,
            &mut project_team,
            &mut mgmt,
            &mut step_up,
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
        assert_eq!(byob.bindings.get(&b1).unwrap().status, ByobBindingStatus::Active);
        assert!(byob.validate_bindings().is_ok());

        // Attempting to activate the SAME bot_id in P2 MUST fail 409 (global uniqueness)!
        let (pv_p2, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            s2.clone(),
            "CR-01.resource.control.verify.v1",
            Some(&r2),
            false,
        );
        let ver2 = handle_resource_control_verify(
            &authority,
            &mut mgmt,
            &mut step_up,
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
        let (pc2, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            s2.clone(),
            "CR-01.custody.intake.v1",
            Some(&r2),
            false,
        );
        let ci2 = handle_custody_intake(
            &authority,
            &mut byob,
            &mut mgmt,
            &mut step_up,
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
        let (ps2, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            s2.clone(),
            "CR-01.binding.stage.v1",
            None,
            false,
        );
        let st2 = handle_binding_stage(
            &authority,
            &mut byob,
            &mut mgmt,
            &mut step_up,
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
        let (pa2, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            s2.clone(),
            "CR-01.binding.activate.v1",
            Some(&b2),
            false,
        );
        let dup_err = handle_binding_activate(
            &mut authority,
            &mut ux_home,
            &mut byob,
            &mut project_team,
            &mut mgmt,
            &mut step_up,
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
        let (pcr, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            s1.clone(),
            "CR-01.custody.intake.v1",
            Some(&r1),
            false,
        );
        let cir = handle_custody_intake(
            &authority,
            &mut byob,
            &mut mgmt,
            &mut step_up,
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
        let (pr, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            s1.clone(),
            "CR-01.binding.rotate.v1",
            Some(&b1),
            false,
        );
        let rot = handle_binding_rotate(
            &authority,
            &mut byob,
            &mut mgmt,
            &mut step_up,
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
        assert_eq!(byob.bindings.get(&b1).unwrap().credential_epoch, 2);

        // Dual-approved transfer from P1 -> P2!
        // Note: pass `require_approval: false` to prove server STILL enforces dual approval!
        let (pt, appr_id_opt, intent_id) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            s1.clone(),
            "CR-01.binding.transfer.v1",
            Some(&b1),
            false,
        );
        let appr_id = appr_id_opt.expect("server MUST enforce approval for transfer");
        assert_eq!(
            step_up.approvals.get(&appr_id).unwrap().state,
            StepUpApprovalStatus::Pending
        );
        // Self-approval MUST fail 403!
        assert_eq!(
            handle_assurance_approve(
                &authority,
                &mut mgmt,
                &mut step_up,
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
            &mut step_up,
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
        assert_eq!(
            step_up.approvals.get(&appr_id).unwrap().state,
            StepUpApprovalStatus::Approved
        );

        let tr = handle_binding_transfer(
            &authority,
            &ux_home,
            &mut byob,
            &mut mgmt,
            &mut step_up,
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
        assert_eq!(byob.bindings.get(&b1).unwrap().status, ByobBindingStatus::Disabled);
        assert_eq!(byob.bindings.get(&target_b).unwrap().status, ByobBindingStatus::Active);
        assert!(byob.validate_bindings().is_ok());

        // Disconnect target binding -> DISABLED, external_state=UNKNOWN.
        let (pd, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            s2.clone(),
            "CR-01.binding.disconnect.v1",
            Some(&target_b),
            false,
        );
        let disc = handle_binding_disconnect(
            &authority,
            &mut byob,
            &mut mgmt,
            &mut step_up,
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
        assert_eq!(byob.bindings.get(&target_b).unwrap().status, ByobBindingStatus::Disabled);
        assert!(byob.validate_bindings().is_ok());
    }

    #[test]
    fn b26_02_rejects_cross_command_cross_target_scope_mismatch_and_caps_ttl_to_session() {
        let mut authority = AuthorityState::default();
        let mut ux_home = UxHomeState::default();
        let mut byob = ByobState::default();
        let mut project_team = ProjectTeamState::default();
        let mut step_up = StepUpState::default();
        let mut mgmt = ManagementOpsState::default();

        let owner = actor(SUBJECT_BOOTSTRAP_OWNER, "sess-sec", "STANDARD");
        let cr = handle_project_create(
            &mut authority,
            &mut ux_home,
            &mut project_team,
            &mut mgmt,
            &owner,
            &json!({
                "request_id": "sec-cr",
                "idempotency_key": "isec-cr",
                "expected_version": 1,
                "scope": { "kind": "GLOBAL_OWNER" },
                "input": { "name": "Security Project" },
            }),
        )
        .unwrap();
        let pid = cr.envelope["result"]["id"].as_str().unwrap().to_owned();
        let rid = cr.envelope["result"]["resource_setup"]["primary_resource_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let (pfo, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            json!({ "kind": "GLOBAL_OWNER" }),
            "CR-01.binding.activate.v1",
            Some(&pid),
            false,
        );
        handle_binding_activate(
            &mut authority,
            &mut ux_home,
            &mut byob,
            &mut project_team,
            &mut mgmt,
            &mut step_up,
            &owner,
            &json!({
                "request_id": "sec-fo",
                "idempotency_key": "isec-fo",
                "expected_version": 1,
                "scope": { "kind": "GLOBAL_OWNER" },
                "input": {
                    "intent": "FIRST_OWNER",
                    "project_id": pid,
                    "bootstrap_permit_id": cr.envelope["result"]["bootstrap_permit_id"],
                    "verified_enrollment_id": cr.envelope["result"]["verified_enrollment_id"],
                },
                "security_references": { "proof_id": pfo },
            }),
        )
        .unwrap();

        let s1 = json!({ "kind": "TENANT", "tenant_id": pid });

        // 1. Handoff scope mismatch -> 403 HANDOFF_SCOPE_MISMATCH.
        record_completed_browser_handoff(
            &mut mgmt,
            "ch-scope-1".to_owned(),
            "frec-scope-1".to_owned(),
            "hoff-scope-1".to_owned(),
            owner.subject_id.to_owned(),
            owner.session_id.to_owned(),
            "intent-srv-scope".to_owned(),
            NOW + 300,
            "TENANT".to_owned(),
            Some(pid.clone()),
            None,
            Some("CR-01.resource.register.v1".to_owned()),
            None,
            owner.session_expires_at_secs,
        );
        let scope_err = handle_assurance_establish(
            &mut mgmt,
            &mut step_up,
            &owner,
            &json!({
                "request_id": "est-scope-bad",
                "idempotency_key": "iest-scope-bad",
                "expected_version": 1,
                "scope": { "kind": "TENANT", "tenant_id": "proj-other" },
                "input": {
                    "challenge_id": "ch-scope-1",
                    "factor_receipt_id": "frec-scope-1",
                    "intent_command_id": "CR-01.resource.register.v1",
                },
            }),
        )
        .expect_err("scope mismatch must reject");
        assert_eq!(scope_err.detail_code, "HANDOFF_SCOPE_MISMATCH");

        // 2. Intent command mismatch on establish -> 403 INTENT_COMMAND_MISMATCH.
        let cmd_est_err = handle_assurance_establish(
            &mut mgmt,
            &mut step_up,
            &owner,
            &json!({
                "request_id": "est-cmd-bad",
                "idempotency_key": "iest-cmd-bad",
                "expected_version": 1,
                "scope": s1,
                "input": {
                    "challenge_id": "ch-scope-1",
                    "factor_receipt_id": "frec-scope-1",
                    "intent_command_id": "CR-01.binding.disconnect.v1",
                },
            }),
        )
        .expect_err("command mismatch on establish must reject");
        assert_eq!(cmd_est_err.detail_code, "INTENT_COMMAND_MISMATCH");

        // 3. Proof minted for `CR-01.binding.stage.v1` MUST be rejected on `CR-01.resource.register.v1`.
        let (p_stage, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            s1.clone(),
            "CR-01.binding.stage.v1",
            None,
            false,
        );
        let cross_cmd_err = handle_resource_register(
            &mut authority,
            &mut mgmt,
            &mut step_up,
            &owner,
            &json!({
                "request_id": "reg-cross-cmd",
                "idempotency_key": "ireg-cross-cmd",
                "expected_version": 1,
                "scope": s1,
                "input": {
                    "community_id": "comm-sec",
                    "name": "Wrong Proof Group",
                    "resource_type": "GROUP",
                },
                "security_references": { "proof_id": p_stage },
            }),
        )
        .expect_err("cross-command proof must fail");
        assert_eq!(cross_cmd_err.detail_code, "STEP_UP_PROOF_COMMAND_MISMATCH");

        // 4. Proof minted for wrong target_id MUST be rejected on `CR-01.resource.update.v1`.
        let (p_wrong_target, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &owner,
            s1.clone(),
            "CR-01.resource.update.v1",
            Some("res-other-target"),
            false,
        );
        let cross_tgt_err = handle_resource_update(
            &authority,
            &mut mgmt,
            &mut step_up,
            &owner,
            &json!({
                "request_id": "upd-wrong-tgt",
                "idempotency_key": "iupd-wrong-tgt",
                "expected_version": 1,
                "scope": s1,
                "input": {
                    "intent": "CONFIGURE",
                    "resource_id": rid,
                    "name": "Hijacked Name",
                },
                "security_references": { "proof_id": p_wrong_target },
            }),
        )
        .expect_err("cross-target proof must fail");
        assert_eq!(cross_tgt_err.detail_code, "STEP_UP_PROOF_TARGET_MISMATCH");

        // 5. Session-expiry TTL cap: proof expires_at_secs <= session_expires_at_secs.
        let short_session_actor = ActorContext {
            subject_id: SUBJECT_BOOTSTRAP_OWNER,
            session_id: "sess-short",
            purpose: "STANDARD",
            now_secs: NOW,
            session_expires_at_secs: NOW + 45,
            correlation_id: "corr-short",
        };
        let (p_short, _, _) = mint_proof(
            &mut mgmt,
            &mut step_up,
            &short_session_actor,
            s1,
            "CR-01.binding.stage.v1",
            None,
            false,
        );
        assert_eq!(
            mgmt.proofs.get(&p_short).unwrap().expires_at_secs,
            NOW + 45
        );
    }
}

// Live wizard stages are called by the existing authenticated browser dispatcher.
// Prepare and finish run in separate ordinary UOWs; observe accepts committed work
// only. No raw credential is persisted in MfaState or returned in an envelope.
pub(crate) mod byob_lifecycle;
pub(crate) mod byob_transfer;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod owner_transfer;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
mod byob_status;

struct LiveWizardPin {
    recheck: Option<BotBindingRecord>,
    rotation: Option<BotBindingRecord>,
    command: &'static str,
    request_id: String,
    key: String,
    digest: String,
    tenant: String,
    resource: String,
    resource_version: u64,
    byob_version: u64,
    authority_version: u64,
    subject: String,
    session: String,
    expires_at: i64,
}
enum LiveWizardWork {
    Intake(crate::byob::custody::PendingLiveIntake),
    Control(crate::byob::service::PendingLiveControl),
}
pub(crate) struct PendingLiveWizard {
    pin: LiveWizardPin,
    work: LiveWizardWork,
}
enum CommittedWizardWork {
    Intake(crate::byob::custody::CommittedLiveIntake),
    Control(crate::byob::service::CommittedLiveControl),
}
pub(crate) struct CommittedLiveWizard {
    pin: LiveWizardPin,
    work: CommittedWizardWork,
}
enum ObservedWizardWork {
    Intake(crate::byob::custody::LiveIntakeObservation),
    Control(crate::byob::service::LiveControlResult),
}
pub(crate) struct ObservedLiveWizard {
    pin: LiveWizardPin,
    work: ObservedWizardWork,
}
fn live_error<T, E>(v: Result<T, E>) -> Result<T, ManagementError> {
    v.map_err(|_| ManagementError::forbidden("LIVE_BYOB_DENIED"))
}

/// S1 MUST mint the MFA mutation receipt BEFORE this call, pass its actual ID
/// here, and persist write_op with that SAME ID before releasing external work.
/// An audit correlation ID is not a substitute for the mutation receipt.
pub(crate) fn prepare_live_wizard(
    state: &mut crate::mfa::MfaState,
    actor: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork,
    clock: &crate::identity::store::DbUtc,
    custody: &crate::byob::custody::PrivateCustody,
    provider: &crate::byob::resources::LiveResourceProvider,
    command: &str,
    request: &Value,
    mutation_receipt: &str,
) -> Result<PendingLiveWizard, ManagementError> {
    prepare_live_wizard_inner(state,actor,uow,clock,custody,provider,command,request,mutation_receipt,None)
}
/// S1 resolves uow.current_telegram_provider_subject(actor,clock).await BEFORE
/// this call in the same actual locked UOW. No caller UID or subject spelling.
pub(crate) fn prepare_live_wizard_current_provider(
    state:&mut crate::mfa::MfaState,actor:&crate::mfa::shared::VerifiedActor,
    uow:&crate::identity::store::IdentityUnitOfWork,clock:&crate::identity::store::DbUtc,
    custody:&crate::byob::custody::PrivateCustody,provider:&crate::byob::resources::LiveResourceProvider,
    command:&str,request:&Value,mutation_receipt:&str,
    subject:&crate::identity::store::CurrentTelegramProviderSubject,
)->Result<PendingLiveWizard,ManagementError>{prepare_live_wizard_inner(state,actor,uow,clock,custody,provider,command,request,mutation_receipt,Some(subject))}
fn prepare_live_wizard_inner(
    state:&mut crate::mfa::MfaState,actor:&crate::mfa::shared::VerifiedActor,
    uow:&crate::identity::store::IdentityUnitOfWork,clock:&crate::identity::store::DbUtc,
    custody:&crate::byob::custody::PrivateCustody,provider:&crate::byob::resources::LiveResourceProvider,
    command:&str,request:&Value,mutation_receipt:&str,
    subject:Option<&crate::identity::store::CurrentTelegramProviderSubject>,
)->Result<PendingLiveWizard,ManagementError>{
    if actor.purpose() != crate::identity::session::SessionPurpose::Standard
        || !actor.matches_uow(uow)
        || !uow.matches_binding(clock.binding())
    {
        return Err(ManagementError::forbidden("CURRENT_STANDARD_ACTOR_REQUIRED"));
    }
    live_error(actor.ensure_current(clock.value()))?;
    let mut recheck = None;
    let (cmd, rid, key, tenant, resource, version, _refs, digest, work) = match command {
        "CR-01.custody.intake.v1" => {
            let mut req = byob_lifecycle::intake(state, request)?;
            let token_hash = sha256_domain_hex(CUSTODY_MAC_DOMAIN, req.input.token.as_bytes());
            let bytes = std::mem::take(&mut req.input.token).into_bytes();

            let (tenant, _, _) = req.scope.require_tenant_scope()?;
            live_error(crate::byob::binding::authorize_owner(
                &state.authority,
                actor,
                uow,
                &tenant,
                clock.value(),
            ))?;
            let digest = sha256_domain_hex(
                IDEM_PAYLOAD_DOMAIN,
                format!(
                    "live-intake:{tenant}:{}:{}:{token_hash}",
                    req.input.resource_id, req.input.purpose
                )
                .as_bytes(),
            );
            let (pending, digest) = if let Some(id) = request["input"]["recheck_binding_id"].as_str() {
                if subject.is_none() || !request.pointer("/security_references/proof_id")
                    .and_then(Value::as_str).is_some_and(|p| p.starts_with("ftc-")) {
                    return Err(ManagementError::forbidden("FT_CONNECTION_DENIED"));
                }
                let row = byob_lifecycle::staged(state, &tenant, id, &req.input.resource_id)?;
                let b = &state.byob.bindings[id];
                if b.staged_by != actor.subject_id() || b.audience != actor.audience()
                    || state.authority.projects.get(&tenant).is_none_or(|x| x.ownership_epoch != b.ownership_epoch) {
                    return Err(ManagementError::forbidden("FT_CONNECTION_DENIED"));
                }
                let pending = live_error(custody.prepare_staged_recheck(b, actor, uow, clock))?;
                let digest = sha256_domain_hex(IDEM_PAYLOAD_DOMAIN,
                    format!("staged-recheck:{tenant}:{}:{id}:{}:{}", req.input.resource_id, b.version, b.custody_receipt_id).as_bytes());
                recheck = Some(row.clone());
                (pending, digest)
            } else {
                let token = live_error(crate::byob::custody::LiveToken::parse(bytes))?;
                (live_error(custody.prepare_live_intake(token, actor, uow, &tenant, clock))?, digest)
            };
            (
                "CR-01.custody.intake.v1",
                req.request_id,
                req.idempotency_key,
                tenant,
                req.input.resource_id,
                req.expected_version,
                req.security_references,
                digest,
                LiveWizardWork::Intake(pending),
            )
        }
        "CR-01.resource.control.verify.v1" => {
            let req: ResourceControlVerifyRequest = serde_json::from_value(request.clone())
                .map_err(|_| ManagementError::invalid_request("INVALID_RESOURCE_VERIFY_REQUEST"))?;
            let (tenant, _, _) = req.scope.require_tenant_scope()?;
            live_error(crate::byob::binding::authorize_owner(
                &state.authority,
                actor,
                uow,
                &tenant,
                clock.value(),
            ))?;
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            let secondary = if subject.is_some() && request.pointer("/security_references/proof_id")
                .and_then(Value::as_str).is_some_and(|id| id.starts_with("ftc-")) {
                ft_secondary_binding(state, &tenant, &req.input.resource_id, &req.input.provider_chat_id)
                    .map(|b| b.id.as_str())
            } else { None };
            #[cfg(not(all(feature = "ft-provisioning", target_os = "linux")))]
            let secondary: Option<&str> = None;
            let binding = state
                .byob
                .bindings
                .values()
                .find(|b| {
                    b.project_id == tenant
                        && (b.primary_resource_id == req.input.resource_id
                            || secondary == Some(b.id.as_str()))
                        && matches!(
                            b.status,
                            ByobBindingStatus::Staged | ByobBindingStatus::Active
                        )
                })
                .ok_or(ManagementError::invalid_state("LIVE_BINDING_REQUIRED"))?;
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            if binding.status == ByobBindingStatus::Active && binding.primary_resource_id == req.input.resource_id
                && super::ft_projects::is_personal_project(state, &tenant)
                && (subject.is_none() || !request.pointer("/security_references/proof_id")
                    .and_then(Value::as_str).is_some_and(|id| id.starts_with("ftc-")))
            {
                return Err(ManagementError::forbidden("FT_CONNECTION_DENIED"));
            }
            let credential = if binding.status == ByobBindingStatus::Active {
                let expected = crate::byob::rotation::ActiveCredentialExpectation {
                    binding_id: binding.id.clone(),
                    custody_receipt_id: binding.custody_receipt_id.clone(),
                    binding_epoch: binding.epoch,
                    credential_epoch: binding.credential_epoch,
                };
                live_error(crate::byob::rotation::prepare_live_credential(
                    custody,
                    &state.byob,
                    &state.authority,
                    actor,
                    uow,
                    &expected,
                    clock,
                ))?
            } else {
                live_error(custody.prepare_live_candidate(binding, actor, uow, clock))?
            };
            let chat = req
                .input
                .provider_chat_id
                .parse::<i64>()
                .ok()
                .filter(|v| *v < 0)
                .ok_or(ManagementError::invalid_request("INVALID_PROVIDER_CHAT_ID"))?;
            let pending=if let Some(subject)=subject {
                live_error(crate::byob::service::prepare_live_control_current(state,actor,uow,clock,provider,&binding.id,&req.input.resource_id,chat,credential,subject))?
            }else{live_error(crate::byob::service::prepare_live_control(state,actor,uow,clock,provider,&binding.id,&req.input.resource_id,chat,credential))?};
            let digest = sha256_domain_hex(
                IDEM_PAYLOAD_DOMAIN,
                format!(
                    "live-control:{tenant}:{}:{chat}:{}",
                    req.input.resource_id, req.expected_version
                )
                .as_bytes(),
            );
            (
                "CR-01.resource.control.verify.v1",
                req.request_id,
                req.idempotency_key,
                tenant,
                req.input.resource_id,
                req.expected_version,
                req.security_references,
                digest,
                LiveWizardWork::Control(pending),
            )
        }
        _ => {
            return Err(ManagementError::invalid_request(
                "UNSUPPORTED_LIVE_WIZARD_COMMAND",
            ));
        }
    };
    if !is_valid_opaque_id(&rid) || !is_valid_opaque_id(&key) || !is_valid_opaque_id(&resource) {
        return Err(ManagementError::invalid_request(
            "INVALID_LIVE_WIZARD_FIELDS",
        ));
    }
    let record = state
        .management_ops
        .resources
        .get(&resource)
        .ok_or(ManagementError::not_found("RESOURCE_NOT_FOUND"))?;
    if record.tenant_id != tenant || record.version != version {
        return Err(ManagementError::version_conflict(
            "RESOURCE_VERSION_CONFLICT",
        ));
    }
    if check_idempotency(
        &state.management_ops,
        cmd,
        actor.subject_id(),
        &key,
        &digest,
    )?
    .is_some()
    {
        return Err(ManagementError::idempotency_conflict(
            "LIVE_REQUEST_ALREADY_COMPLETED",
        ));
    }
    let _native = consume_native_management_assurance(state, actor, uow, clock, cmd, request, mutation_receipt)?;
    Ok(PendingLiveWizard {
        pin: LiveWizardPin {
            recheck,
            rotation: if cmd == "CR-01.custody.intake.v1" && request["input"]["purpose"] == "ROTATE" {
                Some(state.management_ops.bindings.get(request["input"]["binding_id"].as_str()
                    .ok_or(ManagementError::invalid_request("BINDING_ID_REQUIRED"))?)
                    .ok_or(ManagementError::not_found("BINDING_NOT_FOUND"))?.clone())
            } else { None },
            command: cmd,
            request_id: rid,
            key,
            digest,
            tenant,
            resource,
            resource_version: version,
            byob_version: state.byob.version,
            authority_version: state.authority.version,
            subject: actor.subject_id().into(),
            session: actor.session_id().into(),
            expires_at: (clock.value().timestamp() + 300).min(actor.not_after().timestamp()),
        },
        work,
    })
}
impl PendingLiveWizard {
    pub(crate) fn release(
        self,
        commit: &crate::postgres::unit_of_work::CommitReceipt,
    ) -> Result<CommittedLiveWizard, ManagementError> {
        let work = match self.work {
            LiveWizardWork::Intake(w) => {
                CommittedWizardWork::Intake(live_error(w.release(commit))?)
            }
            LiveWizardWork::Control(w) => {
                CommittedWizardWork::Control(live_error(w.release(commit))?)
            }
        };
        Ok(CommittedLiveWizard {
            pin: self.pin,
            work,
        })
    }
}
impl CommittedLiveWizard {
    pub(crate) fn observe(
        self,
        client: &crate::core_ops::telegram_bot_api::TelegramBotApiClient,
        provider: &crate::byob::resources::LiveResourceProvider,
    ) -> Result<ObservedLiveWizard, ManagementError> {
        let work = match self.work {
            CommittedWizardWork::Intake(w) => {
                ObservedWizardWork::Intake(live_error(w.observe(client))?)
            }
            CommittedWizardWork::Control(w) => {
                ObservedWizardWork::Control(live_error(w.observe(provider))?)
            }
        };
        Ok(ObservedLiveWizard {
            pin: self.pin,
            work,
        })
    }
}
pub(crate) fn complete_live_wizard(
    state: &mut crate::mfa::MfaState,
    actor: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork,
    clock: &crate::identity::store::DbUtc,
    custody: &crate::byob::custody::PrivateCustody,
    provider: &crate::byob::resources::LiveResourceProvider,
    observed: ObservedLiveWizard,
    correlation: &str,
) -> Result<ManagementOutcome, ManagementError> {
    let p = observed.pin;
    live_error(crate::byob::binding::authorize_owner(
        &state.authority,
        actor,
        uow,
        &p.tenant,
        clock.value(),
    ))?;
    if actor.subject_id() != p.subject
        || actor.session_id() != p.session
        || !uow.matches_binding(clock.binding())
        || clock.value().timestamp() >= p.expires_at
        || state.byob.version != p.byob_version
        || state.authority.version != p.authority_version
        || state
            .management_ops
            .resources
            .get(&p.resource)
            .is_none_or(|r| r.version != p.resource_version || r.tenant_id != p.tenant)
    {
        return Err(ManagementError::version_conflict(
            "LIVE_WIZARD_CURRENT_PINS_CHANGED",
        ));
    }
    let result = match observed.work {
        ObservedWizardWork::Intake(observation) => {
            if let Some(b) = &p.recheck {
                if byob_lifecycle::staged(state, &p.tenant, &b.binding_id, &p.resource)? != b
                    || !observation.matches_bot(&b.bot_id) {
                    return Err(ManagementError::invalid_state("STAGED_BINDING_CHANGED"));
                }
            }
            if let Some(b) = &p.rotation {
                if state.management_ops.bindings.get(&b.binding_id) != Some(b)
                    || !observation.matches_bot(&b.bot_id) {
                    return Err(ManagementError::invalid_state("ROTATE_BOT_OR_BINDING_CHANGED"));
                }
            }
            let seal = live_error(custody.store_live_observation(
                observation,
                actor,
                uow,
                &p.tenant,
                clock,
            ))?;
            let view = seal.view().clone();
            let id = view.receipt_id.clone();
            state.byob.custody_receipts.insert(
                id.clone(),
                ByobCustodyReceiptRecord {
                    view: view.clone(),
                    version: 1,
                    binding_id: None,
                },
            );
            state.byob.version += 1;
            state.management_ops.custody_receipts.insert(
                id.clone(),
                CustodyReceiptRecord {
                    custody_receipt_id: id.clone(),
                    intake_request_id: p.request_id.clone(),
                    tenant_id: p.tenant.clone(),
                    resource_id: p.resource.clone(),
                    binding_id: p.rotation.as_ref().map(|b| b.binding_id.clone()).unwrap_or_default(),
                    intent_id: p.request_id.clone(),
                    control_evidence_id: String::new(),
                    purpose: if p.rotation.is_some() { "ROTATE" } else { "STAGE" }.into(),
                    bot_id: view.bot_id.clone(),
                    bot_identity: "TELEGRAM_GET_ME".into(),
                    token_fingerprint_sha256: String::new(),
                    sealed_file_name: String::new(),
                    credential_version: p.rotation.as_ref().map_or(1, |b| b.credential_epoch),
                    receipt_version: 1,
                    intake_version: 1,
                    receipt_state: "STORED".into(),
                    state: "VERIFIED".into(),
                    readiness: "READY".into(),
                    receipt_usable: true,
                    created_at_secs: view.issued_at,
                    expires_at_secs: view.expires_at,
                },
            );
            let version = if let Some(b) = &p.recheck {
                byob_lifecycle::replace_staged_receipt(state, b, &id, clock.value().timestamp())?;
                2
            } else { 1 };
            json!({"custody_receipt_id":id,"bot_id":view.bot_id,"receipt_version":version,"state":"STORED","receipt_usable":true,"expires_at":format_utc_rfc3339(view.expires_at)})
        }
        ObservedWizardWork::Control(observation) => apply_control(
            state, actor, uow, clock, provider, observation, p.tenant.clone(), p.resource.clone(), p.resource_version,
        )?,
    };
    sync_native_resource_projection(state, &p.tenant, &p.resource)?;
    store_idempotency(
        &mut state.management_ops,
        p.command,
        actor.subject_id(),
        &p.key,
        p.digest,
        result.clone(),
    );
    Ok(ManagementOutcome {
        envelope: wrap_ok(&p.request_id, result, correlation),
        mutated: true,
        upgrade_bootstrap_session: false,
    })
}

fn apply_control(
    state: &mut crate::mfa::MfaState,
    actor: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork,
    clock: &crate::identity::store::DbUtc,
    provider: &crate::byob::resources::LiveResourceProvider,
    observation: crate::byob::service::LiveControlResult,
    tenant: String, resource: String, resource_version: u64,
) -> Result<Value, ManagementError> {
            let target = observation.target().clone();
            let id = live_error(crate::byob::service::record_live_control(
                state,
                actor,
                uow,
                clock,
                provider,
                observation,
            ))?;
            let verified = live_error(crate::byob::resources::load_control(
                &state.byob,
                &state.authority,
                actor,
                uow,
                &id,
                1,
                &target,
                &provider.verifying_key(),
                clock.value(),
            ))?;
            let rights = verified.rights().clone();
            let chat = verified.provider_chat_id().to_owned();
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            let classification = if std::env::var("GENEZIS_FT_PROFILE").as_deref() == Ok("operator-v1")
                && tenant.starts_with("ft-project-")
            {
                let row = state.management_ops.resources.get(&resource)
                    .ok_or(ManagementError::not_found("RESOURCE_NOT_FOUND"))?;
                let pair = match live_error(verified.resource_type(row.role != "SECONDARY"))? {
                    "group" => ("GROUP", "TELEGRAM_GROUP"),
                    "supergroup" => ("GROUP", "TELEGRAM_SUPERGROUP"),
                    "channel" => ("CHANNEL", "TELEGRAM_CHANNEL"),
                    _ => return Err(ManagementError::forbidden("FT_CONNECTION_DENIED")),
                };
                if row.kind != "UNVERIFIED_TELEGRAM" && row.kind != pair.1 {
                    return Err(ManagementError::forbidden("FT_CONNECTION_DENIED"));
                }
                Some(pair)
            } else {
                None
            };
            #[cfg(not(all(feature = "ft-provisioning", target_os = "linux")))]
            let control_state = "VERIFIED";
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            let mut control_state = "VERIFIED";
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            if classification.is_some() {
                let b = &state.byob.bindings[&target.binding_id];
                if b.status == ByobBindingStatus::Active && b.primary_resource_id == resource {
                    ft_active_primary(state, &state.management_ops.resources[&resource], b, &chat)?;
                    let old = &state.byob.resources.records[&resource];
                    if !rights.can_invite_users || !verified.same_controller(old) {
                        return Err(ManagementError::forbidden("FT_CONNECTION_DENIED"));
                    }
                    control_state = "ACTIVE";
                }
            }
            // Registration uses the existing domain guard, only on ACTIVE bindings.
            if state.byob.bindings[&target.binding_id].status == ByobBindingStatus::Active {
                if target.resource_version == 0 {
                    live_error(crate::byob::resources::register_resource(
                        &mut state.byob,
                        &state.authority,
                        actor,
                        uow,
                        verified,
                        clock.value(),
                    ))?;
                } else {
                    live_error(crate::byob::resources::refresh_live_resource(
                        &mut state.byob,
                        &state.authority,
                        actor,
                        uow,
                        verified,
                        clock.value(),
                    ))?;
                }
            }
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            if std::env::var("GENEZIS_FT_PROFILE").as_deref() == Ok("operator-v1")
                && tenant.starts_with("ft-project-")
            {
                if target.project_id != tenant || target.resource_id != resource {
                    return Err(ManagementError::forbidden("FT_CONNECTION_DENIED"));
                }
                if control_state == "ACTIVE" {
                    live_error(crate::byob::resources::observed_group_type(
                        &state.byob, &state.byob.resources.records[&resource], &id,
                        provider, actor, uow, clock.value(),
                    ))?;
                }
                if state.management_ops.resources[&resource].role == "SECONDARY" {
                    let record = state.byob.resources.records.get(&resource)
                        .ok_or(ManagementError::not_found("RESOURCE_NOT_FOUND"))?;
                    if record.target != target || record.version.checked_add(
                        state.management_ops.group_config_edits.get(&resource).copied().unwrap_or(0)
                    ) != Some(resource_version) {
                        return Err(ManagementError::version_conflict("RESOURCE_VERSION_CONFLICT"));
                    }
                    live_error(crate::byob::resources::observed_resource_type(
                        &state.byob, record, &id, provider, actor, uow, clock.value(),
                    ))?;
                } else {
                    let binding = state.management_ops.bindings.get_mut(&target.binding_id)
                        .ok_or(ManagementError::not_found("BINDING_NOT_FOUND"))?;
                    if binding.project_id != tenant || binding.primary_resource_id != resource
                        || binding.bot_id != target.bot_id
                    {
                        return Err(ManagementError::forbidden("FT_CONNECTION_DENIED"));
                    }
                    // Only project the signed observation. No grant or guard assignment.
                    binding.rights = [
                        ("is_administrator", rights.is_administrator),
                        ("can_invite_users", rights.can_invite_users),
                        ("can_restrict_members", rights.can_restrict_members),
                        ("can_delete_messages", rights.can_delete_messages),
                        ("can_post_messages", rights.can_post_messages),
                    ].into_iter().filter(|(_, present)| *present).map(|(name, _)| name.to_owned()).collect();
                    binding.checked_at = Some(format_utc_rfc3339(clock.value().timestamp()));
                }
            }
            let record = state
                .management_ops
                .resources
                .get_mut(&resource)
                .ok_or(ManagementError::not_found("RESOURCE_NOT_FOUND"))?;
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            if let Some((category, kind)) = classification {
                record.resource_type = category.into();
                record.kind = kind.into();
            }
            record.provider_chat_id = Some(chat);
            record.state = control_state.into();
            record.reason_code = Some("LIVE_TELEGRAM_ADMIN_OBSERVED".into());
            record.is_administrator = Some(rights.is_administrator);
            record.can_invite_users = Some(rights.can_invite_users);
            record.evidence_id = Some(id.clone());
            record.observed_at = Some(format_utc_rfc3339(clock.value().timestamp()));
            record.guard_capability = if record.resource_type == "GROUP" && rights.can_invite_users {
                "CAPABLE"
            } else {
                "UNAVAILABLE"
            }
            .into();
            if control_state != "ACTIVE" { record.guard_assignment = "UNASSIGNED".into(); }
            record.version += 1;
            record.updated_at_secs = clock.value().timestamp();
            Ok(json!({"resource_id":resource,"evidence_id":id,"state":control_state,"bot_rights":rights,"observed_at":record.observed_at,"version":record.version,"guard_assignment":record.guard_assignment}))
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn renew_primary(
    state: &mut crate::mfa::MfaState,
    actor: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork,
    clock: &crate::identity::store::DbUtc,
    provider: &crate::byob::resources::LiveResourceProvider,
    observation: crate::byob::service::LiveControlResult,
) -> Result<(), ManagementError> {
    let target = observation.target().clone();
    let id = &target.resource_id;
    let tenant = &target.project_id;
    let denied = || ManagementError::forbidden("FT_CONNECTION_DENIED");
    let row = state.management_ops.resources.get(id).ok_or_else(denied)?;
    let binding = state.byob.bindings.get(&target.binding_id).ok_or_else(denied)?;
    ft_active_primary(state, row, binding, row.provider_chat_id.as_deref().ok_or_else(denied)?)?;
    let version = row.version;
    version.checked_add(1).ok_or_else(denied)?;
    apply_control(state, actor, uow, clock, provider, observation, tenant.clone(), id.clone(), version)?;
    if state.management_ops.resources[id].state != "ACTIVE" {
        return Err(denied());
    }
    sync_native_resource_projection(state, tenant, id)
}

/// Activation uses the existing wizard proof/dual-approval and binding writer,
/// then registers the actual signed live control under that same mutation/UOW.
/// mutation_receipt must be the actual write_op receipt ID minted BEFORE calling;
/// S1 persists state/audit/receipt in that UOW with this exact ID or rolls back.
pub(crate) fn handle_live_binding_activate(
    state: &mut crate::mfa::MfaState,
    actor: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork,
    clock: &crate::identity::store::DbUtc,
    provider: &crate::byob::resources::LiveResourceProvider,
    request: &Value,
    mutation_receipt: &str,
) -> Result<ManagementOutcome, ManagementError> {
    let req: BindingActivateRequest = serde_json::from_value(request.clone())
        .map_err(|_| ManagementError::invalid_request("INVALID_BINDING_ACTIVATE_REQUEST"))?;
    if req.input.intent != "BINDING"
        || actor.purpose() != crate::identity::session::SessionPurpose::Standard
        || !actor.matches_uow(uow)
        || !uow.matches_binding(clock.binding())
    {
        return Err(ManagementError::forbidden("LIVE_BINDING_ACTOR_REQUIRED"));
    }
    live_error(actor.ensure_current(clock.value()))?;
    let binding_id = req
        .input
        .binding_id
        .as_deref()
        .ok_or(ManagementError::invalid_request("BINDING_ID_REQUIRED"))?;
    let evidence = req
        .input
        .verification_id
        .as_deref()
        .ok_or(ManagementError::invalid_request("VERIFICATION_ID_REQUIRED"))?;
    if byob_transfer::pending(state,binding_id).is_some() {
        return Err(ManagementError::forbidden("NATIVE_BYOB_ACCEPTANCE_REQUIRED"));
    }
    let target = live_error(crate::byob::resources::evidence_target(
        &state.byob,
        evidence,
        1,
    ))?;
    if target.binding_id != binding_id || target.binding_version != req.expected_version {
        return Err(ManagementError::version_conflict(
            "LIVE_ACTIVATION_PIN_MISMATCH",
        ));
    }
    let verified = live_error(crate::byob::resources::load_control(
        &state.byob,
        &state.authority,
        actor,
        uow,
        evidence,
        1,
        &target,
        &provider.verifying_key(),
        clock.value(),
    ))?;
    let context = ActorContext {
        subject_id: actor.subject_id(),
        session_id: actor.session_id(),
        purpose: "STANDARD",
        now_secs: clock.value().timestamp(),
        session_expires_at_secs: actor.not_after().timestamp(),
        correlation_id: mutation_receipt,
    };
    let native = consume_native_management_assurance(state, actor, uow, clock, "CR-01.binding.activate.v1", request, mutation_receipt)?;
    let outcome = handle_activate_bot_binding_inner(
        &mut state.authority,
        &mut state.byob,
        &mut state.management_ops,
        &mut state.step_up,
        &context,
        &req,
        Some(&native),
    )?;
    let verified = live_error(crate::byob::resources::after_live_activation(
        verified,
        &state.byob,
        &state.authority,
        actor,
        uow,
        clock.value(),
    ))?;
    live_error(crate::byob::resources::register_resource(
        &mut state.byob,
        &state.authority,
        actor,
        uow,
        verified,
        clock.value(),
    ))?;
    if let Some(binding) = state.management_ops.bindings.get_mut(binding_id) {
        binding.guard_assigned = false;
        binding.external_state = "OBSERVED_ONLY".into()
    }
    sync_native_resource_projection(state, &target.project_id, &target.resource_id)?;
    Ok(outcome)
}

/// Private factor input; never Serialize/Debug/Clone or ordinary domain state.
#[derive(Deserialize)]
#[serde(transparent)]
pub(crate) struct FirstOwnerCredential(String);
impl FirstOwnerCredential {
    pub(super) fn as_credential(&self) -> &str { &self.0 }
}
impl Drop for FirstOwnerCredential {
    fn drop(&mut self) {
        zeroize_string(&mut self.0);
    }
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum NativeFirstOwnerCommand {
    Create {
        name: String,
    },
    ReviewFirst {
        credential: FirstOwnerCredential,
    },
    BeginFirst {
        admission_id: String,
    },
    CompleteFactor {
        enrollment_id: String,
        challenge_response: FirstOwnerCredential,
        credential: FirstOwnerCredential,
    },
    Confirm {
        project_id: String,
        enrollment_id: String,
    },
    Prove {
        project_id: String,
        enrollment_id: String,
        challenge_id: String,
        factor_id: String,
        credential: FirstOwnerCredential,
    },
    Approve {
        project_id: String,
        enrollment_id: String,
        approval_id: String,
        credential: FirstOwnerCredential,
    },
    Activate {
        project_id: String,
        enrollment_id: String,
        proof_id: String,
        approval_id: String,
    },
}
/// S1 implements this using its CLOSED typed deployment registry/issuer/reviewer
/// and nomination inputs, never HTTP role flags. Every command rechecks trust.
/// The trusted factor ID is selected by the current registry, not the request.
/// The final method must run native plan/apply and mint the existing sealed
/// ProjectSessionAdmission; no management record can substitute for it.
pub(crate) trait NativeFirstOwnerTrust {
    fn ensure_current(
        &self,
        owner: &crate::mfa::shared::VerifiedActor,
        reviewer: &crate::mfa::shared::VerifiedActor,
        uow: &crate::identity::store::IdentityUnitOfWork,
        clock: &crate::identity::store::DbUtc,
    ) -> crate::mfa::shared::MfaResult<()>;
    fn nomination(&self) -> &crate::identity::audience::BoundBootstrapSubject;
    fn reviewer_factor_id(&self) -> &str;
    fn owner_session(&self)->&crate::identity::store::LockedSessionRows;
    fn activate(
        &self,
        locked: &mut crate::mfa::store::LockedMfa,
        owner: &crate::mfa::shared::VerifiedActor,
        reviewer: &crate::mfa::shared::VerifiedActor,
        uow: &mut crate::identity::store::IdentityUnitOfWork,
        clock: &crate::identity::store::DbUtc,
        project: &str,
        enrollment: &str,
        proof: &str,
        approval: &str,
        receipt: &str,
    ) -> crate::mfa::shared::MfaResult<crate::project_team::shared::ProjectSessionAdmission>;
}
pub(crate) struct NativeFirstOwnerOutcome {
    pub(crate) detail: Value,
    pub(crate) admission: Option<crate::project_team::shared::ProjectSessionAdmission>,
}
fn native_factor_actor(
    actor: &crate::mfa::shared::VerifiedActor,
) -> crate::mfa::shared::MfaResult<crate::mfa::factors::ActorBinding> {
    use crate::{
        identity::session::SessionPurpose,
        mfa::{
            factors::{ActorBinding, EnrollmentPurpose},
            shared::MfaError,
        },
    };
    let epoch = crate::identity::principal::positive_to_pg_i64(&actor.epochs().identity)
        .map_err(|_| MfaError::Denied)?;
    let epoch = u64::try_from(epoch).map_err(|_| MfaError::Denied)?;
    let purpose = match actor.purpose() {
        SessionPurpose::BootstrapRestricted => EnrollmentPurpose::BootstrapRestricted,
        SessionPurpose::Standard => EnrollmentPurpose::Standard,
    };
    ActorBinding::new(
        actor.subject_id(),
        actor.session_id(),
        actor.audience(),
        epoch,
        purpose,
    )
    .map_err(|_| MfaError::Denied)
}
fn native_first_owner_intent(state:&crate::mfa::MfaState,owner:&crate::mfa::shared::VerifiedActor,source:&crate::identity::audience::BoundBootstrapSubject,project:&str,enrollment:&str,clock:&crate::identity::store::DbUtc)->crate::mfa::shared::MfaResult<crate::mfa::step_up::IntentBinding>{
    crate::project_team::project::activation_intent(&state.project_team,owner,source,&state.factors,project,enrollment,clock.value()).map_err(|_|crate::mfa::shared::MfaError::Denied)
}
/// One genuine FIRST_OWNER release command path. The browser owner supplies two
/// independently current actors and S1's sealed trust context in THIS locked UOW.
/// It persists outcome/state/audit together; on Activate it consumes admission
/// through the native Tenant transition and releases cookies only after commit.
/// CI may start with a declared preinstalled reviewer credential, but all below
/// factor verification/proof/approval calls execute normally. No reviewer enroll.
pub(crate) fn apply_native_first_owner(
    locked: &mut crate::mfa::store::LockedMfa,
    owner: &crate::mfa::shared::VerifiedActor,
    reviewer: &crate::mfa::shared::VerifiedActor,
    executing: &crate::mfa::shared::VerifiedActor,
    uow: &mut crate::identity::store::IdentityUnitOfWork,
    clock: &crate::identity::store::DbUtc,
    trust: &dyn NativeFirstOwnerTrust,
    command: NativeFirstOwnerCommand,
    mutation_receipt: &str,
) -> crate::mfa::shared::MfaResult<NativeFirstOwnerOutcome> {
    use crate::mfa::{
        shared::{MfaError, MfaResult},
        step_up::{ActorBinding, ApprovalStatus},
    };
    fn checked<T, E>(v: Result<T, E>) -> MfaResult<T> {
        v.map_err(|_| MfaError::Denied)
    }
    if !locked.matches_uow(uow)
        || !uow.matches_binding(clock.binding())
        || !owner.matches_uow(uow)
        || !reviewer.matches_uow(uow)
        || !executing.matches_uow(uow)
        || owner.subject_id() == reviewer.subject_id()
        || owner.audience() != reviewer.audience()
    {
        return Err(MfaError::Denied);
    }
    let now = clock.value();
    owner.ensure_current(now)?;
    reviewer.ensure_current(now)?;
    executing.ensure_current(now)?;
    trust.ensure_current(owner, reviewer, uow, clock)?;
    let source = trust.nomination();
    checked(source.ensure_current(now))?;
    if source.reserved_identity_id() != owner.subject_id()
        || owner.bootstrap_nomination_id() != Some(source.nomination_id())
        || source.subject().audience().as_str() != owner.audience()
    {
        return Err(MfaError::Denied);
    }
    let reviewer_command = matches!(
        &command,
        NativeFirstOwnerCommand::ReviewFirst { .. } | NativeFirstOwnerCommand::Approve { .. }
    );
    let required = if reviewer_command { reviewer } else { owner };
    if executing.subject_id() != required.subject_id()
        || executing.session_id() != required.session_id()
    {
        return Err(MfaError::Denied);
    }
    let owner_factor = native_factor_actor(owner)?;
    let reviewer_factor = native_factor_actor(reviewer)?;
    let upstream = source
        .subject()
        .expires_at()
        .min(owner.not_after())
        .min(reviewer.not_after());
    let state = &mut locked.state;
    let detail = match command {
        NativeFirstOwnerCommand::Create { name } => {
            let project = checked(crate::project_team::project::create_staged(&mut state.project_team,uow,trust.owner_session(),owner,source,&name,clock))?;
            let project_id = project.id.clone();
            native_project_data_projection(state, owner, &project_id, clock)?
        }
        NativeFirstOwnerCommand::ReviewFirst { credential } => {
            checked(state.factors.verify_credential(
                &reviewer_factor,
                trust.reviewer_factor_id(),
                &credential.0,
            ))?;
            let id = checked(state.factors.issue_first(
                &owner_factor,
                &reviewer_factor,
                source.nomination_id(),
                upstream.timestamp(),
                now.timestamp(),
            ))?;
            json!({"admission_id":id,"state":"ISSUED","tenant_authority":false})
        }
        NativeFirstOwnerCommand::BeginFirst { admission_id } => {
            let a = state
                .factors
                .admission(&admission_id)
                .ok_or(MfaError::Denied)?;
            if a.source_id != source.nomination_id()
                || a.reviewer_ids.as_slice() != [reviewer.subject_id().to_owned()]
            {
                return Err(MfaError::Denied);
            }
            let start = checked(state.factors.begin(
                &owner_factor,
                &admission_id,
                None,
                now.timestamp(),
            ))?;
            json!({"enrollment_id":start.enrollment_id,"challenge_id":start.challenge_id,"challenge":start.challenge,"expires_at":start.expires_at,"tenant_authority":false})
        }
        NativeFirstOwnerCommand::CompleteFactor {
            enrollment_id,
            challenge_response,
            credential,
        } => {
            let e = state
                .factors
                .enrollment(&enrollment_id)
                .ok_or(MfaError::Denied)?;
            let a = state
                .factors
                .admission(&e.admission_id)
                .ok_or(MfaError::Denied)?;
            if a.source_id != source.nomination_id() {
                return Err(MfaError::Denied);
            }
            let factor = checked(state.factors.complete(
                &owner_factor,
                &enrollment_id,
                &challenge_response.0,
                &credential.0,
                None,
                now.timestamp(),
            ))?;
            json!({"enrollment_id":enrollment_id,"factor_id":factor,"state":"VERIFIED","tenant_authority":false})
        }
        NativeFirstOwnerCommand::Confirm {
            project_id,
            enrollment_id,
        } => {
            let intent =
                native_first_owner_intent(state, owner, source, &project_id, &enrollment_id, clock)?;
            let confirmation =
                state
                    .step_up
                    .confirm_action(owner, intent.clone(), upstream, now)?;
            let challenge = state
                .step_up
                .begin(owner, &confirmation.id, &intent, upstream, now)?;
            json!({"confirmation_id":confirmation.id,"challenge_id":challenge.id,"expires_at":challenge.expires_at,"tenant_authority":false})
        }
        NativeFirstOwnerCommand::Prove {
            project_id,
            enrollment_id,
            challenge_id,
            factor_id,
            credential,
        } => {
            let intent =
                native_first_owner_intent(state, owner, source, &project_id, &enrollment_id, clock)?;
            if state
                .factors
                .enrollment(&enrollment_id)
                .and_then(|e| e.factor_id.as_deref())
                != Some(factor_id.as_str())
            {
                return Err(MfaError::Denied);
            }
            let proof = state.step_up.issue_proof(
                owner,
                &intent,
                &state.factors,
                &challenge_id,
                &factor_id,
                &credential.0,
                upstream,
                now,
            )?;
            let approval = state
                .step_up
                .request_approval(owner, reviewer, &intent, upstream, now)?;
            json!({"proof_id":proof.id,"approval_id":approval.id,"approval_state":"PENDING","tenant_authority":false})
        }
        NativeFirstOwnerCommand::Approve {
            project_id,
            enrollment_id,
            approval_id,
            credential,
        } => {
            let intent =
                native_first_owner_intent(state, owner, source, &project_id, &enrollment_id, clock)?;
            if state
                .step_up
                .approvals
                .get(&approval_id)
                .is_none_or(|a| a.intent != intent)
            {
                return Err(MfaError::Denied);
            }
            let reviewer_binding = ActorBinding::from_actor(reviewer)?;
            let approval = state.step_up.decide_approval(
                reviewer,
                &reviewer_binding,
                &state.factors,
                &approval_id,
                trust.reviewer_factor_id(),
                &credential.0,
                true,
                upstream,
                now,
            )?;
            if approval.state != ApprovalStatus::Approved {
                return Err(MfaError::Denied);
            }
            json!({"approval_id":approval.id,"state":"APPROVED","tenant_authority":false})
        }
        NativeFirstOwnerCommand::Activate {
            project_id,
            enrollment_id,
            proof_id,
            approval_id,
        } => {
            if mutation_receipt.is_empty() {
                return Err(MfaError::InvalidInput);
            }
            let approval=state.step_up.approvals.get(&approval_id).ok_or(MfaError::Denied)?;
            if approval.state!=ApprovalStatus::Approved
                || approval.approver_factor_id.as_deref()!=Some(trust.reviewer_factor_id())
                || approval.approved_by.as_ref()!=Some(&ActorBinding::from_actor(reviewer)?)
            {return Err(MfaError::Denied)}
            let admission = trust.activate(
                locked,
                owner,
                reviewer,
                uow,
                clock,
                &project_id,
                &enrollment_id,
                &proof_id,
                &approval_id,
                mutation_receipt,
            )?;
            if admission.project_id() != project_id || !admission.owner() { return Err(MfaError::Denied); }
            let mut detail = native_project_data_projection(&mut locked.state, owner, &project_id, clock)?;
            detail["state"] = json!("ACTIVATED_PENDING_SESSION_COMMIT");
            return Ok(NativeFirstOwnerOutcome {
                detail,
                admission: Some(admission),
            });
        }
    };
    Ok(NativeFirstOwnerOutcome {
        detail,
        admission: None,
    })
}

/// DATA only. Authority, memberships and owner grants are produced exclusively
/// by the native project/activation bridge, never by these Home projections.
fn native_project_data_projection(
    state: &mut crate::mfa::MfaState,
    actor: &crate::mfa::shared::VerifiedActor,
    project_id: &str,
    clock: &crate::identity::store::DbUtc,
) -> crate::mfa::shared::MfaResult<Value> {
    use crate::{mfa::shared::MfaError, project_team::model::ProjectStatus as NativeStatus};
    actor.ensure_current(clock.value())?;
    let project = state.project_team.projects.get(project_id).ok_or(MfaError::Denied)?;
    if project.candidate_owner_subject_id != actor.subject_id()
        || project.bootstrap_session_id != actor.session_id()
        || project.audience != actor.audience()
        || actor.bootstrap_nomination_id() != Some(project.nomination_id.as_str())
    { return Err(MfaError::Denied); }
    let active = project.status == NativeStatus::Active;
    if active {
        let authority = state.authority.projects.get(project_id).ok_or(MfaError::Denied)?;
        if project.owner_subject_id.as_deref() != Some(actor.subject_id())
            || authority.owner_subject_id != actor.subject_id()
            || authority.status != ProjectStatus::Active
        { return Err(MfaError::Denied); }
    }
    let name = project.name.clone();
    let version = project.version;
    if !state.ux_home.projects.contains_key(project_id) {
        let community_id = fresh_id("community", state.management_ops.next_seq());
        if state.ux_home.communities.contains_key(&community_id) { return Err(MfaError::Conflict); }
        state.ux_home.communities.insert(community_id.clone(), CommunityHomeConfig {
            community_id: community_id.clone(), tenant_id: project_id.into(), name: name.clone(),
            description: String::new(), publication_state: PublicationState::Unconfigured,
            default_locale: "ru".into(), rules: None, primary_resource_id: None,
        });
        state.ux_home.projects.insert(project_id.into(), HomeProjectRecord {
            project_id: project_id.into(), name: name.clone(), version,
            state: HomeProjectState::Staged, community_id, default_locale: "ru".into(), resource_setup: None,
        });
    }
    let home = state.ux_home.projects.get_mut(project_id).ok_or(MfaError::Denied)?;
    let community = state.ux_home.communities.get(&home.community_id).ok_or(MfaError::Denied)?;
    if community.tenant_id != project_id { return Err(MfaError::Denied); }
    home.name = name;
    home.version = version;
    home.state = if active { HomeProjectState::Active } else { HomeProjectState::Staged };
    Ok(json!({"project_id":project_id,"version":version,"state":home.state.as_str(),
        "community_id":home.community_id,"resource_setup":home.resource_setup,
        "next_action":"REGISTER_PRIMARY_RESOURCE","tenant_authority":false}))
}

// Closed LIVE STAGE DTOs. Historical input structs above remain unchanged.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LiveStageCustodyInput { resource_id: String, token: String, purpose: String }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LiveStageCustodyRequest {
    request_id: String, idempotency_key: String, expected_version: u64,
    scope: WireScope, input: LiveStageCustodyInput,
    #[serde(default)] security_references: Option<WireSecurityReferences>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LiveBindingStageInput { resource_id: String, custody_receipt_id: String, expected_receipt_version: u64 }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LiveBindingStageRequest {
    request_id: String, idempotency_key: String, expected_version: u64,
    scope: WireScope, input: LiveBindingStageInput,
    #[serde(default)] security_references: Option<WireSecurityReferences>,
}

/// S1 implements this using the actual current deployment reviewer registry and
/// scoped current Session, including revocation/version checks. No request role.
pub(crate) trait NativeStandardReviewTrust {
    fn ensure_current(&self, actor: &crate::mfa::shared::VerifiedActor,
        reviewer: &crate::mfa::shared::VerifiedActor, uow: &crate::identity::store::IdentityUnitOfWork,
        clock: &crate::identity::store::DbUtc) -> crate::mfa::shared::MfaResult<()>;
    fn reviewer_factor_id(&self) -> &str;
}

#[derive(Deserialize)]
#[serde(tag="op",rename_all="snake_case",deny_unknown_fields)]
pub(crate) enum NativeStandardAssuranceCommand {
    Confirm { command_id: String, request: Value },
    Prove { command_id: String, request: Value, challenge_id: String, factor_id: String, credential: FirstOwnerCredential },
    Approve { approval_id: String, credential: FirstOwnerCredential },
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn ft_proof_only(refs: &Value, proof: &str) -> bool {
    proof.starts_with("ftc-") && proof.len() > 4 && is_valid_opaque_id(proof)
        && refs == &json!({"proof_id": proof})
}

// The browser boundary must resolve the current Telegram parent through
// ft_scoped_actor in this UOW. Never accept a project/session ID as authority.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn ft_connection_actor(
    state: &crate::mfa::MfaState,
    actor: &crate::mfa::shared::VerifiedActor,
    tenant: &str,
    now: i64,
) -> Result<(), ManagementError> {
    if std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1")
        || !tenant.starts_with("ft-project-")
        || actor.scope_kind() != crate::identity::session::SessionScopeKind::Tenant
        || actor.tenant_id() != Some(tenant)
        || actor.bootstrap_nomination_id().is_some()
    {
        return Err(ManagementError::forbidden("FT_CONNECTION_DENIED"));
    }
    super::ft_projects::verify_personal(state, actor.subject_id(), tenant, actor.audience(), now)
        .map_err(|_| ManagementError::forbidden("FT_CONNECTION_DENIED"))
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn ft_secondary_ready(
    state: &crate::mfa::MfaState,
    tenant: &str,
    primary: &ManagedResourceRecord,
) -> bool {
    let mut active = state.byob.bindings.values().filter(|b| b.project_id == tenant
        && matches!(b.status, ByobBindingStatus::Active | ByobBindingStatus::Staged));
    let Some(b) = active.next() else { return false };
    active.next().is_none()
        && b.status == ByobBindingStatus::Active
        && b.primary_resource_id == primary.resource_id
        && primary.resource_type == "GROUP" && primary.state == "ACTIVE"
        && primary.is_administrator == Some(true) && primary.can_invite_users == Some(true)
        && primary.reason_code.as_deref() == Some("LIVE_TELEGRAM_ADMIN_OBSERVED")
        // The binding keeps its activation receipt. Later observations pin the active version.
        && b.control_evidence_id.is_some()
        && (primary.evidence_id == b.control_evidence_id || primary.evidence_id.as_deref().is_some_and(|id|
            state.byob.resources.records.get(&primary.resource_id).is_some_and(|old|
                old.version > 1 && old.target.binding_id == b.id
                && old.target.resource_id == primary.resource_id && old.target.project_id == tenant
                && old.target.resource_version.checked_add(1) == Some(old.version)
                && crate::byob::resources::evidence_target(&state.byob, id, 1)
                    .is_ok_and(|target| target == old.target))))
        && state.authority.projects.get(tenant).is_some_and(|p| p.ownership_epoch == b.ownership_epoch)
        && state.management_ops.bindings.get(&b.id).is_some_and(|view|
            view.binding_id == b.id && view.project_id == tenant && view.binding_state == "ACTIVE"
            && view.primary_resource_id == primary.resource_id && view.bot_id == b.bot_id
            && view.version == b.version && view.binding_epoch == b.epoch
            && view.credential_epoch == b.credential_epoch)
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn ft_resource_proof_target(row: &ManagedResourceRecord, command: &str) -> bool {
    row.resource_type == "GROUP" || (command == "CR-01.resource.control.verify.v1"
        && row.role == "SECONDARY" && row.resource_type == "CHANNEL"
        && row.kind == "TELEGRAM_CHANNEL" && row.state == "VERIFIED"
        && row.evidence_id.is_some() && row.provider_chat_id.is_some())
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn ft_secondary_binding<'a>(
    state: &'a crate::mfa::MfaState, tenant: &str, resource: &str, chat: &str,
) -> Option<&'a ByobBotBinding> {
    let rows = &state.management_ops.resources;
    let row = rows.get(resource)?;
    let binding = state.byob.bindings.values().find(|b|
        b.project_id == tenant && b.status == ByobBindingStatus::Active)?;
    let primary = rows.get(&binding.primary_resource_id)?;
    let home = state.ux_home.projects.get(tenant)?;
    if row.resource_id != resource || row.role != "SECONDARY"
        || !ft_resource_proof_target(row, "CR-01.resource.control.verify.v1")
        || row.tenant_id != tenant || row.community_id != home.community_id
        || primary.tenant_id != tenant || primary.role != "PRIMARY"
        || primary.community_id != row.community_id || !ft_secondary_ready(state, tenant, primary)
        || chat.parse::<i64>().ok().is_none_or(|id| id >= 0 || id.to_string() != chat)
        || primary.provider_chat_id.as_deref() == Some(chat)
    {
        return None;
    }
    // Management has a staged row before the first BYOB record exists.
    match state.byob.resources.records.get(resource) {
        None if row.state == "STAGED" && row.version == 1
            && row.provider_chat_id.is_none() && row.evidence_id.is_none() => Some(binding),
        Some(old) if row.state == "VERIFIED" && old.target.binding_id == binding.id
            && old.target.resource_id == resource && old.target.project_id == tenant
            && old.version.checked_add(1).and_then(|v| v.checked_add(
                state.management_ops.group_config_edits.get(resource).copied().unwrap_or(0)
            )) == Some(row.version)
            && old.provider_chat_id == chat && row.provider_chat_id.as_deref() == Some(chat)
            && row.evidence_id.is_some() && row.evidence_id != primary.evidence_id => Some(binding),
        _ => None,
    }
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn ft_active_primary(
    state: &crate::mfa::MfaState, row: &ManagedResourceRecord, b: &ByobBotBinding, chat: &str,
) -> Result<(), ManagementError> {
    let denied = || ManagementError::forbidden("FT_CONNECTION_DENIED");
    let tenant = &b.project_id;
    let owner = &state.authority.projects.get(tenant).ok_or_else(denied)?.owner_subject_id;
    let old = state.byob.resources.records.get(&b.primary_resource_id).ok_or_else(denied)?;
    let setup = state.ux_home.projects.get(tenant).and_then(|h| h.resource_setup.as_ref()).ok_or_else(denied)?;
    if state.authority.resources.get(&row.resource_id).is_none_or(|r|
        r.id != row.resource_id || r.project_id != *tenant || r.status != ResourceStatus::Active)
        || !ft_secondary_ready(state, tenant, row) || row.role != "PRIMARY" || row.tenant_id != *tenant
        || setup.primary_resource_id != row.resource_id || setup.resource_version != row.version
        || setup.community_id != row.community_id || row.provider_chat_id.as_deref() != Some(chat)
        || chat.parse::<i64>().ok().is_none_or(|v| v >= 0 || v.to_string() != chat)
        || old.provider_chat_id != chat || old.controller_subject_id != *owner
        || owner.strip_prefix("subj-tg-") != Some(old.provider_actor_id.as_str())
        || old.audience != b.audience || old.target.project_id != *tenant
        || old.target.resource_id != row.resource_id || old.target.binding_id != b.id
        || old.target.bot_id != b.bot_id || old.target.binding_epoch != b.epoch
        || old.target.binding_version != b.version || old.target.resource_version.checked_add(1) != Some(old.version)
        || state.management_ops.bindings[&b.id].custody_receipt_id != b.custody_receipt_id
    {
        return Err(denied());
    }
    Ok(())
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn ft_connection_target(
    state: &crate::mfa::MfaState,
    command: &str,
    tenant: &str,
    request: &Value,
) -> Result<(), ManagementError> {
    let denied = || ManagementError::forbidden("FT_CONNECTION_DENIED");
    if request["scope"] != json!({"kind":"TENANT", "tenant_id":tenant}) {
        return Err(denied());
    }
    let input = &request["input"];
    let mgmt = &state.management_ops;
    // The caller already parsed the command-specific deny_unknown_fields DTO.
    let resource = match command {
        // The typed CONFIGURE validator already pinned both revisions and the group.
        "CR-01.resource.update.v1" if input["intent"] == "CONFIGURE" => return Ok(()),
        "CR-01.resource.register.v1" => {
            let project = state.authority.projects.get(tenant).ok_or_else(denied)?;
            if request["expected_version"].as_u64() != Some(project.version) {
                return Err(ManagementError::version_conflict("FT_CONNECTION_CONFLICT"));
            }
            if input.get("resource_type").is_some_and(|v| v != "GROUP") || input.get("provider_chat_id").is_some()
                || mgmt.resources.values().any(|r| r.tenant_id == tenant && r.role == "PRIMARY"
                    && (input["community_id"] != r.community_id
                        || !ft_secondary_ready(state, tenant, r)))
            {
                return Err(denied());
            }
            return Ok(());
        }
        byob_transfer::COMMAND => {
            // Only native independently reviewed assurance may consume this command.
            let (source, id, _, _) = byob_transfer::release_target(state, request)?;
            if source != tenant { return Err(denied()); }
            Some(mgmt.bindings.get(&id).ok_or_else(denied)?.primary_resource_id.as_str())
        }
        byob_lifecycle::ROTATE | byob_lifecycle::DISCONNECT => {
            let id = input["binding_id"].as_str().ok_or_else(denied)?;
            Some(mgmt.bindings.get(id).ok_or_else(denied)?.primary_resource_id.as_str())
        }
        "CR-01.custody.intake.v1" if input["purpose"] == "ROTATE" => input["resource_id"].as_str(),
        "CR-01.custody.intake.v1" if input["purpose"] == "STAGE" => input["resource_id"].as_str(),
        "CR-01.binding.stage.v1" => input["resource_id"].as_str(),
        "CR-01.resource.control.verify.v1" if input.get("source").is_none() => input["resource_id"].as_str(),
        "CR-01.binding.activate.v1" if input["intent"] == "BINDING"
            && input.as_object().is_some_and(|obj| obj.len() == 3) => {
            let id = input["binding_id"].as_str().ok_or_else(denied)?;
            let binding = mgmt.bindings.get(id).ok_or_else(denied)?;
            if binding.project_id != tenant || binding.binding_state != "STAGED" {
                return Err(denied());
            }
            let row = mgmt.resources.get(&binding.primary_resource_id).ok_or_else(denied)?;
            let evidence = input["verification_id"].as_str().ok_or_else(denied)?;
            if row.evidence_id.as_deref() != Some(evidence) || row.state != "VERIFIED"
                || row.can_invite_users != Some(true) || row.is_administrator != Some(true)
            {
                return Err(denied());
            }
            Some(binding.primary_resource_id.as_str())
        }
        _ => return Err(denied()),
    }.ok_or_else(denied)?;
    let row = mgmt.resources.get(resource).ok_or_else(denied)?;
    if row.role == "SECONDARY" && command == "CR-01.resource.control.verify.v1" {
        let chat = input["provider_chat_id"].as_str().ok_or_else(denied)?;
        return ft_secondary_binding(state, tenant, resource, chat).map(|_| ()).ok_or_else(denied);
    }
    if row.tenant_id != tenant || row.resource_type != "GROUP" || row.role != "PRIMARY"
        || row.resource_id != resource
    {
        return Err(denied());
    }
    if command == "CR-01.custody.intake.v1" && input.get("recheck_binding_id").is_some() {
        byob_lifecycle::staged(state, tenant, input["recheck_binding_id"].as_str().ok_or_else(denied)?, resource)?;
        return Ok(());
    }
    if (command == "CR-01.binding.stage.v1" || (command == "CR-01.custody.intake.v1" && input["purpose"] == "STAGE"))
        && (row.state != "STAGED" || state.byob.bindings.values().any(|b| b.project_id == tenant
            && b.primary_resource_id == resource
            && matches!(b.status, ByobBindingStatus::Staged | ByobBindingStatus::Active)))
    {
        return Err(denied());
    }
    if command == "CR-01.resource.control.verify.v1" {
        let mut bindings = state.byob.bindings.values().filter(|b| b.project_id == tenant
            && b.primary_resource_id == resource
            && matches!(b.status, ByobBindingStatus::Staged | ByobBindingStatus::Active));
        let b = bindings.next().ok_or_else(denied)?;
        if bindings.next().is_some() {
            return Err(denied());
        }
        if b.status == ByobBindingStatus::Active {
            let chat = input["provider_chat_id"].as_str().ok_or_else(denied)?;
            ft_active_primary(state, row, b, chat)?;
        }
    }
    Ok(())
}

// A removed team row alone is not permission to reactivate a membership.
// Require the matching tombstone left by a personal leaf revocation.
fn ft_recipient_slot(
    authority: &AuthorityState, team: &ProjectTeamState, mgmt: &ManagementOpsState,
    tenant: &str, recipient: &str, issuer: &str, audience: &str,
) -> Result<Option<String>, ManagementError> {
    let denied = || ManagementError::invalid_state("TEAM_RECIPIENT_ALREADY_PRESENT");
    if issuer == recipient || authority.grants.values().any(|g|
        g.scope.project_id() == tenant && g.subject_id == recipient && g.status == Status::Active)
        || mgmt.member_capabilities.get(&ManagementOpsState::member_cap_key(tenant, recipient))
            .is_some_and(|caps| !caps.is_empty())
    { return Err(denied()); }
    let mut members = authority.memberships.values().filter(|m| m.project_id == tenant && m.subject_id == recipient);
    let mut locals = team.members.values().filter(|m| m.project_id == tenant && m.subject_id == recipient);
    let (mem, local) = match (members.next(), locals.next()) {
        (None, None) => return Ok(None),
        (Some(m), Some(l)) if members.next().is_none() && locals.next().is_none() => (m,l),
        _ => return Err(denied()),
    };
    let source = local.source_invitation_id.as_ref().ok_or_else(denied)?;
    let invitation = team.invitations.get(source).ok_or_else(denied)?;
    let prior = mgmt.invitations.get(source).ok_or_else(denied)?;
    let gid = prior.revoked_grant_id.as_ref().ok_or_else(denied)?;
    let old = authority.grants.get(gid).ok_or_else(denied)?;
    if mem.status != Status::Revoked || local.status != PtMemberStatus::Removed
        || !matches!(mem.role, Role::Member | Role::Moderator) || local.role != mem.role
        || local.id != mem.id || local.epoch != mem.epoch || local.version != mem.version
        || mem.version == u64::MAX || invitation.membership_id.as_ref() != Some(&mem.id)
        || invitation.status != PtInvitationStatus::Accepted || invitation.issuer_subject_id != issuer
        || invitation.audience != audience || invitation.recipient_subject_id != recipient
        || invitation.project_id != tenant || invitation.role != mem.role
        || prior.state != "ACCEPTED" || prior.project_id != tenant || prior.recipient_subject_id != recipient
        || old.status != Status::Revoked || old.scope != invitation.scope || old.subject_id != recipient
        || old.subject_epoch.checked_add(1) != Some(mem.epoch) || old.issuer_subject_id != issuer
    { return Err(denied()); }
    Ok(Some(source.clone()))
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn ft_leaf_binding(
    state: &crate::mfa::MfaState, binding: StepUpActorBinding, tenant: &str, request: &Value, now: i64,
) -> Result<StepUpIntentBinding, ManagementError> {
    let denied = || ManagementError::forbidden("FT_GRANT_REVOKE_DENIED");
    let req: CapabilityRevokeRequest = serde_json::from_value(request.clone()).map_err(|_| denied())?;
    let id = req.input.capability_grant_id.as_deref().ok_or_else(denied)?;
    let owner = binding.subject_id.as_str();
    let auth = &state.authority;
    let grant = auth.grants.get(id).ok_or_else(denied)?;
    let subject = grant.subject_id.as_str();
    let member = auth.membership(tenant, subject).ok_or_else(denied)?;
    let local = state.project_team.members.get(&member.id).ok_or_else(denied)?;
    let work = member_work::source(&state.management_ops, tenant, grant);
    let source = work.or(local.source_invitation_id.as_deref()).ok_or_else(denied)?;
    let inv = state.project_team.invitations.get(source).ok_or_else(denied)?;
    let record = state.management_ops.invitations.get(source).ok_or_else(denied)?;
    let parent = auth.grants.get(&inv.parent_grant_id).ok_or_else(denied)?;
    if request["scope"] != json!({"kind":"TENANT","tenant_id":tenant})
        || request["input"] != json!({"target_kind":"CAPABILITY","capability_grant_id":id,"reason":req.input.reason})
        || !is_valid_opaque_id(id) || !is_valid_opaque_id(&req.request_id)
        || !is_valid_opaque_id(&req.idempotency_key) || !is_valid_reason(&req.input.reason)
        || req.expected_version == 0 || req.expected_version != grant.version || grant.version == u64::MAX
        || grant.id != id || grant.scope.project_id() != tenant || owner == subject
        || grant.issuer_subject_id != owner || grant.delegable || grant.actions.contains(&Action::CapabilityDelegate)
        || grant.parent_grant_id.as_ref() != Some(&parent.id) || parent.parent_grant_id.is_some()
        || parent.subject_id != owner || !parent.actions.contains(&Action::CapabilityDelegate)
        || current_grant(auth, grant, now).is_err()
        || !matches!(member.role, Role::Member | Role::Moderator) || member.epoch == u64::MAX
        || member.version == u64::MAX || local.status != PtMemberStatus::Active
        || local.id != member.id || local.subject_id != subject || local.project_id != tenant
        || local.role != member.role || local.epoch != member.epoch || local.version != member.version
        || inv.status != PtInvitationStatus::Accepted || inv.membership_id.as_ref() != Some(&member.id)
        || (work.is_none() && inv.accepted_at != Some(local.joined_at)) || inv.role != member.role || inv.id != source
        || inv.project_id != tenant || inv.issuer_subject_id != owner || inv.audience != binding.audience
        || inv.recipient_subject_id != subject || inv.delegable || inv.scope != grant.scope
        || inv.actions != grant.actions || inv.issuer_epoch != grant.issuer_epoch
        || inv.ownership_epoch != grant.ownership_epoch || inv.version != record.version
        || record.id != source || record.state != "ACCEPTED" || record.revoked_grant_id.is_some()
        || record.work_base.is_some() != work.is_some()
        || record.project_id != tenant || record.recipient_subject_id != subject
        || record.inviter_subject_id != owner || record.resource_id.as_deref() != grant.scope.resource_id()
        || record.role_label != role_to_label(member.role)
        || record.capabilities.iter().map(|c| invitation_action(c, tenant, &record.role_label,
            record.resource_id.as_deref(), &record.capabilities)).collect::<Option<BTreeSet<_>>>().as_ref() != Some(&grant.actions)
    { return Err(denied()); }
    // This path only manages a single, non-delegable team assignment.
    if work.is_some() && (inv.accepted_at.is_none() || inv.accepted_at != record.accepted_at_secs
        || record.support_grant_id.is_some() || record.work_grant_id.as_deref() != Some(id)
        || member_work::pin(auth, &state.project_team, &state.management_ops, tenant, subject, owner,
            &binding.audience, now, &record.role_label, record.resource_id.as_deref(),
            &record.capabilities, Some(id))? != record.work_base)
    { return Err(denied()); }
    if auth.grants.values().any(|g| g.status == Status::Active && g.scope.project_id() == tenant
        && ((work.is_none() && g.subject_id == subject && g.id != id) || g.issuer_subject_id == subject
            || g.parent_grant_id.as_deref() == Some(id)))
        || state.project_team.members.values().any(|m| m.project_id == tenant && m.subject_id == subject && m.id != member.id)
        || state.project_team.invitations.values().any(|i| i.project_id == tenant && i.status == PtInvitationStatus::Invited
            && (i.parent_grant_id == id || i.issuer_subject_id == subject))
    { return Err(denied()); }
    let metadata = state.management_ops.member_capabilities.get(&ManagementOpsState::member_cap_key(tenant,subject));
    if work.is_none() && metadata.is_some_and(|extra| extra.iter().any(|c| record.resource_id.is_some() || !record.capabilities.contains(c))) {
        return Err(denied());
    }
    let resource = if let Some(rid) = grant.scope.resource_id() {
        let r = state.management_ops.resources.get(rid).ok_or_else(denied)?;
        let a = auth.resources.get(rid).ok_or_else(denied)?;
        if r.tenant_id != tenant || r.resource_id != rid || a.project_id != tenant || a.id != rid {
            return Err(denied());
        }
        Some((&r.community_id, &r.state, r.version, a.version))
    } else { None };
    let mut payload = request.clone();
    if let Some(refs) = payload.as_object_mut().ok_or_else(denied)?.remove("security_references") {
        if !ft_proof_only(&refs, refs["proof_id"].as_str().ok_or_else(denied)?) { return Err(denied()); }
    }
    let bytes = serde_json::to_vec(&(payload, grant, member, local, inv, record, parent.version, resource, metadata))
        .map_err(|_| denied())?;
    live_error(StepUpIntentBinding::new(binding, "CR-12.capability.revoke.v1", id, positive_u64(req.expected_version), &bytes))
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn revoke_personal_leaf(state: &mut crate::mfa::MfaState, tenant: &str, id: &str) -> Result<(String,u64),ManagementError> {
    let denied = || ManagementError::forbidden("FT_GRANT_REVOKE_DENIED");
    let auth = &mut state.authority;
    let grant = auth.grants.get(id).ok_or_else(denied)?;
    let subject = grant.subject_id.clone();
    let mid = auth.membership(tenant,&subject).ok_or_else(denied)?.id.clone();
    let mem = auth.memberships.get_mut(&mid).ok_or_else(denied)?;
    let local = state.project_team.members.get_mut(&mid).ok_or_else(denied)?;
    let work = member_work::source(&state.management_ops, tenant, grant).map(str::to_owned);
    let source = work.as_deref().or(local.source_invitation_id.as_deref()).ok_or_else(denied)?;
    let record = state.management_ops.invitations.get_mut(source).ok_or_else(denied)?;
    let grant = auth.grants.get_mut(id).ok_or_else(denied)?;
    grant.status = Status::Revoked;
    grant.version += 1;
    record.revoked_grant_id = Some(id.into());
    if work.is_some() {
        auth.version = auth.version.saturating_add(1);
        state.project_team.version = state.project_team.version.saturating_add(1);
        return Ok((id.into(), grant.version));
    }
    if record.support_grant_id.as_deref() == Some(id) {
        super::portal::support::staff::remove_queue(&mut state.portal, tenant, &subject);
        record.support_grant_id = None;
    }
    mem.status = Status::Revoked;
    mem.version += 1;
    mem.epoch += 1;
    local.status = PtMemberStatus::Removed;
    local.version = mem.version;
    local.epoch = mem.epoch;
    state.management_ops.member_capabilities.remove(&ManagementOpsState::member_cap_key(tenant,&subject));
    state.project_team.version = state.project_team.version.saturating_add(1);
    auth.version = auth.version.saturating_add(1);
    Ok((id.into(),grant.version))
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn ft_revoke_intent(
    state: &crate::mfa::MfaState, actor: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork, clock: &crate::identity::store::DbUtc,
    request: &Value,
) -> Result<(StepUpIntentBinding, String), ManagementError> {
    let denied = || ManagementError::forbidden("FT_CANCEL_DENIED");
    let command = "CR-12.capability.revoke.v1";
    if !actor.matches_uow(uow) || !uow.matches_binding(clock.binding())
        || actor.purpose() != crate::identity::session::SessionPurpose::Standard
        || server_requires_dual_approval(command)
    {
        return Err(denied());
    }
    let now = clock.value().timestamp();
    let tenant = actor.tenant_id().ok_or_else(denied)?;
    ft_connection_actor(state, actor, tenant, now)?;
    let scope = Scope::Project { project_id: tenant.into() };
    let decision = crate::authority::policy::authorize(
        &state.authority, actor, uow, Action::CapabilityDelegate, &scope, clock.value(),
    ).map_err(|_| denied())?;
    let req: CapabilityRevokeRequest = serde_json::from_value(request.clone()).map_err(|_| denied())?;
    if decision.role != Role::Owner { return Err(denied()); }
    if req.input.target_kind == "CAPABILITY" {
        let binding = live_error(StepUpActorBinding::from_actor(actor))?;
        return Ok((ft_leaf_binding(state, binding, tenant, request, now)?, tenant.into()));
    }
    let id = req.input.invitation_id.as_deref().ok_or_else(denied)?;
    if decision.role != Role::Owner || request["scope"] != json!({"kind":"TENANT","tenant_id":tenant})
        || !is_valid_opaque_id(&req.request_id) || !is_valid_opaque_id(&req.idempotency_key)
        || !is_valid_opaque_id(id) || !is_valid_reason(&req.input.reason)
        || req.input.target_kind != "INVITATION" || req.input.capability_grant_id.is_some()
        || req.input.member_subject_id.is_some() || req.expected_version == 0
    {
        return Err(denied());
    }
    let inv = state.management_ops.invitations.get(id).ok_or_else(denied)?;
    let stored = state.project_team.invitations.get(id).ok_or_else(denied)?;
    if inv.project_id != tenant || stored.project_id != tenant || inv.id != id || stored.id != id
        || inv.inviter_subject_id != actor.subject_id() || stored.issuer_subject_id != actor.subject_id()
        || stored.audience != actor.audience() || stored.recipient_subject_id != inv.recipient_subject_id
        || stored.version != inv.version || stored.expires_at != inv.expires_at_secs
        || stored.scope.resource_id() != inv.resource_id.as_deref()
    {
        return Err(denied());
    }
    let mut payload = request.clone();
    let refs = payload.as_object_mut().ok_or_else(denied)?.remove("security_references");
    if let Some(ref refs) = refs {
        if !ft_proof_only(refs, refs["proof_id"].as_str().ok_or_else(denied)?) {
            return Err(denied());
        }
    }
    let replay = refs.is_some() && inv.state == "REVOKED" && stored.status == PtInvitationStatus::Revoked
        && req.expected_version.checked_add(1) == Some(inv.version);
    if !replay && (inv.state != "PENDING" || stored.status != PtInvitationStatus::Invited
        || inv.version != req.expected_version || now >= inv.expires_at_secs)
    {
        return Err(ManagementError::version_conflict("INVITATION_NOT_PENDING"));
    }
    let bytes = serde_json::to_vec(&json!([stored.ownership_epoch, stored.issuer_epoch,
        stored.recipient_subject_id, stored.scope, payload])).map_err(|_| denied())?;
    let binding = live_error(StepUpActorBinding::from_actor(actor))?;
    let intent = live_error(StepUpIntentBinding::new(binding, command, id,
        positive_u64(req.expected_version), &bytes))?;
    Ok((intent, tenant.into()))
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn revoke_personal(
    state: &mut crate::mfa::MfaState, actor: &ActorContext<'_>, scoped: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork, clock: &crate::identity::store::DbUtc, request: &Value,
) -> Result<ManagementOutcome, ManagementError> {
    ensure_not_bootstrap(actor)?;
    let denied = || ManagementError::forbidden("FT_CANCEL_DENIED");
    let now = clock.value().timestamp();
    if actor.subject_id != scoped.subject_id() || actor.session_expires_at_secs <= now {
        return Err(denied());
    }
    let tenant = scoped.tenant_id().ok_or_else(denied)?;
    ft_connection_actor(state, scoped, tenant, now)?;
    if !scoped.matches_uow(uow) || !uow.matches_binding(clock.binding())
        || scoped.purpose() != crate::identity::session::SessionPurpose::Standard
        || request["scope"] != json!({"kind":"TENANT","tenant_id":tenant}) {
        return Err(denied());
    }
    live_error(scoped.ensure_current(clock.value()))?;
    let req: CapabilityRevokeRequest = serde_json::from_value(request.clone()).map_err(|_| denied())?;
    let proof = request["security_references"]["proof_id"].as_str().ok_or_else(denied)?;
    let mut domain = request.clone();
    let body = domain.as_object_mut().ok_or_else(denied)?;
    body.remove("security_references");
    body.remove("request_id");
    let digest = sha256_domain_hex(IDEM_PAYLOAD_DOMAIN, json!([scoped.audience(), domain]).to_string().as_bytes());
    if !ft_proof_only(&request["security_references"], proof) { return Err(denied()); }
    if let Some(prev) = check_idempotency(&state.management_ops, "CR-12.capability.revoke.v1", actor.subject_id,
        &req.idempotency_key, &digest)? {
        return Ok(ManagementOutcome { envelope: wrap_ok(&req.request_id, prev, actor.correlation_id),
            mutated: false, upgrade_bootstrap_session: false });
    }
    let (intent, tenant) = ft_revoke_intent(state, scoped, uow, clock, request)?;
    let capability = req.input.target_kind == "CAPABILITY";
    if !capability && state.management_ops.invitations[&intent.target_id].state != "PENDING" {
        return Err(denied());
    }
    super::ft_connection::consume(state, scoped, &intent, proof, now).map_err(|_| denied())?;
    let (id, version) = if capability {
        revoke_personal_leaf(state, &tenant, &intent.target_id)?
    } else {
        revoke_pending(&mut state.project_team, &mut state.management_ops, &intent.target_id)?
    };
    finish_revocation(&mut state.management_ops, actor, &req, &tenant, id, version, digest)
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn active_invite_resource(authority: &AuthorityState, tenant: &str, id: &str) -> Result<u64, ManagementError> {
    authority.resources.get(id)
        .filter(|r| r.id == id && r.project_id == tenant && r.status == ResourceStatus::Active && r.version > 0)
        .map(|r| r.version)
        .ok_or(ManagementError::forbidden("FT_RESOURCE_UNAVAILABLE"))
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn ft_invite_intent(
    state: &crate::mfa::MfaState, actor: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork, clock: &crate::identity::store::DbUtc,
    request: &Value,
) -> Result<(StepUpIntentBinding, String), ManagementError> {
    let denied = || ManagementError::forbidden("FT_INVITE_DENIED");
    if !actor.matches_uow(uow) || !uow.matches_binding(clock.binding())
        || actor.purpose() != crate::identity::session::SessionPurpose::Standard
        || server_requires_dual_approval("CR-12.capability.invite.v1")
    {
        return Err(denied());
    }
    live_error(actor.ensure_current(clock.value()))?;
    let tenant = actor.tenant_id().ok_or_else(denied)?;
    ft_connection_actor(state, actor, tenant, clock.value().timestamp())?;
    let scope = Scope::Project { project_id: tenant.into() };
    let decision = crate::authority::policy::authorize(
        &state.authority, actor, uow, Action::CapabilityDelegate, &scope, clock.value(),
    ).map_err(|_| denied())?;
    if decision.role != Role::Owner { return Err(denied()); }
    use crate::core_ops::portal::support::staff;
    if request.pointer("/input/capabilities").and_then(Value::as_array)
        .is_some_and(|caps| caps.iter().filter_map(Value::as_str).any(staff::is_staff_action))
        && !staff::can_delegate(state, tenant, actor.subject_id(), clock.value().timestamp())
    {
        return Err(denied());
    }
    let binding = live_error(StepUpActorBinding::from_actor(actor))?;
    if let Some(id) = request.pointer("/input/resource_id").and_then(Value::as_str) {
        let resource = state.management_ops.resources.get(id).ok_or_else(denied)?;
        let home = state.ux_home.projects.get(tenant).ok_or_else(denied)?;
        if resource.tenant_id != tenant || resource.community_id != home.community_id
            || resource.resource_id != id || resource.state != "ACTIVE"
        {
            return Err(denied());
        }
    }
    let intent = ft_invite_binding_inner(&state.authority, binding, tenant, request, clock.value().timestamp(),
        Some((&state.project_team, &state.management_ops)))?;
    Ok((intent, tenant.into()))
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn ft_invite_binding(
    authority: &AuthorityState, binding: StepUpActorBinding, tenant: &str, request: &Value, now: i64,
) -> Result<StepUpIntentBinding, ManagementError> {
    ft_invite_binding_inner(authority, binding, tenant, request, now, None)
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn ft_invite_binding_inner(
    authority: &AuthorityState, binding: StepUpActorBinding, tenant: &str, request: &Value, now: i64,
    context: Option<(&ProjectTeamState, &ManagementOpsState)>,
) -> Result<StepUpIntentBinding, ManagementError> {
    let denied = || ManagementError::forbidden("FT_INVITE_DENIED");
    let req: CapabilityInviteRequest = serde_json::from_value(request.clone()).map_err(|_| denied())?;
    let input = req.input;
    let recipient = input.recipient_selector;
    let uid = recipient.strip_prefix("subj-tg-").and_then(|s| s.parse::<u64>().ok()).ok_or_else(denied)?;
    let project = authority.projects.get(tenant).ok_or_else(denied)?;
    if request["scope"] != json!({"kind":"TENANT","tenant_id":tenant})
        || !is_valid_opaque_id(&req.request_id) || !is_valid_opaque_id(&req.idempotency_key)
        || uid == 0 || uid > 4_503_599_627_370_495 || recipient != format!("subj-tg-{uid}")
        || binding.subject_id != project.owner_subject_id || binding.subject_id == recipient
        || input.capability.is_some() || input.expires_in_secs.is_some()
        || !matches!(input.role_label.as_deref(), Some("MEMBER" | "MODERATOR"))
    {
        return Err(denied());
    }
    // Never turn metadata-only labels into ProjectRead, or delegate the
    // ability to grant further access via this single-device workflow.
    let caps = input.capabilities.ok_or_else(denied)?;
    let actions: BTreeSet<_> = caps.iter().map(|c| invitation_action(c, tenant,
        input.role_label.as_deref().unwrap_or_default(), input.resource_id.as_deref(), &caps))
        .collect::<Option<_>>().ok_or_else(denied)?;
    if actions.is_empty() || actions.len() != caps.len() || actions.contains(&Action::CapabilityDelegate) {
        return Err(denied());
    }
    let scope = Scope::Project { project_id: tenant.into() };
    let parent = find_delegable_parent_grant_id(authority, &binding.subject_id, &scope, &actions, now)
        .and_then(|id| authority.grants.get(&id)).ok_or_else(denied)?;
    if parent.version != req.expected_version || parent.version == 0 || parent.expires_at.is_some()
        || !parent.actions.contains(&Action::CapabilityDelegate) || parent.parent_grant_id.is_some()
    {
        return Err(denied());
    }
    let resource_version = input.resource_id.as_deref()
        .map(|id| active_invite_resource(authority, tenant, id)).transpose()?;
    let mut payload = request.clone();
    if let Some(refs) = payload.as_object_mut().ok_or_else(denied)?.remove("security_references") {
        if !ft_proof_only(&refs, refs["proof_id"].as_str().ok_or_else(denied)?) {
            return Err(denied());
        }
    }
    if authority.memberships.values().any(|m| m.project_id == tenant && m.subject_id == recipient && m.status == Status::Active) {
        let (team, mgmt) = context.ok_or_else(denied)?;
        let mut sorted = caps;
        sorted.sort();
        let pin = member_work::pin(authority, team, mgmt, tenant, &recipient, &binding.subject_id,
            &binding.audience, now, input.role_label.as_deref().unwrap_or_default(),
            input.resource_id.as_deref(), &sorted, None)?.ok_or_else(denied)?;
        payload = json!([payload, pin]);
    }
    let bytes = serde_json::to_vec(&json!([project.ownership_epoch, parent.id, parent.subject_epoch, resource_version, payload]))
        .map_err(|_| denied())?;
    live_error(StepUpIntentBinding::new(binding, "CR-12.capability.invite.v1",
        &recipient, positive_u64(parent.version), &bytes))
}

// Separate from native_management_intent: CR-04 is available only on the
// scoped FT device route, never via the generic management approval flow.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn ft_publication_intent(
    state: &crate::mfa::MfaState, actor: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork, clock: &crate::identity::store::DbUtc,
    request: &Value,
) -> Result<(StepUpIntentBinding, String), ManagementError> {
    let denied = || ManagementError::forbidden("FT_PUBLICATION_DENIED");
    if !actor.matches_uow(uow) || !uow.matches_binding(clock.binding())
        || actor.purpose() != crate::identity::session::SessionPurpose::Standard
    {
        return Err(denied());
    }
    live_error(actor.ensure_current(clock.value()))?;
    let tenant = actor.tenant_id().ok_or_else(denied)?;
    ft_connection_actor(state, actor, tenant, clock.value().timestamp())?;
    let scope = Scope::Project { project_id: tenant.into() };
    let decision = crate::authority::policy::authorize(
        &state.authority, actor, uow, Action::FormPublish, &scope, clock.value(),
    ).map_err(|_| denied())?;
    if decision.role != Role::Owner { return Err(denied()); }
    let home = state.ux_home.projects.get(tenant).ok_or_else(denied)?;
    let (form, version) = super::onboarding::form_publish::personal_target(
        &state.onboarding, actor.subject_id(), tenant, &home.community_id, request,
    ).ok_or_else(denied)?;
    let binding = live_error(StepUpActorBinding::from_actor(actor))?;
    Ok((ft_publication_binding(binding, &form, version, request)?, tenant.into()))
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn ft_publication_binding(
    binding: StepUpActorBinding, form: &str, version: u64, request: &Value,
) -> Result<StepUpIntentBinding, ManagementError> {
    let denied = || ManagementError::forbidden("FT_PUBLICATION_DENIED");
    let mut payload = request.clone();
    if let Some(refs) = payload.as_object_mut().ok_or_else(denied)?.remove("security_references") {
        if !ft_proof_only(&refs, refs["proof_id"].as_str().ok_or_else(denied)?) {
            return Err(denied());
        }
    }
    let bytes = serde_json::to_vec(&payload).map_err(|_| denied())?;
    live_error(StepUpIntentBinding::new(
        binding, "CR-04.form.publish.v1", form, positive_u64(version), &bytes,
    ))
}

// A secondary resource can join without changing the binding version. Pin
// the complete tenant snapshot at challenge, proof and locked consumption.
// The binding command still supports explicitly disconnecting a shared bot.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn disconnect_resources(
    state: &crate::mfa::MfaState, tenant: &str, binding: &str,
) -> Result<Value, ManagementError> {
    let denied = || ManagementError::forbidden("DISCONNECT_RESOURCE_MISMATCH");
    let b = byob_lifecycle::current(state, tenant, binding)?;
    let rows = &state.management_ops.resources;
    let mut snapshot = Vec::new();
    for (id, row) in rows.iter().filter(|(_, r)| r.tenant_id == tenant) {
        if id != &row.resource_id || row.version == 0 {
            return Err(denied());
        }
        snapshot.push((id, row.version, &row.role, &row.state));
    }
    for (id, record) in &state.byob.resources.records {
        if record.target.binding_id == binding && (record.target.project_id != tenant
            || record.target.resource_id != *id || record.target.bot_id != b.bot_id
            || rows.get(id).is_none_or(|row| row.tenant_id != tenant))
        {
            return Err(denied());
        }
    }
    Ok(json!([b.primary_resource_id, snapshot]))
}

/// Reconstructed both at confirmation and consumption from current authority,
/// current target version and the SAME mutation bytes, excluding proof selectors.
pub(crate) fn native_management_intent(
    state: &crate::mfa::MfaState, actor: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork, clock: &crate::identity::store::DbUtc,
    command: &str, request: &Value,
) -> Result<(StepUpIntentBinding, String), ManagementError> {
    if !actor.matches_uow(uow) || !uow.matches_binding(clock.binding())
        || actor.purpose() != crate::identity::session::SessionPurpose::Standard
    { return Err(ManagementError::forbidden("CURRENT_STANDARD_ACTOR_REQUIRED")); }
    live_error(actor.ensure_current(clock.value()))?;
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if matches!(command, owner_transfer::STAGE | owner_transfer::ACCEPT) {
        // Proof and approval references are issued after confirmation. Only
        // accept the selector, exact version and idempotency key at this stage.
        let invalid = || ManagementError::invalid_request("INVALID_OWNER_TRANSFER_INTENT");
        let tenant = actor.tenant_id().ok_or_else(invalid)?;
        let field = if command == owner_transfer::STAGE { "recipient_selector" } else { "transfer_id" };
        let selector = request["input"][field].as_str().ok_or_else(invalid)?;
        let version = request["expected_version"].as_u64().ok_or_else(invalid)?;
        let key = request["idempotency_key"].as_str().ok_or_else(invalid)?;
        if !super::ft_projects::is_personal_project(state, tenant)
            || request != &json!({
                "scope": {"kind":"TENANT","tenant_id":tenant},
                "input": {(field): selector}, "expected_version":version, "idempotency_key":key
            }) {
            return Err(invalid());
        }
        let intent = owner_transfer::intent(state, actor, uow, clock, command, tenant, selector, version, key)?;
        return Ok((intent, tenant.to_owned()));
    }
    let (tenant, target, version) = match command {
        byob_transfer::COMMAND => {
            let (tenant,id,version,_) = byob_transfer::release_target(state,request)?;
            (tenant,id,version)
        }
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        byob_lifecycle::ROTATE | byob_lifecycle::DISCONNECT =>
            byob_lifecycle::target(state, command, request, clock.value().timestamp())?,
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        "CR-01.resource.update.v1" => ft_group_settings::target(state, actor, clock.value().timestamp(), request)?,
        "CR-01.resource.register.v1" => {
            let req: ResourceRegisterRequest = serde_json::from_value(request.clone())
                .map_err(|_|ManagementError::invalid_request("INVALID_RESOURCE_REGISTER_REQUEST"))?;
            let (tenant, _, _) = req.scope.require_tenant_scope()?;
            let home = state.ux_home.projects.get(&tenant).ok_or(ManagementError::not_found("PROJECT_NOT_FOUND"))?;
            let community = state.ux_home.communities.get(&req.input.community_id).ok_or(ManagementError::not_found("COMMUNITY_NOT_FOUND"))?;
            if home.state != HomeProjectState::Active || home.community_id != req.input.community_id || community.tenant_id != tenant {
                return Err(ManagementError::forbidden("COMMUNITY_PROJECT_MISMATCH"));
            }
            let project = state.authority.projects.get(&tenant).ok_or(ManagementError::not_found("PROJECT_NOT_FOUND"))?;
            (tenant.clone(), tenant, project.version)
        }
        "CR-01.custody.intake.v1" | "CR-01.resource.control.verify.v1" => {
            let (tenant, resource, version) = if command == "CR-01.custody.intake.v1" {
                let mut req = byob_lifecycle::intake(state, request)?;
                // This copy is not persisted; the intended token is represented
                // only by the canonical payload digest in the native intent.
                zeroize_string(&mut req.input.token);
                (req.scope.require_tenant_scope()?.0, req.input.resource_id, req.expected_version)
            } else {
                let req: ResourceControlVerifyRequest = serde_json::from_value(request.clone())
                    .map_err(|_|ManagementError::invalid_request("INVALID_RESOURCE_VERIFY_REQUEST"))?;
                (req.scope.require_tenant_scope()?.0, req.input.resource_id, req.expected_version)
            };
            let record = state.management_ops.resources.get(&resource).ok_or(ManagementError::not_found("RESOURCE_NOT_FOUND"))?;
            if record.tenant_id != tenant || record.version != version { return Err(ManagementError::version_conflict("RESOURCE_VERSION_CONFLICT")); }
            (tenant, resource, version)
        }
        "CR-01.binding.stage.v1" => {
            let req = parse_live_binding_stage(request)?;
            let tenant = req.scope.require_tenant_scope()?.0;
            validate_live_stage_data(state, actor, clock, &tenant, &req)?;
            (tenant, req.input.custody_receipt_id, req.input.expected_receipt_version)
        }
        "CR-01.binding.activate.v1" => {
            let req: BindingActivateRequest = serde_json::from_value(request.clone())
                .map_err(|_|ManagementError::invalid_request("INVALID_BINDING_ACTIVATE_REQUEST"))?;
            if req.input.intent != "BINDING" { return Err(ManagementError::forbidden("LIVE_BINDING_INTENT_REQUIRED")); }
            let tenant = req.scope.require_tenant_scope()?.0;
            let binding = req.input.binding_id.ok_or(ManagementError::invalid_request("BINDING_ID_REQUIRED"))?;
            let row = state.management_ops.bindings.get(&binding).ok_or(ManagementError::not_found("BINDING_NOT_FOUND"))?;
            if row.project_id != tenant || row.version != req.expected_version { return Err(ManagementError::version_conflict("BINDING_VERSION_CONFLICT")); }
            (tenant, binding, row.version)
        }
        _ => return Err(ManagementError::invalid_request("UNSUPPORTED_NATIVE_ASSURANCE_COMMAND")),
    };
    if actor.tenant_id() != Some(tenant.as_str()) { return Err(ManagementError::forbidden("CURRENT_TENANT_SESSION_REQUIRED")); }
    live_error(crate::byob::binding::authorize_owner(&state.authority, actor, uow, &tenant, clock.value()))?;
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if request.get("security_references").is_none() && tenant.starts_with("ft-project-")
        && std::env::var("GENEZIS_FT_PROFILE").as_deref() == Ok("operator-v1")
    {
        ft_connection_actor(state, actor, &tenant, clock.value().timestamp())?;
        ft_connection_target(state, command, &tenant, request)?;
    }
    let mut payload = request.clone();
    payload.as_object_mut().ok_or(ManagementError::invalid_request("INVALID_NATIVE_MUTATION"))?.remove("security_references");
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if command == byob_lifecycle::DISCONNECT {
        payload["disconnect_resources"] = disconnect_resources(state, &tenant, &target)?;
    }
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if command == "CR-01.resource.control.verify.v1"
        && super::ft_projects::is_personal_project(state, &tenant)
        && std::env::var("GENEZIS_FT_PROFILE").as_deref() == Ok("operator-v1")
    {
        if let Some(b) = state.byob.bindings.values().find(|b| b.project_id == tenant
            && b.primary_resource_id == target && b.status == ByobBindingStatus::Active)
        {
            payload["active_primary_pin"] = json!([b.id, b.version, b.epoch, b.credential_epoch,
                b.bot_id, b.ownership_epoch, b.custody_receipt_id]);
        }
    }
    if command == "CR-01.custody.intake.v1" {
        if let Some(id) = request["input"]["recheck_binding_id"].as_str() {
            let b = byob_lifecycle::staged(state, &tenant, id, &target)?;
            payload["staged_pin"] = json!([b.version,b.custody_receipt_id]);
        }
    }
    // Bind approval to the resolved staged candidate or the exact saved release.
    if command == byob_transfer::COMMAND {
        let (_,_,_,id) = byob_transfer::release_target(state,request)?;
        payload["resolved_target"] = json!(id);
    } else if command == "CR-01.binding.activate.v1" {
        if let Some(t) = byob_transfer::pending(state,&target) {
            payload["release"] = json!([t.id,t.version]);
        }
    }
    let mut bytes = serde_json::to_vec(&payload).map_err(|_|ManagementError::invalid_request("INVALID_NATIVE_MUTATION"))?;
    if let Some(Value::String(raw)) = payload.pointer_mut("/input/token") { zeroize_string(raw); }
    let binding = live_error(StepUpActorBinding::from_actor(actor))?;
    let intent = live_error(StepUpIntentBinding::new(binding, command, &target, positive_u64(version), &bytes));
    bytes.fill(0);
    Ok((intent?, tenant))
}

fn ensure_native_management_target(
    state: &crate::mfa::MfaState, actor: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork, clock: &crate::identity::store::DbUtc,
    intent: &StepUpIntentBinding,
) -> Result<(), ManagementError> {
    if !actor.matches_uow(uow) || !uow.matches_binding(clock.binding()) {
        return Err(ManagementError::forbidden("CURRENT_STANDARD_ACTOR_REQUIRED"));
    }
    live_error(actor.ensure_current(clock.value()))?;
    if intent.actor != live_error(StepUpActorBinding::from_actor(actor))? { return Err(ManagementError::forbidden("APPROVAL_ACTOR_CHANGED")); }
    let tenant = actor.tenant_id().ok_or(ManagementError::forbidden("CURRENT_TENANT_SESSION_REQUIRED"))?;
    live_error(crate::byob::binding::authorize_owner(&state.authority, actor, uow, tenant, clock.value()))?;
    let version = match intent.action.as_str() {
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        owner_transfer::STAGE if super::ft_projects::is_personal_project(state, tenant) => {
            let revision = state.authority.projects.get(tenant).map(|p| p.version)
                .ok_or(ManagementError::forbidden("APPROVAL_TARGET_CHANGED"))?;
            // Consumption rederives the full intent including the member epoch.
            if !state.authority.membership(tenant, &intent.target_id).is_some_and(|member|
                member.status == crate::authority::model::Status::Active
                    && member.role != crate::authority::model::Role::Owner)
            {
                return Err(ManagementError::forbidden("APPROVAL_TARGET_CHANGED"));
            }
            Some(revision)
        }
        "CR-01.resource.register.v1" if intent.target_id == tenant => state.authority.projects.get(tenant).map(|p|p.version),
        "CR-01.custody.intake.v1" | "CR-01.resource.control.verify.v1" => state.management_ops.resources.get(&intent.target_id).filter(|r|r.tenant_id==tenant).map(|r|r.version),
        "CR-01.binding.stage.v1" => state.byob.custody_receipts.get(&intent.target_id)
            .filter(|r| r.binding_id.is_none() && r.view.tenant_id==tenant
                && r.view.actor_subject_id==actor.subject_id() && r.view.actor_session_id==actor.session_id()
                && r.view.audience==actor.audience() && r.view.identity_epoch==actor.epochs().identity.to_string()
                && r.view.session_epoch==actor.epochs().session.to_string()
                && clock.value().timestamp() >= r.view.issued_at && clock.value().timestamp() < r.view.expires_at)
            .map(|r|r.version),
        byob_transfer::COMMAND | byob_lifecycle::ROTATE | byob_lifecycle::DISCONNECT |
        "CR-01.binding.activate.v1" => state.management_ops.bindings.get(&intent.target_id).filter(|r|r.project_id==tenant).map(|r|r.version),
        _ => None,
    }.ok_or(ManagementError::forbidden("APPROVAL_TARGET_CHANGED"))?;
    if intent.target_version != positive_u64(version) { return Err(ManagementError::version_conflict("APPROVAL_TARGET_CHANGED")); }
    Ok(())
}

/// Actual factor-backed native assurance. Native StepUp consumption requires an
/// independent approved reviewer; no body flag suppresses this native invariant.
pub(crate) fn apply_native_standard_assurance(
    state: &mut crate::mfa::MfaState, actor: &crate::mfa::shared::VerifiedActor,
    reviewer: &crate::mfa::shared::VerifiedActor, executing: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork, clock: &crate::identity::store::DbUtc,
    trust: &dyn NativeStandardReviewTrust, command: NativeStandardAssuranceCommand,
) -> Result<Value, ManagementError> {
    if !reviewer.matches_uow(uow) || !executing.matches_uow(uow)
        || reviewer.subject_id() == actor.subject_id() || reviewer.audience() != actor.audience()
    { return Err(ManagementError::forbidden("INDEPENDENT_CURRENT_REVIEWER_REQUIRED")); }
    live_error(trust.ensure_current(actor, reviewer, uow, clock))?;
    live_error(reviewer.ensure_current(clock.value()))?;
    live_error(executing.ensure_current(clock.value()))?;
    let expected = if matches!(&command, NativeStandardAssuranceCommand::Approve{..}) { reviewer } else { actor };
    if executing.subject_id() != expected.subject_id() || executing.session_id() != expected.session_id()
        || executing.audience() != expected.audience()
    { return Err(ManagementError::forbidden("EXECUTING_SESSION_MISMATCH")); }
    let now = clock.value();
    let expires = actor.not_after().min(reviewer.not_after());
    match command {
        NativeStandardAssuranceCommand::Confirm { command_id, request } => {
            let (intent, _) = native_management_intent(state, actor, uow, clock, &command_id, &request)?;
            let confirmation = live_error(state.step_up.confirm_action(actor, intent.clone(), expires, now))?;
            let challenge = live_error(state.step_up.begin(actor, &confirmation.id, &intent, expires, now))?;
            Ok(json!({"intent_id":confirmation.id,"challenge_id":challenge.id,"expires_at":challenge.expires_at,"next_action":"PROVE"}))
        }
        NativeStandardAssuranceCommand::Prove { command_id, request, challenge_id, factor_id, credential } => {
            let (intent, _) = native_management_intent(state, actor, uow, clock, &command_id, &request)?;
            let proof = live_error(state.step_up.issue_proof(actor, &intent, &state.factors, &challenge_id, &factor_id, &credential.0, expires, now))?;
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            if command_id == owner_transfer::ACCEPT {
                // Acceptance consumes the owner's already approved offer and
                // the recipient's own fresh proof, never a second owner approval.
                return Ok(json!({"reference_id":proof.id,"proof_id":proof.id,
                    "intent_id":proof.confirmation_id,"expires_at":proof.expires_at,
                    "state":"ACTIVE","next_action":"PROCEED"}));
            }
            let approval = live_error(state.step_up.request_approval(actor, reviewer, &intent, expires, now))?;
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            byob_transfer::details::remember(state, actor, uow, clock, &approval.id, &request)?;
            Ok(json!({"reference_id":proof.id,"proof_id":proof.id,"intent_id":proof.confirmation_id,"approval_id":approval.id,"expires_at":proof.expires_at,"state":"ACTIVE","approval_status":"PENDING","next_action":"APPROVE"}))
        }
        NativeStandardAssuranceCommand::Approve { approval_id, credential } => {
            // Reviewer approves the already confirmed native intent, never receives
            // the owner's custody token. Consumption rehashes the exact mutation.
            let row = state.step_up.approvals.get(&approval_id).ok_or(ManagementError::not_found("APPROVAL_NOT_FOUND"))?;
            ensure_native_management_target(state, actor, uow, clock, &row.intent)?;
            let binding = live_error(StepUpActorBinding::from_actor(reviewer))?;
            let row = live_error(state.step_up.decide_approval(reviewer, &binding, &state.factors, &approval_id, trust.reviewer_factor_id(), &credential.0, true, expires, now))?;
            Ok(json!({"approval_id":row.id,"state":"APPROVED","next_action":"PROCEED"}))
        }
    }
}

/// Private one-call capability derived ONLY from actual native consumption.
/// It is never serialized, stored as a fixture proof or constructed by a DTO.
struct NativeManagementConsumption {
    subject: String, session: String, tenant: String, command: String, receipt: String,
}
impl NativeManagementConsumption {
    fn check(&self, actor: &ActorContext<'_>, command: &str, tenant: &str) -> Result<(), ManagementError> {
        if self.subject != actor.subject_id || self.session != actor.session_id || self.tenant != tenant
            || self.command != command || self.receipt != actor.correlation_id
        { return Err(ManagementError::forbidden("NATIVE_ASSURANCE_CONSUMPTION_MISMATCH")); }
        Ok(())
    }
}
fn consume_native_management_assurance(
    state: &mut crate::mfa::MfaState, actor: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork, clock: &crate::identity::store::DbUtc,
    command: &str, request: &Value, receipt: &str,
) -> Result<NativeManagementConsumption, ManagementError> {
    let (intent, tenant) = native_management_intent(state, actor, uow, clock, command, request)?;
    let refs: WireSecurityReferences = serde_json::from_value(request.get("security_references").cloned().unwrap_or(Value::Null))
        .map_err(|_|ManagementError::forbidden("NATIVE_SECURITY_REFERENCES_REQUIRED"))?;
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if let Some(proof) = refs.proof_id.as_deref().filter(|id| id.starts_with("ftc-")) {
        // Check wire shape too: Option alone treats an explicit null as absent.
        if !ft_proof_only(&request["security_references"], proof) || !is_valid_opaque_id(receipt) {
            return Err(ManagementError::forbidden("FT_CONNECTION_DENIED"));
        }
        let now = clock.value().timestamp();
        ft_connection_actor(state, actor, &tenant, now)?;
        ft_connection_target(state, command, &tenant, request)?;
        super::ft_connection::consume(state, actor, &intent, proof, now).map_err(|code| match code {
            "FT_CONNECTION_CONFLICT" => ManagementError::version_conflict("FT_CONNECTION_CONFLICT"),
            "FT_CONNECTION_INVALID" => ManagementError::invalid_request("FT_CONNECTION_INVALID"),
            _ => ManagementError::forbidden("FT_CONNECTION_DENIED"),
        })?;
        return Ok(NativeManagementConsumption {
            subject: actor.subject_id().into(), session: actor.session_id().into(),
            tenant, command: command.into(), receipt: receipt.into(),
        });
    }
    let approval = refs.approval_ids.as_ref().filter(|v|v.len()==1).and_then(|v|v.first()).map(String::as_str)
        .ok_or(ManagementError::forbidden("ONE_NATIVE_APPROVAL_REQUIRED"))?;
    live_error(state.step_up.consume_for_mutation(actor, &intent, &state.factors, refs.proof_id.as_deref(), Some(approval), receipt, clock.value()))?;
    Ok(NativeManagementConsumption { subject: actor.subject_id().into(), session: actor.session_id().into(), tenant, command: command.into(), receipt: receipt.into() })
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
fn ft_resource_growth_error(error: super::portal::PortalError) -> ManagementError {
    let mut denied = ManagementError::forbidden("FT_RESOURCE_QUOTA_EXCEEDED");
    if error.status == 403 && error.code == "QUOTA_EXCEEDED" {
        denied.contract_code = "QUOTA_EXCEEDED";
    }
    denied
}

#[cfg(all(test, feature = "ft-provisioning", target_os = "linux"))]
#[test]
fn ft_resource_growth_preserves_only_quota_code() {
    use super::portal::PortalError;

    let error = ft_resource_growth_error(PortalError::quota_exceeded(0, 2, 2));
    assert_eq!(error.status, 403);
    assert_eq!(
        error.to_error_envelope("test"),
        json!({"code":"QUOTA_EXCEEDED","correlation_id":"test","retryable":false})
    );
    assert_eq!(
        ft_resource_growth_error(PortalError::forbidden("INTERNAL")),
        ManagementError::forbidden("FT_RESOURCE_QUOTA_EXCEEDED")
    );
}

/// S1 routes CR-01.resource.register.v1 here after actual Tenant admission. Same
/// primary locked MFA/UOW, persist DATA/audit/receipt together or roll back all.
/// mutation_receipt is the actual write_op ID minted before calling, not corr.
pub(crate) fn handle_live_resource_register(
    state: &mut crate::mfa::MfaState, actor: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork, clock: &crate::identity::store::DbUtc,
    request: &Value, mutation_receipt: &str,
) -> Result<ManagementOutcome, ManagementError> {
    let native = consume_native_management_assurance(state, actor, uow, clock, "CR-01.resource.register.v1", request, mutation_receipt)?;
    let context = ActorContext { subject_id:actor.subject_id(), session_id:actor.session_id(), purpose:"STANDARD",
        now_secs:clock.value().timestamp(), session_expires_at_secs:actor.not_after().timestamp(), correlation_id:mutation_receipt };
    let growth = Ok(());
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    let growth = if native.tenant.starts_with("ft-project-")
        && std::env::var("GENEZIS_FT_PROFILE").as_deref() == Ok("operator-v1")
    {
        use super::portal::plans::ft::{Growth, check_growth};
        check_growth(state, &native.tenant, context.now_secs, Growth::RegisterResource)
            .map_err(ft_resource_growth_error)
    } else { growth };
    let outcome = handle_resource_register_inner(&mut state.authority, &mut state.management_ops, &mut state.step_up, &context, request, Some(&native), growth)?;
    let resource_id = outcome.envelope.pointer("/result/resource_id").and_then(Value::as_str).ok_or(ManagementError::invalid_state("REGISTERED_RESOURCE_RESULT_MISSING"))?;
    sync_native_resource_projection(state, &native.tenant, resource_id)?;
    Ok(outcome)
}

fn parse_live_binding_stage(request: &Value) -> Result<LiveBindingStageRequest, ManagementError> {
    let req: LiveBindingStageRequest = serde_json::from_value(request.clone())
        .map_err(|_|ManagementError::invalid_request("INVALID_LIVE_BINDING_STAGE_REQUEST"))?;
    if !is_valid_opaque_id(&req.request_id) || !is_valid_opaque_id(&req.idempotency_key)
        || !is_valid_opaque_id(&req.input.resource_id) || !is_valid_opaque_id(&req.input.custody_receipt_id)
        || req.expected_version == 0 || req.input.expected_receipt_version == 0
    { return Err(ManagementError::invalid_request("INVALID_LIVE_BINDING_STAGE_FIELDS")); }
    Ok(req)
}

/// These are current DATA consistency checks, not a seal/authority constructor.
/// The live mutation below additionally resolves actual private custody bytes.
fn validate_live_stage_data(
    state: &crate::mfa::MfaState, actor: &crate::mfa::shared::VerifiedActor,
    clock: &crate::identity::store::DbUtc, tenant: &str, req: &LiveBindingStageRequest,
) -> Result<(), ManagementError> {
    let resource = state.management_ops.resources.get(&req.input.resource_id)
        .ok_or(ManagementError::not_found("RESOURCE_NOT_FOUND"))?;
    let authority_resource = state.authority.resources.get(&req.input.resource_id)
        .ok_or(ManagementError::not_found("RESOURCE_NOT_FOUND"))?;
    let project = state.authority.projects.get(tenant).ok_or(ManagementError::not_found("PROJECT_NOT_FOUND"))?;
    if project.status != ProjectStatus::Active || project.owner_subject_id != actor.subject_id()
        || project.ownership_epoch == 0 || resource.tenant_id != tenant || resource.role != "PRIMARY"
        || resource.state != "STAGED" || authority_resource.project_id != tenant
        || authority_resource.status != ResourceStatus::Staged
    { return Err(ManagementError::forbidden("LIVE_STAGE_RESOURCE_PROJECT_MISMATCH")); }
    if resource.version != req.expected_version { return Err(ManagementError::version_conflict("RESOURCE_VERSION_CONFLICT")); }
    let saved = state.byob.custody_receipts.get(&req.input.custody_receipt_id)
        .ok_or(ManagementError::not_found("CUSTODY_RECEIPT_NOT_FOUND"))?;
    let projection = state.management_ops.custody_receipts.get(&req.input.custody_receipt_id)
        .ok_or(ManagementError::not_found("CUSTODY_RECEIPT_NOT_FOUND"))?;
    let view = &saved.view;
    if saved.version != req.input.expected_receipt_version || saved.binding_id.is_some() {
        return Err(ManagementError::version_conflict("CUSTODY_RECEIPT_VERSION_CONFLICT"));
    }
    if view.receipt_id != req.input.custody_receipt_id || view.tenant_id != tenant
        || view.actor_subject_id != actor.subject_id() || view.actor_session_id != actor.session_id()
        || view.audience != actor.audience() || view.identity_epoch != actor.epochs().identity.to_string()
        || view.session_epoch != actor.epochs().session.to_string()
        || projection.tenant_id != tenant || projection.resource_id != req.input.resource_id
        || projection.bot_id != view.bot_id || projection.receipt_state != "STORED"
        || !projection.receipt_usable || !projection.binding_id.is_empty()
        || projection.receipt_version != saved.version
    { return Err(ManagementError::forbidden("LIVE_STAGE_CUSTODY_MISMATCH")); }
    if clock.value().timestamp() < view.issued_at || clock.value().timestamp() >= view.expires_at {
        return Err(ManagementError::challenge_expired("CUSTODY_RECEIPT_EXPIRED"));
    }
    Ok(())
}

/// S1 routes genuine CR-01.binding.stage.v1 here. Mint mutation_receipt BEFORE
/// call; write all native/MFA/projection/audit state using SAME receipt/UOW or
/// roll back all. No legacy proof handoff, fixture audience or assumed rights.
pub(crate) fn handle_live_binding_stage(
    state: &mut crate::mfa::MfaState, actor: &crate::mfa::shared::VerifiedActor,
    uow: &crate::identity::store::IdentityUnitOfWork, clock: &crate::identity::store::DbUtc,
    custody: &crate::byob::custody::PrivateCustody, provider: &crate::byob::resources::LiveResourceProvider,
    request: &Value, mutation_receipt: &str,
) -> Result<ManagementOutcome, ManagementError> {
    let req = parse_live_binding_stage(request)?;
    let tenant = req.scope.require_tenant_scope()?.0;
    // Rebuild canonical native intent/current authority before touching custody.
    let _ = native_management_intent(state, actor, uow, clock, "CR-01.binding.stage.v1", request)?;
    let receipt = live_error(custody.resolve(&req.input.custody_receipt_id, actor, uow, &tenant, clock))?;
    let saved = state.byob.custody_receipts.get(&req.input.custody_receipt_id)
        .ok_or(ManagementError::not_found("CUSTODY_RECEIPT_NOT_FOUND"))?;
    if &saved.view != receipt.view() { return Err(ManagementError::forbidden("PRIVATE_CUSTODY_RECEIPT_MISMATCH")); }
    let plan = live_error(crate::byob::binding::plan_mutation(
        &state.byob, &state.authority, actor, uow,
        crate::byob::binding::BindingMutation::Stage {
            project_id: tenant.clone(), resource_id: req.input.resource_id.clone(),
            custody_receipt_id: req.input.custody_receipt_id.clone(),
            expected_receipt_version: req.input.expected_receipt_version,
        }, &receipt, &provider.verifying_key(), clock,
    ))?;
    let _consumed = consume_native_management_assurance(state, actor, uow, clock, "CR-01.binding.stage.v1", request, mutation_receipt)?;
    let _view = live_error(crate::byob::binding::apply_plan(
        &mut state.byob, &state.authority, actor, uow, plan, &receipt, &provider.verifying_key(), clock,
    ))?;
    let saved = state.byob.custody_receipts.get(&req.input.custody_receipt_id)
        .ok_or(ManagementError::not_found("CUSTODY_RECEIPT_NOT_FOUND"))?;
    let receipt_version = saved.version;
    let id = saved.binding_id.as_deref().ok_or(ManagementError::invalid_state("NATIVE_BINDING_RESULT_MISSING"))?;
    let binding = state.byob.bindings.get(id).ok_or(ManagementError::not_found("BINDING_NOT_FOUND"))?.clone();
    // Resolves/MAC-checks private receipt and parses actual LIVE token bytes.
    // A synthetic receipt/token cannot enter this live path. No network here.
    drop(live_error(custody.prepare_live_candidate(&binding, actor, uow, clock))?);
    if state.management_ops.bindings.contains_key(&binding.id) { return Err(ManagementError::invalid_state("BINDING_ALREADY_PROJECTED")); }
    state.management_ops.bindings.insert(binding.id.clone(), BotBindingRecord {
        binding_id:binding.id.clone(), project_id:binding.project_id.clone(), bot_id:binding.bot_id.clone(),
        primary_resource_id:binding.primary_resource_id.clone(), custody_receipt_id:binding.custody_receipt_id.clone(),
        binding_state:"STAGED".into(), binding_epoch:binding.epoch, credential_epoch:binding.credential_epoch,
        version:binding.version, rights:Vec::new(), guard_capable:false, guard_assigned:false,
        checked_at:None, external_state:"UNVERIFIED".into(), created_at_secs:binding.created_at,
        updated_at_secs:clock.value().timestamp(),
    });
    let projection = state.management_ops.custody_receipts.get_mut(&req.input.custody_receipt_id)
        .ok_or(ManagementError::not_found("CUSTODY_RECEIPT_NOT_FOUND"))?;
    projection.binding_id = binding.id.clone();
    projection.receipt_version = receipt_version;
    let context = ActorContext { subject_id:actor.subject_id(), session_id:actor.session_id(), purpose:"STANDARD",
        now_secs:clock.value().timestamp(), session_expires_at_secs:actor.not_after().timestamp(), correlation_id:mutation_receipt };
    let operation = record_operation(&mut state.management_ops, &tenant, Some(&binding.primary_resource_id),
        "CR-01.binding.stage.v1", &context, "SUCCEEDED", "STAGED", "UNVERIFIED", None,
        "Binding staged from current private custody receipt and native assurance.", "BINDING_STAGED");
    let result = json!({"binding_id":binding.id,"version":binding.version,"state":"STAGED","bot_id":binding.bot_id,
        "binding_epoch":binding.epoch,"credential_epoch":binding.credential_epoch,"operation_id":operation,
        "custody_receipt_id":binding.custody_receipt_id,"receipt_version":receipt_version,
        "resource_id":binding.primary_resource_id,"resource_version":req.expected_version});
    Ok(ManagementOutcome { envelope:wrap_ok(&req.request_id,result,mutation_receipt), mutated:true, upgrade_bootstrap_session:false })
}

fn sync_native_resource_projection(state: &mut crate::mfa::MfaState, tenant: &str, resource_id: &str) -> Result<(), ManagementError> {
    let resource = state.management_ops.resources.get(resource_id).ok_or(ManagementError::not_found("RESOURCE_NOT_FOUND"))?;
    let home = state.ux_home.projects.get_mut(tenant).ok_or(ManagementError::not_found("PROJECT_NOT_FOUND"))?;
    if resource.tenant_id != tenant || home.community_id != resource.community_id { return Err(ManagementError::forbidden("COMMUNITY_PROJECT_MISMATCH")); }
    if resource.role == "PRIMARY" {
        let community = state.ux_home.communities.get_mut(&resource.community_id).ok_or(ManagementError::not_found("COMMUNITY_NOT_FOUND"))?;
        if community.tenant_id != tenant { return Err(ManagementError::forbidden("COMMUNITY_PROJECT_MISMATCH")); }
        community.primary_resource_id = Some(resource_id.into());
        home.resource_setup = Some(ResourceSetupRecord { community_id:resource.community_id.clone(), community_version:1,
            primary_resource_id:resource_id.into(), resource_version:resource.version });
    }
    Ok(())
}

#[cfg(all(test, feature = "ft-provisioning", target_os = "linux"))]
mod ft_connection_tests {
    use super::*;

    #[test]
    fn ticket_delegation_requires_explicit_project_moderator_read() {
        for action in [
            Action::TicketAssign, Action::TicketReview, Action::TicketReply,
            Action::TicketEscalate, Action::TicketResolve, Action::TicketClose, Action::TicketReopen,
        ] {
            let name = action.as_str();
            let caps = ["ticket.read".to_owned(), name.to_owned()];
            let resolve = |tenant, role, resource| invitation_action(name, tenant, role, resource, &caps);
            assert_eq!(resolve("ft-project-a", "MODERATOR", None), Some(action));
            assert_eq!(resolve("ft-project-a", "MEMBER", None), None);
            assert_eq!(resolve("ft-project-a", "MODERATOR", Some("group")), None);
            assert_eq!(resolve("other", "MODERATOR", None), None);
            assert_eq!(invitation_action(name, "ft-project-a", "MODERATOR", None, &caps[1..]), None);
            assert!(!is_known_capability(name));
            assert_eq!(action_for_capability_name(name), None);
        }
    }

    #[test]
    fn proof_wire_is_exclusive() {
        let proof = "ftc-specific";
        assert!(ft_proof_only(&json!({"proof_id": proof}), proof));
        for refs in [
            json!({"proof_id": proof, "approval_ids": null}),
            json!({"proof_id": proof, "approval_ids": []}),
            json!({"proof_id": proof, "approval_ids": ["other"]}),
            json!({"proof_id": proof, "jit_id": null}),
            json!({"proof_id": "step-proof"}),
        ] {
            assert!(!ft_proof_only(&refs, proof));
        }
    }

    #[test]
    fn secondary_registration_requires_matching_active_binding() {
        let mut state = crate::mfa::MfaState::default();
        let tenant = "ft-project-test";
        state.authority.projects.insert(tenant.into(), Project {
            id: tenant.into(), owner_subject_id: "owner".into(), ownership_epoch: 1,
            version: 2, status: ProjectStatus::Active,
        });
        state.management_ops.resources.insert("r".into(), ManagedResourceRecord {
            resource_id:"r".into(), tenant_id:tenant.into(), community_id:"c".into(),
            name:"primary".into(), resource_type:"GROUP".into(), kind:"TELEGRAM_GROUP".into(),
            role:"PRIMARY".into(), state:"ACTIVE".into(), provider_chat_id:Some("-10".into()),
            can_invite_users:Some(true), is_administrator:Some(true), evidence_id:Some("e".into()),
            reason_code:Some("LIVE_TELEGRAM_ADMIN_OBSERVED".into()), observed_at:Some("2025-01-01T00:00:00Z".into()),
            guard_capability:"CAPABLE".into(), guard_assignment:"UNASSIGNED".into(),
            version:2, created_at_secs:1, updated_at_secs:2,
        });
        let request = json!({"scope":{"kind":"TENANT","tenant_id":tenant},
            "expected_version":2,"input":{"resource_type":"GROUP","community_id":"c"}});
        let check = |s: &crate::mfa::MfaState, q: &Value| ft_connection_target(s, "CR-01.resource.register.v1", tenant, q);
        assert!(check(&state, &request).is_err());
        state.byob.bindings.insert("b".into(), ByobBotBinding {
            id:"b".into(), project_id:tenant.into(), bot_id:"bot".into(), primary_resource_id:"r".into(),
            version:2, epoch:1, credential_epoch:1, status:ByobBindingStatus::Active,
            custody_receipt_id:"receipt".into(), staged_by:"owner".into(), audience:"a".into(),
            ownership_epoch:1, created_at:1, activated_at:Some(2), control_evidence_id:Some("e".into()),
        });
        state.management_ops.bindings.insert("b".into(), BotBindingRecord {
            binding_id:"b".into(), project_id:tenant.into(), bot_id:"bot".into(), primary_resource_id:"r".into(),
            custody_receipt_id:"receipt".into(), binding_state:"ACTIVE".into(), binding_epoch:1,
            credential_epoch:1, version:2, rights:vec![], guard_capable:true, guard_assigned:false,
            checked_at:None, external_state:"OBSERVED_ONLY".into(), created_at_secs:1, updated_at_secs:2,
        });
        assert!(check(&state, &request).is_ok());
        let original = disconnect_resources(&state, tenant, "b").unwrap();
        assert!(disconnect_resources(&state, "ft-project-other", "b").is_err());
        let mut secondary = state.management_ops.resources["r"].clone();
        secondary.resource_id = "secondary".into();
        secondary.role = "SECONDARY".into();
        state.management_ops.resources.insert("secondary".into(), secondary);
        assert_ne!(disconnect_resources(&state, tenant, "b").unwrap(), original);
        state.management_ops.resources.remove("secondary");
        state.management_ops.resources.get_mut("r").unwrap().version += 1;
        assert_ne!(disconnect_resources(&state, tenant, "b").unwrap(), original);
        assert_eq!(state.authority.projects[tenant].owner_subject_id, "owner");
        assert_eq!(state.management_ops.bindings["b"].binding_state, "ACTIVE");
        let mut foreign = request.clone();
        foreign["input"]["community_id"] = json!("other");
        assert!(check(&state, &foreign).is_err());
        state.byob.bindings.get_mut("b").unwrap().status = ByobBindingStatus::Staged;
        assert!(check(&state, &request).is_err());
    }

    #[test]
    fn group_registration_pins_current_authority_version_and_scope() {
        let mut state = crate::mfa::MfaState::default();
        let tenant = "ft-project-test";
        state.authority.projects.insert(tenant.into(), Project {
            id: tenant.into(), owner_subject_id: "owner".into(), ownership_epoch: 1,
            version: 2, status: ProjectStatus::Active,
        });
        let request = json!({"scope":{"kind":"TENANT","tenant_id":tenant},
                             "expected_version":2,"input":{"resource_type":"GROUP"}});
        let check = |q: &Value| ft_connection_target(&state, "CR-01.resource.register.v1", tenant, q);
        assert!(check(&request).is_ok());
        for (field, value) in [
            ("/expected_version", json!(1)), ("/input/resource_type", json!("CHANNEL")),
            ("/scope/tenant_id", json!("ft-project-other")),
        ] {
            let mut invalid = request.clone();
            *invalid.pointer_mut(field).unwrap() = value;
            assert!(check(&invalid).is_err());
        }
        for command in ["CR-01.binding.transfer.v1", "CR-01.binding.rotate.v1", "CR-01.binding.disconnect.v1"] {
            assert!(ft_connection_target(&state, command, tenant, &request).is_err());
        }
    }
}

#[cfg(test)]
mod native_first_owner_tests {
    use super::*;
    use crate::mfa::factors::{ActorBinding, EnrollmentPurpose, EnrollmentStatus, FactorState};
    #[test]
    fn command_union_rejects_reviewer_enrollment_and_client_selected_reviewer() {
        assert!(
            serde_json::from_value::<NativeFirstOwnerCommand>(
                json!({"op":"enroll_reviewer","credential":"private-fixture-only"})
            )
            .is_err()
        );
        assert!(serde_json::from_value::<NativeFirstOwnerCommand>(json!({"op":"review_first","credential":"private-fixture-only","reviewer_id":"client-chosen"})).is_err());
        assert!(serde_json::from_value::<NativeFirstOwnerCommand>(json!({"op":"activate","project_id":"p","enrollment_id":"e","proof_id":"proof","approval_id":"approval","role":"owner"})).is_err());
        assert!(serde_json::from_value::<NativeFirstOwnerCommand>(json!({"op":"activate","project_id":"p","enrollment_id":"e","proof_id":"proof","approval_id":"approval"})).is_ok());
    }
    #[test]
    fn declared_preinstalled_factor_fixture_still_verifies_reviewer_and_enrolls_owner() {
        use sha2::{Digest, Sha256};
        // Explicit permitted CI INITIAL STATE; not deployment provisioning and not
        // a shortcut for the operations below. Registry/nomination/UOW are NOT proved
        // by this domain-only test and require S1/integrated functional CI.
        let id = "preinstalled-reviewer-factor";
        let credential = "b08-isolated-preinstalled-credential";
        let mut h = Sha256::new();
        h.update(b"DEV11_SYNTHETIC_FACTOR_V1\0");
        h.update((id.len() as u64).to_be_bytes());
        h.update(id.as_bytes());
        h.update(credential.as_bytes());
        let digest: [u8; 32] = h.finalize().into();
        let fixture = json!({"admissions":{},"enrollments":{},"challenges":{},"proofs":{},"factors":{id:{"id":id,"subject":"reviewer","audience":"b08-fixture","status":"ACTIVE","credential_digest":digest}}});
        let mut factors: FactorState = serde_json::from_value(fixture).unwrap();
        let owner = ActorBinding::new(
            "owner",
            "owner-session",
            "b08-fixture",
            1,
            EnrollmentPurpose::BootstrapRestricted,
        )
        .unwrap();
        let reviewer = ActorBinding::new(
            "reviewer",
            "reviewer-session",
            "b08-fixture",
            1,
            EnrollmentPurpose::Standard,
        )
        .unwrap();
        assert!(
            factors
                .verify_credential(&reviewer, id, "wrong-credential")
                .is_err()
        );
        factors
            .verify_credential(&reviewer, id, credential)
            .unwrap();
        assert!(
            factors
                .issue_first(&owner, &owner, "fixture-final-nomination", 1000, 100)
                .is_err()
        );
        let admission = factors
            .issue_first(&owner, &reviewer, "fixture-final-nomination", 1000, 100)
            .unwrap();
        let start = factors.begin(&owner, &admission, None, 100).unwrap();
        assert!(
            factors
                .complete(
                    &owner,
                    &start.enrollment_id,
                    "wrong-challenge",
                    "owner-private-fixture-credential",
                    None,
                    100
                )
                .is_err()
        );
        let factor = factors
            .complete(
                &owner,
                &start.enrollment_id,
                &start.challenge,
                "owner-private-fixture-credential",
                None,
                100,
            )
            .unwrap();
        assert_eq!(
            factors.enrollment(&start.enrollment_id).unwrap().status,
            EnrollmentStatus::Verified
        );
        factors
            .verify_credential(&owner, &factor, "owner-private-fixture-credential")
            .unwrap();
        assert!(
            factors
                .verify_credential(&owner, &factor, "wrong-owner-credential")
                .is_err()
        );
    }
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
mod ft_group_settings {
    use super::*;
    use crate::core_ops::{
        entry::model::{EntryMode, EntryPolicyState, ResourceKind, TriState},
        spaces::{
            authz,
            model::{PolicyRevisionState, SpaceCapability, SpaceKind},
        },
    };
    const CMD: &str = "CR-01.resource.update.v1";
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Configure {
        request_id: String,
        idempotency_key: String,
        expected_version: u64,
        scope: WireScope,
        input: Settings,
        #[serde(default, rename = "security_references")]
        _refs: Option<WireSecurityReferences>,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Settings {
        intent: String,
        resource_id: String,
        name: String,
        entry_mode: String,
        initial_space_ids: Vec<String>,
        expected_policy_revision: u64,
    }
    fn denied() -> ManagementError {
        ManagementError::forbidden("FT_RESOURCE_CONFIGURE_DENIED")
    }
    fn conflict() -> ManagementError {
        ManagementError::version_conflict("FT_RESOURCE_CONFIGURE_CONFLICT")
    }
    fn parse(request: &Value) -> Result<Configure, ManagementError> {
        let req: Configure = serde_json::from_value(request.clone())
            .map_err(|_| ManagementError::invalid_request("INVALID_RESOURCE_UPDATE_REQUEST"))?;
        let i = &req.input;
        if i.intent != "CONFIGURE"
            || !is_valid_name(&i.name)
            || i.name.chars().count() > 120
            || !is_valid_opaque_id(&req.request_id)
            || !is_valid_opaque_id(&req.idempotency_key)
            || !is_valid_opaque_id(&i.resource_id)
            || req.expected_version == 0
            || i.expected_policy_revision == 0
            || !matches!(i.entry_mode.as_str(), "STRICT" | "FLEXIBLE")
            || i.initial_space_ids.len() > 100
            || i.initial_space_ids.iter().collect::<BTreeSet<_>>().len()
                != i.initial_space_ids.len()
            || i.initial_space_ids.iter().any(|id| !is_valid_opaque_id(id))
        {
            return Err(denied());
        }
        Ok(req)
    }
    pub(super) fn target(
        state: &crate::mfa::MfaState,
        actor: &crate::mfa::shared::VerifiedActor,
        now: i64,
        request: &Value,
    ) -> Result<(String, String, u64), ManagementError> {
        let req = parse(request)?;
        let (tenant, _, _) = req.scope.require_tenant_scope()?;
        ft_connection_actor(state, actor, &tenant, now)?;
        authz::require_space_capability(
            &state.authority,
            &state.spaces,
            &tenant,
            actor.subject_id(),
            SpaceCapability::CommunityInitialSpacesPublish,
            now,
        )
        .map_err(|_| denied())?;
        let i = req.input;
        let row = state
            .management_ops
            .resources
            .get(&i.resource_id)
            .ok_or_else(denied)?;
        let cid = &state
            .ux_home
            .projects
            .get(&tenant)
            .ok_or_else(denied)?
            .community_id;
        let comm = state.onboarding.communities.get(cid).ok_or_else(denied)?;
        let policy = state.spaces.current_policy(cid).ok_or_else(denied)?;
        let entry = state
            .entry
            .policies
            .get(&i.resource_id)
            .ok_or_else(denied)?;
        let meta = state
            .entry
            .resource_meta
            .get(&i.resource_id)
            .ok_or_else(denied)?;
        // A local group rename must preserve both the current access mode and the
        // entire ordered community list. Never infer either from a missing policy.
        if request["scope"] != json!({"kind":"TENANT","tenant_id":tenant})
            || row.tenant_id != tenant
            || row.resource_id != i.resource_id
            || row.community_id != *cid
            || row.resource_type != "GROUP"
            || !matches!(
                (row.role.as_str(), row.state.as_str()),
                ("PRIMARY", "ACTIVE") | ("SECONDARY", "VERIFIED")
            )
            || comm.tenant_id != tenant
            || comm.community_id != *cid
            || policy.tenant_id != tenant
            || policy.community_id != *cid
            || policy.state != PolicyRevisionState::Published
            || comm.initial_space_policy_id != policy.policy_id
            || comm.initial_space_policy_revision != policy.policy_revision
            || policy.initial_space_ids != i.initial_space_ids
            || entry.tenant_id != tenant
            || entry.community_id != *cid
            || entry.resource_id != i.resource_id
            || entry.state != EntryPolicyState::Published
            || entry.mode.as_str() != i.entry_mode
            || meta.tenant_id != tenant
            || meta.resource_id != i.resource_id
            || meta.community_id.as_ref() != Some(cid)
            || i.initial_space_ids.iter().any(|id| {
                state.spaces.resources.get(id).is_none_or(|s| {
                    s.resource_id != *id
                        || s.tenant_id != tenant
                        || s.community_id != *cid
                        || s.navigation_only
                        || s.kind.is_navigation_only()
                        || s.kind == SpaceKind::ForumTopic
                })
            })
            || (entry.mode == EntryMode::Strict
                && (meta.resource_kind == ResourceKind::BasicGroup
                    || !meta.bot_is_admin
                    || !meta.can_invite_users
                    || meta.guard_capable != TriState::True
                    || meta.guard_assigned != TriState::True
                    || meta.degraded))
        {
            return Err(denied());
        }
        if row.version != req.expected_version || comm.version != i.expected_policy_revision {
            return Err(conflict());
        }
        Ok((tenant, i.resource_id, row.version))
    }
    pub(crate) fn handle_ft_resource_update(
        state: &mut crate::mfa::MfaState,
        actor: &crate::mfa::shared::VerifiedActor,
        uow: &crate::identity::store::IdentityUnitOfWork,
        clock: &crate::identity::store::DbUtc,
        request: &Value,
        receipt: &str,
    ) -> Result<ManagementOutcome, ManagementError> {
        let req = parse(request)?;
        let now = clock.value().timestamp();
        let refs = &request["security_references"];
        if !refs["proof_id"]
            .as_str()
            .is_some_and(|p| ft_proof_only(refs, p))
        {
            return Err(denied());
        }
        let (tenant, id, _) = target(state, actor, now, request)?;
        let digest = sha256_domain_hex(
            IDEM_PAYLOAD_DOMAIN,
            serde_json::to_string(&json!([tenant, request["input"], req.expected_version]))
                .map_err(|_| denied())?
                .as_bytes(),
        );
        if check_idempotency(
            &state.management_ops,
            CMD,
            actor.subject_id(),
            &req.idempotency_key,
            &digest,
        )?
        .is_some()
        {
            return Err(ManagementError::idempotency_conflict(
                "RESOURCE_UPDATE_ALREADY_COMPLETED",
            ));
        }
        let cid = state.management_ops.resources[&id].community_id.clone();
        let mut next = state
            .spaces
            .current_policy(&cid)
            .ok_or_else(denied)?
            .clone();
        let inc = |v: u64| v.checked_add(1).ok_or_else(conflict);
        next.policy_revision = inc(next.policy_revision)?;
        next.policy_id = format!("pol-init-{cid}-v{}", next.policy_revision);
        if !is_valid_opaque_id(&next.policy_id)
            || state.spaces.policies.contains_key(&next.policy_id)
        {
            return Err(conflict());
        }
        next.version = 1;
        next.published_by = actor.subject_id().into();
        next.created_at_secs = now;
        next.updated_at_secs = now;
        next.superseded_at_secs = None;
        let version = inc(req.expected_version)?;
        let community_version = inc(req.input.expected_policy_revision)?;
        let entry = &state.entry.policies[&id];
        let entry_revision = inc(entry.policy_revision)?;
        let entry_version = inc(entry.version)?;
        let edits = inc(state
            .management_ops
            .group_config_edits
            .get(&id)
            .copied()
            .unwrap_or(0))?;
        consume_native_management_assurance(state, actor, uow, clock, CMD, request, receipt)?;
        let row = state
            .management_ops
            .resources
            .get_mut(&id)
            .ok_or_else(denied)?;
        row.name = req.input.name.trim().into();
        row.version = version;
        row.updated_at_secs = now;
        state
            .management_ops
            .group_config_edits
            .insert(id.clone(), edits);
        let entry = state.entry.policies.get_mut(&id).ok_or_else(denied)?;
        entry.policy_revision = entry_revision;
        entry.version = entry_version;
        entry.updated_at_secs = now;
        entry.initial_space_ids = next.initial_space_ids.clone();
        let comm = state
            .onboarding
            .communities
            .get_mut(&cid)
            .ok_or_else(denied)?;
        comm.version = community_version;
        comm.updated_at_secs = now;
        comm.initial_space_policy_id = next.policy_id.clone();
        comm.initial_space_policy_revision = next.policy_revision;
        let result = json!({"id":id,"version":version,"state":"ACTIVE","initial_space_policy_id":next.policy_id,
        "initial_space_policy_revision":next.policy_revision,"entry_policy_revision":entry_revision,"protection_mode":null,"intent":"CONFIGURE"});
        state
            .spaces
            .current_policy_by_community
            .insert(cid, next.policy_id.clone());
        state.spaces.policies.insert(next.policy_id.clone(), next);
        sync_native_resource_projection(state, &tenant, &id)?;
        let ctx = ActorContext {
            subject_id: actor.subject_id(),
            session_id: actor.session_id(),
            purpose: "STANDARD",
            now_secs: now,
            session_expires_at_secs: actor.not_after().timestamp(),
            correlation_id: receipt,
        };
        record_operation(
            &mut state.management_ops,
            &tenant,
            Some(&id),
            CMD,
            &ctx,
            "SUCCEEDED",
            "ACTIVE",
            "UNCHANGED",
            None,
            "Group display name configured.",
            "RESOURCE_CONFIGURED",
        );
        store_idempotency(
            &mut state.management_ops,
            CMD,
            actor.subject_id(),
            &req.idempotency_key,
            digest,
            result.clone(),
        );
        Ok(ManagementOutcome {
            envelope: wrap_ok(&req.request_id, result, receipt),
            mutated: true,
            upgrade_bootstrap_session: false,
        })
    }
    #[test]
    fn group_configure_rejects_disconnect_and_partial_policy() {
        let mut req = json!({"request_id":"request","idempotency_key":"key","expected_version":2,"scope":{"kind":"TENANT","tenant_id":"tenant"},"input":{"intent":"CONFIGURE","resource_id":"group","name":"Club","entry_mode":"FLEXIBLE","initial_space_ids":["a"],"expected_policy_revision":3}});
        assert!(parse(&req).is_ok());
        for intent in ["DISCONNECT", "DISABLE", "PROTECTION_STOP"] {
            req["input"]["intent"] = json!(intent);
            assert!(parse(&req).is_err());
        }
        req["input"]["intent"] = json!("CONFIGURE");
        req["input"]
            .as_object_mut()
            .unwrap()
            .remove("expected_policy_revision");
        assert!(parse(&req).is_err());
    }
}
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) use ft_group_settings::handle_ft_resource_update;
