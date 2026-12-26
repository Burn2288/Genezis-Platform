//! DEV-25 Server Home Projection, Role-Free Capability Resolution & Preflight Guards.
//!
//! Persists `UxHomeState` inside `MfaState::ux_home` and projects:
//! - `CR-03.home.read.v1` (strictly conforming to `CR-03.home.read.v1.schema.json`)
//! - `CR-03.home.context.v1` (authenticated presentation context & accessible projects)
//! - `CR-01.project.list.v1` (strictly conforming to `CR-01.project.list.v1.schema.json`)
//! - `CR-01.project.read.v1` (strictly conforming to `CR-01.project.read.v1.schema.json`)
//! - `CR-10.diagnostics.read.v1` (independently gated on `Action::DiagnosticsRead`)
//! - `CR-09.rule.publish.v1` & `CR-01.binding.rotate.v1` guarded capability preflight
//!
//! Security invariants:
//! - Role labels (`OWNER`, `ADMIN`, `MODERATOR`, `MEMBER`, `APPLICANT`) NEVER grant
//!   capabilities by themselves. Every `permitted_actions` entry and protected read/action
//!   is evaluated live against `AuthorityState` + `authority::policy::current_grant`.
//! - `CR-10.diagnostics.read.v1` is emitted and allowed ONLY when `Action::DiagnosticsRead`
//!   is explicitly held in a current, non-revoked, unexpired grant chain.
//! - Uses `std::time::SystemTime` only (no chrono clock features).

mod own_restrictions;

use crate::authority::{
    model::{Action, AuthorityState, ProjectStatus, Role, Scope, Status},
    policy::{current_grant, scope_contains},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_OPAQUE_ID_LEN: usize = 128;
const MAX_COMMUNITY_NAME_LEN: usize = 120;
const MAX_TEXT_LEN: usize = 2048;
const MAX_PAGE_LIMIT: usize = 100;
const DEFAULT_PAGE_LIMIT: usize = 25;
const MAX_PERMITTED_ACTIONS: usize = 256;

fn default_locale_ru() -> String {
    "ru".to_owned()
}

fn current_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0)
}

fn fresh_correlation_id() -> String {
    let mut bytes = [0u8; 12];
    if getrandom::getrandom(&mut bytes).is_err() {
        let ts = current_unix_secs();
        return format!("corr-home-{ts}");
    }
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut hex = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        hex.push(HEX[(b >> 4) as usize] as char);
        hex.push(HEX[(b & 0x0f) as usize] as char);
    }
    format!("corr-{hex}")
}

fn is_valid_opaque_id(value: &str) -> bool {
    let len = value.chars().count();
    len >= 1 && len <= MAX_OPAQUE_ID_LEN && !value.chars().any(char::is_control)
}

fn is_valid_utc_timestamp(value: &str) -> bool {
    value.len() >= 20
        && value.len() <= 64
        && value.ends_with('Z')
        && !value.chars().any(char::is_control)
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}

fn normalize_locale(value: &str) -> &'static str {
    if value == "en" { "en" } else { "ru" }
}

// ============================================================================
// Error Taxonomy (Closed D2 Contract Envelope)
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldError {
    pub field: String,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HomeProjectionError {
    pub http_status: u16,
    pub code: &'static str,
    pub retryable: bool,
    pub detail_code: Option<&'static str>,
    pub field_errors: Vec<FieldError>,
}

impl HomeProjectionError {
    pub fn invalid_request(field: &str, reason: &str) -> Self {
        Self {
            http_status: 400,
            code: "INVALID_REQUEST",
            retryable: false,
            detail_code: None,
            field_errors: vec![FieldError {
                field: field.to_owned(),
                reason: reason.to_owned(),
            }],
        }
    }

    pub fn invalid_request_plain() -> Self {
        Self {
            http_status: 400,
            code: "INVALID_REQUEST",
            retryable: false,
            detail_code: None,
            field_errors: Vec::new(),
        }
    }

    pub fn unauthenticated() -> Self {
        Self {
            http_status: 401,
            code: "UNAUTHENTICATED",
            retryable: false,
            detail_code: None,
            field_errors: Vec::new(),
        }
    }

    pub fn forbidden() -> Self {
        Self {
            http_status: 403,
            code: "FORBIDDEN",
            retryable: false,
            detail_code: None,
            field_errors: Vec::new(),
        }
    }

    pub fn not_found() -> Self {
        Self {
            http_status: 404,
            code: "NOT_FOUND",
            retryable: false,
            detail_code: None,
            field_errors: Vec::new(),
        }
    }

    pub fn unknown_command() -> Self {
        Self {
            http_status: 404,
            code: "UNKNOWN_COMMAND",
            retryable: false,
            detail_code: None,
            field_errors: Vec::new(),
        }
    }

    pub fn invalid_state(detail_code: &'static str) -> Self {
        Self {
            http_status: 409,
            code: "INVALID_STATE",
            retryable: false,
            detail_code: Some(detail_code),
            field_errors: Vec::new(),
        }
    }

    pub fn http_status(&self) -> u16 {
        self.http_status
    }

    pub fn code(&self) -> &'static str {
        self.code
    }

    pub fn detail_code(&self) -> Option<&'static str> {
        self.detail_code
    }

    /// Formats a closed D2 `common.schema.json#/$defs/Error` JSON envelope.
    pub fn to_error_envelope(&self, correlation_id: &str) -> Value {
        let corr = if is_valid_opaque_id(correlation_id) {
            correlation_id.to_owned()
        } else {
            fresh_correlation_id()
        };
        if self.field_errors.is_empty() {
            json!({
                "code": self.code,
                "correlation_id": corr,
                "retryable": self.retryable,
            })
        } else {
            json!({
                "code": self.code,
                "correlation_id": corr,
                "retryable": self.retryable,
                "field_errors": self.field_errors,
            })
        }
    }
}

impl fmt::Display for HomeProjectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.detail_code {
            Some(detail) => write!(f, "HOME_PROJECTION:{}:{detail}", self.code),
            None => write!(f, "HOME_PROJECTION:{}", self.code),
        }
    }
}

impl Error for HomeProjectionError {}

// ============================================================================
// Persisted UX Home State (`MfaState::ux_home`)
// ============================================================================

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HomeProjectState {
    Staged,
    #[default]
    Active,
    Disabled,
}

impl HomeProjectState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Staged => "STAGED",
            Self::Active => "ACTIVE",
            Self::Disabled => "DISABLED",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceSetupRecord {
    pub community_id: String,
    pub community_version: u64,
    pub primary_resource_id: String,
    pub resource_version: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HomeProjectRecord {
    pub project_id: String,
    pub name: String,
    pub version: u64,
    pub state: HomeProjectState,
    pub community_id: String,
    #[serde(default = "default_locale_ru")]
    pub default_locale: String,
    #[serde(default)]
    pub resource_setup: Option<ResourceSetupRecord>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PublicationState {
    Published,
    #[default]
    Unconfigured,
}

impl PublicationState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Published => "PUBLISHED",
            Self::Unconfigured => "UNCONFIGURED",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommunityRulesConfig {
    pub form_id: String,
    pub rules_version: u64,
    pub rules_text: String,
    pub locale: String,
    #[serde(default)]
    pub locale_fallback: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommunityHomeConfig {
    pub community_id: String,
    pub tenant_id: String,
    pub name: String,
    pub description: String,
    pub publication_state: PublicationState,
    #[serde(default = "default_locale_ru")]
    pub default_locale: String,
    #[serde(default)]
    pub rules: Option<CommunityRulesConfig>,
    #[serde(default)]
    pub primary_resource_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OnboardingState {
    #[default]
    NotStarted,
    InProgress,
    Submitted,
    Expired,
}

impl OnboardingState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotStarted => "NOT_STARTED",
            Self::InProgress => "IN_PROGRESS",
            Self::Submitted => "SUBMITTED",
            Self::Expired => "EXPIRED",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GrantState {
    #[default]
    None,
    Pending,
    Granted,
    Expired,
    Revoked,
}

impl GrantState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::Pending => "PENDING",
            Self::Granted => "GRANTED",
            Self::Expired => "EXPIRED",
            Self::Revoked => "REVOKED",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ObservationState {
    Present,
    #[default]
    Absent,
    Unknown,
}

impl ObservationState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Present => "PRESENT",
            Self::Absent => "ABSENT",
            Self::Unknown => "UNKNOWN",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MemberHomeObservation {
    pub onboarding_state: OnboardingState,
    pub submission_id: Option<String>,
    pub grant_state: GrantState,
    pub grant_version: Option<u64>,
    pub observation: ObservationState,
    pub observed_at: Option<String>,
    pub support_available: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiagnosticEntry {
    pub entry_id: String,
    pub category: String,
    pub state: String,
    pub recorded_at: String,
    pub safe_summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PermittedActionDescriptor {
    pub command_id: String,
    pub resource_id: Option<String>,
}

/// Durable Home & Project UX projection store persisted in `MfaState::ux_home`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UxHomeState {
    #[serde(default)]
    pub projects: BTreeMap<String, HomeProjectRecord>,
    #[serde(default)]
    pub communities: BTreeMap<String, CommunityHomeConfig>,
    /// Keyed by `"{community_id}:{subject_id}"`.
    #[serde(default)]
    pub observations: BTreeMap<String, MemberHomeObservation>,
    /// Keyed by `tenant_id`; holds strictly redacted safe diagnostic summaries.
    #[serde(default)]
    pub diagnostics: BTreeMap<String, Vec<DiagnosticEntry>>,
}

impl UxHomeState {
    pub fn observation_key(community_id: &str, subject_id: &str) -> String {
        format!("{community_id}:{subject_id}")
    }
}

// ============================================================================
// Wire Request Deserializers (Strict `deny_unknown_fields`)
// ============================================================================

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

impl WireSecurityReferences {
    fn validate(&self) -> Result<(), HomeProjectionError> {
        if let Some(ref pid) = self.proof_id {
            if !is_valid_opaque_id(pid) {
                return Err(HomeProjectionError::invalid_request(
                    "security_references.proof_id",
                    "FORMAT",
                ));
            }
        }
        if let Some(ref jit) = self.jit_id {
            if !is_valid_opaque_id(jit) {
                return Err(HomeProjectionError::invalid_request(
                    "security_references.jit_id",
                    "FORMAT",
                ));
            }
        }
        if let Some(ref ids) = self.approval_ids {
            if ids.is_empty() || ids.len() > 2 {
                return Err(HomeProjectionError::invalid_request(
                    "security_references.approval_ids",
                    "RANGE",
                ));
            }
            let mut seen = BTreeSet::new();
            for id in ids {
                if !is_valid_opaque_id(id) || !seen.insert(id.as_str()) {
                    return Err(HomeProjectionError::invalid_request(
                        "security_references.approval_ids",
                        "FORMAT",
                    ));
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireTenantScope {
    kind: String,
    tenant_id: String,
    #[serde(default)]
    resource_id: Option<String>,
}

impl WireTenantScope {
    fn validate(&self) -> Result<Scope, HomeProjectionError> {
        if self.kind != "TENANT" {
            return Err(HomeProjectionError::invalid_request("scope.kind", "FORMAT"));
        }
        if !is_valid_opaque_id(&self.tenant_id) {
            return Err(HomeProjectionError::invalid_request(
                "scope.tenant_id",
                "FORMAT",
            ));
        }
        if let Some(ref rid) = self.resource_id {
            if !is_valid_opaque_id(rid) {
                return Err(HomeProjectionError::invalid_request(
                    "scope.resource_id",
                    "FORMAT",
                ));
            }
            return Ok(Scope::Resource {
                project_id: self.tenant_id.clone(),
                resource_id: rid.clone(),
            });
        }
        Ok(Scope::Project {
            project_id: self.tenant_id.clone(),
        })
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireGlobalOwnerScope {
    kind: String,
}

impl WireGlobalOwnerScope {
    fn validate(&self) -> Result<(), HomeProjectionError> {
        if self.kind != "GLOBAL_OWNER" {
            return Err(HomeProjectionError::invalid_request("scope.kind", "FORMAT"));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
enum WireScopeSelector {
    #[serde(rename = "TENANT")]
    Tenant {
        tenant_id: String,
        #[serde(default)]
        resource_id: Option<String>,
    },
    #[serde(rename = "GLOBAL_OWNER")]
    GlobalOwner,
}

impl WireScopeSelector {
    fn validate(&self) -> Result<(), HomeProjectionError> {
        match self {
            Self::Tenant {
                tenant_id,
                resource_id,
            } => {
                if !is_valid_opaque_id(tenant_id) {
                    return Err(HomeProjectionError::invalid_request(
                        "scope.tenant_id",
                        "FORMAT",
                    ));
                }
                if let Some(rid) = resource_id {
                    if !is_valid_opaque_id(rid) {
                        return Err(HomeProjectionError::invalid_request(
                            "scope.resource_id",
                            "FORMAT",
                        ));
                    }
                }
                Ok(())
            }
            Self::GlobalOwner => Ok(()),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireHomeReadInput {
    community_id: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireHomeReadRequest {
    request_id: String,
    scope: WireTenantScope,
    input: WireHomeReadInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireEmptyInput {}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireHomeContextRequest {
    request_id: String,
    scope: WireScopeSelector,
    input: WireEmptyInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WirePage {
    #[serde(default)]
    limit: Option<usize>,
    #[serde(default)]
    cursor: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireProjectListInput {
    page: WirePage,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireProjectListRequest {
    request_id: String,
    scope: WireGlobalOwnerScope,
    input: WireProjectListInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireProjectReadRequest {
    request_id: String,
    scope: WireTenantScope,
    input: WireEmptyInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireDiagnosticsInput {
    #[serde(default)]
    operation_id: Option<String>,
    #[serde(default)]
    view: Option<String>,
    #[serde(default)]
    event_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireDiagnosticsReadRequest {
    request_id: String,
    scope: WireTenantScope,
    input: WireDiagnosticsInput,
    #[serde(default)]
    security_references: Option<WireSecurityReferences>,
}

#[derive(Clone, Debug, Deserialize)]
struct WireGuardedPreflightRequest {
    request_id: String,
    scope: WireTenantScope,
}

// ============================================================================
// Authoritative Capability Resolution (Real DEV-12 AuthorityState PDP)
// ============================================================================

/// Maps an explicit granted `Action` to its canonical DEV-25 UI command IDs.
/// `Action::DiagnosticsRead` maps exclusively to `CR-10.diagnostics.read.v1`.
pub fn command_ids_for_action(action: Action) -> &'static [&'static str] {
    match action {
        Action::ProjectRead => &[
            "CR-01.project.read.v1",
            "CR-01.project.list.v1",
            "CR-01.resource.read.v1",
        ],
        Action::BindingManage => &[
            "CR-01.binding.list.v1",
            "CR-01.binding.read.v1",
            "CR-01.binding.stage.v1",
            "CR-01.binding.activate.v1",
            "CR-01.binding.rotate.v1",
            "CR-01.binding.transfer.v1",
            "CR-01.binding.disconnect.v1",
            "CR-01.custody.intake.v1",
            "CR-01.custody.status.v1",
            "CR-01.resource.register.v1",
            "CR-01.resource.control.verify.v1",
            "CR-01.resource.update.v1",
        ],
        Action::TeamRead => &["CR-12.team.list.v1"],
        Action::CapabilityDelegate => &["CR-12.capability.invite.v1", "CR-12.capability.revoke.v1"],
        Action::FormPublish => &["CR-09.rule.publish.v1", "CR-04.form.publish.v1"],
        Action::AccessManage => &["CR-08.grant.grant.v1", "CR-07.request.decide.v1"],
        Action::ModerationRestrict => &["CR-08.restriction.apply.v1"],
        Action::TicketRead => &["CR-11.ticket.list.v1"],
        Action::TicketSelf => &["CR-11.ticket.create.v1"],
        Action::AppealReview => &["CR-11.appeal.review.v1"],
        Action::DiagnosticsRead => &[
            "CR-10.diagnostics.read.v1",
            "CR-10.operation.list.v1",
            "CR-10.operation.read.v1",
        ],
        _ => &[],
    }
}

/// Evaluates whether `subject_id` currently holds `action` on `target_scope` through
/// an active, unexpired, lineage-verified `CapabilityGrant` in `AuthorityState`.
/// Role labels alone NEVER return `true`.
pub fn subject_has_action(
    authority: &AuthorityState,
    subject_id: &str,
    target_scope: &Scope,
    action: Action,
    now_secs: i64,
) -> bool {
    if subject_id.is_empty() || target_scope.validate().is_err() {
        return false;
    }
    for grant in authority.grants.values() {
        if grant.subject_id == subject_id
            && grant.actions.contains(&action)
            && scope_contains(&grant.scope, target_scope)
            && current_grant(authority, grant, now_secs).is_ok()
        {
            return true;
        }
    }
    false
}

/// Computes the exact deduplicated `permitted_actions` list for `subject_id` in
/// `tenant_id` (and optional `resource_id`) strictly from currently valid DEV-12
/// `CapabilityGrant` records. Role labels alone produce an empty vector.
pub fn compute_permitted_actions(
    authority: &AuthorityState,
    subject_id: &str,
    tenant_id: &str,
    resource_id: Option<&str>,
    now_secs: i64,
) -> Vec<PermittedActionDescriptor> {
    if subject_id.is_empty() || tenant_id.is_empty() {
        return Vec::new();
    }
    let mut set = BTreeSet::new();
    for grant in authority.grants.values() {
        if grant.subject_id != subject_id || grant.scope.project_id() != tenant_id {
            continue;
        }
        if current_grant(authority, grant, now_secs).is_err() {
            continue;
        }
        let descriptor_resource = match (&grant.scope, resource_id) {
            (Scope::Project { .. }, _) => None,
            (Scope::Resource { resource_id: r, .. }, Some(req_r)) if r == req_r => Some(r.clone()),
            (Scope::Resource { .. }, Some(_)) => continue,
            (Scope::Resource { resource_id: r, .. }, None) => Some(r.clone()),
        };
        for &action in &grant.actions {
            for &cmd_id in command_ids_for_action(action) {
                if set.len() < MAX_PERMITTED_ACTIONS {
                    set.insert(PermittedActionDescriptor {
                        command_id: cmd_id.to_owned(),
                        resource_id: descriptor_resource.clone(),
                    });
                }
            }
        }
    }
    set.into_iter().collect()
}

fn has_active_project_access(
    authority: &AuthorityState,
    project_id: &str,
    subject_id: &str,
    now_secs: i64,
) -> bool {
    if authority
        .projects
        .get(project_id)
        .is_some_and(|p| p.status == ProjectStatus::Staged && p.owner_subject_id == subject_id)
    {
        return true;
    }
    if authority
        .membership(project_id, subject_id)
        .is_some_and(|m| m.status == Status::Active)
    {
        return true;
    }
    authority.grants.values().any(|g| {
        g.subject_id == subject_id
            && g.scope.project_id() == project_id
            && current_grant(authority, g, now_secs).is_ok()
    })
}

/// Strictly a presentation label derived from active membership; NEVER grants authority.
fn presentation_role_label(
    authority: &AuthorityState,
    project_id: &str,
    subject_id: &str,
) -> &'static str {
    match authority
        .membership(project_id, subject_id)
        .filter(|m| m.status == Status::Active)
        .map(|m| m.role)
    {
        Some(Role::Owner) => "OWNER",
        Some(Role::Admin) => "ADMIN",
        Some(Role::Moderator) => "MODERATOR",
        Some(Role::Member) => "MEMBER",
        None => "APPLICANT",
    }
}

fn compute_home_actions(
    is_published: bool,
    authenticated: bool,
    obs: &MemberHomeObservation,
) -> Vec<&'static str> {
    if !is_published {
        if authenticated && obs.support_available {
            return vec!["UNAVAILABLE", "SUPPORT"];
        }
        return vec!["UNAVAILABLE"];
    }
    if !authenticated {
        return vec!["NONE"];
    }
    let mut actions: Vec<&'static str> = Vec::new();
    match (obs.onboarding_state, obs.grant_state) {
        (OnboardingState::NotStarted, GrantState::None) => actions.push("START"),
        (OnboardingState::InProgress, _) => actions.push("RESUME"),
        (_, GrantState::Expired | GrantState::Revoked) | (OnboardingState::Expired, _) => {
            actions.push("REENTER");
        }
        _ => {}
    }
    if obs.support_available && !actions.contains(&"SUPPORT") {
        actions.push("SUPPORT");
    }
    if actions.is_empty() {
        actions.push("NONE");
    }
    actions
}

// ============================================================================
// Contract Handlers
// ============================================================================

/// Handles `CR-03.home.read.v1` using current OS UTC time (`SystemTime::now()`).
/// Strictly conforms to `CR-03.home.read.v1.schema.json`.
pub fn handle_home_read(
    home_state: &UxHomeState,
    authority: &AuthorityState,
    subject_id: Option<&str>,
    req_val: &Value,
) -> Result<Value, HomeProjectionError> {
    handle_home_read_at(
        home_state,
        authority,
        subject_id,
        req_val,
        current_unix_secs(),
    )
}

/// Deterministic timestamp variant of `handle_home_read` for unit & functional tests.
pub fn handle_home_read_at(
    home_state: &UxHomeState,
    authority: &AuthorityState,
    subject_id: Option<&str>,
    req_val: &Value,
    now_secs: i64,
) -> Result<Value, HomeProjectionError> {
    let req: WireHomeReadRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| HomeProjectionError::invalid_request_plain())?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(HomeProjectionError::invalid_request("request_id", "FORMAT"));
    }
    let _target_scope = req.scope.validate()?;
    if !is_valid_opaque_id(&req.input.community_id) {
        return Err(HomeProjectionError::invalid_request(
            "input.community_id",
            "FORMAT",
        ));
    }
    if let Some(ref sec) = req.security_references {
        sec.validate()?;
    }

    let community = home_state
        .communities
        .get(&req.input.community_id)
        .filter(|c| c.tenant_id == req.scope.tenant_id)
        .ok_or_else(HomeProjectionError::not_found)?;

    let active_subject = subject_id.filter(|s| !s.is_empty());
    let (obs, permitted_actions) = match active_subject {
        Some(sid) => {
            let obs_key = UxHomeState::observation_key(&community.community_id, sid);
            let obs = home_state
                .observations
                .get(&obs_key)
                .cloned()
                .unwrap_or_default();
            let permitted = compute_permitted_actions(
                authority,
                sid,
                &req.scope.tenant_id,
                req.scope.resource_id.as_deref(),
                now_secs,
            );
            (obs, permitted)
        }
        None => (MemberHomeObservation::default(), Vec::new()),
    };

    let safe_observed_at = obs
        .observed_at
        .as_deref()
        .filter(|ts| is_valid_utc_timestamp(ts))
        .map(str::to_owned);
    let safe_submission_id = obs
        .submission_id
        .as_deref()
        .filter(|id| is_valid_opaque_id(id))
        .map(str::to_owned);
    let safe_grant_version = obs.grant_version.filter(|&v| v >= 1);

    let is_published = community.publication_state == PublicationState::Published
        && community
            .rules
            .as_ref()
            .is_some_and(|r| is_valid_opaque_id(&r.form_id));
    let actions = compute_home_actions(is_published, active_subject.is_some(), &obs);

    let safe_name = truncate_chars(&community.name, MAX_COMMUNITY_NAME_LEN);
    let safe_description = truncate_chars(&community.description, MAX_TEXT_LEN);

    let result_obj = if is_published {
        let rules = community
            .rules
            .as_ref()
            .ok_or_else(HomeProjectionError::not_found)?;
        let rules_ver = rules.rules_version.max(1);
        json!({
            "community_id": community.community_id,
            "name": safe_name,
            "description": safe_description,
            "rules_version": rules_ver,
            "onboarding": {
                "state": obs.onboarding_state.as_str(),
                "submission_id": safe_submission_id,
            },
            "grant": {
                "state": obs.grant_state.as_str(),
                "version": safe_grant_version,
            },
            "observation": obs.observation.as_str(),
            "observed_at": safe_observed_at,
            "actions": actions,
            "permitted_actions": permitted_actions,
            "publication_state": PublicationState::Published.as_str(),
            "rules": {
                "form_id": rules.form_id,
                "rules_version": rules_ver,
                "rules_text": truncate_chars(&rules.rules_text, MAX_TEXT_LEN),
                "locale": normalize_locale(&rules.locale),
                "locale_fallback": rules.locale_fallback,
            },
        })
    } else {
        json!({
            "community_id": community.community_id,
            "name": safe_name,
            "description": safe_description,
            "rules_version": Value::Null,
            "onboarding": {
                "state": obs.onboarding_state.as_str(),
                "submission_id": safe_submission_id,
            },
            "grant": {
                "state": obs.grant_state.as_str(),
                "version": safe_grant_version,
            },
            "observation": obs.observation.as_str(),
            "observed_at": safe_observed_at,
            "actions": actions,
            "permitted_actions": permitted_actions,
            "publication_state": PublicationState::Unconfigured.as_str(),
            "rules": Value::Null,
        })
    };

    Ok(json!({
        "request_id": req.request_id,
        "result": result_obj,
        "correlation_id": fresh_correlation_id(),
    }))
}

/// DEV-27 enhanced variant of `CR-03.home.read.v1` that projects community description,
/// publication state, published localized rules, live role-free onboarding permitted actions,
/// and caller onboarding attempt status from `OnboardingState` when a matching
/// `(community_id, tenant_id)` exists, falling back transparently to `UxHomeState`.
pub fn handle_home_read_with_onboarding(
    home_state: &UxHomeState,
    onboarding_state: &super::onboarding::model::OnboardingState,
    authority: &AuthorityState,
    subject_id: Option<&str>,
    preferred_locale: Option<&str>,
    req_val: &Value,
    now_secs: i64,
) -> Result<Value, HomeProjectionError> {
    handle_home_read_with_onboarding_and_entry(
        home_state,
        onboarding_state,
        None,
        authority,
        subject_id,
        preferred_locale,
        req_val,
        now_secs,
    )
}

/// DEV-29 enhanced variant of `CR-03.home.read.v1` that additionally projects explicit,
/// role-free DEV-29 entry, restriction, and operation capabilities (`entry.read`,
/// `entry.manage`, `moderation.restrict`, `operation.read`, `operation.manage`)
/// from `EntryControlState` when supplied.
#[allow(clippy::too_many_arguments)]
pub fn handle_home_read_with_onboarding_and_entry(
    home_state: &UxHomeState,
    onboarding_state: &super::onboarding::model::OnboardingState,
    entry_state: Option<&super::entry::model::EntryControlState>,
    authority: &AuthorityState,
    subject_id: Option<&str>,
    preferred_locale: Option<&str>,
    req_val: &Value,
    now_secs: i64,
) -> Result<Value, HomeProjectionError> {
    handle_home_read_with_all_domains(
        home_state,
        onboarding_state,
        entry_state,
        None,
        authority,
        subject_id,
        preferred_locale,
        req_val,
        now_secs,
    )
}

/// DEV-30 enhanced variant of `CR-03.home.read.v1` that additionally projects explicit,
/// role-free DEV-30 Decision Queue capabilities (`access.read`, `request.decide`,
/// `request.override`, `access.self`) from `AccessQueueState` when supplied.
#[allow(clippy::too_many_arguments)]
pub fn handle_home_read_with_all_domains(
    home_state: &UxHomeState,
    onboarding_state: &super::onboarding::model::OnboardingState,
    entry_state: Option<&super::entry::model::EntryControlState>,
    access_queue_state: Option<&super::access_queue::model::AccessQueueState>,
    authority: &AuthorityState,
    subject_id: Option<&str>,
    preferred_locale: Option<&str>,
    req_val: &Value,
    now_secs: i64,
) -> Result<Value, HomeProjectionError> {
    handle_home_read_with_all_domains_and_spaces(
        home_state,
        onboarding_state,
        entry_state,
        access_queue_state,
        None,
        authority,
        subject_id,
        preferred_locale,
        req_val,
        now_secs,
    )
}

/// DEV-31 enhanced variant of `CR-03.home.read.v1` that additionally projects explicit,
/// role-free DEV-31 Spaces & AccessGrant capabilities (`space.list`,
/// `community.initial_spaces.read`, `community.initial_spaces.publish`, `grant.read`,
/// `access.manage`) from `SpacesState` when supplied.
#[allow(clippy::too_many_arguments)]
pub fn handle_home_read_with_all_domains_and_spaces(
    home_state: &UxHomeState,
    onboarding_state: &super::onboarding::model::OnboardingState,
    entry_state: Option<&super::entry::model::EntryControlState>,
    access_queue_state: Option<&super::access_queue::model::AccessQueueState>,
    spaces_state: Option<&super::spaces::model::SpacesState>,
    authority: &AuthorityState,
    subject_id: Option<&str>,
    preferred_locale: Option<&str>,
    req_val: &Value,
    now_secs: i64,
) -> Result<Value, HomeProjectionError> {
    handle_home_read_with_all_domains_and_migration(
        home_state,
        onboarding_state,
        entry_state,
        access_queue_state,
        spaces_state,
        None,
        authority,
        subject_id,
        preferred_locale,
        req_val,
        now_secs,
    )
}

/// DEV-32 enhanced variant of `CR-03.home.read.v1` that additionally projects explicit,
/// role-free DEV-32 Existing Member Migration capabilities (`migration.read`,
/// `migration.manage`) from `MigrationState` when supplied.
#[allow(clippy::too_many_arguments)]
pub fn handle_home_read_with_all_domains_and_migration(
    home_state: &UxHomeState,
    onboarding_state: &super::onboarding::model::OnboardingState,
    entry_state: Option<&super::entry::model::EntryControlState>,
    access_queue_state: Option<&super::access_queue::model::AccessQueueState>,
    spaces_state: Option<&super::spaces::model::SpacesState>,
    migration_state: Option<&super::migration::model::MigrationState>,
    authority: &AuthorityState,
    subject_id: Option<&str>,
    preferred_locale: Option<&str>,
    req_val: &Value,
    now_secs: i64,
) -> Result<Value, HomeProjectionError> {
    handle_home_read_with_all_domains_and_moderation(
        home_state,
        onboarding_state,
        entry_state,
        access_queue_state,
        spaces_state,
        migration_state,
        None,
        authority,
        subject_id,
        preferred_locale,
        req_val,
        now_secs,
    )
}

/// DEV-33 enhanced variant of `CR-03.home.read.v1` that additionally projects explicit,
/// role-free DEV-33 Moderation capabilities (`moderation.read`, `moderation.signals.read`,
/// `moderation.restrict`) from `ModerationState` when supplied.
#[allow(clippy::too_many_arguments)]
pub fn handle_home_read_with_all_domains_and_moderation(
    home_state: &UxHomeState,
    onboarding_state: &super::onboarding::model::OnboardingState,
    entry_state: Option<&super::entry::model::EntryControlState>,
    access_queue_state: Option<&super::access_queue::model::AccessQueueState>,
    spaces_state: Option<&super::spaces::model::SpacesState>,
    migration_state: Option<&super::migration::model::MigrationState>,
    moderation_state: Option<&super::moderation::model::ModerationState>,
    authority: &AuthorityState,
    subject_id: Option<&str>,
    preferred_locale: Option<&str>,
    req_val: &Value,
    now_secs: i64,
) -> Result<Value, HomeProjectionError> {
    handle_home_read_with_all_domains_and_rule_editor(
        home_state,
        onboarding_state,
        entry_state,
        access_queue_state,
        spaces_state,
        migration_state,
        moderation_state,
        None,
        authority,
        subject_id,
        preferred_locale,
        req_val,
        now_secs,
    )
}

/// DEV-34 enhanced variant of `CR-03.home.read.v1` that additionally projects explicit,
/// role-free DEV-34 Rule Editor capabilities (`rule.read`, `rule.draft`, `rule.preview`,
/// `rule.publish`, `rule.rollback`, `rule.disable`) from `RuleEditorState` when supplied.
#[allow(clippy::too_many_arguments)]
pub fn handle_home_read_with_all_domains_and_rule_editor(
    home_state: &UxHomeState,
    onboarding_state: &super::onboarding::model::OnboardingState,
    entry_state: Option<&super::entry::model::EntryControlState>,
    access_queue_state: Option<&super::access_queue::model::AccessQueueState>,
    spaces_state: Option<&super::spaces::model::SpacesState>,
    migration_state: Option<&super::migration::model::MigrationState>,
    moderation_state: Option<&super::moderation::model::ModerationState>,
    rule_editor_state: Option<&super::rule_editor::model::RuleEditorState>,
    authority: &AuthorityState,
    subject_id: Option<&str>,
    preferred_locale: Option<&str>,
    req_val: &Value,
    now_secs: i64,
) -> Result<Value, HomeProjectionError> {
    handle_home_read_with_all_domains_and_detectors(
        home_state,
        onboarding_state,
        entry_state,
        access_queue_state,
        spaces_state,
        migration_state,
        moderation_state,
        rule_editor_state,
        None,
        authority,
        subject_id,
        preferred_locale,
        req_val,
        now_secs,
    )
}

/// DEV-35 enhanced variant of `CR-03.home.read.v1` that additionally projects explicit,
/// role-free DEV-35 Detectors & Newcomer/Raid Protection capabilities
/// (`detectors.read`, `detectors.evaluate`, `detectors.review`, `detectors.policy.manage`,
/// `detectors.protection.manage`, plus `CR-18.detectors.projection.v1` when `detectors.read`
/// is held) from `DetectorsState` when supplied.
#[allow(clippy::too_many_arguments)]
pub fn handle_home_read_with_all_domains_and_detectors(
    home_state: &UxHomeState,
    onboarding_state: &super::onboarding::model::OnboardingState,
    entry_state: Option<&super::entry::model::EntryControlState>,
    access_queue_state: Option<&super::access_queue::model::AccessQueueState>,
    spaces_state: Option<&super::spaces::model::SpacesState>,
    migration_state: Option<&super::migration::model::MigrationState>,
    moderation_state: Option<&super::moderation::model::ModerationState>,
    rule_editor_state: Option<&super::rule_editor::model::RuleEditorState>,
    detectors_state: Option<&super::detectors::model::DetectorsState>,
    authority: &AuthorityState,
    subject_id: Option<&str>,
    preferred_locale: Option<&str>,
    req_val: &Value,
    now_secs: i64,
) -> Result<Value, HomeProjectionError> {
    handle_home_read_with_all_domains_and_portal(
        home_state,
        onboarding_state,
        entry_state,
        access_queue_state,
        spaces_state,
        migration_state,
        moderation_state,
        rule_editor_state,
        detectors_state,
        None,
        authority,
        subject_id,
        preferred_locale,
        req_val,
        now_secs,
    )
}

/// DEV-36 enhanced variant of `CR-03.home.read.v1` that additionally projects explicit,
/// role-free DEV-36 Portal capabilities (`portal.*` plus `CR-19.portal.projection.v1`
/// when `portal.read` is held) from `PortalState` when supplied.
#[allow(clippy::too_many_arguments)]
pub fn handle_home_read_with_all_domains_and_portal(
    home_state: &UxHomeState,
    onboarding_state: &super::onboarding::model::OnboardingState,
    entry_state: Option<&super::entry::model::EntryControlState>,
    access_queue_state: Option<&super::access_queue::model::AccessQueueState>,
    spaces_state: Option<&super::spaces::model::SpacesState>,
    migration_state: Option<&super::migration::model::MigrationState>,
    moderation_state: Option<&super::moderation::model::ModerationState>,
    rule_editor_state: Option<&super::rule_editor::model::RuleEditorState>,
    detectors_state: Option<&super::detectors::model::DetectorsState>,
    portal_state: Option<&super::portal::model::PortalState>,
    authority: &AuthorityState,
    subject_id: Option<&str>,
    preferred_locale: Option<&str>,
    req_val: &Value,
    now_secs: i64,
) -> Result<Value, HomeProjectionError> {
    let req: WireHomeReadRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| HomeProjectionError::invalid_request_plain())?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(HomeProjectionError::invalid_request("request_id", "FORMAT"));
    }
    let _target_scope = req.scope.validate()?;
    if !is_valid_opaque_id(&req.input.community_id) {
        return Err(HomeProjectionError::invalid_request(
            "input.community_id",
            "FORMAT",
        ));
    }
    if let Some(ref sec) = req.security_references {
        sec.validate()?;
    }

    let Some(ob_comm) = onboarding_state
        .communities
        .get(&req.input.community_id)
        .filter(|c| c.tenant_id == req.scope.tenant_id)
    else {
        let mut envelope = handle_home_read_at(home_state, authority, subject_id, req_val, now_secs)?;
        // An older owner home can predate the onboarding community. Keep the
        // dashboard's read selectors independent of form setup. The portal
        // and access projections remain the only sources of actual counts.
        let tenant = &req.scope.tenant_id;
        let owner = subject_id.filter(|sid| {
            req.scope.resource_id.is_none()
                && !onboarding_state.communities.contains_key(&req.input.community_id)
                && home_state.projects.get(tenant).is_some_and(|p| {
                    p.project_id == *tenant && p.state == HomeProjectState::Active
                        && p.community_id == req.input.community_id
                })
                && authority.projects.get(tenant).is_some_and(|p| {
                    p.id == *tenant && p.status == ProjectStatus::Active && p.owner_subject_id == *sid
                })
                && authority.membership(tenant, sid).is_some_and(|m| m.status == Status::Active)
                && subject_has_action(authority, sid, &Scope::Project {
                    project_id: tenant.clone(),
                }, Action::ProjectRead, now_secs)
        });
        if let Some(sid) = owner {
            use super::portal::model::PortalCapability::*;
            let actions = envelope["result"]["permitted_actions"].as_array_mut()
                .ok_or_else(HomeProjectionError::not_found)?;
            let mut add = |cmd: &str| {
                if actions.len() < MAX_PERMITTED_ACTIONS {
                    actions.push(json!({"command_id":cmd,"resource_id":null}));
                }
            };
            if let Some(queue) = access_queue_state {
                if super::access_queue::authz::require_access_capability(
                    authority, queue, tenant, sid,
                    super::access_queue::model::AccessCapability::AccessRead, now_secs,
                ).is_ok() {
                    add("access.read");
                }
            }
            if let Some(portal) = portal_state {
                for cap in [PortalSupportSelf, PortalSupportRead, PortalSupportTeam] {
                    if super::portal::authz::has_portal_capability(
                        authority, portal, tenant, sid, cap, now_secs,
                    ) {
                        add(cap.as_str());
                    }
                }
            }
        }
        own_restrictions::attach(&mut envelope["result"], entry_state, authority, subject_id, &req, now_secs);
        return Ok(envelope);
    };

    let active_subject = subject_id.filter(|s| !s.is_empty());
    if let Some(sid) = active_subject {
        let has_ob_home = super::onboarding::model::has_capability(
            onboarding_state,
            sid,
            &ob_comm.tenant_id,
            &ob_comm.community_id,
            super::onboarding::model::OnboardingCapability::HomeRead,
        );
        let has_proj_access =
            has_active_project_access(authority, &ob_comm.tenant_id, sid, now_secs);
        if !has_ob_home && !has_proj_access {
            return Err(HomeProjectionError::not_found());
        }
    }
    let (mut obs, mut permitted_actions) = match active_subject {
        Some(sid) => {
            let obs_key = UxHomeState::observation_key(&ob_comm.community_id, sid);
            let obs = home_state
                .observations
                .get(&obs_key)
                .cloned()
                .unwrap_or_default();
            let permitted = compute_permitted_actions(
                authority,
                sid,
                &req.scope.tenant_id,
                req.scope.resource_id.as_deref(),
                now_secs,
            );
            (obs, permitted)
        }
        None => (MemberHomeObservation::default(), Vec::new()),
    };

    if let Some(sid) = active_subject {
        if let Some(sub) = onboarding_state.latest_submission_for_subject(&ob_comm.community_id, sid)
        {
            let eff_state = match sub.state {
                super::onboarding::model::SubmissionState::InProgress
                    if now_secs >= sub.expires_at_secs =>
                {
                    OnboardingState::Expired
                }
                super::onboarding::model::SubmissionState::InProgress => {
                    OnboardingState::InProgress
                }
                super::onboarding::model::SubmissionState::Submitted => OnboardingState::Submitted,
                super::onboarding::model::SubmissionState::Expired => OnboardingState::Expired,
            };
            obs.onboarding_state = eff_state;
            obs.submission_id = Some(sub.submission_id.clone());
        }

        // Synchronize live role-free onboarding permitted actions with `OnboardingState`.
        let mut set: BTreeSet<PermittedActionDescriptor> = permitted_actions.into_iter().collect();
        if !super::onboarding::model::has_capability(
            onboarding_state,
            sid,
            &ob_comm.tenant_id,
            &ob_comm.community_id,
            super::onboarding::model::OnboardingCapability::FormPublish,
        ) {
            set.retain(|d| d.command_id != "CR-04.form.publish.v1");
        }
        let extra_caps = [
            (
                super::onboarding::model::OnboardingCapability::SettingsConfigure,
                "CR-01.settings.update.v1",
            ),
            (
                super::onboarding::model::OnboardingCapability::FormDraft,
                "CR-04.form.draft.save.v1",
            ),
            (
                super::onboarding::model::OnboardingCapability::FormPreview,
                "CR-04.form.preview.v1",
            ),
            (
                super::onboarding::model::OnboardingCapability::FormConfigure,
                "CR-04.form.versions.list.v1",
            ),
            (
                super::onboarding::model::OnboardingCapability::SourceAggregateRead,
                "source.aggregate.read",
            ),
            (
                super::onboarding::model::OnboardingCapability::SourceAggregateRead,
                "CR-05.analytics.read.v1",
            ),
            (
                super::onboarding::model::OnboardingCapability::SourceAnswerRead,
                "CR-05.source.read.v1",
            ),
            (
                super::onboarding::model::OnboardingCapability::SubmissionPrivacyAgent,
                "CR-13.submission.correct.v1",
            ),
            (
                super::onboarding::model::OnboardingCapability::SubmissionPrivacyAgent,
                "CR-13.submission.delete.v1",
            ),
        ];
        for (cap, cmd_id) in extra_caps {
            if set.len() < MAX_PERMITTED_ACTIONS
                && super::onboarding::model::has_capability(
                    onboarding_state,
                    sid,
                    &ob_comm.tenant_id,
                    &ob_comm.community_id,
                    cap,
                )
            {
                set.insert(PermittedActionDescriptor {
                    command_id: cmd_id.to_owned(),
                    resource_id: None,
                });
            }
        }
        if let Some(entry) = entry_state {
            let entry_caps = [
                (super::entry::model::EntryCapability::EntryRead, "entry.read"),
                (
                    super::entry::model::EntryCapability::EntryManage,
                    "entry.manage",
                ),
                (
                    super::entry::model::EntryCapability::ModerationRestrict,
                    "moderation.restrict",
                ),
                (
                    super::entry::model::EntryCapability::OperationRead,
                    "operation.read",
                ),
                (
                    super::entry::model::EntryCapability::OperationManage,
                    "operation.manage",
                ),
            ];
            for (cap, cmd_id) in entry_caps {
                if set.len() < MAX_PERMITTED_ACTIONS
                    && entry.has_entry_capability(&ob_comm.tenant_id, sid, cap)
                {
                    set.insert(PermittedActionDescriptor {
                        command_id: cmd_id.to_owned(),
                        resource_id: None,
                    });
                }
            }
            if set.len() < MAX_PERMITTED_ACTIONS
                && subject_has_action(
                    authority,
                    sid,
                    &Scope::Project {
                        project_id: ob_comm.tenant_id.clone(),
                    },
                    Action::ModerationRestrict,
                    now_secs,
                )
            {
                set.insert(PermittedActionDescriptor {
                    command_id: "moderation.restrict".to_owned(),
                    resource_id: None,
                });
            }
        }
        if let Some(queue) = access_queue_state {
            let queue_caps = [
                (
                    super::access_queue::model::AccessCapability::AccessRead,
                    "access.read",
                ),
                (
                    super::access_queue::model::AccessCapability::RequestDecide,
                    "request.decide",
                ),
                (
                    super::access_queue::model::AccessCapability::RequestOverride,
                    "request.override",
                ),
                (
                    super::access_queue::model::AccessCapability::AccessSelf,
                    "access.self",
                ),
            ];
            for (cap, cmd_id) in queue_caps {
                if set.len() < MAX_PERMITTED_ACTIONS
                    && queue.has_access_capability(&ob_comm.tenant_id, sid, cap)
                {
                    set.insert(PermittedActionDescriptor {
                        command_id: cmd_id.to_owned(),
                        resource_id: None,
                    });
                }
            }
        }
        if let Some(spaces) = spaces_state {
            let space_caps = [
                (
                    super::spaces::model::SpaceCapability::SpaceList,
                    "space.list",
                ),
                (
                    super::spaces::model::SpaceCapability::CommunityInitialSpacesRead,
                    "community.initial_spaces.read",
                ),
                (
                    super::spaces::model::SpaceCapability::CommunityInitialSpacesPublish,
                    "community.initial_spaces.publish",
                ),
                (
                    super::spaces::model::SpaceCapability::GrantRead,
                    "grant.read",
                ),
                (
                    super::spaces::model::SpaceCapability::AccessManage,
                    "access.manage",
                ),
            ];
            for (cap, cmd_id) in space_caps {
                if set.len() < MAX_PERMITTED_ACTIONS
                    && spaces.has_capability(&ob_comm.tenant_id, sid, cap)
                {
                    set.insert(PermittedActionDescriptor {
                        command_id: cmd_id.to_owned(),
                        resource_id: None,
                    });
                }
            }
        }
        if let Some(migration) = migration_state {
            let mig_caps = [
                (
                    super::migration::model::MigrationCapability::MigrationRead,
                    "migration.read",
                ),
                (
                    super::migration::model::MigrationCapability::MigrationManage,
                    "migration.manage",
                ),
            ];
            for (cap, cmd_id) in mig_caps {
                if set.len() < MAX_PERMITTED_ACTIONS
                    && migration.has_capability(&ob_comm.tenant_id, sid, cap)
                {
                    set.insert(PermittedActionDescriptor {
                        command_id: cmd_id.to_owned(),
                        resource_id: None,
                    });
                }
            }
        }
        if let Some(moderation) = moderation_state {
            let mod_caps = [
                (
                    super::moderation::model::ModerationCapability::ModerationRead,
                    "moderation.read",
                ),
                (
                    super::moderation::model::ModerationCapability::ModerationSignalsRead,
                    "moderation.signals.read",
                ),
                (
                    super::moderation::model::ModerationCapability::ModerationRestrict,
                    "moderation.restrict",
                ),
            ];
            for (cap, cmd_id) in mod_caps {
                if set.len() < MAX_PERMITTED_ACTIONS
                    && moderation.has_capability(&ob_comm.tenant_id, sid, cap)
                {
                    set.insert(PermittedActionDescriptor {
                        command_id: cmd_id.to_owned(),
                        resource_id: None,
                    });
                }
            }
        }
        if let Some(rule_editor) = rule_editor_state {
            let rule_caps = [
                (
                    super::rule_editor::model::RuleEditorCapability::RuleRead,
                    "rule.read",
                ),
                (
                    super::rule_editor::model::RuleEditorCapability::RuleDraft,
                    "rule.draft",
                ),
                (
                    super::rule_editor::model::RuleEditorCapability::RulePreview,
                    "rule.preview",
                ),
                (
                    super::rule_editor::model::RuleEditorCapability::RulePublish,
                    "rule.publish",
                ),
                (
                    super::rule_editor::model::RuleEditorCapability::RuleRollback,
                    "rule.rollback",
                ),
                (
                    super::rule_editor::model::RuleEditorCapability::RuleDisable,
                    "rule.disable",
                ),
            ];
            for (cap, cmd_id) in rule_caps {
                if set.len() < MAX_PERMITTED_ACTIONS
                    && rule_editor.has_capability(&ob_comm.tenant_id, sid, cap)
                {
                    set.insert(PermittedActionDescriptor {
                        command_id: cmd_id.to_owned(),
                        resource_id: None,
                    });
                }
            }
        }
        if let Some(detectors) = detectors_state {
            let det_caps = [
                (
                    super::detectors::model::DetectorCapability::DetectorsRead,
                    "detectors.read",
                ),
                (
                    super::detectors::model::DetectorCapability::DetectorsEvaluate,
                    "detectors.evaluate",
                ),
                (
                    super::detectors::model::DetectorCapability::DetectorsReview,
                    "detectors.review",
                ),
                (
                    super::detectors::model::DetectorCapability::DetectorsPolicyManage,
                    "detectors.policy.manage",
                ),
                (
                    super::detectors::model::DetectorCapability::DetectorsProtectionManage,
                    "detectors.protection.manage",
                ),
            ];
            for (cap, cmd_id) in det_caps {
                if set.len() < MAX_PERMITTED_ACTIONS
                    && super::detectors::authz::has_detector_capability(
                        authority,
                        detectors,
                        &ob_comm.tenant_id,
                        sid,
                        cap,
                        now_secs,
                    )
                {
                    set.insert(PermittedActionDescriptor {
                        command_id: cmd_id.to_owned(),
                        resource_id: None,
                    });
                }
            }
            if set.len() < MAX_PERMITTED_ACTIONS
                && super::detectors::authz::has_detector_capability(
                    authority,
                    detectors,
                    &ob_comm.tenant_id,
                    sid,
                    super::detectors::model::DetectorCapability::DetectorsRead,
                    now_secs,
                )
            {
                set.insert(PermittedActionDescriptor {
                    command_id: "CR-18.detectors.projection.v1".to_owned(),
                    resource_id: None,
                });
            }
        }
        if let Some(portal) = portal_state {
            for cap in super::portal::model::PortalCapability::ALL {
                if set.len() < MAX_PERMITTED_ACTIONS
                    && super::portal::authz::has_portal_capability(
                        authority,
                        portal,
                        &ob_comm.tenant_id,
                        sid,
                        cap,
                        now_secs,
                    )
                {
                    set.insert(PermittedActionDescriptor {
                        command_id: cap.as_str().to_owned(),
                        resource_id: None,
                    });
                }
            }
            if set.len() < MAX_PERMITTED_ACTIONS
                && super::portal::authz::has_portal_capability(
                    authority,
                    portal,
                    &ob_comm.tenant_id,
                    sid,
                    super::portal::model::PortalCapability::PortalRead,
                    now_secs,
                )
            {
                set.insert(PermittedActionDescriptor {
                    command_id: "CR-19.portal.projection.v1".to_owned(),
                    resource_id: None,
                });
            }
        }
        permitted_actions = set.into_iter().collect();
    }

    let safe_observed_at = obs
        .observed_at
        .as_deref()
        .filter(|ts| is_valid_utc_timestamp(ts))
        .map(str::to_owned);
    let safe_submission_id = obs
        .submission_id
        .as_deref()
        .filter(|id| is_valid_opaque_id(id))
        .map(str::to_owned);
    let safe_grant_version = obs.grant_version.filter(|&v| v >= 1);

    let published_form = onboarding_state.published_form_for_community(&ob_comm.community_id);
    let published_rules_version = ob_comm.current_rules_version.filter(|&v| v >= 1);
    let is_published = published_form.is_some() && published_rules_version.is_some();
    let actions = compute_home_actions(is_published, active_subject.is_some(), &obs);

    let safe_name = truncate_chars(&ob_comm.name, MAX_COMMUNITY_NAME_LEN);
    let safe_description = truncate_chars(&ob_comm.description, MAX_TEXT_LEN);

    let effective_locale = preferred_locale
        .filter(|l| matches!(*l, "ru" | "en"))
        .or_else(|| {
            onboarding_state
                .tenant_presentation
                .get(&ob_comm.tenant_id)
                .map(|t| t.locale.as_str())
        })
        .unwrap_or(ob_comm.default_locale.as_str());

    let mut result_obj = if is_published {
        let form = published_form.ok_or_else(HomeProjectionError::not_found)?;
        let rules_ver = published_rules_version.unwrap_or(1);
        let (resolved_rules_text, resolved_locale, locale_fallback) =
            super::onboarding::model::resolve_localized_text(&form.rules_i18n, effective_locale);
        json!({
            "community_id": ob_comm.community_id,
            "name": safe_name,
            "description": safe_description,
            "rules_version": rules_ver,
            "onboarding": {
                "state": obs.onboarding_state.as_str(),
                "submission_id": safe_submission_id,
            },
            "grant": {
                "state": obs.grant_state.as_str(),
                "version": safe_grant_version,
            },
            "observation": obs.observation.as_str(),
            "observed_at": safe_observed_at,
            "actions": actions,
            "permitted_actions": permitted_actions,
            "publication_state": PublicationState::Published.as_str(),
            "rules": {
                "form_id": form.form_id,
                "rules_version": rules_ver,
                "rules_text": truncate_chars(&resolved_rules_text, MAX_TEXT_LEN),
                "locale": resolved_locale,
                "locale_fallback": locale_fallback,
            },
        })
    } else {
        json!({
            "community_id": ob_comm.community_id,
            "name": safe_name,
            "description": safe_description,
            "rules_version": Value::Null,
            "onboarding": {
                "state": obs.onboarding_state.as_str(),
                "submission_id": safe_submission_id,
            },
            "grant": {
                "state": obs.grant_state.as_str(),
                "version": safe_grant_version,
            },
            "observation": obs.observation.as_str(),
            "observed_at": safe_observed_at,
            "actions": actions,
            "permitted_actions": permitted_actions,
            "publication_state": PublicationState::Unconfigured.as_str(),
            "rules": Value::Null,
        })
    };

    own_restrictions::attach(&mut result_obj, entry_state, authority, active_subject, &req, now_secs);
    Ok(json!({
        "request_id": req.request_id,
        "result": result_obj,
        "correlation_id": fresh_correlation_id(),
    }))
}

/// Handles `CR-03.home.context.v1` returning safe presentation context for an
/// authenticated subject. Lists ONLY projects for which `subject_id` holds an active
/// membership or valid DEV-12 grant; `presentation_role` is strictly a label.
pub fn handle_home_context(
    home_state: &UxHomeState,
    authority: &AuthorityState,
    subject_id: &str,
    audience_bot_id: &str,
    req_val: &Value,
    now_secs: i64,
) -> Result<Value, HomeProjectionError> {
    if subject_id.is_empty() {
        return Err(HomeProjectionError::unauthenticated());
    }
    let req: WireHomeContextRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| HomeProjectionError::invalid_request_plain())?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(HomeProjectionError::invalid_request("request_id", "FORMAT"));
    }
    req.scope.validate()?;
    let _ = &req.input;
    if let Some(ref sec) = req.security_references {
        sec.validate()?;
    }

    let mut accessible_projects: Vec<&HomeProjectRecord> = Vec::new();
    for proj in home_state.projects.values() {
        if has_active_project_access(authority, &proj.project_id, subject_id, now_secs) {
            accessible_projects.push(proj);
        }
    }

    let (active_project_id, active_community_id) = match &req.scope {
        WireScopeSelector::Tenant { tenant_id, .. } => {
            if let Some(proj) = accessible_projects
                .iter()
                .find(|p| p.project_id == *tenant_id)
            {
                (
                    Some(proj.project_id.clone()),
                    Some(proj.community_id.clone()),
                )
            } else {
                let public_comm = home_state
                    .communities
                    .values()
                    .find(|c| c.tenant_id == *tenant_id)
                    .map(|c| c.community_id.clone());
                (None, public_comm)
            }
        }
        WireScopeSelector::GlobalOwner => {
            if let Some(first) = accessible_projects.first() {
                (
                    Some(first.project_id.clone()),
                    Some(first.community_id.clone()),
                )
            } else {
                let fallback_comm = home_state.communities.keys().next().cloned();
                (None, fallback_comm)
            }
        }
    };

    let diagnostics_permitted = active_project_id.as_deref().is_some_and(|pid| {
        subject_has_action(
            authority,
            subject_id,
            &Scope::Project {
                project_id: pid.to_owned(),
            },
            Action::DiagnosticsRead,
            now_secs,
        )
    });

    let projects_json: Vec<Value> = accessible_projects
        .iter()
        .map(|proj| {
            json!({
                "project_id": proj.project_id,
                "name": truncate_chars(&proj.name, MAX_TEXT_LEN),
                "version": proj.version.max(1),
                "state": proj.state.as_str(),
                "community_id": proj.community_id,
                "presentation_role": presentation_role_label(authority, &proj.project_id, subject_id),
                "default_locale": normalize_locale(&proj.default_locale),
            })
        })
        .collect();

    Ok(json!({
        "request_id": req.request_id,
        "result": {
            "subject_id": subject_id,
            "audience_bot_id": audience_bot_id,
            "projects": projects_json,
            "active_project_id": active_project_id,
            "active_community_id": active_community_id,
            "diagnostics_permitted": diagnostics_permitted,
            "future_routes_status": {
                "project_setup": "AVAILABLE",
                "team_management": "AVAILABLE",
                "onboarding_forms": "AVAILABLE",
                "moderation_console": "DEV28_PENDING",
            },
        },
        "correlation_id": fresh_correlation_id(),
    }))
}

/// Handles `CR-01.project.list.v1` strictly matching `CR-01.project.list.v1.schema.json`.
/// Lists ONLY projects where the authenticated actor holds an active role or grant.
pub fn handle_project_list(
    home_state: &UxHomeState,
    authority: &AuthorityState,
    subject_id: &str,
    req_val: &Value,
    now_secs: i64,
) -> Result<Value, HomeProjectionError> {
    if subject_id.is_empty() {
        return Err(HomeProjectionError::unauthenticated());
    }
    let req: WireProjectListRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| HomeProjectionError::invalid_request_plain())?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(HomeProjectionError::invalid_request("request_id", "FORMAT"));
    }
    req.scope.validate()?;
    let _ = &req.input;
    if let Some(ref sec) = req.security_references {
        sec.validate()?;
    }

    let limit = match req.input.page.limit {
        Some(0) | Some(101..) => {
            return Err(HomeProjectionError::invalid_request(
                "input.page.limit",
                "RANGE",
            ));
        }
        Some(v) => v.min(MAX_PAGE_LIMIT),
        None => DEFAULT_PAGE_LIMIT,
    };
    if let Some(ref cur) = req.input.page.cursor {
        if !is_valid_opaque_id(cur) {
            return Err(HomeProjectionError::invalid_request(
                "input.page.cursor",
                "FORMAT",
            ));
        }
    }

    let mut matching: Vec<&HomeProjectRecord> = home_state
        .projects
        .values()
        .filter(|proj| {
            has_active_project_access(authority, &proj.project_id, subject_id, now_secs)
                && req
                    .input
                    .page
                    .cursor
                    .as_deref()
                    .is_none_or(|c| proj.project_id.as_str() > c)
        })
        .collect();
    matching.sort_by(|a, b| a.project_id.cmp(&b.project_id));

    let has_more = matching.len() > limit;
    let page_slice = if has_more {
        &matching[..limit]
    } else {
        &matching[..]
    };
    let next_cursor = if has_more {
        page_slice.last().map(|p| p.project_id.clone())
    } else {
        None
    };

    let items: Vec<Value> = page_slice
        .iter()
        .map(|proj| {
            json!({
                "project_id": proj.project_id,
                "name": truncate_chars(&proj.name, MAX_TEXT_LEN),
                "version": proj.version.max(1),
            })
        })
        .collect();

    Ok(json!({
        "request_id": req.request_id,
        "result": {
            "items": items,
            "next_cursor": next_cursor,
        },
        "correlation_id": fresh_correlation_id(),
    }))
}

/// Handles `CR-01.project.read.v1` strictly matching `CR-01.project.read.v1.schema.json`.
/// Enforces active membership AND explicit `Action::ProjectRead` grant on the target scope.
pub fn handle_project_read(
    home_state: &UxHomeState,
    authority: &AuthorityState,
    subject_id: &str,
    req_val: &Value,
    now_secs: i64,
) -> Result<Value, HomeProjectionError> {
    if subject_id.is_empty() {
        return Err(HomeProjectionError::unauthenticated());
    }
    let req: WireProjectReadRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| HomeProjectionError::invalid_request_plain())?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(HomeProjectionError::invalid_request("request_id", "FORMAT"));
    }
    let target_scope = req.scope.validate()?;
    let _ = &req.input;
    if let Some(ref sec) = req.security_references {
        sec.validate()?;
    }

    let has_membership = authority
        .membership(&req.scope.tenant_id, subject_id)
        .is_some_and(|m| m.status == Status::Active);
    if !has_membership
        || !subject_has_action(
            authority,
            subject_id,
            &target_scope,
            Action::ProjectRead,
            now_secs,
        )
    {
        return Err(HomeProjectionError::forbidden());
    }

    let proj = home_state
        .projects
        .get(&req.scope.tenant_id)
        .ok_or_else(HomeProjectionError::not_found)?;

    let mut result_obj = json!({
        "project_id": proj.project_id,
        "name": truncate_chars(&proj.name, MAX_TEXT_LEN),
        "version": proj.version.max(1),
        "state": proj.state.as_str(),
    });
    if let Some(ref setup) = proj.resource_setup {
        if let Some(map) = result_obj.as_object_mut() {
            map.insert(
                "resource_setup".to_owned(),
                json!({
                    "community_id": setup.community_id,
                    "community_version": setup.community_version.max(1),
                    "primary_resource_id": setup.primary_resource_id,
                    "resource_version": setup.resource_version.max(1),
                    "state": "STAGED",
                    "kind": "UNVERIFIED_TELEGRAM",
                }),
            );
        }
    }

    Ok(json!({
        "request_id": req.request_id,
        "result": result_obj,
        "correlation_id": fresh_correlation_id(),
    }))
}

/// Handles `CR-10.diagnostics.read.v1`: fails closed with `403 FORBIDDEN` unless
/// `Action::DiagnosticsRead` is explicitly held in an active DEV-12 grant for the
/// target scope (even for `Owner`/`Admin`/`Moderator` role labels!).
pub fn handle_diagnostics_read(
    home_state: &UxHomeState,
    authority: &AuthorityState,
    subject_id: &str,
    req_val: &Value,
    now_secs: i64,
) -> Result<Value, HomeProjectionError> {
    if subject_id.is_empty() {
        return Err(HomeProjectionError::unauthenticated());
    }
    let req: WireDiagnosticsReadRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| HomeProjectionError::invalid_request_plain())?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(HomeProjectionError::invalid_request("request_id", "FORMAT"));
    }
    let target_scope = req.scope.validate()?;
    let _ = &req.input;
    if let Some(ref sec) = req.security_references {
        sec.validate()?;
    }
    if let Some(ref op_id) = req.input.operation_id {
        if !is_valid_opaque_id(op_id) {
            return Err(HomeProjectionError::invalid_request(
                "input.operation_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref view) = req.input.view {
        if view != "MODERATION_FACT" {
            return Err(HomeProjectionError::invalid_request("input.view", "FORMAT"));
        }
        match req.input.event_id.as_deref() {
            Some(eid) if is_valid_opaque_id(eid) => {}
            _ => {
                return Err(HomeProjectionError::invalid_request(
                    "input.event_id",
                    "REQUIRED",
                ));
            }
        }
    }

    if !subject_has_action(
        authority,
        subject_id,
        &target_scope,
        Action::DiagnosticsRead,
        now_secs,
    ) {
        return Err(HomeProjectionError::forbidden());
    }

    let entries: Vec<Value> = home_state
        .diagnostics
        .get(&req.scope.tenant_id)
        .map(|list| {
            list.iter()
                .map(|entry| {
                    json!({
                        "entry_id": entry.entry_id,
                        "category": entry.category,
                        "state": entry.state,
                        "recorded_at": entry.recorded_at,
                        "safe_summary": truncate_chars(&entry.safe_summary, MAX_TEXT_LEN),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let scope_json = match req.scope.resource_id {
        Some(ref rid) => json!({
            "kind": "TENANT",
            "tenant_id": req.scope.tenant_id,
            "resource_id": rid,
        }),
        None => json!({
            "kind": "TENANT",
            "tenant_id": req.scope.tenant_id,
        }),
    };

    Ok(json!({
        "request_id": req.request_id,
        "result": {
            "scope": scope_json,
            "diagnostic_entries": entries,
            "status": "DIAGNOSTICS_READY",
        },
        "correlation_id": fresh_correlation_id(),
    }))
}

/// Server-side CorePDP preflight for guarded DEV-25 target commands:
/// - `CR-09.rule.publish.v1` requires `Action::FormPublish`
/// - `CR-01.binding.rotate.v1` requires `Action::BindingManage`
///
/// Returns `403 FORBIDDEN` if the capability is missing or revoked; if capability
/// passes, returns honest `409 INVALID_STATE` (`FUTURE_ROUTE_DEV26`) rather than
/// faking a mutation success.
pub fn handle_guarded_action_preflight(
    command_id: &str,
    authority: &AuthorityState,
    subject_id: &str,
    req_val: &Value,
    now_secs: i64,
) -> Result<Value, HomeProjectionError> {
    if subject_id.is_empty() {
        return Err(HomeProjectionError::unauthenticated());
    }
    let required_action = match command_id {
        "CR-09.rule.publish.v1" => Action::FormPublish,
        "CR-01.binding.rotate.v1" => Action::BindingManage,
        _ => return Err(HomeProjectionError::unknown_command()),
    };

    let req: WireGuardedPreflightRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| HomeProjectionError::invalid_request_plain())?;
    if !is_valid_opaque_id(&req.request_id) {
        return Err(HomeProjectionError::invalid_request("request_id", "FORMAT"));
    }
    let target_scope = req.scope.validate()?;

    if !subject_has_action(authority, subject_id, &target_scope, required_action, now_secs) {
        return Err(HomeProjectionError::forbidden());
    }

    Err(HomeProjectionError::invalid_state("FUTURE_ROUTE_DEV26"))
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::model::{CapabilityGrant, Membership, Project, ProjectStatus};

    const NOW: i64 = 1_796_600_000;
    const TENANT_ID: &str = "proj-alpha";
    const COMMUNITY_ID: &str = "comm-alpha";
    const OWNER_ID: &str = "subj-owner";
    const ADMIN_ID: &str = "subj-admin";
    const MOD_ID: &str = "subj-mod";
    const MEMBER_ID: &str = "subj-member";
    const OUTSIDER_ID: &str = "subj-outsider";

    fn seed_home_and_authority() -> (UxHomeState, AuthorityState) {
        let mut authority = AuthorityState::default();
        authority.projects.insert(
            TENANT_ID.to_owned(),
            Project {
                id: TENANT_ID.to_owned(),
                owner_subject_id: OWNER_ID.to_owned(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        for (mid, sid, role) in [
            ("mem-owner", OWNER_ID, Role::Owner),
            ("mem-admin", ADMIN_ID, Role::Admin),
            ("mem-mod", MOD_ID, Role::Moderator),
            ("mem-member", MEMBER_ID, Role::Member),
        ] {
            authority.memberships.insert(
                mid.to_owned(),
                Membership {
                    id: mid.to_owned(),
                    subject_id: sid.to_owned(),
                    project_id: TENANT_ID.to_owned(),
                    role,
                    epoch: 1,
                    version: 1,
                    status: Status::Active,
                },
            );
        }

        // Owner root grant WITHOUT Action::DiagnosticsRead (to prove independent gating).
        let owner_actions: BTreeSet<Action> = [
            Action::ProjectRead,
            Action::BindingManage,
            Action::TeamRead,
            Action::CapabilityDelegate,
            Action::FormPublish,
            Action::AccessManage,
            Action::ModerationRestrict,
            Action::TicketRead,
            Action::TicketSelf,
        ]
        .into_iter()
        .collect();
        authority.grants.insert(
            "grant-owner-root".to_owned(),
            CapabilityGrant {
                id: "grant-owner-root".to_owned(),
                subject_id: OWNER_ID.to_owned(),
                scope: Scope::Project {
                    project_id: TENANT_ID.to_owned(),
                },
                actions: owner_actions,
                delegable: true,
                issuer_subject_id: OWNER_ID.to_owned(),
                parent_grant_id: None,
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 1,
                status: Status::Active,
                expires_at: Some(NOW + 3600),
            },
        );

        // Delegated Admin grant with FormPublish + ProjectRead + TeamRead.
        authority.grants.insert(
            "grant-admin".to_owned(),
            CapabilityGrant {
                id: "grant-admin".to_owned(),
                subject_id: ADMIN_ID.to_owned(),
                scope: Scope::Project {
                    project_id: TENANT_ID.to_owned(),
                },
                actions: [Action::ProjectRead, Action::TeamRead, Action::FormPublish]
                    .into_iter()
                    .collect(),
                delegable: false,
                issuer_subject_id: OWNER_ID.to_owned(),
                parent_grant_id: Some("grant-owner-root".to_owned()),
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 1,
                status: Status::Active,
                expires_at: Some(NOW + 3600),
            },
        );

        let mut home = UxHomeState::default();
        home.projects.insert(
            TENANT_ID.to_owned(),
            HomeProjectRecord {
                project_id: TENANT_ID.to_owned(),
                name: "Alpha Community Project".to_owned(),
                version: 2,
                state: HomeProjectState::Active,
                community_id: COMMUNITY_ID.to_owned(),
                default_locale: "ru".to_owned(),
                resource_setup: Some(ResourceSetupRecord {
                    community_id: COMMUNITY_ID.to_owned(),
                    community_version: 1,
                    primary_resource_id: "res-main-chat".to_owned(),
                    resource_version: 1,
                }),
            },
        );
        home.communities.insert(
            COMMUNITY_ID.to_owned(),
            CommunityHomeConfig {
                community_id: COMMUNITY_ID.to_owned(),
                tenant_id: TENANT_ID.to_owned(),
                name: "Alpha Community".to_owned(),
                description: "Public summary for Alpha".to_owned(),
                publication_state: PublicationState::Published,
                default_locale: "ru".to_owned(),
                rules: Some(CommunityRulesConfig {
                    form_id: "form-alpha-1".to_owned(),
                    rules_version: 3,
                    rules_text: "Respect all members.".to_owned(),
                    locale: "ru".to_owned(),
                    locale_fallback: false,
                }),
                primary_resource_id: Some("res-main-chat".to_owned()),
            },
        );
        home.observations.insert(
            UxHomeState::observation_key(COMMUNITY_ID, MEMBER_ID),
            MemberHomeObservation {
                onboarding_state: OnboardingState::Submitted,
                submission_id: Some("sub-member-1".to_owned()),
                grant_state: GrantState::Granted,
                grant_version: Some(4),
                observation: ObservationState::Present,
                observed_at: Some("2026-12-06T12:00:00Z".to_owned()),
                support_available: true,
            },
        );
        home.diagnostics.insert(
            TENANT_ID.to_owned(),
            vec![DiagnosticEntry {
                entry_id: "diag-001".to_owned(),
                category: "OUTBOX".to_owned(),
                state: "HEALTHY".to_owned(),
                recorded_at: "2026-12-06T12:05:00Z".to_owned(),
                safe_summary: "All bounded queues nominal".to_owned(),
            }],
        );
        (home, authority)
    }

    #[test]
    fn legacy_owner_dashboard_reads_only_current_capabilities() {
        use crate::core_ops::portal::model::PortalCapability::PortalSupportSelf;
        let (home, authority) = seed_home_and_authority();
        let mut state = crate::mfa::MfaState::default();
        let req = json!({"request_id":"legacy-home",
            "scope":{"kind":"TENANT","tenant_id":TENANT_ID},
            "input":{"community_id":COMMUNITY_ID}});
        let reads = |s: &crate::mfa::MfaState, sid: &str| {
            let out = handle_home_read_with_all_domains_and_portal(
                &home, &s.onboarding, None, Some(&s.access_queue), None, None, None,
                None, None, Some(&s.portal), &authority, Some(sid), None, &req, NOW,
            ).unwrap();
            let actions = out["result"]["permitted_actions"].as_array().unwrap();
            ["access.read", "portal.support.self"].map(|cmd|
                actions.iter().any(|v| v["command_id"] == cmd && v["resource_id"].is_null()))
        };
        assert_eq!(reads(&state, OWNER_ID), [false, false]);
        state.access_queue.grant_capabilities(TENANT_ID, OWNER_ID, &["access.read"]);
        state.portal.grant_capabilities(TENANT_ID, OWNER_ID, &[PortalSupportSelf]);
        assert_eq!(reads(&state, OWNER_ID), [true, true]);
        assert_eq!(reads(&state, OUTSIDER_ID), [false, false]);
        state.access_queue.revoke_capability(TENANT_ID, OWNER_ID, "access.read");
        assert_eq!(reads(&state, OWNER_ID), [false, true]);
        state.portal.revoke_capability(TENANT_ID, OWNER_ID, PortalSupportSelf);
        assert_eq!(reads(&state, OWNER_ID), [false, false]);
    }

    #[test]
    fn public_visitor_receives_only_safe_public_summary_and_empty_permitted_actions() {
        let (home, authority) = seed_home_and_authority();
        let req = json!({
            "request_id": "req-public-1",
            "scope": { "kind": "TENANT", "tenant_id": TENANT_ID },
            "input": { "community_id": COMMUNITY_ID },
        });
        let resp = handle_home_read_at(&home, &authority, None, &req, NOW).expect("public read");
        let res = &resp["result"];
        assert_eq!(res["community_id"], COMMUNITY_ID);
        assert_eq!(res["publication_state"], "PUBLISHED");
        assert_eq!(res["rules_version"], 3);
        assert_eq!(res["onboarding"]["state"], "NOT_STARTED");
        assert!(res["onboarding"]["submission_id"].is_null());
        assert_eq!(res["grant"]["state"], "NONE");
        assert!(res["grant"]["version"].is_null());
        assert_eq!(res["observation"], "ABSENT");
        assert!(res["observed_at"].is_null());
        assert_eq!(res["actions"], json!(["NONE"]));
        assert_eq!(res["permitted_actions"], json!([]));
    }

    #[test]
    fn role_labels_never_mint_capabilities_without_active_grants() {
        let (home, mut authority) = seed_home_and_authority();
        // Remove all grants while keeping Owner, Admin, Moderator memberships Active.
        authority.grants.clear();

        for actor in [OWNER_ID, ADMIN_ID, MOD_ID, MEMBER_ID] {
            let req = json!({
                "request_id": "req-no-grant",
                "scope": { "kind": "TENANT", "tenant_id": TENANT_ID },
                "input": { "community_id": COMMUNITY_ID },
            });
            let resp = handle_home_read_at(&home, &authority, Some(actor), &req, NOW)
                .expect("home read");
            assert_eq!(
                resp["result"]["permitted_actions"],
                json!([]),
                "role label alone must NEVER grant capabilities for {actor}"
            );

            let proj_read_req = json!({
                "request_id": "req-proj-read",
                "scope": { "kind": "TENANT", "tenant_id": TENANT_ID },
                "input": {},
            });
            let err = handle_project_read(&home, &authority, actor, &proj_read_req, NOW)
                .expect_err("project.read must fail without explicit grant");
            assert_eq!(err.http_status, 403);
            assert_eq!(err.code, "FORBIDDEN");
        }
    }

    #[test]
    fn diagnostics_read_is_independently_gated_even_for_owner_and_admin() {
        let (home, mut authority) = seed_home_and_authority();
        let diag_req = json!({
            "request_id": "req-diag-1",
            "scope": { "kind": "TENANT", "tenant_id": TENANT_ID },
            "input": {},
        });

        // Owner & Admin WITHOUT Action::DiagnosticsRead MUST receive 403 FORBIDDEN.
        for actor in [OWNER_ID, ADMIN_ID] {
            let err = handle_diagnostics_read(&home, &authority, actor, &diag_req, NOW)
                .expect_err("diagnostics denied without DiagnosticsRead");
            assert_eq!(err.http_status, 403);
            assert_eq!(err.code, "FORBIDDEN");

            let home_req = json!({
                "request_id": "req-home-nodiag",
                "scope": { "kind": "TENANT", "tenant_id": TENANT_ID },
                "input": { "community_id": COMMUNITY_ID },
            });
            let h = handle_home_read_at(&home, &authority, Some(actor), &home_req, NOW)
                .expect("home read");
            let cmds: Vec<&str> = h["result"]["permitted_actions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x["command_id"].as_str().unwrap())
                .collect();
            assert!(!cmds.contains(&"CR-10.diagnostics.read.v1"));
        }

        // Grant Action::DiagnosticsRead explicitly to Owner root grant -> now permitted!
        authority
            .grants
            .get_mut("grant-owner-root")
            .unwrap()
            .actions
            .insert(Action::DiagnosticsRead);

        let diag_ok = handle_diagnostics_read(&home, &authority, OWNER_ID, &diag_req, NOW)
            .expect("diagnostics permitted");
        assert_eq!(diag_ok["result"]["status"], "DIAGNOSTICS_READY");
        assert_eq!(diag_ok["result"]["diagnostic_entries"][0]["entry_id"], "diag-001");

        // Admin STILL denied because admin's delegated grant does not include DiagnosticsRead!
        let admin_err = handle_diagnostics_read(&home, &authority, ADMIN_ID, &diag_req, NOW)
            .expect_err("admin still denied");
        assert_eq!(admin_err.http_status, 403);

        // HomeContext reflects diagnostics_permitted accurately.
        let ctx_req = json!({
            "request_id": "req-ctx",
            "scope": { "kind": "GLOBAL_OWNER" },
            "input": {},
        });
        let owner_ctx =
            handle_home_context(&home, &authority, OWNER_ID, "bot-1", &ctx_req, NOW)
                .expect("owner ctx");
        assert_eq!(owner_ctx["result"]["diagnostics_permitted"], true);
        let admin_ctx =
            handle_home_context(&home, &authority, ADMIN_ID, "bot-1", &ctx_req, NOW)
                .expect("admin ctx");
        assert_eq!(admin_ctx["result"]["diagnostics_permitted"], false);
    }

    #[test]
    fn capability_revocation_updates_permitted_actions_and_denies_direct_call() {
        let (home, mut authority) = seed_home_and_authority();
        let publish_req = json!({
            "request_id": "req-pub-1",
            "scope": { "kind": "TENANT", "tenant_id": TENANT_ID },
            "input": {},
        });

        // Before revocation: Admin has FormPublish -> preflight passes capability check
        // and returns honest 409 INVALID_STATE (never fake success).
        let before = handle_guarded_action_preflight(
            "CR-09.rule.publish.v1",
            &authority,
            ADMIN_ID,
            &publish_req,
            NOW,
        )
        .expect_err("guarded future route");
        assert_eq!(before.http_status, 409);
        assert_eq!(before.code, "INVALID_STATE");
        assert_eq!(before.detail_code, Some("FUTURE_ROUTE_DEV26"));

        // Revoke FormPublish from Admin's grant -> permitted_actions drops CR-09.rule.publish.v1
        // and direct call immediately fails with 403 FORBIDDEN.
        authority
            .grants
            .get_mut("grant-admin")
            .unwrap()
            .actions
            .remove(&Action::FormPublish);

        let home_req = json!({
            "request_id": "req-home-revoked",
            "scope": { "kind": "TENANT", "tenant_id": TENANT_ID },
            "input": { "community_id": COMMUNITY_ID },
        });
        let h = handle_home_read_at(&home, &authority, Some(ADMIN_ID), &home_req, NOW)
            .expect("home read");
        let cmds: Vec<&str> = h["result"]["permitted_actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x["command_id"].as_str().unwrap())
            .collect();
        assert!(!cmds.contains(&"CR-09.rule.publish.v1"));

        let after = handle_guarded_action_preflight(
            "CR-09.rule.publish.v1",
            &authority,
            ADMIN_ID,
            &publish_req,
            NOW,
        )
        .expect_err("revoked capability must deny");
        assert_eq!(after.http_status, 403);
        assert_eq!(after.code, "FORBIDDEN");
    }

    #[test]
    fn separate_community_unconfigured_onboarding_grant_and_observation_states_projected() {
        let (mut home, authority) = seed_home_and_authority();

        // Member with SUBMITTED + GRANTED + PRESENT + observed_at.
        let req = json!({
            "request_id": "req-member-1",
            "scope": { "kind": "TENANT", "tenant_id": TENANT_ID },
            "input": { "community_id": COMMUNITY_ID },
        });
        let m_resp = handle_home_read_at(&home, &authority, Some(MEMBER_ID), &req, NOW)
            .expect("member read");
        assert_eq!(m_resp["result"]["onboarding"]["state"], "SUBMITTED");
        assert_eq!(m_resp["result"]["onboarding"]["submission_id"], "sub-member-1");
        assert_eq!(m_resp["result"]["grant"]["state"], "GRANTED");
        assert_eq!(m_resp["result"]["grant"]["version"], 4);
        assert_eq!(m_resp["result"]["observation"], "PRESENT");
        assert_eq!(m_resp["result"]["observed_at"], "2026-12-06T12:00:00Z");

        // Switch community to UNCONFIGURED and observation to UNKNOWN.
        let comm = home.communities.get_mut(COMMUNITY_ID).unwrap();
        comm.publication_state = PublicationState::Unconfigured;
        comm.rules = None;
        home.observations.insert(
            UxHomeState::observation_key(COMMUNITY_ID, MEMBER_ID),
            MemberHomeObservation {
                onboarding_state: OnboardingState::NotStarted,
                submission_id: None,
                grant_state: GrantState::Granted,
                grant_version: Some(5),
                observation: ObservationState::Unknown,
                observed_at: None,
                support_available: false,
            },
        );
        let u_resp = handle_home_read_at(&home, &authority, Some(MEMBER_ID), &req, NOW)
            .expect("unconfigured read");
        assert_eq!(u_resp["result"]["publication_state"], "UNCONFIGURED");
        assert!(u_resp["result"]["rules_version"].is_null());
        assert!(u_resp["result"]["rules"].is_null());
        assert_eq!(u_resp["result"]["onboarding"]["state"], "NOT_STARTED");
        assert_eq!(u_resp["result"]["grant"]["state"], "GRANTED");
        assert_eq!(u_resp["result"]["observation"], "UNKNOWN");
        assert!(u_resp["result"]["observed_at"].is_null());
        assert_eq!(u_resp["result"]["actions"], json!(["UNAVAILABLE"]));
    }

    #[test]
    fn project_list_and_read_isolate_foreign_subjects_and_reject_unknown_fields() {
        let (home, authority) = seed_home_and_authority();

        let list_req = json!({
            "request_id": "req-list-1",
            "scope": { "kind": "GLOBAL_OWNER" },
            "input": { "page": { "limit": 10 } },
        });
        let outsider_list = handle_project_list(&home, &authority, OUTSIDER_ID, &list_req, NOW)
            .expect("outsider list");
        assert_eq!(outsider_list["result"]["items"], json!([]));
        assert!(outsider_list["result"]["next_cursor"].is_null());

        let owner_list = handle_project_list(&home, &authority, OWNER_ID, &list_req, NOW)
            .expect("owner list");
        assert_eq!(owner_list["result"]["items"][0]["project_id"], TENANT_ID);

        let read_req = json!({
            "request_id": "req-read-1",
            "scope": { "kind": "TENANT", "tenant_id": TENANT_ID },
            "input": {},
        });
        let owner_read = handle_project_read(&home, &authority, OWNER_ID, &read_req, NOW)
            .expect("owner read");
        assert_eq!(owner_read["result"]["project_id"], TENANT_ID);
        assert_eq!(owner_read["result"]["state"], "ACTIVE");
        assert_eq!(
            owner_read["result"]["resource_setup"]["kind"],
            "UNVERIFIED_TELEGRAM"
        );

        // Unknown field rejected with 400 INVALID_REQUEST.
        let bad_req = json!({
            "request_id": "req-bad",
            "scope": { "kind": "TENANT", "tenant_id": TENANT_ID },
            "input": { "community_id": COMMUNITY_ID, "extra": true },
        });
        let bad_err = handle_home_read_at(&home, &authority, None, &bad_req, NOW)
            .expect_err("unknown field rejected");
        assert_eq!(bad_err.http_status, 400);
        assert_eq!(bad_err.code, "INVALID_REQUEST");
    }

    #[test]
    fn home_read_with_onboarding_enforces_foreign_tenant_isolation_and_allows_authorized_subjects() {
        let mut state = crate::mfa::MfaState::default();
        assert!(crate::core_ops::browser_session::ensure_synthetic_dev25_fixtures(
            &mut state
        ));
        let now = crate::core_ops::onboarding::model::DEV27_SEED_TS_SECS;

        for community_id in ["comm-alpha", "comm-gamma"] {
            let req = json!({
                "request_id": format!("req-home-{community_id}"),
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "community_id": community_id },
            });

            // Unauthenticated visitor and authorized tenant subjects/applicants succeed.
            let allowed_subjects: [Option<&str>; 5] = [
                None,
                Some("subj-dev25-owner"),
                Some("subj-dev25-applicant"),
                Some("sub-applicant-2"),
                Some("subj-dev25-mod"),
            ];
            for sid in allowed_subjects {
                let ok = handle_home_read_with_onboarding(
                    &state.ux_home,
                    &state.onboarding,
                    &state.authority,
                    sid,
                    Some("ru"),
                    &req,
                    now,
                )
                .expect("authorized subject or visitor must succeed");
                assert_eq!(ok["result"]["community_id"], community_id);
            }

            // Foreign tenant subject (`foreign_owner`) MUST be denied with 404 NOT_FOUND.
            let foreign_err = handle_home_read_with_onboarding(
                &state.ux_home,
                &state.onboarding,
                &state.authority,
                Some("subj-dev25-foreign"),
                Some("ru"),
                &req,
                now,
            )
            .expect_err("foreign_owner must be isolated from proj-alpha communities");
            assert_eq!(foreign_err.http_status, 404);
            assert_eq!(foreign_err.code, "NOT_FOUND");
        }

        // DEV-28 server-derived permitted_actions separation:
        // analytics_only_admin gets source.aggregate.read & CR-05.analytics.read.v1 (NO CR-05.source.read.v1);
        // privacy_agent gets CR-05.source.read.v1 & CR-13.* (NO source.aggregate.read).
        let analytics_req = json!({
            "request_id": "req-home-analytics-caps",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "community_id": "comm-analytics" },
        });
        let analyst_resp = handle_home_read_with_onboarding(
            &state.ux_home,
            &state.onboarding,
            &state.authority,
            Some(crate::core_ops::onboarding::model::SUBJECT_ANALYTICS_ADMIN),
            Some("ru"),
            &analytics_req,
            now,
        )
        .expect("analytics_only_admin home read succeeds");
        let analyst_cmds: Vec<&str> = analyst_resp["result"]["permitted_actions"]
            .as_array()
            .expect("permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(analyst_cmds.contains(&"source.aggregate.read"));
        assert!(analyst_cmds.contains(&"CR-05.analytics.read.v1"));
        assert!(!analyst_cmds.contains(&"CR-05.source.read.v1"));

        let privacy_resp = handle_home_read_with_onboarding(
            &state.ux_home,
            &state.onboarding,
            &state.authority,
            Some(crate::core_ops::onboarding::model::SUBJECT_PRIVACY_AGENT),
            Some("ru"),
            &analytics_req,
            now,
        )
        .expect("privacy_agent home read succeeds");
        let privacy_cmds: Vec<&str> = privacy_resp["result"]["permitted_actions"]
            .as_array()
            .expect("permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(privacy_cmds.contains(&"CR-05.source.read.v1"));
        assert!(privacy_cmds.contains(&"CR-13.submission.correct.v1"));
        assert!(privacy_cmds.contains(&"CR-13.submission.delete.v1"));
        assert!(!privacy_cmds.contains(&"source.aggregate.read"));

        // DEV-29 role-free entry/restriction/operation permitted_actions projection:
        let entry_req = json!({
            "request_id": "req-home-entry-caps",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": { "community_id": "comm-alpha" },
        });
        let owner_entry_resp = handle_home_read_with_onboarding_and_entry(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            &state.authority,
            Some("subj-dev25-owner"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("owner home read with entry succeeds");
        let owner_entry_cmds: Vec<&str> = owner_entry_resp["result"]["permitted_actions"]
            .as_array()
            .expect("owner permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(owner_entry_cmds.contains(&"entry.read"));
        assert!(owner_entry_cmds.contains(&"entry.manage"));
        assert!(owner_entry_cmds.contains(&"moderation.restrict"));
        assert!(owner_entry_cmds.contains(&"operation.read"));
        assert!(owner_entry_cmds.contains(&"operation.manage"));

        let admin_entry_resp = handle_home_read_with_onboarding_and_entry(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            &state.authority,
            Some("subj-dev25-admin"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("admin home read with entry succeeds");
        let admin_entry_cmds: Vec<&str> = admin_entry_resp["result"]["permitted_actions"]
            .as_array()
            .expect("admin permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(admin_entry_cmds.contains(&"entry.read"));
        assert!(admin_entry_cmds.contains(&"moderation.restrict"));
        assert!(admin_entry_cmds.contains(&"operation.read"));
        assert!(!admin_entry_cmds.contains(&"entry.manage"));
        assert!(!admin_entry_cmds.contains(&"operation.manage"));

        // DEV-30 role-free Decision Queue permitted_actions projection:
        let owner_q_resp = handle_home_read_with_all_domains(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            &state.authority,
            Some("subj-dev25-owner"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("owner home read with access_queue succeeds");
        let owner_q_cmds: Vec<&str> = owner_q_resp["result"]["permitted_actions"]
            .as_array()
            .expect("owner permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(owner_q_cmds.contains(&"access.read"));
        assert!(owner_q_cmds.contains(&"request.decide"));
        assert!(owner_q_cmds.contains(&"request.override"));

        let admin_q_resp = handle_home_read_with_all_domains(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            &state.authority,
            Some("subj-dev25-admin"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("admin home read with access_queue succeeds");
        let admin_q_cmds: Vec<&str> = admin_q_resp["result"]["permitted_actions"]
            .as_array()
            .expect("admin permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(admin_q_cmds.contains(&"access.read"));
        assert!(admin_q_cmds.contains(&"request.decide"));
        assert!(!admin_q_cmds.contains(&"request.override"));

        let applicant_q_resp = handle_home_read_with_all_domains(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            &state.authority,
            Some("subj-dev25-applicant"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("applicant home read with access_queue succeeds");
        let applicant_q_cmds: Vec<&str> = applicant_q_resp["result"]["permitted_actions"]
            .as_array()
            .expect("applicant permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(applicant_q_cmds.contains(&"access.self"));
        assert!(!applicant_q_cmds.contains(&"access.read"));
        assert!(!applicant_q_cmds.contains(&"request.decide"));
        assert!(!applicant_q_cmds.contains(&"request.override"));

        // DEV-31 role-free Spaces & AccessGrant permitted_actions projection:
        let owner_s_resp = handle_home_read_with_all_domains_and_spaces(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            Some(&state.spaces),
            &state.authority,
            Some("subj-dev25-owner"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("owner home read with spaces succeeds");
        let owner_s_cmds: Vec<&str> = owner_s_resp["result"]["permitted_actions"]
            .as_array()
            .expect("owner permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(owner_s_cmds.contains(&"space.list"));
        assert!(owner_s_cmds.contains(&"community.initial_spaces.read"));
        assert!(owner_s_cmds.contains(&"community.initial_spaces.publish"));
        assert!(owner_s_cmds.contains(&"grant.read"));
        assert!(owner_s_cmds.contains(&"access.manage"));

        let mod_s_resp = handle_home_read_with_all_domains_and_spaces(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            Some(&state.spaces),
            &state.authority,
            Some("subj-dev25-mod"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("moderator home read with spaces succeeds");
        let mod_s_cmds: Vec<&str> = mod_s_resp["result"]["permitted_actions"]
            .as_array()
            .expect("mod permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(mod_s_cmds.contains(&"space.list"));
        assert!(mod_s_cmds.contains(&"community.initial_spaces.read"));
        assert!(mod_s_cmds.contains(&"grant.read"));
        assert!(!mod_s_cmds.contains(&"community.initial_spaces.publish"));
        assert!(!mod_s_cmds.contains(&"access.manage"));

        let member_s_resp = handle_home_read_with_all_domains_and_spaces(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            Some(&state.spaces),
            &state.authority,
            Some("subj-dev25-member"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("member home read with spaces succeeds");
        let member_s_cmds: Vec<&str> = member_s_resp["result"]["permitted_actions"]
            .as_array()
            .expect("member permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(member_s_cmds.contains(&"space.list"));
        assert!(!member_s_cmds.contains(&"grant.read"));
        assert!(!member_s_cmds.contains(&"access.manage"));

        // DEV-32 role-free Existing Member Migration permitted_actions projection:
        let owner_m_resp = handle_home_read_with_all_domains_and_migration(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            Some(&state.spaces),
            Some(&state.migration),
            &state.authority,
            Some("subj-dev25-owner"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("owner home read with migration succeeds");
        let owner_m_cmds: Vec<&str> = owner_m_resp["result"]["permitted_actions"]
            .as_array()
            .expect("owner permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(owner_m_cmds.contains(&"migration.read"));
        assert!(owner_m_cmds.contains(&"migration.manage"));

        let mod_m_resp = handle_home_read_with_all_domains_and_migration(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            Some(&state.spaces),
            Some(&state.migration),
            &state.authority,
            Some("subj-dev25-mod"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("mod home read with migration succeeds");
        let mod_m_cmds: Vec<&str> = mod_m_resp["result"]["permitted_actions"]
            .as_array()
            .expect("mod permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(mod_m_cmds.contains(&"migration.read"));
        assert!(!mod_m_cmds.contains(&"migration.manage"));

        let member_m_resp = handle_home_read_with_all_domains_and_migration(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            Some(&state.spaces),
            Some(&state.migration),
            &state.authority,
            Some("subj-dev25-member"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("member home read with migration succeeds");
        let member_m_cmds: Vec<&str> = member_m_resp["result"]["permitted_actions"]
            .as_array()
            .expect("member permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(!member_m_cmds.contains(&"migration.read"));
        assert!(!member_m_cmds.contains(&"migration.manage"));

        // DEV-33 role-free Moderation permitted_actions projection:
        let mod_d33_resp = handle_home_read_with_all_domains_and_moderation(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            Some(&state.spaces),
            Some(&state.migration),
            Some(&state.moderation),
            &state.authority,
            Some("subj-dev25-mod"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("mod home read with moderation succeeds");
        let mod_d33_cmds: Vec<&str> = mod_d33_resp["result"]["permitted_actions"]
            .as_array()
            .expect("mod permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(mod_d33_cmds.contains(&"moderation.read"));
        assert!(mod_d33_cmds.contains(&"moderation.signals.read"));
        assert!(mod_d33_cmds.contains(&"moderation.restrict"));

        let member_d33_resp = handle_home_read_with_all_domains_and_moderation(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            Some(&state.spaces),
            Some(&state.migration),
            Some(&state.moderation),
            &state.authority,
            Some("subj-dev25-member"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("member home read with moderation succeeds");
        let member_d33_cmds: Vec<&str> = member_d33_resp["result"]["permitted_actions"]
            .as_array()
            .expect("member permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(!member_d33_cmds.contains(&"moderation.read"));
        assert!(!member_d33_cmds.contains(&"moderation.signals.read"));
        assert!(!member_d33_cmds.contains(&"moderation.restrict"));

        // DEV-34 role-free Rule Editor permitted_actions projection:
        let owner_d34_resp = handle_home_read_with_all_domains_and_rule_editor(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            Some(&state.spaces),
            Some(&state.migration),
            Some(&state.moderation),
            Some(&state.rule_editor),
            &state.authority,
            Some("subj-dev25-owner"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("owner home read with rule_editor succeeds");
        let owner_d34_cmds: Vec<&str> = owner_d34_resp["result"]["permitted_actions"]
            .as_array()
            .expect("owner permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        for cap in [
            "rule.read",
            "rule.draft",
            "rule.preview",
            "rule.publish",
            "rule.rollback",
            "rule.disable",
        ] {
            assert!(owner_d34_cmds.contains(&cap));
        }

        let mod_d34_resp = handle_home_read_with_all_domains_and_rule_editor(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            Some(&state.spaces),
            Some(&state.migration),
            Some(&state.moderation),
            Some(&state.rule_editor),
            &state.authority,
            Some("subj-dev25-mod"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("mod home read with rule_editor succeeds");
        let mod_d34_cmds: Vec<&str> = mod_d34_resp["result"]["permitted_actions"]
            .as_array()
            .expect("mod permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(mod_d34_cmds.contains(&"rule.read"));
        assert!(mod_d34_cmds.contains(&"rule.preview"));
        assert!(!mod_d34_cmds.contains(&"rule.draft"));
        assert!(!mod_d34_cmds.contains(&"rule.publish"));
        assert!(!mod_d34_cmds.contains(&"rule.rollback"));
        assert!(!mod_d34_cmds.contains(&"rule.disable"));

        // DEV-35 role-free Detectors & Protection permitted_actions projection:
        let owner_d35_resp = handle_home_read_with_all_domains_and_detectors(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            Some(&state.spaces),
            Some(&state.migration),
            Some(&state.moderation),
            Some(&state.rule_editor),
            Some(&state.detectors),
            &state.authority,
            Some("subj-dev25-owner"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("owner home read with detectors succeeds");
        let owner_d35_cmds: Vec<&str> = owner_d35_resp["result"]["permitted_actions"]
            .as_array()
            .expect("owner permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        for cap in [
            "detectors.read",
            "detectors.evaluate",
            "detectors.review",
            "detectors.policy.manage",
            "detectors.protection.manage",
            "CR-18.detectors.projection.v1",
        ] {
            assert!(owner_d35_cmds.contains(&cap));
        }

        let mod_d35_resp = handle_home_read_with_all_domains_and_detectors(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            Some(&state.spaces),
            Some(&state.migration),
            Some(&state.moderation),
            Some(&state.rule_editor),
            Some(&state.detectors),
            &state.authority,
            Some("subj-dev25-mod"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("mod home read with detectors succeeds");
        let mod_d35_cmds: Vec<&str> = mod_d35_resp["result"]["permitted_actions"]
            .as_array()
            .expect("mod permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(mod_d35_cmds.contains(&"detectors.read"));
        assert!(mod_d35_cmds.contains(&"detectors.evaluate"));
        assert!(mod_d35_cmds.contains(&"detectors.review"));
        assert!(mod_d35_cmds.contains(&"CR-18.detectors.projection.v1"));
        assert!(!mod_d35_cmds.contains(&"detectors.policy.manage"));
        assert!(!mod_d35_cmds.contains(&"detectors.protection.manage"));

        let member_d35_resp = handle_home_read_with_all_domains_and_detectors(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            Some(&state.spaces),
            Some(&state.migration),
            Some(&state.moderation),
            Some(&state.rule_editor),
            Some(&state.detectors),
            &state.authority,
            Some("subj-dev25-member"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("member home read with detectors succeeds");
        let member_d35_cmds: Vec<&str> = member_d35_resp["result"]["permitted_actions"]
            .as_array()
            .expect("member permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(!member_d35_cmds.contains(&"detectors.read"));
        assert!(!member_d35_cmds.contains(&"CR-18.detectors.projection.v1"));

        // DEV-36 role-free Portal permitted_actions projection (with strict OP separation):
        let owner_d36_resp = handle_home_read_with_all_domains_and_portal(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            Some(&state.spaces),
            Some(&state.migration),
            Some(&state.moderation),
            Some(&state.rule_editor),
            Some(&state.detectors),
            Some(&state.portal),
            &state.authority,
            Some("subj-dev25-owner"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("owner home read with portal succeeds");
        let owner_d36_cmds: Vec<&str> = owner_d36_resp["result"]["permitted_actions"]
            .as_array()
            .expect("owner permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        for cap in [
            "portal.read",
            "portal.support.read",
            "portal.support.self",
            "portal.support.team",
            "portal.support.appeal",
            "portal.profile.self",
            "portal.profile.visible",
            "portal.handle.self",
            "portal.handle.reissue",
            "portal.plan.read",
            "portal.plan.manage",
            "CR-19.portal.projection.v1",
        ] {
            assert!(owner_d36_cmds.contains(&cap), "missing {cap}");
        }
        assert!(!owner_d36_cmds.contains(&"portal.op.read"));
        assert!(!owner_d36_cmds.contains(&"portal.op.case"));
        assert!(!owner_d36_cmds.contains(&"portal.op.jit_authorize"));

        let op_d36_resp = handle_home_read_with_all_domains_and_portal(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            Some(&state.spaces),
            Some(&state.migration),
            Some(&state.moderation),
            Some(&state.rule_editor),
            Some(&state.detectors),
            Some(&state.portal),
            &state.authority,
            Some("subj-dev25-owner-diag"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("op actor home read with portal succeeds");
        let op_d36_cmds: Vec<&str> = op_d36_resp["result"]["permitted_actions"]
            .as_array()
            .expect("op permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(op_d36_cmds.contains(&"portal.op.read"));
        assert!(op_d36_cmds.contains(&"portal.op.case"));
        assert!(op_d36_cmds.contains(&"portal.op.jit_authorize"));

        let member_d36_resp = handle_home_read_with_all_domains_and_portal(
            &state.ux_home,
            &state.onboarding,
            Some(&state.entry),
            Some(&state.access_queue),
            Some(&state.spaces),
            Some(&state.migration),
            Some(&state.moderation),
            Some(&state.rule_editor),
            Some(&state.detectors),
            Some(&state.portal),
            &state.authority,
            Some("subj-dev25-member"),
            Some("ru"),
            &entry_req,
            now,
        )
        .expect("member home read with portal succeeds");
        let member_d36_cmds: Vec<&str> = member_d36_resp["result"]["permitted_actions"]
            .as_array()
            .expect("member permitted_actions")
            .iter()
            .filter_map(|v| v["command_id"].as_str())
            .collect();
        assert!(member_d36_cmds.contains(&"portal.read"));
        assert!(member_d36_cmds.contains(&"portal.support.self"));
        assert!(member_d36_cmds.contains(&"portal.profile.self"));
        assert!(member_d36_cmds.contains(&"portal.handle.self"));
        assert!(member_d36_cmds.contains(&"portal.plan.read"));
        assert!(member_d36_cmds.contains(&"CR-19.portal.projection.v1"));
        assert!(!member_d36_cmds.contains(&"portal.support.team"));
        assert!(!member_d36_cmds.contains(&"portal.plan.manage"));
        assert!(!member_d36_cmds.contains(&"portal.op.read"));
    }
}
