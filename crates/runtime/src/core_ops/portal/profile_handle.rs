//! DEV-36 Wave 2 (S5 ownership): Voluntary Profile Lifecycle (`CR-15.profile.*`)
//! and Global Handle Registry (`CR-16.handle.*`).
//!
//! Security & architectural invariants:
//! - Strictly fail-closed: rejects `BOOTSTRAP_RESTRICTED` (`403`), foreign tenants (`404`),
//!   revoked memberships (`403`), and callers lacking explicit role-free `PortalCapability` (`403`).
//! - Operational UID (`subj-*`) remains active regardless of voluntary Profile creation,
//!   withdrawal (`unpublish`), or deletion (`delete`).
//! - `CR-15.profile.create.v1` enforces explicit `opt_in == true` and defaults strictly to
//!   `visibility = PRIVATE` and `published_fields = []`.
//! - `CR-15.profile.unpublish.v1` withdraws public visibility while preserving private draft,
//!   operational UID, and handle reservations (`withdraw != delete`).
//! - `CR-15.profile.lookup.v1` enforces deleted/private `404 PROFILE_NOT_VISIBLE`, audience
//!   isolation (`403 AUDIENCE_FORBIDDEN`), generation fence (`409 STALE_PROFILE_GENERATION`),
//!   and field minimization (returns ONLY `published_fields`).
//! - `CR-16.handle.availability.v1` normalizes handles (`trim`, strip `@`, ASCII lowercase,
//!   `^[a-z0-9_]{3,24}$`), enforces per-caller lookup quota (`429 RATE_LIMITED` after >25
//!   lookups), and NEVER reveals `owner_subject_id` or `tenant_id`.
//! - `CR-16.handle.reissue.review.v1` requires `PortalHandleReissue` and consumes a single-use
//!   intent-bound Step-Up proof via `consume_portal_step_up(..., Some(&reservation_id), true)`
//!   BEFORE CAS/mutation, advancing `generation += 1` and rotating `handle_link_token` on
//!   approval while rejecting stale generations with `409 STALE_HANDLE_GENERATION`.
//! - Zero ambient clocks (`Utc::now()`/`Local::now()`); Rust 1.85.0 edition 2024 clean.

use super::{
    PortalContext, PortalOutcome, PortalSecurityReferencesInput, PortalWireScope, authz,
    check_idempotency, consume_portal_step_up, ensure_not_bootstrap, fresh_id,
    handle_record_to_wire, profile_to_wire, push_audit_entry, record_commit_receipt,
    sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        HandleRecord, HandleState, MAX_HANDLE_AVAILABILITY_LOOKUPS, MAX_PORTAL_TEXT_LEN,
        PortalCapability, PortalError, PortalState, ProfileRecord, ProfileVisibility,
        is_valid_opaque_id, normalize_global_handle,
    },
};
use crate::{
    authority::model::AuthorityState,
    core_ops::management_ops::ManagementOpsState,
    mfa::step_up::StepUpState,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

const CMD_PROFILE_CREATE: &str = "CR-15.profile.create.v1";
const CMD_PROFILE_READ: &str = "CR-15.profile.read.v1";
const CMD_PROFILE_UPDATE: &str = "CR-15.profile.update.v1";
const CMD_PROFILE_PUBLISH: &str = "CR-15.profile.publish.v1";
const CMD_PROFILE_LOOKUP: &str = "CR-15.profile.lookup.v1";
const CMD_PROFILE_UNPUBLISH: &str = "CR-15.profile.unpublish.v1";
const CMD_PROFILE_DELETE: &str = "CR-15.profile.delete.v1";
const CMD_HANDLE_AVAILABILITY: &str = "CR-16.handle.availability.v1";
const CMD_HANDLE_CLAIM: &str = "CR-16.handle.claim.v1";
const CMD_HANDLE_RELEASE: &str = "CR-16.handle.release.v1";
const CMD_HANDLE_REISSUE_REVIEW: &str = "CR-16.handle.reissue.review.v1";

// ============================================================================
// Strict Wire Envelopes & Inputs (`API_SEAMS.md` Section 4)
// ============================================================================

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileCreateEnvelope {
    request_id: String,
    scope: PortalWireScope,
    input: ProfileCreateInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileCreateInput {
    notice_version: String,
    opt_in: bool,
    #[serde(default)]
    display_name: Option<String>,
    #[serde(default)]
    bio: Option<String>,
    #[serde(default)]
    preferred_badge: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct EmptyInput {}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileReadEnvelope {
    request_id: String,
    scope: PortalWireScope,
    #[serde(default)]
    input: EmptyInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileUpdateEnvelope {
    request_id: String,
    scope: PortalWireScope,
    input: ProfileUpdateInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ProfileUpdateInput {
    #[serde(default)]
    display_name: Option<String>,
    #[serde(default)]
    bio: Option<String>,
    #[serde(default)]
    preferred_badge: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfilePublishEnvelope {
    request_id: String,
    scope: PortalWireScope,
    input: ProfilePublishInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfilePublishInput {
    published_fields: Vec<String>,
    visibility: ProfileVisibility,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileLookupEnvelope {
    request_id: String,
    scope: PortalWireScope,
    input: ProfileLookupInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileLookupInput {
    profile_id: String,
    #[serde(default)]
    expected_generation: Option<u64>,
    #[serde(default)]
    caller_audience: Option<ProfileVisibility>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileUnpublishEnvelope {
    request_id: String,
    scope: PortalWireScope,
    #[serde(default)]
    input: ProfileUnpublishInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ProfileUnpublishInput {
    #[serde(default)]
    reason_code: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileDeleteEnvelope {
    request_id: String,
    scope: PortalWireScope,
    input: ProfileDeleteInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileDeleteInput {
    reason_code: String,
    confirmation_ref: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HandleAvailabilityEnvelope {
    request_id: String,
    scope: PortalWireScope,
    input: HandleQueryInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HandleQueryInput {
    handle: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HandleClaimEnvelope {
    request_id: String,
    scope: PortalWireScope,
    input: HandleQueryInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HandleReleaseEnvelope {
    request_id: String,
    scope: PortalWireScope,
    input: HandleReleaseInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HandleReleaseInput {
    handle: String,
    generation: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum HandleReissueDecision {
    Approve,
    Deny,
}

impl HandleReissueDecision {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Approve => "APPROVE",
            Self::Deny => "DENY",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HandleReissueReviewEnvelope {
    request_id: String,
    scope: PortalWireScope,
    input: HandleReissueReviewInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HandleReissueReviewInput {
    reservation_id: String,
    generation: u64,
    decision: HandleReissueDecision,
    reason_code: String,
    #[serde(default)]
    reclaim_to_subject_id: Option<String>,
}

// ============================================================================
// Shared Validation Helpers
// ============================================================================

fn validate_request_id(request_id: &str) -> Result<(), PortalError> {
    if !is_valid_opaque_id(request_id) {
        return Err(PortalError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    Ok(())
}

fn require_idempotency_key<'a>(
    envelope_key: Option<&'a str>,
    ctx_key: Option<&'a str>,
) -> Result<&'a str, PortalError> {
    let Some(key) = envelope_key.or(ctx_key) else {
        return Err(PortalError::invalid_request_field(
            "IDEMPOTENCY_KEY_REQUIRED",
            "idempotency_key",
            "REQUIRED",
        ));
    };
    if !is_valid_opaque_id(key) {
        return Err(PortalError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }
    Ok(key)
}

fn require_expected_version(
    envelope_version: Option<u64>,
    ctx_version: Option<u64>,
) -> Result<u64, PortalError> {
    let Some(version) = envelope_version.or(ctx_version) else {
        return Err(PortalError::invalid_request_field(
            "EXPECTED_VERSION_REQUIRED",
            "expected_version",
            "REQUIRED",
        ));
    };
    if version < 1 {
        return Err(PortalError::invalid_request_field(
            "EXPECTED_VERSION_INVALID",
            "expected_version",
            "RANGE",
        ));
    }
    Ok(version)
}

fn sanitize_optional_text(
    raw: Option<&str>,
    field: &str,
    max_len: usize,
) -> Result<Option<String>, PortalError> {
    let Some(val) = raw else {
        return Ok(None);
    };
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > max_len
        || trimmed.chars().any(|c| c.is_control() && c != '\n')
    {
        return Err(PortalError::invalid_request_field(
            "TEXT_FIELD_INVALID",
            field,
            "FORMAT",
        ));
    }
    Ok(Some(trimmed.to_owned()))
}

fn validate_published_fields(raw_fields: &[String]) -> Result<Vec<String>, PortalError> {
    let mut out = Vec::new();
    for field in raw_fields {
        let trimmed = field.trim();
        let allowed = matches!(trimmed, "display_name" | "bio" | "preferred_badge");
        if !allowed {
            return Err(PortalError::invalid_request_field(
                "INVALID_PUBLISHED_FIELD",
                "input.published_fields",
                "ENUM",
            ));
        }
        if !out.iter().any(|existing: &String| existing == trimmed) {
            out.push(trimmed.to_owned());
        }
    }
    Ok(out)
}

// ============================================================================
// 1. `CR-15.profile.create.v1`
// ============================================================================

/// `CR-15.profile.create.v1` handler (Wave 2 implemented by S5).
pub fn handle_profile_create(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;

    let env: ProfileCreateEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_REQUEST_PAYLOAD"))?;
    validate_request_id(&env.request_id)?;
    let (tenant_id, _resource_id) = env.scope.require_tenant_scope()?;
    let idem_key = require_idempotency_key(env.idempotency_key.as_deref(), ctx.idempotency_key)?;
    let _expected_version = require_expected_version(env.expected_version, ctx.expected_version)?;
    let _ = &env.security_references;

    if !env.input.opt_in {
        return Err(PortalError::invalid_request_field(
            "OPT_IN_REQUIRED",
            "input.opt_in",
            "REQUIRED",
        ));
    }
    if !is_valid_opaque_id(&env.input.notice_version) {
        return Err(PortalError::invalid_request_field(
            "NOTICE_VERSION_INVALID",
            "input.notice_version",
            "FORMAT",
        ));
    }
    let display_name = sanitize_optional_text(
        env.input.display_name.as_deref(),
        "input.display_name",
        MAX_PORTAL_TEXT_LEN,
    )?;
    let bio = sanitize_optional_text(
        env.input.bio.as_deref(),
        "input.bio",
        MAX_PORTAL_TEXT_LEN,
    )?;
    let preferred_badge = sanitize_optional_text(
        env.input.preferred_badge.as_deref(),
        "input.preferred_badge",
        128,
    )?;

    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalProfileSelf,
    )?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "notice_version": env.input.notice_version,
        "opt_in": env.input.opt_in,
        "display_name": display_name,
        "bio": bio,
        "preferred_badge": preferred_badge,
    });
    let payload_sha256 = sha256_payload_hex(CMD_PROFILE_CREATE, &canonical_payload);
    if let Some(cached) = check_idempotency(
        portal,
        CMD_PROFILE_CREATE,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &env.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let next_generation = match portal.profiles.get(ctx.subject_id) {
        Some(existing) if !existing.deleted => {
            return Err(PortalError::invalid_state("PROFILE_ALREADY_EXISTS"));
        }
        Some(deleted_prev) => deleted_prev.generation.saturating_add(1),
        None => 1,
    };

    let profile_id = fresh_id(portal, "prof");
    let record = ProfileRecord {
        profile_id: profile_id.clone(),
        subject_id: ctx.subject_id.to_owned(),
        tenant_id: tenant_id.clone(),
        notice_version: env.input.notice_version.clone(),
        opt_in: true,
        display_name,
        bio,
        preferred_badge,
        visibility: ProfileVisibility::Private,
        published_fields: Vec::new(),
        deleted: false,
        delete_reason_code: None,
        delete_confirmation_ref: None,
        generation: next_generation,
        version: 1,
        created_at_secs: ctx.now_secs,
        updated_at_secs: ctx.now_secs,
        deleted_at_secs: None,
    };

    portal
        .profiles
        .insert(ctx.subject_id.to_owned(), record.clone());
    let state_version = portal.bump_version();

    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_PROFILE_CREATE,
        &profile_id,
        "PRIVATE",
        false,
        format!(
            "voluntary profile created profile={} generation={} visibility=PRIVATE",
            profile_id, next_generation
        ),
    );
    record_commit_receipt(
        portal,
        CMD_PROFILE_CREATE,
        ctx,
        &tenant_id,
        &profile_id,
        record.version,
    );

    let wire = profile_to_wire(&record);
    let result = json!({
        "profile": wire,
        "own_profile": profile_to_wire(&record),
        "uid_active": true,
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_PROFILE_CREATE,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &env.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 2. `CR-15.profile.read.v1`
// ============================================================================

/// `CR-15.profile.read.v1` handler (Wave 2 implemented by S5).
pub fn handle_profile_read(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;

    let env: ProfileReadEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_REQUEST_PAYLOAD"))?;
    validate_request_id(&env.request_id)?;
    let (tenant_id, _resource_id) = env.scope.require_tenant_scope()?;
    let _ = (
        &env.input,
        &env.idempotency_key,
        &env.expected_version,
        &env.security_references,
    );

    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalProfileSelf,
    )?;

    let own_profile = portal
        .profiles
        .get(ctx.subject_id)
        .filter(|p| !p.deleted)
        .map(profile_to_wire);

    let result = json!({
        "subject_id": ctx.subject_id,
        "own_profile": own_profile,
        "uid_active": true,
        "delete_watermark": portal.profile_delete_watermark,
        "deleted_watermark": portal.profile_delete_watermark,
        "cache_ack_generation": portal.profile_cache_ack_generation,
        "state_version": portal.version.max(1),
    });

    Ok(PortalOutcome::read_only(wrap_ok(
        &env.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 3. `CR-15.profile.update.v1`
// ============================================================================

/// `CR-15.profile.update.v1` handler (Wave 2 implemented by S5).
pub fn handle_profile_update(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;

    let env: ProfileUpdateEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_REQUEST_PAYLOAD"))?;
    validate_request_id(&env.request_id)?;
    let (tenant_id, _resource_id) = env.scope.require_tenant_scope()?;
    let idem_key = require_idempotency_key(env.idempotency_key.as_deref(), ctx.idempotency_key)?;
    let expected_version = require_expected_version(env.expected_version, ctx.expected_version)?;
    let _ = &env.security_references;

    let display_name_update = match env.input.display_name.as_deref() {
        Some(raw) => Some(sanitize_optional_text(
            Some(raw),
            "input.display_name",
            MAX_PORTAL_TEXT_LEN,
        )?),
        None => None,
    };
    let bio_update = match env.input.bio.as_deref() {
        Some(raw) => Some(sanitize_optional_text(
            Some(raw),
            "input.bio",
            MAX_PORTAL_TEXT_LEN,
        )?),
        None => None,
    };
    let badge_update = match env.input.preferred_badge.as_deref() {
        Some(raw) => Some(sanitize_optional_text(
            Some(raw),
            "input.preferred_badge",
            128,
        )?),
        None => None,
    };

    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalProfileSelf,
    )?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "display_name": env.input.display_name,
        "bio": env.input.bio,
        "preferred_badge": env.input.preferred_badge,
    });
    let payload_sha256 = sha256_payload_hex(CMD_PROFILE_UPDATE, &canonical_payload);
    if let Some(cached) = check_idempotency(
        portal,
        CMD_PROFILE_UPDATE,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &env.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let existing = portal
        .profiles
        .get(ctx.subject_id)
        .filter(|p| !p.deleted)
        .cloned()
        .ok_or(PortalError::not_found("PROFILE_NOT_FOUND"))?;

    if expected_version != existing.version {
        return Err(PortalError::version_conflict("EXPECTED_VERSION_MISMATCH"));
    }

    let mut updated = existing;
    if let Some(dn) = display_name_update {
        updated.display_name = dn;
    }
    if let Some(b) = bio_update {
        updated.bio = b;
    }
    if let Some(badge) = badge_update {
        updated.preferred_badge = badge;
    }
    updated.version = updated.version.saturating_add(1);
    updated.updated_at_secs = ctx.now_secs;

    portal
        .profiles
        .insert(ctx.subject_id.to_owned(), updated.clone());
    let state_version = portal.bump_version();

    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_PROFILE_UPDATE,
        &updated.profile_id,
        updated.visibility.as_str(),
        false,
        format!(
            "profile updated profile={} version={}",
            updated.profile_id, updated.version
        ),
    );
    record_commit_receipt(
        portal,
        CMD_PROFILE_UPDATE,
        ctx,
        &tenant_id,
        &updated.profile_id,
        updated.version,
    );

    let result = json!({
        "profile": profile_to_wire(&updated),
        "own_profile": profile_to_wire(&updated),
        "uid_active": true,
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_PROFILE_UPDATE,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &env.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 4. `CR-15.profile.publish.v1`
// ============================================================================

/// `CR-15.profile.publish.v1` handler (Wave 2 implemented by S5).
pub fn handle_profile_publish(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;

    let env: ProfilePublishEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_REQUEST_PAYLOAD"))?;
    validate_request_id(&env.request_id)?;
    let (tenant_id, _resource_id) = env.scope.require_tenant_scope()?;
    let idem_key = require_idempotency_key(env.idempotency_key.as_deref(), ctx.idempotency_key)?;
    let expected_version = require_expected_version(env.expected_version, ctx.expected_version)?;
    let _ = &env.security_references;

    if !matches!(
        env.input.visibility,
        ProfileVisibility::Community | ProfileVisibility::Public
    ) {
        return Err(PortalError::invalid_request_field(
            "PUBLISH_VISIBILITY_INVALID",
            "input.visibility",
            "ENUM",
        ));
    }
    let published_fields = validate_published_fields(&env.input.published_fields)?;

    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalProfileSelf,
    )?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "published_fields": published_fields,
        "visibility": env.input.visibility.as_str(),
    });
    let payload_sha256 = sha256_payload_hex(CMD_PROFILE_PUBLISH, &canonical_payload);
    if let Some(cached) = check_idempotency(
        portal,
        CMD_PROFILE_PUBLISH,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &env.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let existing = portal
        .profiles
        .get(ctx.subject_id)
        .filter(|p| !p.deleted)
        .cloned()
        .ok_or(PortalError::not_found("PROFILE_NOT_FOUND"))?;

    if expected_version != existing.version {
        return Err(PortalError::version_conflict("EXPECTED_VERSION_MISMATCH"));
    }

    let mut updated = existing;
    updated.visibility = env.input.visibility;
    updated.published_fields = published_fields;
    updated.version = updated.version.saturating_add(1);
    updated.updated_at_secs = ctx.now_secs;

    portal
        .profiles
        .insert(ctx.subject_id.to_owned(), updated.clone());
    let state_version = portal.bump_version();

    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_PROFILE_PUBLISH,
        &updated.profile_id,
        updated.visibility.as_str(),
        false,
        format!(
            "profile published profile={} visibility={} fields={}",
            updated.profile_id,
            updated.visibility.as_str(),
            updated.published_fields.join(",")
        ),
    );
    record_commit_receipt(
        portal,
        CMD_PROFILE_PUBLISH,
        ctx,
        &tenant_id,
        &updated.profile_id,
        updated.version,
    );

    let result = json!({
        "profile": profile_to_wire(&updated),
        "own_profile": profile_to_wire(&updated),
        "uid_active": true,
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_PROFILE_PUBLISH,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &env.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 5. `CR-15.profile.lookup.v1`
// ============================================================================

/// `CR-15.profile.lookup.v1` handler (Wave 2 implemented by S5).
pub fn handle_profile_lookup(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;

    let env: ProfileLookupEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_REQUEST_PAYLOAD"))?;
    validate_request_id(&env.request_id)?;
    let (tenant_id, _resource_id) = env.scope.require_tenant_scope()?;
    let _ = (
        &env.idempotency_key,
        &env.expected_version,
        &env.security_references,
    );

    if !is_valid_opaque_id(&env.input.profile_id) {
        return Err(PortalError::invalid_request_field(
            "PROFILE_ID_INVALID",
            "input.profile_id",
            "FORMAT",
        ));
    }
    let caller_audience = match env.input.caller_audience {
        Some(ProfileVisibility::Private) => {
            return Err(PortalError::invalid_request_field(
                "CALLER_AUDIENCE_INVALID",
                "input.caller_audience",
                "ENUM",
            ));
        }
        Some(aud) => aud,
        None => ProfileVisibility::Community,
    };

    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalProfileVisible,
    )?;

    let Some(profile) = portal.profile_by_id(&env.input.profile_id) else {
        return Err(PortalError::not_found_with_code(
            "PROFILE_NOT_VISIBLE",
            "PROFILE_NOT_VISIBLE",
        ));
    };
    if profile.tenant_id != tenant_id
        || profile.deleted
        || profile.visibility == ProfileVisibility::Private
    {
        return Err(PortalError::not_found_with_code(
            "PROFILE_NOT_VISIBLE",
            "PROFILE_NOT_VISIBLE",
        ));
    }

    if profile.visibility == ProfileVisibility::Community
        && caller_audience == ProfileVisibility::Public
    {
        return Err(PortalError::forbidden_with_code(
            "AUDIENCE_FORBIDDEN",
            "AUDIENCE_FORBIDDEN",
        ));
    }

    if let Some(exp_gen) = env.input.expected_generation {
        if exp_gen != profile.generation {
            return Err(PortalError::conflict_with_code(
                "STALE_PROFILE_GENERATION",
                "STALE_PROFILE_GENERATION",
            ));
        }
    }

    // Strict projection minimization: expose ONLY fields listed in `profile.published_fields`.
    let mut fields = Map::new();
    for field_name in &profile.published_fields {
        match field_name.as_str() {
            "display_name" => {
                fields.insert("display_name".to_owned(), json!(profile.display_name));
            }
            "bio" => {
                fields.insert("bio".to_owned(), json!(profile.bio));
            }
            "preferred_badge" => {
                fields.insert("preferred_badge".to_owned(), json!(profile.preferred_badge));
            }
            _ => {}
        }
    }

    let result = json!({
        "profile_id": profile.profile_id,
        "visibility": profile.visibility.as_str(),
        "generation": profile.generation,
        "version": profile.version,
        "published_fields": profile.published_fields,
        "fields": Value::Object(fields),
        "uid_active": true,
        "state_version": portal.version.max(1),
    });

    Ok(PortalOutcome::read_only(wrap_ok(
        &env.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 6. `CR-15.profile.unpublish.v1`
// ============================================================================

/// `CR-15.profile.unpublish.v1` handler (Wave 2 implemented by S5).
pub fn handle_profile_unpublish(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;

    let env: ProfileUnpublishEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_REQUEST_PAYLOAD"))?;
    validate_request_id(&env.request_id)?;
    let (tenant_id, _resource_id) = env.scope.require_tenant_scope()?;
    let idem_key = require_idempotency_key(env.idempotency_key.as_deref(), ctx.idempotency_key)?;
    let expected_version = require_expected_version(env.expected_version, ctx.expected_version)?;
    let _ = &env.security_references;

    if let Some(ref rc) = env.input.reason_code {
        if !rc.trim().is_empty() && !is_valid_opaque_id(rc) {
            return Err(PortalError::invalid_request_field(
                "REASON_CODE_INVALID",
                "input.reason_code",
                "FORMAT",
            ));
        }
    }

    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalProfileSelf,
    )?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "reason_code": env.input.reason_code,
    });
    let payload_sha256 = sha256_payload_hex(CMD_PROFILE_UNPUBLISH, &canonical_payload);
    if let Some(cached) = check_idempotency(
        portal,
        CMD_PROFILE_UNPUBLISH,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &env.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let existing = portal
        .profiles
        .get(ctx.subject_id)
        .filter(|p| !p.deleted)
        .cloned()
        .ok_or(PortalError::not_found("PROFILE_NOT_FOUND"))?;

    if expected_version != existing.version {
        return Err(PortalError::version_conflict("EXPECTED_VERSION_MISMATCH"));
    }

    // Withdraw public visibility ONLY: preserve private draft, operational UID, and handles.
    let mut updated = existing;
    updated.visibility = ProfileVisibility::Private;
    updated.published_fields.clear();
    updated.version = updated.version.saturating_add(1);
    updated.updated_at_secs = ctx.now_secs;

    portal
        .profiles
        .insert(ctx.subject_id.to_owned(), updated.clone());
    let state_version = portal.bump_version();

    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_PROFILE_UNPUBLISH,
        &updated.profile_id,
        "PRIVATE",
        false,
        format!(
            "profile unpublished (withdrawn, draft preserved) profile={} version={}",
            updated.profile_id, updated.version
        ),
    );
    record_commit_receipt(
        portal,
        CMD_PROFILE_UNPUBLISH,
        ctx,
        &tenant_id,
        &updated.profile_id,
        updated.version,
    );

    let result = json!({
        "profile": profile_to_wire(&updated),
        "own_profile": profile_to_wire(&updated),
        "uid_active": true,
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_PROFILE_UNPUBLISH,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &env.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 7. `CR-15.profile.delete.v1`
// ============================================================================

/// `CR-15.profile.delete.v1` handler (Wave 2 implemented by S5).
pub fn handle_profile_delete(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    if deletion::configured() {
        return Err(PortalError::forbidden("PROFILE_OWNER_REQUIRED"));
    }

    let env: ProfileDeleteEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_REQUEST_PAYLOAD"))?;
    validate_request_id(&env.request_id)?;
    let (tenant_id, _resource_id) = env.scope.require_tenant_scope()?;
    let idem_key = require_idempotency_key(env.idempotency_key.as_deref(), ctx.idempotency_key)?;
    let expected_version = require_expected_version(env.expected_version, ctx.expected_version)?;
    let _ = &env.security_references;

    if !is_valid_opaque_id(env.input.reason_code.trim()) {
        return Err(PortalError::invalid_request_field(
            "REASON_CODE_REQUIRED",
            "input.reason_code",
            "REQUIRED",
        ));
    }
    if !is_valid_opaque_id(env.input.confirmation_ref.trim()) {
        return Err(PortalError::invalid_request_field(
            "CONFIRMATION_REF_REQUIRED",
            "input.confirmation_ref",
            "REQUIRED",
        ));
    }

    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalProfileSelf,
    )?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "reason_code": env.input.reason_code.trim(),
        "confirmation_ref": env.input.confirmation_ref.trim(),
    });
    let payload_sha256 = sha256_payload_hex(CMD_PROFILE_DELETE, &canonical_payload);
    if let Some(cached) = check_idempotency(
        portal,
        CMD_PROFILE_DELETE,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &env.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let existing = portal
        .profiles
        .get(ctx.subject_id)
        .cloned()
        .ok_or(PortalError::not_found("PROFILE_NOT_FOUND"))?;
    if existing.deleted {
        return Err(PortalError::invalid_state("PROFILE_ALREADY_DELETED"));
    }
    if expected_version != existing.version {
        return Err(PortalError::version_conflict("EXPECTED_VERSION_MISMATCH"));
    }

    let mut updated = existing;
    updated.deleted = true;
    updated.visibility = ProfileVisibility::Private;
    updated.published_fields.clear();
    updated.display_name = None;
    updated.bio = None;
    updated.preferred_badge = None;
    updated.delete_reason_code = Some(env.input.reason_code.trim().to_owned());
    updated.delete_confirmation_ref = Some(env.input.confirmation_ref.trim().to_owned());
    updated.generation = updated.generation.saturating_add(1);
    updated.version = updated.version.saturating_add(1);
    updated.updated_at_secs = ctx.now_secs;
    updated.deleted_at_secs = Some(ctx.now_secs);

    portal
        .profiles
        .insert(ctx.subject_id.to_owned(), updated.clone());
    portal.profile_delete_watermark = portal.profile_delete_watermark.saturating_add(1);
    portal.profile_cache_ack_generation = portal.profile_cache_ack_generation.saturating_add(1);
    let delete_watermark = portal.profile_delete_watermark;
    let cache_ack_generation = portal.profile_cache_ack_generation;
    let state_version = portal.bump_version();

    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_PROFILE_DELETE,
        &updated.profile_id,
        "DELETED",
        false,
        format!(
            "voluntary profile deleted profile={} reason={} watermark={} uid_active=true",
            updated.profile_id,
            env.input.reason_code.trim(),
            delete_watermark
        ),
    );
    record_commit_receipt(
        portal,
        CMD_PROFILE_DELETE,
        ctx,
        &tenant_id,
        &updated.profile_id,
        updated.version,
    );

    let result = json!({
        "profile_id": updated.profile_id,
        "deleted": true,
        "generation": updated.generation,
        "version": updated.version,
        "uid_active": true,
        "delete_watermark": delete_watermark,
        "deleted_watermark": delete_watermark,
        "cache_ack_generation": cache_ack_generation,
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_PROFILE_DELETE,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &env.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 8. `CR-16.handle.availability.v1`
// ============================================================================

/// `CR-16.handle.availability.v1` handler (Wave 2 implemented by S5).
pub fn handle_handle_availability(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;

    let env: HandleAvailabilityEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_REQUEST_PAYLOAD"))?;
    validate_request_id(&env.request_id)?;
    let (tenant_id, _resource_id) = env.scope.require_tenant_scope()?;
    let _ = (
        &env.idempotency_key,
        &env.expected_version,
        &env.security_references,
    );

    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalHandleSelf,
    )?;

    let normalized = normalize_global_handle(&env.input.handle)?;

    // Enforce per-caller lookup quota (`429 RATE_LIMITED` after >25 lookups).
    let used_before = portal
        .handle_lookup_counts
        .get(ctx.subject_id)
        .copied()
        .unwrap_or(0);
    if used_before >= MAX_HANDLE_AVAILABILITY_LOOKUPS {
        return Err(PortalError::rate_limited("HANDLE_LOOKUP_RATE_LIMITED"));
    }
    let lookups_used = used_before.saturating_add(1);
    portal
        .handle_lookup_counts
        .insert(ctx.subject_id.to_owned(), lookups_used);

    let (available, status_code) = match portal.handles.get(&normalized) {
        None => (true, "AVAILABLE"),
        Some(rec) => match rec.state {
            HandleState::Available => (true, "AVAILABLE"),
            HandleState::Claimed => (false, "CLAIMED"),
            HandleState::Quarantined => (false, "QUARANTINED"),
        },
    };

    // Privacy invariant: NEVER reveal `owner_subject_id` or `tenant_id` in availability checks.
    let result = json!({
        "normalized_handle": normalized,
        "available": available,
        "status_code": status_code,
        "lookups_used": lookups_used,
        "lookups_limit": MAX_HANDLE_AVAILABILITY_LOOKUPS,
    });

    Ok(PortalOutcome::mutated(wrap_ok(
        &env.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 9. `CR-16.handle.claim.v1`
// ============================================================================

/// `CR-16.handle.claim.v1` handler (Wave 2 implemented by S5).
pub fn handle_handle_claim(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;

    let env: HandleClaimEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_REQUEST_PAYLOAD"))?;
    validate_request_id(&env.request_id)?;
    let (tenant_id, _resource_id) = env.scope.require_tenant_scope()?;
    let idem_key = require_idempotency_key(env.idempotency_key.as_deref(), ctx.idempotency_key)?;
    let _expected_version = require_expected_version(env.expected_version, ctx.expected_version)?;
    let _ = &env.security_references;

    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalHandleSelf,
    )?;

    let normalized = normalize_global_handle(&env.input.handle)?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "normalized_handle": normalized,
    });
    let payload_sha256 = sha256_payload_hex(CMD_HANDLE_CLAIM, &canonical_payload);
    if let Some(cached) = check_idempotency(
        portal,
        CMD_HANDLE_CLAIM,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &env.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let existing_opt = portal.handles.get(&normalized).cloned();
    let record = match existing_opt {
        Some(existing) => match existing.state {
            HandleState::Claimed => {
                return Err(PortalError::conflict_with_code(
                    "HANDLE_ALREADY_CLAIMED",
                    "HANDLE_ALREADY_CLAIMED",
                ));
            }
            HandleState::Quarantined => {
                return Err(PortalError::conflict_with_code(
                    "HANDLE_QUARANTINED",
                    "HANDLE_QUARANTINED",
                ));
            }
            HandleState::Available => {
                let link_token = fresh_id(portal, "hlt");
                let mut updated = existing;
                updated.owner_subject_id = Some(ctx.subject_id.to_owned());
                updated.tenant_id = Some(tenant_id.clone());
                updated.state = HandleState::Claimed;
                updated.handle_link_token = link_token;
                updated.version = updated.version.saturating_add(1);
                updated.updated_at_secs = ctx.now_secs;
                updated
            }
        },
        None => {
            let reservation_id = fresh_id(portal, "hdl");
            let link_token = fresh_id(portal, "hlt");
            HandleRecord {
                reservation_id,
                normalized_handle: normalized.clone(),
                owner_subject_id: Some(ctx.subject_id.to_owned()),
                tenant_id: Some(tenant_id.clone()),
                state: HandleState::Claimed,
                generation: 1,
                handle_link_token: link_token,
                last_reissue_reason: None,
                version: 1,
                updated_at_secs: ctx.now_secs,
            }
        }
    };

    portal.handles.insert(normalized, record.clone());
    let state_version = portal.bump_version();

    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_HANDLE_CLAIM,
        &record.reservation_id,
        "CLAIMED",
        false,
        format!(
            "handle claimed handle={} reservation={} generation={}",
            record.normalized_handle, record.reservation_id, record.generation
        ),
    );
    record_commit_receipt(
        portal,
        CMD_HANDLE_CLAIM,
        ctx,
        &tenant_id,
        &record.reservation_id,
        record.version,
    );

    let result = json!({
        "handle": handle_record_to_wire(&record, true),
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_HANDLE_CLAIM,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &env.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 10. `CR-16.handle.release.v1`
// ============================================================================

/// `CR-16.handle.release.v1` handler (Wave 2 implemented by S5).
pub fn handle_handle_release(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;

    let env: HandleReleaseEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_REQUEST_PAYLOAD"))?;
    validate_request_id(&env.request_id)?;
    let (tenant_id, _resource_id) = env.scope.require_tenant_scope()?;
    let idem_key = require_idempotency_key(env.idempotency_key.as_deref(), ctx.idempotency_key)?;
    let expected_version = require_expected_version(env.expected_version, ctx.expected_version)?;
    let _ = &env.security_references;

    if env.input.generation < 1 {
        return Err(PortalError::invalid_request_field(
            "GENERATION_INVALID",
            "input.generation",
            "RANGE",
        ));
    }

    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalHandleSelf,
    )?;

    let normalized = normalize_global_handle(&env.input.handle)?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "normalized_handle": normalized,
        "generation": env.input.generation,
    });
    let payload_sha256 = sha256_payload_hex(CMD_HANDLE_RELEASE, &canonical_payload);
    if let Some(cached) = check_idempotency(
        portal,
        CMD_HANDLE_RELEASE,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &env.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    let existing = portal
        .handles
        .get(&normalized)
        .cloned()
        .ok_or(PortalError::not_found("HANDLE_NOT_FOUND"))?;

    if existing.owner_subject_id.as_deref() != Some(ctx.subject_id) {
        return Err(PortalError::forbidden("HANDLE_OWNER_MISMATCH"));
    }
    if existing.state != HandleState::Claimed {
        return Err(PortalError::invalid_state("HANDLE_NOT_CLAIMED"));
    }
    if env.input.generation != existing.generation {
        return Err(PortalError::conflict_with_code(
            "STALE_HANDLE_GENERATION",
            "STALE_HANDLE_GENERATION",
        ));
    }
    if expected_version != existing.version {
        return Err(PortalError::version_conflict("EXPECTED_VERSION_MISMATCH"));
    }

    let mut updated = existing;
    updated.state = HandleState::Quarantined;
    updated.owner_subject_id = None;
    updated.version = updated.version.saturating_add(1);
    updated.updated_at_secs = ctx.now_secs;

    portal.handles.insert(normalized, updated.clone());
    let state_version = portal.bump_version();

    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_HANDLE_RELEASE,
        &updated.reservation_id,
        "QUARANTINED",
        false,
        format!(
            "handle released to quarantine handle={} reservation={} generation={}",
            updated.normalized_handle, updated.reservation_id, updated.generation
        ),
    );
    record_commit_receipt(
        portal,
        CMD_HANDLE_RELEASE,
        ctx,
        &tenant_id,
        &updated.reservation_id,
        updated.version,
    );

    let result = json!({
        "handle": handle_record_to_wire(&updated, false),
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_HANDLE_RELEASE,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &env.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// 11. `CR-16.handle.reissue.review.v1` (Step-Up Required)
// ============================================================================

/// `CR-16.handle.reissue.review.v1` handler (Wave 2 implemented by S5, Step-Up required).
pub fn handle_handle_reissue_review(
    authority: &AuthorityState,
    mgmt: &mut ManagementOpsState,
    step_up: &mut StepUpState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ensure_not_bootstrap(ctx)?;

    let env: HandleReissueReviewEnvelope = serde_json::from_value(req_val.clone())
        .map_err(|_| PortalError::invalid_request("INVALID_REQUEST_PAYLOAD"))?;
    validate_request_id(&env.request_id)?;
    let (tenant_id, _resource_id) = env.scope.require_tenant_scope()?;
    if tenant_id.starts_with("ft-project-") { return Err(PortalError::forbidden("GLOBAL_HANDLE_REVIEW_REQUIRED")); }
    let idem_key = require_idempotency_key(env.idempotency_key.as_deref(), ctx.idempotency_key)?;
    let expected_version = require_expected_version(env.expected_version, ctx.expected_version)?;

    if !is_valid_opaque_id(&env.input.reservation_id) {
        return Err(PortalError::invalid_request_field(
            "RESERVATION_ID_INVALID",
            "input.reservation_id",
            "FORMAT",
        ));
    }
    if env.input.generation < 1 {
        return Err(PortalError::invalid_request_field(
            "GENERATION_INVALID",
            "input.generation",
            "RANGE",
        ));
    }
    if !is_valid_opaque_id(env.input.reason_code.trim()) {
        return Err(PortalError::invalid_request_field(
            "REASON_CODE_REQUIRED",
            "input.reason_code",
            "REQUIRED",
        ));
    }
    let norm_reclaim_subject = env
        .input
        .reclaim_to_subject_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(subj) = norm_reclaim_subject {
        if !is_valid_opaque_id(subj) {
            return Err(PortalError::invalid_request_field(
                "RECLAIM_SUBJECT_INVALID",
                "input.reclaim_to_subject_id",
                "FORMAT",
            ));
        }
    }

    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalHandleReissue,
    )?;

    let canonical_payload = json!({
        "tenant_id": tenant_id,
        "reservation_id": env.input.reservation_id,
        "generation": env.input.generation,
        "decision": env.input.decision.as_str(),
        "reason_code": env.input.reason_code.trim(),
        "reclaim_to_subject_id": norm_reclaim_subject,
    });
    let payload_sha256 = sha256_payload_hex(CMD_HANDLE_REISSUE_REVIEW, &canonical_payload);
    if let Some(cached) = check_idempotency(
        portal,
        CMD_HANDLE_REISSUE_REVIEW,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &env.request_id,
            cached,
            ctx.correlation_id,
        )));
    }

    // Explicit 403 STEP_UP_REQUIRED when proof_id is absent, then consume single-use
    // target-bound Step-Up proof BEFORE CAS/mutation.
    let has_proof = env
        .security_references
        .as_ref()
        .or(ctx.security_references.as_ref())
        .and_then(|s| s.proof_id.as_deref())
        .is_some_and(is_valid_opaque_id);
    if !has_proof {
        return Err(PortalError::step_up_required("STEP_UP_PROOF_REQUIRED"));
    }

    consume_portal_step_up(
        mgmt,
        step_up,
        env.security_references.as_ref(),
        ctx,
        &tenant_id,
        CMD_HANDLE_REISSUE_REVIEW,
        Some(&env.input.reservation_id),
        true,
    )?;

    let existing = portal
        .handle_by_reservation_id(&env.input.reservation_id)
        .cloned()
        .ok_or(PortalError::not_found("HANDLE_RESERVATION_NOT_FOUND"))?;

    if let Some(ref rec_tenant) = existing.tenant_id {
        if rec_tenant != &tenant_id {
            return Err(PortalError::not_found("HANDLE_RESERVATION_NOT_FOUND"));
        }
    }
    if existing.state != HandleState::Quarantined {
        return Err(PortalError::invalid_state("HANDLE_NOT_QUARANTINED"));
    }
    if env.input.generation != existing.generation {
        return Err(PortalError::conflict_with_code(
            "STALE_HANDLE_GENERATION",
            "STALE_HANDLE_GENERATION",
        ));
    }
    if expected_version != existing.version {
        return Err(PortalError::version_conflict("EXPECTED_VERSION_MISMATCH"));
    }

    let mut updated = existing;
    updated.last_reissue_reason = Some(env.input.reason_code.trim().to_owned());
    match env.input.decision {
        HandleReissueDecision::Approve => {
            updated.generation = updated.generation.saturating_add(1);
            updated.handle_link_token = fresh_id(portal, "hlt");
            match norm_reclaim_subject {
                Some(subj) => {
                    updated.state = HandleState::Claimed;
                    updated.owner_subject_id = Some(subj.to_owned());
                    updated.tenant_id = Some(tenant_id.clone());
                }
                None => {
                    updated.state = HandleState::Available;
                    updated.owner_subject_id = None;
                }
            }
        }
        HandleReissueDecision::Deny => {
            updated.state = HandleState::Quarantined;
        }
    }
    updated.version = updated.version.saturating_add(1);
    updated.updated_at_secs = ctx.now_secs;

    portal
        .handles
        .insert(updated.normalized_handle.clone(), updated.clone());
    let state_version = portal.bump_version();

    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_HANDLE_REISSUE_REVIEW,
        &updated.reservation_id,
        updated.state.as_str(),
        false,
        format!(
            "handle reissue reviewed handle={} decision={} generation={} state={}",
            updated.normalized_handle,
            env.input.decision.as_str(),
            updated.generation,
            updated.state.as_str()
        ),
    );
    record_commit_receipt(
        portal,
        CMD_HANDLE_REISSUE_REVIEW,
        ctx,
        &tenant_id,
        &updated.reservation_id,
        updated.version,
    );

    let result = json!({
        "handle": handle_record_to_wire(&updated, true),
        "decision": env.input.decision.as_str(),
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_HANDLE_REISSUE_REVIEW,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &env.request_id,
        result,
        ctx.correlation_id,
    )))
}

// ============================================================================
// Unit Tests (`DEV-36 Wave 2 S5`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        authority::model::{Membership, Project, ProjectStatus, Role, Status},
        core_ops::{management_ops::StepUpProofRecord, portal::model::DEV36_SEED_TS_SECS},
    };

    const TEST_SESSION_ID: &str = "sess-dev36-s5";

    fn seeded_fixture(
        now_secs: i64,
    ) -> (AuthorityState, ManagementOpsState, StepUpState, PortalState) {
        let mut auth = AuthorityState::default();
        auth.projects.insert(
            "proj-alpha".to_owned(),
            Project {
                id: "proj-alpha".to_owned(),
                owner_subject_id: "subj-dev25-owner".to_owned(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        auth.projects.insert(
            "proj-beta".to_owned(),
            Project {
                id: "proj-beta".to_owned(),
                owner_subject_id: "subj-dev25-foreign".to_owned(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        for (id, subj, proj, role) in [
            ("mem-owner", "subj-dev25-owner", "proj-alpha", Role::Owner),
            ("mem-mod", "subj-dev25-mod", "proj-alpha", Role::Moderator),
            ("mem-member", "subj-dev25-member", "proj-alpha", Role::Member),
            ("mem-foreign", "subj-dev25-foreign", "proj-beta", Role::Owner),
        ] {
            auth.memberships.insert(
                id.to_owned(),
                Membership {
                    id: id.to_owned(),
                    subject_id: subj.to_owned(),
                    project_id: proj.to_owned(),
                    role,
                    epoch: 1,
                    version: 1,
                    status: Status::Active,
                },
            );
        }

        let mgmt = ManagementOpsState::default();
        let step_up = StepUpState::default();
        let mut portal = PortalState::default();
        portal.seed_synthetic_dev36(now_secs);
        (auth, mgmt, step_up, portal)
    }

    fn make_ctx<'a>(subject_id: &'a str, purpose: &'a str, now_secs: i64) -> PortalContext<'a> {
        PortalContext {
            subject_id,
            session_id: TEST_SESSION_ID,
            session_purpose: purpose,
            session_expires_at_secs: now_secs + 3_600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-dev36-s5",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    fn seed_reissue_step_up_proof(
        mgmt: &mut ManagementOpsState,
        proof_id: &str,
        subject_id: &str,
        reservation_id: &str,
        now_secs: i64,
    ) {
        mgmt.proofs.insert(
            proof_id.to_owned(),
            StepUpProofRecord {
                reference_id: proof_id.to_owned(),
                subject_id: subject_id.to_owned(),
                session_id: TEST_SESSION_ID.to_owned(),
                scope_kind: "TENANT".to_owned(),
                tenant_id: Some("proj-alpha".to_owned()),
                resource_id: None,
                intent_id: format!("intent-{proof_id}"),
                intent_command_id: Some(CMD_HANDLE_REISSUE_REVIEW.to_owned()),
                intent_target_id: Some(reservation_id.to_owned()),
                challenge_id: format!("chg-{proof_id}"),
                factor_receipt_id: format!("frec-{proof_id}"),
                state: "ACTIVE".to_owned(),
                version: 1,
                created_at_secs: now_secs,
                expires_at_secs: now_secs + 300,
                approval_id: None,
            },
        );
    }

    #[test]
    fn voluntary_profile_lifecycle_private_default_audience_withdraw_and_delete() {
        let t0 = DEV36_SEED_TS_SECS;
        let (auth, _mgmt, _step_up, mut portal) = seeded_fixture(t0);
        let member_ctx = make_ctx("subj-dev25-member", "STANDARD", t0);
        let mod_ctx = make_ctx("subj-dev25-mod", "STANDARD", t0);

        // Read before creation -> own_profile = null, uid_active = true
        let read0 = handle_profile_read(
            &auth,
            &portal,
            &member_ctx,
            &json!({
                "request_id": "req-pr-0",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {},
            }),
        )
        .expect("read without profile succeeds");
        assert!(!read0.mutated);
        assert!(read0.envelope["result"]["own_profile"].is_null());
        assert_eq!(read0.envelope["result"]["uid_active"], true);

        // opt_in=false rejected 400
        let opt_err = handle_profile_create(
            &auth,
            &mut portal,
            &member_ctx,
            &json!({
                "request_id": "req-pc-noopt",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "notice_version": "v1",
                    "opt_in": false,
                    "display_name": "Alice",
                },
                "idempotency_key": "idem-pc-noopt",
                "expected_version": 1,
            }),
        )
        .expect_err("opt_in=false must fail");
        assert_eq!(opt_err.status, 400);

        // Create voluntary profile -> private default, published_fields = []
        let created = handle_profile_create(
            &auth,
            &mut portal,
            &member_ctx,
            &json!({
                "request_id": "req-pc-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "notice_version": "v1",
                    "opt_in": true,
                    "display_name": "Alice Member",
                    "bio": "Private bio secret",
                },
                "idempotency_key": "idem-pc-1",
                "expected_version": 1,
            }),
        )
        .expect("profile create succeeds");
        assert!(created.mutated);
        let profile_id = created.envelope["result"]["profile"]["profile_id"]
            .as_str()
            .expect("profile_id")
            .to_owned();
        assert_eq!(created.envelope["result"]["profile"]["visibility"], "PRIVATE");
        assert_eq!(
            created.envelope["result"]["profile"]["published_fields"],
            json!([])
        );

        // Duplicate create -> 409
        let dup = handle_profile_create(
            &auth,
            &mut portal,
            &member_ctx,
            &json!({
                "request_id": "req-pc-dup",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "notice_version": "v1", "opt_in": true },
                "idempotency_key": "idem-pc-dup",
                "expected_version": 1,
            }),
        )
        .expect_err("duplicate active profile must return 409");
        assert_eq!(dup.status, 409);

        // Lookup while PRIVATE -> 404 PROFILE_NOT_VISIBLE
        let priv_lookup = handle_profile_lookup(
            &auth,
            &portal,
            &mod_ctx,
            &json!({
                "request_id": "req-pl-priv",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "profile_id": profile_id },
            }),
        )
        .expect_err("private profile must not be visible");
        assert_eq!(priv_lookup.status, 404);
        assert_eq!(priv_lookup.code, "PROFILE_NOT_VISIBLE");

        // Update with stale CAS -> 409, then valid CAS -> v2
        let stale_upd = handle_profile_update(
            &auth,
            &mut portal,
            &member_ctx,
            &json!({
                "request_id": "req-pu-stale",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "preferred_badge": "helper" },
                "idempotency_key": "idem-pu-stale",
                "expected_version": 99,
            }),
        )
        .expect_err("stale version must fail 409");
        assert_eq!(stale_upd.status, 409);

        let upd = handle_profile_update(
            &auth,
            &mut portal,
            &member_ctx,
            &json!({
                "request_id": "req-pu-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "preferred_badge": "helper" },
                "idempotency_key": "idem-pu-1",
                "expected_version": 1,
            }),
        )
        .expect("update v1 -> v2 succeeds");
        assert_eq!(upd.envelope["result"]["profile"]["version"], 2);

        // Publish COMMUNITY with ONLY display_name (bio must NOT leak!)
        let published = handle_profile_publish(
            &auth,
            &mut portal,
            &member_ctx,
            &json!({
                "request_id": "req-pp-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "published_fields": ["display_name"],
                    "visibility": "COMMUNITY",
                },
                "idempotency_key": "idem-pp-1",
                "expected_version": 2,
            }),
        )
        .expect("publish COMMUNITY succeeds");
        assert_eq!(published.envelope["result"]["profile"]["version"], 3);

        // PUBLIC audience on COMMUNITY-only -> 403 AUDIENCE_FORBIDDEN
        let pub_aud_err = handle_profile_lookup(
            &auth,
            &portal,
            &mod_ctx,
            &json!({
                "request_id": "req-pl-aud",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "profile_id": profile_id,
                    "caller_audience": "PUBLIC",
                },
            }),
        )
        .expect_err("PUBLIC audience must be rejected on COMMUNITY profile");
        assert_eq!(pub_aud_err.status, 403);
        assert_eq!(pub_aud_err.code, "AUDIENCE_FORBIDDEN");

        // COMMUNITY audience lookup returns ONLY display_name (no bio!)
        let comm_lookup = handle_profile_lookup(
            &auth,
            &portal,
            &mod_ctx,
            &json!({
                "request_id": "req-pl-comm",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "profile_id": profile_id,
                    "caller_audience": "COMMUNITY",
                    "expected_generation": 1,
                },
            }),
        )
        .expect("COMMUNITY lookup succeeds");
        assert_eq!(
            comm_lookup.envelope["result"]["fields"],
            json!({ "display_name": "Alice Member" })
        );
        assert!(comm_lookup.envelope["result"]["fields"].get("bio").is_none());

        // Stale expected_generation -> 409
        let gen_err = handle_profile_lookup(
            &auth,
            &portal,
            &mod_ctx,
            &json!({
                "request_id": "req-pl-gen",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "profile_id": profile_id,
                    "expected_generation": 99,
                },
            }),
        )
        .expect_err("mismatched generation must return 409");
        assert_eq!(gen_err.status, 409);

        // Unpublish (withdraw != delete): visibility -> PRIVATE, draft preserved!
        let unpub = handle_profile_unpublish(
            &auth,
            &mut portal,
            &member_ctx,
            &json!({
                "request_id": "req-punp-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {},
                "idempotency_key": "idem-punp-1",
                "expected_version": 3,
            }),
        )
        .expect("unpublish succeeds");
        assert_eq!(unpub.envelope["result"]["profile"]["visibility"], "PRIVATE");
        assert_eq!(
            unpub.envelope["result"]["profile"]["display_name"],
            "Alice Member"
        );
        assert_eq!(
            unpub.envelope["result"]["profile"]["bio"],
            "Private bio secret"
        );
        assert_eq!(unpub.envelope["result"]["profile"]["version"], 4);

        // Delete profile -> deleted=true, watermarks incremented, uid_active=true
        let deleted = handle_profile_delete(
            &auth,
            &mut portal,
            &member_ctx,
            &json!({
                "request_id": "req-pdel-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "reason_code": "USER_REQUEST",
                    "confirmation_ref": "confirm-del-1",
                },
                "idempotency_key": "idem-pdel-1",
                "expected_version": 4,
            }),
        )
        .expect("delete succeeds");
        assert_eq!(deleted.envelope["result"]["deleted"], true);
        assert_eq!(deleted.envelope["result"]["uid_active"], true);
        assert_eq!(deleted.envelope["result"]["delete_watermark"], 1);
        assert_eq!(deleted.envelope["result"]["cache_ack_generation"], 1);

        // Read after delete -> own_profile=null, uid_active=true, watermark=1
        let read_after = handle_profile_read(
            &auth,
            &portal,
            &member_ctx,
            &json!({
                "request_id": "req-pr-after",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {},
            }),
        )
        .expect("read after delete succeeds");
        assert!(read_after.envelope["result"]["own_profile"].is_null());
        assert_eq!(read_after.envelope["result"]["uid_active"], true);
        assert_eq!(read_after.envelope["result"]["delete_watermark"], 1);
    }

    #[test]
    fn handle_availability_privacy_rate_limit_claim_release_quarantine_and_step_up_reissue() {
        let t0 = DEV36_SEED_TS_SECS;
        let (auth, mut mgmt, mut step_up, mut portal) = seeded_fixture(t0);
        let member_ctx = make_ctx("subj-dev25-member", "STANDARD", t0);
        let mod_ctx = make_ctx("subj-dev25-mod", "STANDARD", t0);
        let owner_ctx = make_ctx("subj-dev25-owner", "STANDARD", t0);

        // Invalid handle format -> 400
        let bad_hdl = handle_handle_availability(
            &auth,
            &mut portal,
            &member_ctx,
            &json!({
                "request_id": "req-ha-bad",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "handle": "x!" },
            }),
        )
        .expect_err("invalid handle format must return 400");
        assert_eq!(bad_hdl.status, 400);

        // Claim `@Nova_Handle` -> normalized `nova_handle`, gen=1, state=CLAIMED
        let claimed = handle_handle_claim(
            &auth,
            &mut portal,
            &member_ctx,
            &json!({
                "request_id": "req-hc-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "handle": " @Nova_Handle " },
                "idempotency_key": "idem-hc-1",
                "expected_version": 1,
            }),
        )
        .expect("claim succeeds");
        let reservation_id = claimed.envelope["result"]["handle"]["reservation_id"]
            .as_str()
            .expect("reservation_id")
            .to_owned();
        let token_gen1 = claimed.envelope["result"]["handle"]["handle_link_token"]
            .as_str()
            .expect("link token")
            .to_owned();
        assert_eq!(
            claimed.envelope["result"]["handle"]["normalized_handle"],
            "nova_handle"
        );
        assert_eq!(claimed.envelope["result"]["handle"]["generation"], 1);
        assert_eq!(claimed.envelope["result"]["handle"]["state"], "CLAIMED");

        // Availability check by another caller NEVER reveals owner_subject_id or tenant_id!
        let avail = handle_handle_availability(
            &auth,
            &mut portal,
            &mod_ctx,
            &json!({
                "request_id": "req-ha-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "handle": "@NOVA_HANDLE" },
            }),
        )
        .expect("availability check succeeds");
        assert_eq!(avail.envelope["result"]["available"], false);
        assert_eq!(avail.envelope["result"]["status_code"], "CLAIMED");
        assert!(avail.envelope["result"].get("owner_subject_id").is_none());
        assert!(avail.envelope["result"].get("tenant_id").is_none());

        // Claiming already-claimed handle -> 409 HANDLE_ALREADY_CLAIMED
        let dup_claim = handle_handle_claim(
            &auth,
            &mut portal,
            &mod_ctx,
            &json!({
                "request_id": "req-hc-dup",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "handle": "nova_handle" },
                "idempotency_key": "idem-hc-dup",
                "expected_version": 1,
            }),
        )
        .expect_err("claiming claimed handle must fail 409");
        assert_eq!(dup_claim.status, 409);
        assert_eq!(dup_claim.code, "HANDLE_ALREADY_CLAIMED");

        // Non-owner cannot release -> 403
        let non_owner_rel = handle_handle_release(
            &auth,
            &mut portal,
            &mod_ctx,
            &json!({
                "request_id": "req-hr-forbid",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "handle": "nova_handle", "generation": 1 },
                "idempotency_key": "idem-hr-forbid",
                "expected_version": 1,
            }),
        )
        .expect_err("non-owner release must fail 403");
        assert_eq!(non_owner_rel.status, 403);

        // Owner releases handle -> transitions to QUARANTINED (version 2)
        let released = handle_handle_release(
            &auth,
            &mut portal,
            &member_ctx,
            &json!({
                "request_id": "req-hr-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "handle": "@nova_handle", "generation": 1 },
                "idempotency_key": "idem-hr-1",
                "expected_version": 1,
            }),
        )
        .expect("owner release succeeds");
        assert_eq!(released.envelope["result"]["handle"]["state"], "QUARANTINED");
        assert_eq!(released.envelope["result"]["handle"]["version"], 2);

        // Naive re-claim while QUARANTINED -> 409 HANDLE_QUARANTINED
        let q_claim = handle_handle_claim(
            &auth,
            &mut portal,
            &mod_ctx,
            &json!({
                "request_id": "req-hc-q",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "handle": "nova_handle" },
                "idempotency_key": "idem-hc-q",
                "expected_version": 1,
            }),
        )
        .expect_err("quarantined handle cannot be naively claimed");
        assert_eq!(q_claim.status, 409);
        assert_eq!(q_claim.code, "HANDLE_QUARANTINED");

        // Mod lacks PortalHandleReissue -> 403
        let mod_reissue = handle_handle_reissue_review(
            &auth,
            &mut mgmt,
            &mut step_up,
            &mut portal,
            &mod_ctx,
            &json!({
                "request_id": "req-re-mod",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "reservation_id": reservation_id,
                    "generation": 1,
                    "decision": "APPROVE",
                    "reason_code": "COOLDOWN_CLEARED",
                },
                "idempotency_key": "idem-re-mod",
                "expected_version": 2,
            }),
        )
        .expect_err("mod lacks reissue capability");
        assert_eq!(mod_reissue.status, 403);

        // Owner without Step-Up -> 403 STEP_UP_REQUIRED
        let no_su = handle_handle_reissue_review(
            &auth,
            &mut mgmt,
            &mut step_up,
            &mut portal,
            &owner_ctx,
            &json!({
                "request_id": "req-re-nosu",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "reservation_id": reservation_id,
                    "generation": 1,
                    "decision": "APPROVE",
                    "reason_code": "COOLDOWN_CLEARED",
                },
                "idempotency_key": "idem-re-nosu",
                "expected_version": 2,
            }),
        )
        .expect_err("missing Step-Up must fail 403");
        assert_eq!(no_su.status, 403);
        assert_eq!(no_su.code, "STEP_UP_REQUIRED");

        // Stale generation with valid Step-Up -> 409 STALE_HANDLE_GENERATION
        seed_reissue_step_up_proof(
            &mut mgmt,
            "proof-re-stale",
            "subj-dev25-owner",
            &reservation_id,
            t0,
        );
        let stale_gen = handle_handle_reissue_review(
            &auth,
            &mut mgmt,
            &mut step_up,
            &mut portal,
            &owner_ctx,
            &json!({
                "request_id": "req-re-stale",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "reservation_id": reservation_id,
                    "generation": 99,
                    "decision": "APPROVE",
                    "reason_code": "COOLDOWN_CLEARED",
                },
                "idempotency_key": "idem-re-stale",
                "expected_version": 2,
                "security_references": { "proof_id": "proof-re-stale" },
            }),
        )
        .expect_err("stale generation must return 409");
        assert_eq!(stale_gen.status, 409);
        assert_eq!(stale_gen.code, "STALE_HANDLE_GENERATION");

        // Valid Step-Up APPROVE -> generation 1 -> 2, rotates handle_link_token, resets AVAILABLE
        seed_reissue_step_up_proof(
            &mut mgmt,
            "proof-re-ok",
            "subj-dev25-owner",
            &reservation_id,
            t0,
        );
        let approved = handle_handle_reissue_review(
            &auth,
            &mut mgmt,
            &mut step_up,
            &mut portal,
            &owner_ctx,
            &json!({
                "request_id": "req-re-ok",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "reservation_id": reservation_id,
                    "generation": 1,
                    "decision": "APPROVE",
                    "reason_code": "COOLDOWN_CLEARED",
                },
                "idempotency_key": "idem-re-ok",
                "expected_version": 2,
                "security_references": { "proof_id": "proof-re-ok" },
            }),
        )
        .expect("reissue review APPROVE succeeds");
        assert_eq!(approved.envelope["result"]["handle"]["generation"], 2);
        assert_eq!(approved.envelope["result"]["handle"]["state"], "AVAILABLE");
        let token_gen2 = approved.envelope["result"]["handle"]["handle_link_token"]
            .as_str()
            .expect("rotated link token")
            .to_owned();
        assert_ne!(token_gen1, token_gen2);

        // Consumed Step-Up proof replay -> 409
        let su_replay = handle_handle_reissue_review(
            &auth,
            &mut mgmt,
            &mut step_up,
            &mut portal,
            &owner_ctx,
            &json!({
                "request_id": "req-re-replay",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {
                    "reservation_id": reservation_id,
                    "generation": 2,
                    "decision": "APPROVE",
                    "reason_code": "COOLDOWN_CLEARED",
                },
                "idempotency_key": "idem-re-replay",
                "expected_version": 3,
                "security_references": { "proof_id": "proof-re-ok" },
            }),
        )
        .expect_err("replayed proof must return 409");
        assert_eq!(su_replay.status, 409);

        // Now mod can claim generation 2 atomically!
        let reclaimed = handle_handle_claim(
            &auth,
            &mut portal,
            &mod_ctx,
            &json!({
                "request_id": "req-hc-gen2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "handle": "nova_handle" },
                "idempotency_key": "idem-hc-gen2",
                "expected_version": 1,
            }),
        )
        .expect("reclaim after reissue review succeeds");
        assert_eq!(reclaimed.envelope["result"]["handle"]["generation"], 2);
        assert_eq!(reclaimed.envelope["result"]["handle"]["state"], "CLAIMED");

        // Per-caller availability rate limit: 25 allowed, 26th -> 429 RATE_LIMITED
        for idx in 0..MAX_HANDLE_AVAILABILITY_LOOKUPS {
            let res = handle_handle_availability(
                &auth,
                &mut portal,
                &owner_ctx,
                &json!({
                    "request_id": format!("req-rl-{idx}"),
                    "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                    "input": { "handle": format!("probe_{idx}") },
                }),
            )
            .expect("within 25 lookup quota");
            assert_eq!(res.envelope["result"]["available"], true);
        }
        let limited = handle_handle_availability(
            &auth,
            &mut portal,
            &owner_ctx,
            &json!({
                "request_id": "req-rl-26",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "handle": "probe_26" },
            }),
        )
        .expect_err("26th lookup must return 429 RATE_LIMITED");
        assert_eq!(limited.status, 429);
        assert_eq!(limited.code, "RATE_LIMITED");
    }
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod exports;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod registry;

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod deletion;
