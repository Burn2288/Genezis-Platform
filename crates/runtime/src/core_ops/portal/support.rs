//! DEV-36 Wave 2 (S2 ownership): Support Tickets Lifecycle, Availability Hours,
//! Appeals & Redacted Diagnostic Linking (`CR-11.*`).
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`) and blank subjects
//!   (`401 UNAUTHENTICATED`).
//! - Role-free capability authorization via `authz::*`:
//!   - `view="QUEUE"`, `assign`, `escalate`, `close`, `link_diagnostic`, `INTERNAL` replies,
//!     and replying/reopening another user's ticket strictly require `PortalSupportTeam`.
//!   - `appeal.review` strictly requires `PortalSupportAppeal` and updates ONLY
//!     `ticket.restriction_id`, leaving all sibling restrictions untouched.
//!   - Non-team authors never see `INTERNAL` messages in `ticket.list` or `ticket.read`.
//!   - `link_diagnostic` attaches only tenant-scoped `OP_REDACTED` references without
//!     expanding tenant visibility.
//! - Uses caller-supplied UTC `ctx.now_secs` only; zero ambient wall-clock calls.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero reserved `gen` identifiers).

use super::{
    PortalContext, PortalOutcome, PortalSecurityReferencesInput, PortalWireScope,
    appealable_restriction_to_wire, authz, check_idempotency, ensure_not_bootstrap, fresh_id,
    push_audit_entry, record_commit_receipt, sha256_payload_hex, store_idempotency,
    support_hours_to_wire, support_ticket_to_wire, wrap_ok,
};
use super::model::{
    AppealDecision, LinkedDiagnosticRef, MAX_PORTAL_TEXT_LEN, PortalCapability, PortalError,
    PortalState, RestrictionStatus, SupportTicketRecord, TicketKind, TicketMessageRecord,
    TicketMessageVisibility, TicketState, is_valid_opaque_id,
};
use crate::authority::model::AuthorityState;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
mod personal;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) mod staff;
mod appeals;
mod queue;
#[cfg(feature = "ft-provisioning")]
pub(crate) mod platform;
mod schedule;
mod window;
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) use personal::{dispatch_personal, member_action};

#[cfg(all(test, feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn test_queue_access(
    state: &crate::mfa::MfaState, tenant: &str, subject: &str, now: i64,
) -> bool {
    queue::Queue::new(&state.authority, &state.portal, tenant, now).can_read(subject)
}

// Only the scoped FT dispatcher can supply a validated author context.
#[derive(Clone, Copy)]
enum TicketAccess<'a> {
    Portal(&'a AuthorityState),
    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    Personal(personal::Author<'a>),
}

impl TicketAccess<'_> {
    fn team(self, portal: &PortalState, ctx: &PortalContext<'_>, tenant: &str,
            required: PortalCapability) -> Result<bool, PortalError> {
        match self {
            Self::Portal(authority) => {
                authz::require_session_portal_capability(authority, portal, ctx, tenant, required)?;
                Ok(authz::has_portal_capability(authority, portal, tenant, ctx.subject_id,
                    PortalCapability::PortalSupportTeam, ctx.now_secs))
            }
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            Self::Personal(_) => Ok(false),
        }
    }

    fn community(self, portal: &PortalState, tenant: &str, community: &str) -> Result<(), PortalError> {
        match self {
            Self::Portal(_) => ensure_community_in_tenant(portal, tenant, community),
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            Self::Personal(author) => author.community(tenant, community),
        }
    }

    fn digest(self, command: &str, payload: &Value) -> String {
        match self {
            Self::Portal(_) => sha256_payload_hex(command, payload),
            // A cached team response must never replay into the author lane.
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            Self::Personal(_) => sha256_payload_hex(&format!("ft.personal.{command}"), payload),
        }
    }
}

const CMD_TICKET_CREATE: &str = "CR-11.ticket.create.v1";
// Project-local destination from support_tickets/shared.rs (harness-only module).
const PROJECT_ESCALATION: &str = "ESCALATED";
const CMD_TICKET_ASSIGN: &str = "CR-11.ticket.assign.v1";
const CMD_TICKET_REPLY: &str = "CR-11.ticket.reply.v1";
const CMD_TICKET_ESCALATE: &str = "CR-11.ticket.escalate.v1";
const CMD_TICKET_CLOSE: &str = "CR-11.ticket.close.v1";
const CMD_TICKET_REOPEN: &str = "CR-11.ticket.reopen.v1";
const CMD_APPEAL_REVIEW: &str = "CR-11.appeal.review.v1";
const CMD_TICKET_LINK_DIAGNOSTIC: &str = "CR-11.ticket.link_diagnostic.v1";
const MAX_TITLE_LEN: usize = 256;
const MAX_REASON_CODE_LEN: usize = 128;

// ============================================================================
// Strict Wire Deserializers (`deny_unknown_fields`)
// ============================================================================

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum TicketListView {
    My,
    Queue,
}

impl TicketListView {
    const fn as_str(self) -> &'static str {
        match self {
            Self::My => "MY",
            Self::Queue => "QUEUE",
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireGetAvailabilityInput {
    community_id: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireGetAvailabilityRequest {
    request_id: String,
    scope: PortalWireScope,
    input: WireGetAvailabilityInput,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketCreateInput {
    community_id: String,
    kind: TicketKind,
    subject_title: String,
    body: String,
    #[serde(default)]
    restriction_id: Option<String>,
    #[serde(default)]
    topic_resource_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketCreateRequest {
    request_id: String,
    scope: PortalWireScope,
    input: WireTicketCreateInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketListInput {
    view: TicketListView,
    community_id: String,
    #[serde(default)]
    state_filter: Option<TicketState>,
    #[serde(default)]
    kind: Option<TicketKind>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketListRequest {
    request_id: String,
    scope: PortalWireScope,
    input: WireTicketListInput,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketReadInput {
    ticket_id: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketReadRequest {
    request_id: String,
    scope: PortalWireScope,
    input: WireTicketReadInput,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketAssignInput {
    ticket_id: String,
    assignee_id: String,
    reason_code: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketAssignRequest {
    request_id: String,
    scope: PortalWireScope,
    input: WireTicketAssignInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketReplyInput {
    ticket_id: String,
    body: String,
    visibility: TicketMessageVisibility,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketReplyRequest {
    request_id: String,
    scope: PortalWireScope,
    input: WireTicketReplyInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketEscalateInput {
    ticket_id: String,
    target_queue_id: String,
    reason_code: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketEscalateRequest {
    request_id: String,
    scope: PortalWireScope,
    input: WireTicketEscalateInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketCloseInput {
    ticket_id: String,
    resolution_note: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketCloseRequest {
    request_id: String,
    scope: PortalWireScope,
    input: WireTicketCloseInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketReopenInput {
    ticket_id: String,
    body: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketReopenRequest {
    request_id: String,
    scope: PortalWireScope,
    input: WireTicketReopenInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireAppealReviewInput {
    ticket_id: String,
    decision: AppealDecision,
    reason_code: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireAppealReviewRequest {
    request_id: String,
    scope: PortalWireScope,
    input: WireAppealReviewInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketLinkDiagnosticInput {
    ticket_id: String,
    operation_id: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTicketLinkDiagnosticRequest {
    request_id: String,
    scope: PortalWireScope,
    input: WireTicketLinkDiagnosticInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<PortalSecurityReferencesInput>,
}

// ============================================================================
// Validation Helpers
// ============================================================================

fn validate_security_references(
    sec_refs: Option<&PortalSecurityReferencesInput>,
) -> Result<(), PortalError> {
    let Some(refs) = sec_refs else {
        return Ok(());
    };
    if let Some(ref pid) = refs.proof_id {
        if !is_valid_opaque_id(pid) {
            return Err(PortalError::invalid_request_field(
                "PROOF_ID_INVALID",
                "security_references.proof_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref jit) = refs.jit_id {
        if !is_valid_opaque_id(jit) {
            return Err(PortalError::invalid_request_field(
                "JIT_ID_INVALID",
                "security_references.jit_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref ids) = refs.approval_ids {
        if ids.is_empty() || ids.len() > 2 {
            return Err(PortalError::invalid_request_field(
                "APPROVAL_IDS_INVALID",
                "security_references.approval_ids",
                "RANGE",
            ));
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for id in ids {
            if !is_valid_opaque_id(id) || !seen.insert(id.as_str()) {
                return Err(PortalError::invalid_request_field(
                    "APPROVAL_IDS_INVALID",
                    "security_references.approval_ids",
                    "FORMAT",
                ));
            }
        }
    }
    Ok(())
}

fn require_mutation_meta<'a>(
    request_id: &str,
    idem_opt: Option<&'a str>,
    ctx_idem: Option<&'a str>,
    ver_opt: Option<u64>,
    ctx_ver: Option<u64>,
) -> Result<(&'a str, u64), PortalError> {
    if !is_valid_opaque_id(request_id) {
        return Err(PortalError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    let idem_key = idem_opt.or(ctx_idem).ok_or_else(|| {
        PortalError::invalid_request_field("IDEMPOTENCY_KEY_REQUIRED", "idempotency_key", "REQUIRED")
    })?;
    if !is_valid_opaque_id(idem_key) {
        return Err(PortalError::invalid_request_field(
            "IDEMPOTENCY_KEY_INVALID",
            "idempotency_key",
            "FORMAT",
        ));
    }
    let expected_version = ver_opt.or(ctx_ver).ok_or_else(|| {
        PortalError::invalid_request_field(
            "EXPECTED_VERSION_REQUIRED",
            "expected_version",
            "REQUIRED",
        )
    })?;
    if expected_version < 1 {
        return Err(PortalError::invalid_request_field(
            "EXPECTED_VERSION_RANGE",
            "expected_version",
            "RANGE",
        ));
    }
    Ok((idem_key, expected_version))
}

fn validate_bounded_text(
    raw: &str,
    max_len: usize,
    field: &'static str,
    detail: &'static str,
) -> Result<String, PortalError> {
    let trimmed = raw.trim();
    let count = trimmed.chars().count();
    if count == 0 || count > max_len {
        return Err(PortalError::invalid_request_field(detail, field, "RANGE"));
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\r' && c != '\t')
        || trimmed.contains('<')
        || trimmed.contains('>')
    {
        return Err(PortalError::invalid_request_field(detail, field, "FORMAT"));
    }
    Ok(trimmed.to_owned())
}

fn ensure_community_in_tenant(
    portal: &PortalState,
    tenant_id: &str,
    community_id: &str,
) -> Result<(), PortalError> {
    if !is_valid_opaque_id(community_id) {
        return Err(PortalError::invalid_request_field(
            "COMMUNITY_ID_INVALID",
            "input.community_id",
            "FORMAT",
        ));
    }
    if let Some(hours) = portal.support_hours.get(community_id) {
        if hours.tenant_id != tenant_id {
            return Err(PortalError::not_found("COMMUNITY_NOT_FOUND"));
        }
        return Ok(());
    }
    if !portal.support_hours.is_empty() {
        return Err(PortalError::not_found("COMMUNITY_NOT_FOUND"));
    }
    Ok(())
}

fn require_self_or_team_session(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    tenant_id: &str,
) -> Result<bool, PortalError> {
    ensure_not_bootstrap(ctx)?;
    if !is_valid_opaque_id(ctx.subject_id) || ctx.subject_id.trim().is_empty() {
        return Err(PortalError::unauthenticated("SUBJECT_REQUIRED"));
    }
    authz::ensure_tenant_visible(authority, portal, tenant_id, ctx.subject_id, ctx.now_secs)?;
    let has_self = authz::has_portal_capability(
        authority,
        portal,
        tenant_id,
        ctx.subject_id,
        PortalCapability::PortalSupportSelf,
        ctx.now_secs,
    );
    let has_team = authz::has_portal_capability(
        authority,
        portal,
        tenant_id,
        ctx.subject_id,
        PortalCapability::PortalSupportTeam,
        ctx.now_secs,
    );
    if !has_self && !has_team {
        return Err(PortalError::forbidden("CAPABILITY_REQUIRED"));
    }
    Ok(has_team)
}

// ============================================================================
// Public Contract Entrypoints (11 `CR-11.*` Handlers)
// ============================================================================

/// `CR-11.ticket.get_availability.v1` handler (read-only).
pub fn handle_ticket_get_availability(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let req = serde_json::from_value::<WireGetAvailabilityRequest>(req_val.clone())
        .map_err(|_| PortalError::invalid_request("TICKET_AVAILABILITY_SCHEMA_INVALID"))?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(PortalError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;
    validate_security_references(req.security_references.as_ref())?;
    if !is_valid_opaque_id(&req.input.community_id) {
        return Err(PortalError::invalid_request_field(
            "COMMUNITY_ID_INVALID",
            "input.community_id",
            "FORMAT",
        ));
    }

    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalSupportRead,
    )?;

    let Some(hours) = portal.support_hours.get(&req.input.community_id) else {
        return Err(PortalError::not_found("COMMUNITY_NOT_FOUND"));
    };
    if hours.tenant_id != tenant_id {
        return Err(PortalError::not_found("COMMUNITY_NOT_FOUND"));
    }

    Ok(PortalOutcome::read_only(wrap_ok(
        &req.request_id,
        schedule::project(authority, portal, hours, ctx.now_secs),
        ctx.correlation_id,
    )))
}

/// Only the two published channels belong in user-facing responses.
#[cfg(feature = "ft-provisioning")]
pub(crate) fn support_contacts(state: &crate::mfa::MfaState) -> Value {
    let defaults = &state.platform_settings.defaults;
    json!({
        "support_email": defaults.support_email,
        "support_handle": defaults.support_handle,
    })
}

/// Standard project adapters for the portal dispatcher. Use the same locked
/// aggregate for entry facts, ticket projection and creation.
pub(crate) fn project_projection(
    state: &crate::mfa::MfaState, ctx: &PortalContext<'_>, req: &Value,
) -> Result<PortalOutcome, PortalError> {
    let mut out = super::handle_portal_projection(&state.authority, &state.portal, ctx, req)?;
    appeals::project(&state.entry, &state.portal, ctx, &mut out.envelope["result"]);
    #[cfg(feature = "ft-provisioning")]
    {
        out.envelope["result"]["support_contacts"] = support_contacts(state);
        out.envelope["result"]["support_default_timezone"] = json!(state.platform_settings.defaults.timezone());
    }
    Ok(out)
}

pub(crate) fn project_create(
    state: &mut crate::mfa::MfaState, ctx: &PortalContext<'_>, req: &Value,
) -> Result<PortalOutcome, PortalError> {
    let authority = &state.authority;
    appeals::create(&state.entry, &mut state.portal, ctx, req,
        |p| handle_ticket_create(authority, p, ctx, req))
}

/// `CR-11.ticket.create.v1` handler (`GENERAL` or `APPEAL` with valid `restriction_id`).
pub fn handle_ticket_create(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ticket_create(TicketAccess::Portal(authority), portal, ctx, req_val)
}

fn ticket_create(
    access: TicketAccess<'_>,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let mut input = req_val.clone();
    let complaint = input["input"]["kind"] == "COMPLAINT";
    if complaint {
        input["input"]["kind"] = json!("GENERAL");
    }
    let req = serde_json::from_value::<WireTicketCreateRequest>(input)
        .map_err(|_| PortalError::invalid_request("TICKET_CREATE_SCHEMA_INVALID"))?;
    let (idem_key, expected_version) = require_mutation_meta(
        &req.request_id,
        req.idempotency_key.as_deref(),
        ctx.idempotency_key,
        req.expected_version,
        ctx.expected_version,
    )?;
    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;
    validate_security_references(req.security_references.as_ref())?;

    let subject_title = validate_bounded_text(
        &req.input.subject_title,
        MAX_TITLE_LEN,
        "input.subject_title",
        "SUBJECT_TITLE_INVALID",
    )?;
    let body = validate_bounded_text(
        &req.input.body,
        MAX_PORTAL_TEXT_LEN,
        "input.body",
        "TICKET_BODY_INVALID",
    )?;
    if let Some(ref rid) = req.input.topic_resource_id {
        if !is_valid_opaque_id(rid) {
            return Err(PortalError::invalid_request_field(
                "TOPIC_RESOURCE_ID_INVALID",
                "input.topic_resource_id",
                "FORMAT",
            ));
        }
    }

    let is_team = access.team(portal, ctx, &tenant_id, PortalCapability::PortalSupportSelf)?;

    access.community(portal, &tenant_id, &req.input.community_id)?;

    let normalized_restriction_id: Option<String> = match req.input.kind {
        TicketKind::Appeal => {
            let Some(ref raw_rid) = req.input.restriction_id else {
                return Err(PortalError::invalid_request_field(
                    "RESTRICTION_ID_REQUIRED",
                    "input.restriction_id",
                    "REQUIRED",
                ));
            };
            let trimmed = raw_rid.trim();
            if !is_valid_opaque_id(trimmed) {
                return Err(PortalError::invalid_request_field(
                    "RESTRICTION_ID_INVALID",
                    "input.restriction_id",
                    "FORMAT",
                ));
            }
            let Some(restr) = portal.appealable_restrictions.get(trimmed) else {
                return Err(PortalError::not_found("RESTRICTION_NOT_FOUND"));
            };
            if restr.restriction_id != trimmed || restr.tenant_id != tenant_id
                || restr.community_id != req.input.community_id || restr.subject_id != ctx.subject_id
                || req.input.topic_resource_id.is_some() || _scope_res_id.is_some()
            {
                return Err(PortalError::not_found("RESTRICTION_NOT_FOUND"));
            }
            Some(trimmed.to_owned())
        }
        TicketKind::General if req.input.restriction_id.is_some() => {
            return Err(PortalError::invalid_request("UNEXPECTED_RESTRICTION"));
        }
        TicketKind::General => None,
    };
    let category = if complaint { "COMPLAINT" } else { req.input.kind.as_str() };

    let idem_payload = json!({
        "tenant_id": tenant_id,
        "community_id": req.input.community_id,
        "kind": category,
        "subject_title": subject_title,
        "body": body,
        "restriction_id": normalized_restriction_id,
        "topic_resource_id": req.input.topic_resource_id,
        "expected_version": expected_version,
    });
    let payload_sha256 = access.digest(CMD_TICKET_CREATE, &idem_payload);
    if let Some(stored) = check_idempotency(
        portal,
        CMD_TICKET_CREATE,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &req.request_id,
            stored,
            ctx.correlation_id,
        )));
    }

    if let Some(id) = &normalized_restriction_id {
        let r = &portal.appealable_restrictions[id];
        if r.status != RestrictionStatus::Active {
            return Err(PortalError::not_found("RESTRICTION_NOT_FOUND"));
        }
        if r.appeal_ticket_id.is_some() {
            return Err(PortalError::version_conflict("APPEAL_ALREADY_REGISTERED"));
        }
    }

    let ticket_id = fresh_id(portal, "tkt");
    let ticket = SupportTicketRecord {
        ticket_id: ticket_id.clone(),
        tenant_id: tenant_id.clone(),
        community_id: req.input.community_id,
        author_subject_id: ctx.subject_id.to_owned(),
        kind: req.input.kind,
        state: TicketState::Open,
        subject_title,
        body,
        restriction_id: normalized_restriction_id.clone(),
        topic_resource_id: req.input.topic_resource_id,
        assignee_id: None,
        escalated_queue_id: None,
        resolution_note: None,
        appeal_decision: None,
        appeal_reason_code: None,
        messages: Vec::new(),
        linked_diagnostics: Vec::new(),
        version: 1,
        created_at_secs: ctx.now_secs,
        updated_at_secs: ctx.now_secs,
    };

    if let Some(ref rid) = normalized_restriction_id {
        if let Some(restr) = portal.appealable_restrictions.get_mut(rid) {
            if restr.tenant_id == tenant_id {
                restr.appeal_ticket_id = Some(ticket_id.clone());
                restr.updated_at_secs = ctx.now_secs;
            }
        }
    }

    let mut ticket_wire = support_ticket_to_wire(&ticket, is_team);
    if complaint {
        push_audit_entry(portal, ctx, &tenant_id, appeals::CATEGORY, &ticket_id,
            category, false, "Complaint registered".into());
        ticket_wire["kind"] = json!(category);
    }
    portal.tickets.insert(ticket_id.clone(), ticket);
    let state_version = portal.bump_version();

    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_TICKET_CREATE,
        &ticket_id,
        TicketState::Open.as_str(),
        false,
        format!("Created {} ticket {}", category, ticket_id),
    );
    let _receipt_id = record_commit_receipt(portal, CMD_TICKET_CREATE, ctx, &tenant_id, &ticket_id, 1);

    let result = json!({
        "ticket": ticket_wire,
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_TICKET_CREATE,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// `CR-11.ticket.list.v1` handler (read-only; `QUEUE` requires `portal.support.team`).
pub fn handle_ticket_list(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ticket_list(TicketAccess::Portal(authority), portal, ctx, req_val)
}

fn ticket_list(
    access: TicketAccess<'_>,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ticket_list_in(access, portal, ctx, req_val, |tenant, community| {
        access.community(portal, tenant, community)
    })
}

fn ticket_list_in(
    access: TicketAccess<'_>,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
    check_community: impl FnOnce(&str, &str) -> Result<(), PortalError>,
) -> Result<PortalOutcome, PortalError> {
    let req = serde_json::from_value::<WireTicketListRequest>(req_val.clone())
        .map_err(|_| PortalError::invalid_request("TICKET_LIST_SCHEMA_INVALID"))?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(PortalError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;
    validate_security_references(req.security_references.as_ref())?;

    let has_team = access.team(portal, ctx, &tenant_id, PortalCapability::PortalSupportRead)?;

    if req.input.view == TicketListView::Queue && !has_team {
        return Err(PortalError::forbidden("SUPPORT_TEAM_REQUIRED"));
    }

    check_community(&tenant_id, &req.input.community_id)?;

    let mut matching: Vec<&SupportTicketRecord> = portal
        .tickets
        .values()
        .filter(|t| {
            if t.tenant_id != tenant_id || t.community_id != req.input.community_id {
                return false;
            }
            if req.input.view == TicketListView::My && t.author_subject_id != ctx.subject_id {
                return false;
            }
            if let Some(sf) = req.input.state_filter {
                if t.state != sf {
                    return false;
                }
            }
            if let Some(k) = req.input.kind {
                if t.kind != k {
                    return false;
                }
            }
            true
        })
        .collect();
    matching.sort_by(|a, b| a.ticket_id.cmp(&b.ticket_id));

    let mut result = json!({
        "view": req.input.view.as_str(),
        "community_id": req.input.community_id,
    });
    let queue = if req.input.view == TicketListView::Queue {
        if _scope_res_id.is_some() {
            return Err(PortalError::forbidden("PROJECT_QUEUE_REQUIRED"));
        }
        let authority = match access {
            TicketAccess::Portal(a) => a,
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            TicketAccess::Personal(_) => return Err(PortalError::forbidden("SUPPORT_TEAM_REQUIRED")),
        };
        let queue = queue::Queue::new(authority, portal, &tenant_id, ctx.now_secs);
        result["assignees"] = json!(queue.candidates(ctx.subject_id)?);
        result["tenant_id"] = json!(tenant_id);
        Some(queue)
    } else {
        None
    };
    let mut tickets = Vec::with_capacity(matching.len());
    for t in matching {
        let staff = queue.is_some() && t.author_subject_id != ctx.subject_id;
        let mut wire = support_ticket_to_wire(t, staff);
        appeals::category(portal, &mut wire);
        if t.state == TicketState::Closed {
            let permitted = if staff {
                queue.as_ref().is_some_and(|q| q.can_reopen(ctx.subject_id))
            } else {
                t.author_subject_id == ctx.subject_id
            };
            wire["can_reopen"] = json!(permitted && recent_closure(portal, t, ctx.now_secs).is_some());
        }
        if let Some(q) = &queue {
            if staff && matches!(t.state, TicketState::Open | TicketState::Assigned | TicketState::Reopened) {
                if t.kind == TicketKind::Appeal && t.appeal_decision.is_none() {
                    if q.can_review(ctx.subject_id, t) {
                        if let Some(r) = t.restriction_id.as_ref()
                            .and_then(|id| portal.appealable_restrictions.get(id)
                                .filter(|r| &r.restriction_id == id))
                            .filter(|r| r.tenant_id == t.tenant_id && r.community_id == t.community_id
                                && r.subject_id == t.author_subject_id
                                && r.appeal_ticket_id.as_deref() == Some(t.ticket_id.as_str()))
                        {
                            wire["can_review"] = json!(true);
                            wire["review_basis"] = json!({
                                "restriction_id":r.restriction_id, "resource_id":r.resource_id,
                                "kind":r.kind, "reason_code":r.reason_code,
                            });
                        }
                    }
                }
                wire["can_close"] = json!(q.can_close(ctx.subject_id, t) && has_review(t));
                wire["can_reply"] = json!(q.can_reply(ctx.subject_id, false));
                wire["can_note"] = json!(q.can_reply(ctx.subject_id, true));
                if t.escalated_queue_id.is_none() && q.can_escalate(ctx.subject_id, t) {
                    wire["escalation_target"] = json!(PROJECT_ESCALATION);
                }
            }
        }
        tickets.push(wire);
    }
    result["tickets"] = Value::Array(tickets);
    Ok(PortalOutcome::read_only(wrap_ok(&req.request_id, result, ctx.correlation_id)))
}

/// `CR-11.ticket.read.v1` handler (read-only; filters `INTERNAL` messages for non-team authors).
pub fn handle_ticket_read(
    authority: &AuthorityState,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ticket_read(TicketAccess::Portal(authority), portal, ctx, req_val)
}

fn ticket_read(
    access: TicketAccess<'_>,
    portal: &PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let req = serde_json::from_value::<WireTicketReadRequest>(req_val.clone())
        .map_err(|_| PortalError::invalid_request("TICKET_READ_SCHEMA_INVALID"))?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(PortalError::invalid_request_field(
            "REQUEST_ID_INVALID",
            "request_id",
            "FORMAT",
        ));
    }
    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;
    validate_security_references(req.security_references.as_ref())?;
    if !is_valid_opaque_id(&req.input.ticket_id) {
        return Err(PortalError::invalid_request_field(
            "TICKET_ID_INVALID",
            "input.ticket_id",
            "FORMAT",
        ));
    }

    let has_team = access.team(portal, ctx, &tenant_id, PortalCapability::PortalSupportRead)?;

    let Some(ticket) = portal.tickets.get(&req.input.ticket_id) else {
        return Err(PortalError::not_found("TICKET_NOT_FOUND"));
    };
    if ticket.tenant_id != tenant_id {
        return Err(PortalError::not_found("TICKET_NOT_FOUND"));
    }

    if ticket.author_subject_id != ctx.subject_id && !has_team {
        return Err(PortalError::forbidden("TICKET_ACCESS_DENIED"));
    }

    let mut wire = support_ticket_to_wire(ticket, has_team && ticket.author_subject_id != ctx.subject_id);
    appeals::category(portal, &mut wire);
    Ok(PortalOutcome::read_only(wrap_ok(
        &req.request_id, json!({"ticket": wire}), ctx.correlation_id,
    )))
}

/// `CR-11.ticket.assign.v1` handler (`portal.support.team`, CAS `expected_version == ticket.version`).
pub fn handle_ticket_assign(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let req = serde_json::from_value::<WireTicketAssignRequest>(req_val.clone())
        .map_err(|_| PortalError::invalid_request("TICKET_ASSIGN_SCHEMA_INVALID"))?;
    let (idem_key, expected_version) = require_mutation_meta(
        &req.request_id,
        req.idempotency_key.as_deref(),
        ctx.idempotency_key,
        req.expected_version,
        ctx.expected_version,
    )?;
    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;
    validate_security_references(req.security_references.as_ref())?;

    if !is_valid_opaque_id(&req.input.ticket_id) {
        return Err(PortalError::invalid_request_field(
            "TICKET_ID_INVALID",
            "input.ticket_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.assignee_id) {
        return Err(PortalError::invalid_request_field(
            "ASSIGNEE_ID_INVALID",
            "input.assignee_id",
            "FORMAT",
        ));
    }
    let reason_code = validate_bounded_text(
        &req.input.reason_code,
        MAX_REASON_CODE_LEN,
        "input.reason_code",
        "REASON_CODE_INVALID",
    )?;

    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalSupportTeam,
    )?;

    let queue = queue::Queue::new(authority, portal, &tenant_id, ctx.now_secs);
    if _scope_res_id.is_some() || !queue.can_assign(ctx.subject_id) {
        return Err(PortalError::forbidden("TICKET_ASSIGN_REQUIRED"));
    }
    if !queue.eligible(&req.input.assignee_id) {
        return Err(PortalError::forbidden("ASSIGNEE_NOT_ELIGIBLE"));
    }

    let idem_payload = json!({
        "tenant_id": tenant_id,
        "ticket_id": req.input.ticket_id,
        "assignee_id": req.input.assignee_id,
        "reason_code": reason_code,
        "expected_version": expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_TICKET_ASSIGN, &idem_payload);
    if let Some(stored) = check_idempotency(
        portal,
        CMD_TICKET_ASSIGN,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &req.request_id,
            stored,
            ctx.correlation_id,
        )));
    }

    let (ticket_wire, new_ticket_ver) = {
        let Some(ticket) = portal.tickets.get_mut(&req.input.ticket_id) else {
            return Err(PortalError::not_found("TICKET_NOT_FOUND"));
        };
        if ticket.tenant_id != tenant_id {
            return Err(PortalError::not_found("TICKET_NOT_FOUND"));
        }
        if expected_version != ticket.version {
            return Err(PortalError::version_conflict("TICKET_VERSION_CONFLICT"));
        }
        if ticket.state == TicketState::Closed {
            return Err(PortalError::invalid_state("TICKET_CLOSED"));
        }
        if ticket.state == TicketState::Escalated {
            return Err(PortalError::invalid_state("TICKET_OUTSIDE_PROJECT_QUEUE"));
        }
        ticket.assignee_id = Some(req.input.assignee_id.clone());
        if matches!(ticket.state, TicketState::Open | TicketState::Reopened) {
            ticket.state = TicketState::Assigned;
        }
        ticket.version = ticket.version.saturating_add(1);
        ticket.updated_at_secs = ctx.now_secs;
        (support_ticket_to_wire(ticket, ticket.author_subject_id != ctx.subject_id), ticket.version)
    };

    let state_version = portal.bump_version();
    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_TICKET_ASSIGN,
        &req.input.ticket_id,
        TicketState::Assigned.as_str(),
        false,
        format!(
            "Assigned ticket {} to {} ({})",
            req.input.ticket_id, req.input.assignee_id, reason_code
        ),
    );
    let _receipt_id = record_commit_receipt(
        portal,
        CMD_TICKET_ASSIGN,
        ctx,
        &tenant_id,
        &req.input.ticket_id,
        new_ticket_ver,
    );

    let result = json!({
        "ticket": ticket_wire,
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_TICKET_ASSIGN,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// `CR-11.ticket.reply.v1` handler (author `PUBLIC` or team `PUBLIC|INTERNAL`, CAS).
pub fn handle_ticket_reply(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ticket_reply(TicketAccess::Portal(authority), portal, ctx, req_val)
}

fn ticket_reply(
    access: TicketAccess<'_>,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let req = serde_json::from_value::<WireTicketReplyRequest>(req_val.clone())
        .map_err(|_| PortalError::invalid_request("TICKET_REPLY_SCHEMA_INVALID"))?;
    let (idem_key, expected_version) = require_mutation_meta(
        &req.request_id,
        req.idempotency_key.as_deref(),
        ctx.idempotency_key,
        req.expected_version,
        ctx.expected_version,
    )?;
    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;
    validate_security_references(req.security_references.as_ref())?;

    if !is_valid_opaque_id(&req.input.ticket_id) {
        return Err(PortalError::invalid_request_field(
            "TICKET_ID_INVALID",
            "input.ticket_id",
            "FORMAT",
        ));
    }
    let body = validate_bounded_text(
        &req.input.body,
        MAX_PORTAL_TEXT_LEN,
        "input.body",
        "REPLY_BODY_INVALID",
    )?;

    let has_team = match access {
        TicketAccess::Portal(authority) => require_self_or_team_session(authority, portal, ctx, &tenant_id)?,
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        TicketAccess::Personal(_) => false,
    };
    if req.input.visibility == TicketMessageVisibility::Internal && !has_team {
        return Err(PortalError::forbidden("INTERNAL_NOTE_TEAM_REQUIRED"));
    }

    // Check current access before replay. A cached staff response can include notes.
    let current = portal.tickets.get(&req.input.ticket_id)
        .filter(|t| t.tenant_id == tenant_id)
        .ok_or_else(|| PortalError::not_found("TICKET_NOT_FOUND"))?;
    let internal = req.input.visibility == TicketMessageVisibility::Internal;
    if current.author_subject_id == ctx.subject_id {
        if internal {
            return Err(PortalError::forbidden("AUTHOR_CANNOT_ADD_INTERNAL_NOTE"));
        }
    } else {
        let authority = match access {
            TicketAccess::Portal(a) => a,
            #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
            TicketAccess::Personal(_) => return Err(PortalError::forbidden("SUPPORT_TEAM_REQUIRED")),
        };
        if !has_team || _scope_res_id.is_some()
            || !queue::Queue::new(authority, portal, &tenant_id, ctx.now_secs)
                .can_reply(ctx.subject_id, internal)
        {
            return Err(PortalError::forbidden("TICKET_REPLY_REQUIRED"));
        }
    }

    let idem_payload = json!({
        "tenant_id": tenant_id,
        "ticket_id": req.input.ticket_id,
        "body": body,
        "visibility": req.input.visibility.as_str(),
        "expected_version": expected_version,
    });
    let payload_sha256 = access.digest(CMD_TICKET_REPLY, &idem_payload);
    if let Some(stored) = check_idempotency(
        portal,
        CMD_TICKET_REPLY,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &req.request_id,
            stored,
            ctx.correlation_id,
        )));
    }

    // Pre-validate ticket existence, ownership, CAS, and non-closed state before allocating message_id.
    {
        let Some(ticket) = portal.tickets.get(&req.input.ticket_id) else {
            return Err(PortalError::not_found("TICKET_NOT_FOUND"));
        };
        if ticket.tenant_id != tenant_id {
            return Err(PortalError::not_found("TICKET_NOT_FOUND"));
        }
        if ticket.author_subject_id != ctx.subject_id && !has_team {
            return Err(PortalError::forbidden("SUPPORT_TEAM_REQUIRED"));
        }
        if expected_version != ticket.version {
            return Err(PortalError::version_conflict("TICKET_VERSION_CONFLICT"));
        }
        if ticket.state == TicketState::Closed {
            return Err(PortalError::invalid_state("TICKET_CLOSED"));
        }
    }

    let message_id = fresh_id(portal, "tmsg");
    let (ticket_wire, new_ticket_ver, outcome_state) = {
        let ticket = portal
            .tickets
            .get_mut(&req.input.ticket_id)
            .ok_or_else(|| PortalError::not_found("TICKET_NOT_FOUND"))?;
        ticket.messages.push(TicketMessageRecord {
            message_id: message_id.clone(),
            author_subject_id: ctx.subject_id.to_owned(),
            visibility: req.input.visibility,
            body,
            created_at_secs: ctx.now_secs,
        });
        ticket.version = ticket.version.saturating_add(1);
        ticket.updated_at_secs = ctx.now_secs;
        (
            support_ticket_to_wire(ticket, has_team && ticket.author_subject_id != ctx.subject_id),
            ticket.version,
            ticket.state.as_str(),
        )
    };

    let state_version = portal.bump_version();
    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_TICKET_REPLY,
        &req.input.ticket_id,
        outcome_state,
        false,
        format!(
            "Posted {} reply {} on ticket {}",
            req.input.visibility.as_str(),
            message_id,
            req.input.ticket_id
        ),
    );
    let _receipt_id = record_commit_receipt(
        portal,
        CMD_TICKET_REPLY,
        ctx,
        &tenant_id,
        &req.input.ticket_id,
        new_ticket_ver,
    );

    let result = json!({
        "ticket": ticket_wire,
        "message_id": message_id,
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_TICKET_REPLY,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// `CR-11.ticket.escalate.v1` handler (`portal.support.team`, transfer to project second line, reset to OPEN, CAS).
pub fn handle_ticket_escalate(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let req = serde_json::from_value::<WireTicketEscalateRequest>(req_val.clone())
        .map_err(|_| PortalError::invalid_request("TICKET_ESCALATE_SCHEMA_INVALID"))?;
    let (idem_key, expected_version) = require_mutation_meta(
        &req.request_id,
        req.idempotency_key.as_deref(),
        ctx.idempotency_key,
        req.expected_version,
        ctx.expected_version,
    )?;
    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;
    validate_security_references(req.security_references.as_ref())?;

    if !is_valid_opaque_id(&req.input.ticket_id) {
        return Err(PortalError::invalid_request_field(
            "TICKET_ID_INVALID",
            "input.ticket_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.target_queue_id) {
        return Err(PortalError::invalid_request_field(
            "TARGET_QUEUE_ID_INVALID",
            "input.target_queue_id",
            "FORMAT",
        ));
    }
    let reason_code = validate_bounded_text(
        &req.input.reason_code,
        MAX_REASON_CODE_LEN,
        "input.reason_code",
        "REASON_CODE_INVALID",
    )?;

    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalSupportTeam,
    )?;

    let current = portal.tickets.get(&req.input.ticket_id)
        .filter(|t| t.tenant_id == tenant_id)
        .ok_or_else(|| PortalError::not_found("TICKET_NOT_FOUND"))?;
    if _scope_res_id.is_some() || req.input.target_queue_id != PROJECT_ESCALATION
        || current.author_subject_id == ctx.subject_id
        || !queue::Queue::new(authority, portal, &tenant_id, ctx.now_secs)
            .can_escalate(ctx.subject_id, current)
    {
        return Err(PortalError::forbidden("PROJECT_ESCALATION_REQUIRED"));
    }

    let idem_payload = json!({
        "tenant_id": tenant_id,
        "ticket_id": req.input.ticket_id,
        "target_queue_id": req.input.target_queue_id,
        "reason_code": reason_code,
        "expected_version": expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_TICKET_ESCALATE, &idem_payload);
    if let Some(stored) = check_idempotency(
        portal,
        CMD_TICKET_ESCALATE,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &req.request_id,
            stored,
            ctx.correlation_id,
        )));
    }

    let (ticket_wire, new_ticket_ver) = {
        let Some(ticket) = portal.tickets.get_mut(&req.input.ticket_id) else {
            return Err(PortalError::not_found("TICKET_NOT_FOUND"));
        };
        if ticket.tenant_id != tenant_id {
            return Err(PortalError::not_found("TICKET_NOT_FOUND"));
        }
        if expected_version != ticket.version {
            return Err(PortalError::version_conflict("TICKET_VERSION_CONFLICT"));
        }
        if ticket.state == TicketState::Closed {
            return Err(PortalError::invalid_state("TICKET_CLOSED"));
        }
        if ticket.escalated_queue_id.is_some() || ticket.state == TicketState::Escalated {
            return Err(PortalError::invalid_state("TICKET_ALREADY_ESCALATED"));
        }
        ticket.assignee_id = None;
        ticket.state = TicketState::Open;
        ticket.escalated_queue_id = Some(req.input.target_queue_id.clone());
        ticket.version = ticket.version.saturating_add(1);
        ticket.updated_at_secs = ctx.now_secs;
        (support_ticket_to_wire(ticket, ticket.author_subject_id != ctx.subject_id), ticket.version)
    };

    let state_version = portal.bump_version();
    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_TICKET_ESCALATE,
        &req.input.ticket_id,
        TicketState::Open.as_str(),
        false,
        format!(
            "Escalated ticket {} to queue {} ({})",
            req.input.ticket_id, req.input.target_queue_id, reason_code
        ),
    );
    let _receipt_id = record_commit_receipt(
        portal,
        CMD_TICKET_ESCALATE,
        ctx,
        &tenant_id,
        &req.input.ticket_id,
        new_ticket_ver,
    );

    let result = json!({
        "ticket": ticket_wire,
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_TICKET_ESCALATE,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

fn has_review(ticket: &SupportTicketRecord) -> bool {
    ticket.kind != TicketKind::Appeal
        || (ticket.appeal_decision.is_some() && ticket.restriction_id.is_some())
}

// Only the committed close establishes the deadline. Later diagnostics may
// change updated_at_secs without starting a new seven-day window.
fn recent_closure<'a>(
    portal: &'a PortalState,
    ticket: &SupportTicketRecord,
    now: i64,
) -> Option<&'a super::model::PortalCommitReceipt> {
    let receipt = portal.commit_receipts.iter().rev().find(|r| {
        r.command_id == CMD_TICKET_CLOSE && r.tenant_id == ticket.tenant_id
            && r.target_id == ticket.ticket_id
    })?;
    let age = now.checked_sub(receipt.recorded_at_secs)?;
    (ticket.state == TicketState::Closed && receipt.version <= ticket.version
        && (0..=crate::support_tickets::model::REOPEN_SECONDS).contains(&age))
        .then_some(receipt)
}

/// `CR-11.ticket.close.v1` handler (`portal.support.team`, non-empty `resolution_note`, CAS).
pub fn handle_ticket_close(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let req = serde_json::from_value::<WireTicketCloseRequest>(req_val.clone())
        .map_err(|_| PortalError::invalid_request("TICKET_CLOSE_SCHEMA_INVALID"))?;
    let (idem_key, expected_version) = require_mutation_meta(
        &req.request_id,
        req.idempotency_key.as_deref(),
        ctx.idempotency_key,
        req.expected_version,
        ctx.expected_version,
    )?;
    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;
    validate_security_references(req.security_references.as_ref())?;

    if !is_valid_opaque_id(&req.input.ticket_id) {
        return Err(PortalError::invalid_request_field(
            "TICKET_ID_INVALID",
            "input.ticket_id",
            "FORMAT",
        ));
    }
    let resolution_note = validate_bounded_text(
        &req.input.resolution_note,
        MAX_PORTAL_TEXT_LEN,
        "input.resolution_note",
        "RESOLUTION_NOTE_REQUIRED",
    )?;

    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalSupportTeam,
    )?;

    let current = portal.tickets.get(&req.input.ticket_id)
        .filter(|t| t.tenant_id == tenant_id)
        .ok_or_else(|| PortalError::not_found("TICKET_NOT_FOUND"))?;
    if _scope_res_id.is_some()
        || !queue::Queue::new(authority, portal, &tenant_id, ctx.now_secs)
            .can_close(ctx.subject_id, current)
    {
        return Err(PortalError::forbidden("TICKET_CLOSE_REQUIRED"));
    }

    let idem_payload = json!({
        "tenant_id": tenant_id,
        "ticket_id": req.input.ticket_id,
        "resolution_note": resolution_note,
        "expected_version": expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_TICKET_CLOSE, &idem_payload);
    if let Some(stored) = check_idempotency(
        portal,
        CMD_TICKET_CLOSE,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &req.request_id,
            stored,
            ctx.correlation_id,
        )));
    }

    let (ticket_wire, new_ticket_ver) = {
        let Some(ticket) = portal.tickets.get_mut(&req.input.ticket_id) else {
            return Err(PortalError::not_found("TICKET_NOT_FOUND"));
        };
        if ticket.tenant_id != tenant_id {
            return Err(PortalError::not_found("TICKET_NOT_FOUND"));
        }
        if expected_version != ticket.version {
            return Err(PortalError::version_conflict("TICKET_VERSION_CONFLICT"));
        }
        if ticket.state == TicketState::Closed {
            return Err(PortalError::invalid_state("TICKET_ALREADY_CLOSED"));
        }
        if !has_review(ticket) || ticket.state == TicketState::Escalated {
            return Err(PortalError::invalid_state("TICKET_REVIEW_REQUIRED"));
        }
        // The portal close contract commits the visible outcome and closure together.
        ticket.resolution_note = Some(resolution_note);
        ticket.state = TicketState::Closed;
        ticket.version = ticket.version.saturating_add(1);
        ticket.updated_at_secs = ctx.now_secs;
        (support_ticket_to_wire(ticket, ticket.author_subject_id != ctx.subject_id), ticket.version)
    };

    let state_version = portal.bump_version();
    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_TICKET_CLOSE,
        &req.input.ticket_id,
        TicketState::Closed.as_str(),
        false,
        format!("Closed ticket {}", req.input.ticket_id),
    );
    let _receipt_id = record_commit_receipt(
        portal,
        CMD_TICKET_CLOSE,
        ctx,
        &tenant_id,
        &req.input.ticket_id,
        new_ticket_ver,
    );

    let result = json!({
        "ticket": ticket_wire,
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_TICKET_CLOSE,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// `CR-11.ticket.reopen.v1` handler (own closed ticket or team, requires `Closed` + CAS).
pub fn handle_ticket_reopen(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    ticket_reopen(TicketAccess::Portal(authority), portal, ctx, req_val)
}

fn ticket_reopen(
    access: TicketAccess<'_>,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let req = serde_json::from_value::<WireTicketReopenRequest>(req_val.clone())
        .map_err(|_| PortalError::invalid_request("TICKET_REOPEN_SCHEMA_INVALID"))?;
    let (idem_key, expected_version) = require_mutation_meta(
        &req.request_id,
        req.idempotency_key.as_deref(),
        ctx.idempotency_key,
        req.expected_version,
        ctx.expected_version,
    )?;
    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;
    validate_security_references(req.security_references.as_ref())?;

    if !is_valid_opaque_id(&req.input.ticket_id) {
        return Err(PortalError::invalid_request_field(
            "TICKET_ID_INVALID",
            "input.ticket_id",
            "FORMAT",
        ));
    }
    let body = validate_bounded_text(
        &req.input.body,
        MAX_PORTAL_TEXT_LEN,
        "input.body",
        "REOPEN_BODY_INVALID",
    )?;

    let has_team = match access {
        TicketAccess::Portal(authority) => require_self_or_team_session(authority, portal, ctx, &tenant_id)?,
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        TicketAccess::Personal(_) => false,
    };
    let current = portal.tickets.get(&req.input.ticket_id)
        .filter(|t| t.tenant_id == tenant_id)
        .ok_or_else(|| PortalError::not_found("TICKET_NOT_FOUND"))?;
    let permitted = match access {
        TicketAccess::Portal(authority) if current.author_subject_id == ctx.subject_id => {
            use crate::authority::{model::{Action, Scope}, policy};
            let scope = Scope::Project { project_id: tenant_id.clone() };
            authority.membership(&tenant_id, ctx.subject_id).is_some_and(|m| {
                policy::authorize_member(authority, ctx.subject_id, m.role,
                    Action::TicketReopen, &scope, ctx.now_secs).is_ok()
            })
        }
        TicketAccess::Portal(authority) => has_team
            && queue::Queue::new(authority, portal, &tenant_id, ctx.now_secs).can_reopen(ctx.subject_id),
        #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
        TicketAccess::Personal(_) => current.author_subject_id == ctx.subject_id,
    };
    if !permitted || _scope_res_id.is_some() {
        return Err(PortalError::forbidden("TICKET_REOPEN_REQUIRED"));
    }
    let idem_payload = json!({
        "tenant_id": tenant_id,
        "ticket_id": req.input.ticket_id,
        "body": body,
        "expected_version": expected_version,
    });
    let payload_sha256 = access.digest(CMD_TICKET_REOPEN, &idem_payload);
    if let Some(stored) = check_idempotency(
        portal,
        CMD_TICKET_REOPEN,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &req.request_id,
            stored,
            ctx.correlation_id,
        )));
    }

    {
        let Some(ticket) = portal.tickets.get(&req.input.ticket_id) else {
            return Err(PortalError::not_found("TICKET_NOT_FOUND"));
        };
        if ticket.tenant_id != tenant_id {
            return Err(PortalError::not_found("TICKET_NOT_FOUND"));
        }
        if ticket.author_subject_id != ctx.subject_id && !has_team {
            return Err(PortalError::forbidden("SUPPORT_TEAM_REQUIRED"));
        }
        if ticket.state != TicketState::Closed {
            return Err(PortalError::invalid_state("TICKET_NOT_CLOSED"));
        }
        if expected_version != ticket.version {
            return Err(PortalError::version_conflict("TICKET_VERSION_CONFLICT"));
        }
    }

    let receipt = recent_closure(portal, current, ctx.now_secs)
        .ok_or_else(|| PortalError::invalid_state("REOPEN_WINDOW_EXPIRED"))?;
    let previous = current.resolution_note.clone().map(|body| {
        (body, receipt.subject_id.clone(), receipt.recorded_at_secs)
    });
    let history = previous.map(|(body, author_subject_id, created_at_secs)| TicketMessageRecord {
        message_id: fresh_id(portal, "tmsg"),
        author_subject_id,
        visibility: TicketMessageVisibility::Public,
        body,
        created_at_secs,
    });
    let message_id = fresh_id(portal, "tmsg");
    let (ticket_wire, new_ticket_ver) = {
        let ticket = portal
            .tickets
            .get_mut(&req.input.ticket_id)
            .ok_or_else(|| PortalError::not_found("TICKET_NOT_FOUND"))?;
        ticket.state = TicketState::Open;
        ticket.assignee_id = None;
        ticket.resolution_note = None;
        ticket.appeal_decision = None;
        ticket.appeal_reason_code = None;
        ticket.messages.extend(history);
        ticket.messages.push(TicketMessageRecord {
            message_id,
            author_subject_id: ctx.subject_id.to_owned(),
            visibility: TicketMessageVisibility::Public,
            body,
            created_at_secs: ctx.now_secs,
        });
        ticket.version = ticket.version.saturating_add(1);
        ticket.updated_at_secs = ctx.now_secs;
        (support_ticket_to_wire(ticket, has_team && ticket.author_subject_id != ctx.subject_id), ticket.version)
    };

    let state_version = portal.bump_version();
    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_TICKET_REOPEN,
        &req.input.ticket_id,
        TicketState::Open.as_str(),
        false,
        format!("Reopened ticket {}", req.input.ticket_id),
    );
    let _receipt_id = record_commit_receipt(
        portal,
        CMD_TICKET_REOPEN,
        ctx,
        &tenant_id,
        &req.input.ticket_id,
        new_ticket_ver,
    );

    let result = json!({
        "ticket": ticket_wire,
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_TICKET_REOPEN,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// `CR-11.appeal.review.v1` handler (`portal.support.appeal`; updates ONLY target `restriction_id`).
pub fn handle_appeal_review(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let req = serde_json::from_value::<WireAppealReviewRequest>(req_val.clone())
        .map_err(|_| PortalError::invalid_request("APPEAL_REVIEW_SCHEMA_INVALID"))?;
    let (idem_key, expected_version) = require_mutation_meta(
        &req.request_id,
        req.idempotency_key.as_deref(),
        ctx.idempotency_key,
        req.expected_version,
        ctx.expected_version,
    )?;
    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;
    validate_security_references(req.security_references.as_ref())?;

    if !is_valid_opaque_id(&req.input.ticket_id) {
        return Err(PortalError::invalid_request_field(
            "TICKET_ID_INVALID",
            "input.ticket_id",
            "FORMAT",
        ));
    }
    let reason_code = validate_bounded_text(
        &req.input.reason_code,
        MAX_REASON_CODE_LEN,
        "input.reason_code",
        "REASON_CODE_INVALID",
    )?;

    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalSupportAppeal,
    )?;

    let current = portal.tickets.get(&req.input.ticket_id)
        .filter(|t| t.tenant_id == tenant_id)
        .ok_or_else(|| PortalError::not_found("TICKET_NOT_FOUND"))?;
    if _scope_res_id.is_some() || !queue::Queue::new(authority, portal, &tenant_id, ctx.now_secs)
        .can_review(ctx.subject_id, current) {
        return Err(PortalError::forbidden("ASSIGNED_REVIEWER_REQUIRED"));
    }

    let idem_payload = json!({
        "tenant_id": tenant_id,
        "ticket_id": req.input.ticket_id,
        "decision": req.input.decision.as_str(),
        "reason_code": reason_code,
        "expected_version": expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_APPEAL_REVIEW, &idem_payload);
    if let Some(stored) = check_idempotency(
        portal,
        CMD_APPEAL_REVIEW,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &req.request_id,
            stored,
            ctx.correlation_id,
        )));
    }

    let target_restriction_id = {
        let Some(ticket) = portal.tickets.get(&req.input.ticket_id) else {
            return Err(PortalError::not_found("TICKET_NOT_FOUND"));
        };
        if ticket.tenant_id != tenant_id {
            return Err(PortalError::not_found("TICKET_NOT_FOUND"));
        }
        if ticket.kind != TicketKind::Appeal {
            return Err(PortalError::invalid_state("NOT_AN_APPEAL_TICKET"));
        }
        let Some(ref rid) = ticket.restriction_id else {
            return Err(PortalError::invalid_state("APPEAL_RESTRICTION_MISSING"));
        };
        if expected_version != ticket.version {
            return Err(PortalError::version_conflict("TICKET_VERSION_CONFLICT"));
        }
        if ticket.appeal_decision.is_some() || ticket.state == TicketState::Closed {
            return Err(PortalError::invalid_state("APPEAL_REVIEW_UNAVAILABLE"));
        }
        rid.clone()
    };

    let new_status = match req.input.decision {
        AppealDecision::Uphold => RestrictionStatus::Upheld,
        AppealDecision::Overturn => RestrictionStatus::Overturned,
        AppealDecision::Reduce => RestrictionStatus::Reduced,
    };

    // Update ONLY `ticket.restriction_id`, leaving every sibling restriction untouched.
    let restriction_wire = {
        let Some(restr) = portal.appealable_restrictions.get_mut(&target_restriction_id) else {
            return Err(PortalError::not_found("RESTRICTION_NOT_FOUND"));
        };
        if restr.tenant_id != tenant_id || restr.community_id != current.community_id
            || restr.subject_id != current.author_subject_id || restr.restriction_id != target_restriction_id
            || restr.appeal_ticket_id.as_deref() != Some(req.input.ticket_id.as_str())
        {
            return Err(PortalError::not_found("RESTRICTION_NOT_FOUND"));
        }
        // Review records the decision only. The live moderation measure remains unchanged.
        restr.status = new_status;
        restr.appeal_ticket_id = Some(req.input.ticket_id.clone());
        restr.version = restr.version.saturating_add(1);
        restr.updated_at_secs = ctx.now_secs;
        appealable_restriction_to_wire(restr)
    };

    let (ticket_wire, new_ticket_ver) = {
        let ticket = portal
            .tickets
            .get_mut(&req.input.ticket_id)
            .ok_or_else(|| PortalError::not_found("TICKET_NOT_FOUND"))?;
        ticket.appeal_decision = Some(req.input.decision);
        ticket.appeal_reason_code = Some(reason_code.clone());
        ticket.version = ticket.version.saturating_add(1);
        ticket.updated_at_secs = ctx.now_secs;
        (support_ticket_to_wire(ticket, ticket.author_subject_id != ctx.subject_id), ticket.version)
    };

    let state_version = portal.bump_version();
    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_APPEAL_REVIEW,
        &req.input.ticket_id,
        new_status.as_str(),
        false,
        format!(
            "Appeal ticket {} decided {} on restriction {} ({})",
            req.input.ticket_id,
            req.input.decision.as_str(),
            target_restriction_id,
            reason_code
        ),
    );
    let _receipt_id = record_commit_receipt(
        portal,
        CMD_APPEAL_REVIEW,
        ctx,
        &tenant_id,
        &req.input.ticket_id,
        new_ticket_ver,
    );

    let result = json!({
        "ticket": ticket_wire,
        "restriction": restriction_wire,
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_APPEAL_REVIEW,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// `CR-11.ticket.link_diagnostic.v1` handler (`portal.support.team`, `OP_REDACTED` link only, CAS).
pub fn handle_ticket_link_diagnostic(
    authority: &AuthorityState,
    portal: &mut PortalState,
    ctx: &PortalContext<'_>,
    req_val: &Value,
) -> Result<PortalOutcome, PortalError> {
    let req = serde_json::from_value::<WireTicketLinkDiagnosticRequest>(req_val.clone())
        .map_err(|_| PortalError::invalid_request("TICKET_LINK_DIAGNOSTIC_SCHEMA_INVALID"))?;
    let (idem_key, expected_version) = require_mutation_meta(
        &req.request_id,
        req.idempotency_key.as_deref(),
        ctx.idempotency_key,
        req.expected_version,
        ctx.expected_version,
    )?;
    let (tenant_id, _scope_res_id) = req.scope.require_tenant_scope()?;
    validate_security_references(req.security_references.as_ref())?;

    if !is_valid_opaque_id(&req.input.ticket_id) {
        return Err(PortalError::invalid_request_field(
            "TICKET_ID_INVALID",
            "input.ticket_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&req.input.operation_id) {
        return Err(PortalError::invalid_request_field(
            "OPERATION_ID_INVALID",
            "input.operation_id",
            "FORMAT",
        ));
    }

    authz::require_session_portal_capability(
        authority,
        portal,
        ctx,
        &tenant_id,
        PortalCapability::PortalSupportTeam,
    )?;

    let idem_payload = json!({
        "tenant_id": tenant_id,
        "ticket_id": req.input.ticket_id,
        "operation_id": req.input.operation_id,
        "expected_version": expected_version,
    });
    let payload_sha256 = sha256_payload_hex(CMD_TICKET_LINK_DIAGNOSTIC, &idem_payload);
    if let Some(stored) = check_idempotency(
        portal,
        CMD_TICKET_LINK_DIAGNOSTIC,
        ctx.subject_id,
        idem_key,
        &payload_sha256,
    )? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            &req.request_id,
            stored,
            ctx.correlation_id,
        )));
    }

    // Resolve tenant-scoped redacted diagnostic reference (never expands tenant visibility).
    let Some(diag) = portal.redacted_diagnostics.values().find(|d| {
        d.tenant_id == tenant_id
            && (d.operation_id == req.input.operation_id
                || d.diagnostic_ref_id == req.input.operation_id)
    }) else {
        return Err(PortalError::not_found("DIAGNOSTIC_NOT_FOUND"));
    };
    let diagnostic_ref_id = diag.diagnostic_ref_id.clone();
    let operation_id = diag.operation_id.clone();

    let (ticket_wire, new_ticket_ver) = {
        let Some(ticket) = portal.tickets.get_mut(&req.input.ticket_id) else {
            return Err(PortalError::not_found("TICKET_NOT_FOUND"));
        };
        if ticket.tenant_id != tenant_id {
            return Err(PortalError::not_found("TICKET_NOT_FOUND"));
        }
        if expected_version != ticket.version {
            return Err(PortalError::version_conflict("TICKET_VERSION_CONFLICT"));
        }
        if !ticket
            .linked_diagnostics
            .iter()
            .any(|d| d.operation_id == operation_id)
        {
            ticket.linked_diagnostics.push(LinkedDiagnosticRef {
                diagnostic_ref_id: diagnostic_ref_id.clone(),
                operation_id: operation_id.clone(),
                visibility: "OP_REDACTED".to_owned(),
                linked_at_secs: ctx.now_secs,
                linked_by: ctx.subject_id.to_owned(),
            });
        }
        ticket.version = ticket.version.saturating_add(1);
        ticket.updated_at_secs = ctx.now_secs;
        (support_ticket_to_wire(ticket, ticket.author_subject_id != ctx.subject_id), ticket.version)
    };

    let state_version = portal.bump_version();
    push_audit_entry(
        portal,
        ctx,
        &tenant_id,
        CMD_TICKET_LINK_DIAGNOSTIC,
        &req.input.ticket_id,
        "LINKED_OP_REDACTED",
        false,
        format!(
            "Linked OP_REDACTED diagnostic {} to ticket {}",
            operation_id, req.input.ticket_id
        ),
    );
    let _receipt_id = record_commit_receipt(
        portal,
        CMD_TICKET_LINK_DIAGNOSTIC,
        ctx,
        &tenant_id,
        &req.input.ticket_id,
        new_ticket_ver,
    );

    let result = json!({
        "ticket": ticket_wire,
        "diagnostic_ref": {
            "diagnostic_ref_id": diagnostic_ref_id,
            "operation_id": operation_id,
            "visibility": "OP_REDACTED",
        },
        "state_version": state_version,
    });
    store_idempotency(
        portal,
        CMD_TICKET_LINK_DIAGNOSTIC,
        ctx.subject_id,
        idem_key,
        payload_sha256,
        result.clone(),
        ctx.now_secs,
    );

    Ok(PortalOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core_ops::{
            browser_session::ensure_synthetic_dev25_fixtures,
            portal::model::{
                DEV36_SEED_TS_SECS, SEED_DIAGNOSTIC_BETA_REF_ID, SEED_DIAGNOSTIC_REF_ID,
                SEED_RESTRICTION_APPEAL_ID, SEED_RESTRICTION_SIBLING_ID,
            },
        },
        mfa::MfaState,
    };

    fn seeded_mfa() -> MfaState {
        let mut state = MfaState::default();
        let _ = ensure_synthetic_dev25_fixtures(&mut state);
        state
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> PortalContext<'static> {
        PortalContext {
            subject_id,
            session_id: "sess-s2-dev36",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 900,
            audience_bot_id: "bot-dev25-alpha",
            locale: "en",
            correlation_id: "corr-s2-dev36",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[cfg(feature = "ft-provisioning")]
    #[test]
    fn support_contacts_follow_current_settings_after_authorization() {
        let mut state = seeded_mfa();
        let now = DEV36_SEED_TS_SECS + 60;
        let ctx = make_ctx("subj-dev25-member", now);
        let req = json!({
            "request_id":"req-support-contacts",
            "scope":{"kind":"TENANT","tenant_id":"proj-alpha"},
            "input":{}
        });
        for (email, handle) in [("help@example.invalid", "@example_help"), ("", "")] {
            state.platform_settings.defaults.support_email = email.into();
            state.platform_settings.defaults.support_handle = handle.into();
            let out = project_projection(&state, &ctx, &req).unwrap();
            assert!(!out.mutated);
            assert_eq!(out.envelope["result"]["support_contacts"], json!({
                "support_email":email, "support_handle":handle
            }));
        }
        let foreign = make_ctx("subj-dev25-foreign", now);
        assert!(project_projection(&state, &foreign, &req).is_err());
    }

    #[test]
    fn ticket_lifecycle_isolates_internal_notes_enforces_cas_and_links_redacted_diagnostics() {
        let mut state = seeded_mfa();
        let now = DEV36_SEED_TS_SECS + 60;
        let member_ctx = make_ctx("subj-dev25-member", now);
        let mod_ctx = make_ctx("subj-dev25-mod", now);
        let foreign_ctx = make_ctx("subj-dev25-foreign", now);

        // 1. Availability hours read succeeds for member, isolated 404 for foreign tenant.
        let avail_req = json!({
            "request_id": "req-avail-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "community_id": "comm-alpha" }
        });
        let avail_out =
            handle_ticket_get_availability(&state.authority, &state.portal, &member_ctx, &avail_req)
                .expect("member reads availability");
        assert!(!avail_out.mutated);
        assert_eq!(avail_out.envelope["result"]["community_id"], "comm-alpha");
        assert_eq!(avail_out.envelope["result"]["available_now"], true);

        let foreign_avail = handle_ticket_get_availability(
            &state.authority,
            &state.portal,
            &foreign_ctx,
            &avail_req,
        )
        .expect_err("foreign tenant must receive 404");
        assert_eq!(foreign_avail.status, 404);

        // 2. Member creates GENERAL ticket (v1 OPEN).
        let create_req = json!({
            "request_id": "req-tkt-create-1",
            "idempotency_key": "idem-tkt-create-1",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "community_id": "comm-alpha",
                "kind": "GENERAL",
                "subject_title": "Question about chat access",
                "body": "Need help understanding topic permissions."
            }
        });
        let create_out =
            handle_ticket_create(&state.authority, &mut state.portal, &member_ctx, &create_req)
                .expect("member creates general ticket");
        assert!(create_out.mutated);
        let ticket_id = create_out.envelope["result"]["ticket"]["ticket_id"]
            .as_str()
            .expect("ticket_id")
            .to_owned();
        assert_eq!(create_out.envelope["result"]["ticket"]["state"], "OPEN");
        assert_eq!(create_out.envelope["result"]["ticket"]["version"], 1);

        // 3. Member CANNOT list QUEUE (403) or post INTERNAL note (403).
        let queue_req = json!({
            "request_id": "req-list-queue",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "view": "QUEUE", "community_id": "comm-alpha" }
        });
        let queue_err = handle_ticket_list(&state.authority, &state.portal, &member_ctx, &queue_req)
            .expect_err("member cannot list support queue");
        assert_eq!(queue_err.status, 403);

        let member_internal_req = json!({
            "request_id": "req-reply-int-mem",
            "idempotency_key": "idem-reply-int-mem",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "ticket_id": ticket_id,
                "body": "Attempted internal note",
                "visibility": "INTERNAL"
            }
        });
        let int_err = handle_ticket_reply(
            &state.authority,
            &mut state.portal,
            &member_ctx,
            &member_internal_req,
        )
        .expect_err("member cannot post INTERNAL note");
        assert_eq!(int_err.status, 403);

        // 4. Mod assigns (v1 -> v2), posts INTERNAL note (v2 -> v3) + PUBLIC reply (v3 -> v4).
        let assign_req = json!({
            "request_id": "req-assign-1",
            "idempotency_key": "idem-assign-1",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "ticket_id": ticket_id,
                "assignee_id": "subj-dev25-mod",
                "reason_code": "TRIAGE_ASSIGNED"
            }
        });
        use crate::authority::model::Action;
        // Explicit test grants. The moderator role alone cannot assign.
        assert!(handle_ticket_assign(&state.authority, &mut state.portal, &mod_ctx, &assign_req).is_err());
        state.authority.grants.get_mut("grant-dev25-alpha-mod").unwrap()
            .actions.extend([Action::TicketAssign, Action::TicketReview, Action::TicketReply,
                Action::TicketResolve, Action::TicketEscalate, Action::TicketClose]);
        state.authority.grants.get_mut("grant-dev25-alpha-member").unwrap()
            .actions.insert(Action::TicketReopen);
        let queue = handle_ticket_list(&state.authority, &state.portal, &mod_ctx, &queue_req).unwrap();
        assert_eq!(queue.envelope["result"]["assignees"], json!(["subj-dev25-mod"]));
        let mut forged = assign_req.clone();
        forged["input"]["assignee_id"] = json!("subj-dev25-member");
        assert!(handle_ticket_assign(&state.authority, &mut state.portal, &mod_ctx, &forged).is_err());
        assert_eq!(state.portal.tickets[&ticket_id].version, 1);
        let assign_out =
            handle_ticket_assign(&state.authority, &mut state.portal, &mod_ctx, &assign_req)
                .expect("mod assigns ticket");
        assert_eq!(assign_out.envelope["result"]["ticket"]["state"], "ASSIGNED");
        assert_eq!(assign_out.envelope["result"]["ticket"]["version"], 2);

        let mod_internal_req = json!({
            "request_id": "req-reply-int-mod",
            "idempotency_key": "idem-reply-int-mod",
            "expected_version": 2,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "ticket_id": ticket_id,
                "body": "Internal staff note hidden from member",
                "visibility": "INTERNAL"
            }
        });
        let mod_int_out = handle_ticket_reply(
            &state.authority,
            &mut state.portal,
            &mod_ctx,
            &mod_internal_req,
        )
        .expect("mod posts internal note");
        assert_eq!(mod_int_out.envelope["result"]["ticket"]["version"], 3);

        let mod_public_req = json!({
            "request_id": "req-reply-pub-mod",
            "idempotency_key": "idem-reply-pub-mod",
            "expected_version": 3,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "ticket_id": ticket_id,
                "body": "Public answer for member",
                "visibility": "PUBLIC"
            }
        });
        let mod_pub_out =
            handle_ticket_reply(&state.authority, &mut state.portal, &mod_ctx, &mod_public_req)
                .expect("mod posts public reply");
        assert_eq!(mod_pub_out.envelope["result"]["ticket"]["version"], 4);

        // 5. Member reads ticket -> INTERNAL message strictly filtered out! Team sees both.
        let read_req = json!({
            "request_id": "req-read-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "ticket_id": ticket_id }
        });
        let mem_read = handle_ticket_read(&state.authority, &state.portal, &member_ctx, &read_req)
            .expect("author reads own ticket");
        let mem_msgs = mem_read.envelope["result"]["ticket"]["messages"]
            .as_array()
            .expect("messages array");
        assert_eq!(mem_msgs.len(), 1);
        assert_eq!(mem_msgs[0]["visibility"], "PUBLIC");

        let team_read = handle_ticket_read(&state.authority, &state.portal, &mod_ctx, &read_req)
            .expect("team reads ticket");
        assert_eq!(
            team_read.envelope["result"]["ticket"]["messages"]
                .as_array()
                .expect("team messages")
                .len(),
            2
        );

        // 6. Escalate (v4 -> v5), link OP_REDACTED diagnostic (v5 -> v6), reject foreign diagnostic (404).
        let esc_req = json!({
            "request_id": "req-esc-1",
            "idempotency_key": "idem-esc-1",
            "expected_version": 4,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "ticket_id": ticket_id,
                "target_queue_id": "ESCALATED",
                "reason_code": "COMPLEX_PERMISSION_CHECK"
            }
        });
        let mut foreign_queue = esc_req.clone();
        foreign_queue["input"]["target_queue_id"] = json!("outside");
        assert!(handle_ticket_escalate(&state.authority, &mut state.portal, &mod_ctx, &foreign_queue).is_err());
        let esc_out =
            handle_ticket_escalate(&state.authority, &mut state.portal, &mod_ctx, &esc_req)
                .expect("mod escalates ticket");
        assert_eq!(esc_out.envelope["result"]["ticket"]["state"], "OPEN");
        assert_eq!(esc_out.envelope["result"]["ticket"]["escalated_queue_id"], "ESCALATED");
        assert!(esc_out.envelope["result"]["ticket"]["assignee_id"].is_null());
        assert_eq!(esc_out.envelope["result"]["ticket"]["version"], 5);

        let foreign_diag_req = json!({
            "request_id": "req-diag-foreign",
            "idempotency_key": "idem-diag-foreign",
            "expected_version": 5,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "ticket_id": ticket_id,
                "operation_id": SEED_DIAGNOSTIC_BETA_REF_ID
            }
        });
        let foreign_diag_err = handle_ticket_link_diagnostic(
            &state.authority,
            &mut state.portal,
            &mod_ctx,
            &foreign_diag_req,
        )
        .expect_err("foreign diagnostic ref must return 404");
        assert_eq!(foreign_diag_err.status, 404);

        let link_diag_req = json!({
            "request_id": "req-diag-alpha",
            "idempotency_key": "idem-diag-alpha",
            "expected_version": 5,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "ticket_id": ticket_id,
                "operation_id": SEED_DIAGNOSTIC_REF_ID
            }
        });
        let link_out = handle_ticket_link_diagnostic(
            &state.authority,
            &mut state.portal,
            &mod_ctx,
            &link_diag_req,
        )
        .expect("mod links OP_REDACTED diagnostic");
        assert_eq!(link_out.envelope["result"]["ticket"]["version"], 6);
        assert_eq!(
            link_out.envelope["result"]["diagnostic_ref"]["visibility"],
            "OP_REDACTED"
        );

        // 7. Reopen BEFORE close fails with 409 INVALID_STATE; close with empty note fails 400; close (v6 -> v7) then reopen with stale CAS fails 409 VERSION_CONFLICT; reopen with v7 -> v8 OPEN.
        let early_reopen = json!({
            "request_id": "req-reopen-early",
            "idempotency_key": "idem-reopen-early",
            "expected_version": 6,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "ticket_id": ticket_id, "body": "Trying to reopen open ticket" }
        });
        let early_err = handle_ticket_reopen(
            &state.authority,
            &mut state.portal,
            &member_ctx,
            &early_reopen,
        )
        .expect_err("reopen on non-closed ticket must return 409");
        assert_eq!(early_err.status, 409);
        assert_eq!(early_err.code, "INVALID_STATE");

        let empty_close = json!({
            "request_id": "req-close-empty",
            "idempotency_key": "idem-close-empty",
            "expected_version": 6,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "ticket_id": ticket_id, "resolution_note": "   " }
        });
        let empty_err =
            handle_ticket_close(&state.authority, &mut state.portal, &mod_ctx, &empty_close)
                .expect_err("empty resolution note must fail 400");
        assert_eq!(empty_err.status, 400);

        let close_req = json!({
            "request_id": "req-close-1",
            "idempotency_key": "idem-close-1",
            "expected_version": 6,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "ticket_id": ticket_id,
                "resolution_note": "Resolved topic permission guidance."
            }
        });
        let close_out =
            handle_ticket_close(&state.authority, &mut state.portal, &mod_ctx, &close_req)
                .expect("mod closes ticket");
        assert_eq!(close_out.envelope["result"]["ticket"]["state"], "CLOSED");
        assert_eq!(close_out.envelope["result"]["ticket"]["version"], 7);

        let stale_reopen = json!({
            "request_id": "req-reopen-stale",
            "idempotency_key": "idem-reopen-stale",
            "expected_version": 6,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "ticket_id": ticket_id, "body": "Still have a follow-up" }
        });
        let stale_err = handle_ticket_reopen(
            &state.authority,
            &mut state.portal,
            &member_ctx,
            &stale_reopen,
        )
        .expect_err("stale CAS on reopen must return 409 VERSION_CONFLICT");
        assert_eq!(stale_err.status, 409);
        assert_eq!(stale_err.code, "VERSION_CONFLICT");

        let reopen_req = json!({
            "request_id": "req-reopen-ok",
            "idempotency_key": "idem-reopen-ok",
            "expected_version": 7,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "ticket_id": ticket_id, "body": "Follow-up after closing" }
        });
        let mut later = make_ctx("subj-dev25-member", now + 7 * 86400 + 1);
        state.portal.tickets.get_mut(&ticket_id).unwrap().updated_at_secs = later.now_secs;
        assert!(handle_ticket_reopen(&state.authority, &mut state.portal, &later, &reopen_req).is_err());
        later.now_secs -= 1;
        let reopen_out =
            handle_ticket_reopen(&state.authority, &mut state.portal, &later, &reopen_req)
                .expect("member reopens own closed ticket");
        assert_eq!(reopen_out.envelope["result"]["ticket"]["state"], "OPEN");
        let reopened = &state.portal.tickets[&ticket_id];
        assert!(reopened.assignee_id.is_none() && reopened.resolution_note.is_none());
        assert_eq!(reopened.messages[2].body, "Resolved topic permission guidance.");
        assert_eq!(reopened.messages[3].body, "Follow-up after closing");
        assert_eq!(reopen_out.envelope["result"]["ticket"]["version"], 8);
    }

    #[test]
    fn appeal_review_updates_only_target_restriction_leaving_sibling_untouched() {
        let mut state = seeded_mfa();
        let now = DEV36_SEED_TS_SECS + 120;
        let member_ctx = make_ctx("subj-dev25-member", now);
        let mod_ctx = make_ctx("subj-dev25-mod", now);

        // 1. APPEAL without restriction_id fails 400.
        let missing_rid_req = json!({
            "request_id": "req-app-norid",
            "idempotency_key": "idem-app-norid",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "community_id": "comm-alpha",
                "kind": "APPEAL",
                "subject_title": "Appeal mute",
                "body": "Missing restriction id"
            }
        });
        let missing_err = handle_ticket_create(
            &state.authority,
            &mut state.portal,
            &member_ctx,
            &missing_rid_req,
        )
        .expect_err("appeal without restriction_id must fail");
        assert_eq!(missing_err.status, 400);

        // 2. Member creates APPEAL targeting SEED_RESTRICTION_APPEAL_ID.
        let appeal_create_req = json!({
            "request_id": "req-app-create",
            "idempotency_key": "idem-app-create",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "community_id": "comm-alpha",
                "kind": "APPEAL",
                "subject_title": "Appeal temporary flood mute",
                "body": "False positive mute during welcome chat.",
                "restriction_id": SEED_RESTRICTION_APPEAL_ID
            }
        });
        let create_out = handle_ticket_create(
            &state.authority,
            &mut state.portal,
            &member_ctx,
            &appeal_create_req,
        )
        .expect("member creates appeal ticket");
        let appeal_ticket_id = create_out.envelope["result"]["ticket"]["ticket_id"]
            .as_str()
            .expect("appeal ticket id")
            .to_owned();

        let mut duplicate = appeal_create_req.clone();
        duplicate["idempotency_key"] = json!("another-appeal");
        let err = handle_ticket_create(&state.authority, &mut state.portal, &member_ctx, &duplicate)
            .expect_err("the same measure cannot acquire a second appeal link");
        assert_eq!(err.status, 409);
        duplicate["input"]["kind"] = json!("GENERAL");
        assert!(handle_ticket_create(&state.authority, &mut state.portal, &member_ctx, &duplicate).is_err());
        assert_eq!(state.portal.appealable_restrictions[SEED_RESTRICTION_APPEAL_ID]
            .appeal_ticket_id.as_deref(), Some(appeal_ticket_id.as_str()));

        // 3. Member CANNOT review own appeal -> 403 FORBIDDEN.
        let review_req = json!({
            "request_id": "req-app-review",
            "idempotency_key": "idem-app-review",
            "expected_version": 1,
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "ticket_id": appeal_ticket_id,
                "decision": "OVERTURN",
                "reason_code": "FALSE_POSITIVE_CONFIRMED"
            }
        });
        let mem_rev_err = handle_appeal_review(
            &state.authority,
            &mut state.portal,
            &member_ctx,
            &review_req,
        )
        .expect_err("member cannot review appeal");
        assert_eq!(mem_rev_err.status, 403);

        // 4. Mod reviews appeal (OVERTURN) -> target restriction OVERTURNED, sibling remains ACTIVE v1!
        use crate::authority::model::Action;
        state.authority.grants.get_mut("grant-dev25-alpha-mod").unwrap().actions.insert(Action::TicketReview);
        assert!(handle_appeal_review(&state.authority, &mut state.portal, &mod_ctx, &review_req).is_err());
        state.portal.tickets.get_mut(&appeal_ticket_id).unwrap().assignee_id = Some(mod_ctx.subject_id.into());
        let sibling_before = state.portal.appealable_restrictions[SEED_RESTRICTION_SIBLING_ID].clone();
        let review_out =
            handle_appeal_review(&state.authority, &mut state.portal, &mod_ctx, &review_req)
                .expect("mod reviews appeal");
        assert!(review_out.mutated);
        assert_eq!(
            review_out.envelope["result"]["ticket"]["appeal_decision"],
            "OVERTURN"
        );
        assert_eq!(
            review_out.envelope["result"]["restriction"]["status"],
            "OVERTURNED"
        );
        assert_eq!(
            state.portal.appealable_restrictions[SEED_RESTRICTION_APPEAL_ID].status,
            RestrictionStatus::Overturned
        );
        assert_eq!(
            state.portal.appealable_restrictions[SEED_RESTRICTION_SIBLING_ID],
            sibling_before
        );
    }
}
