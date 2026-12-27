//! DEV-31 Wave 2 (S4 ownership): `FC-SPACE-INTEREST` + `FC-SPACE-RESOURCE-GUARD` —
//! `CR-03.spaces.list.v1`, `CR-03.spaces.interest.v1`, and `CR-03.spaces.projection.v1`.
//!
//! Security & architectural invariants:
//! - Strictly rejects `BOOTSTRAP_RESTRICTED` sessions (`403 FORBIDDEN`).
//! - Role-free capability evaluation via `authz::{require_space_capability, has_space_capability,
//!   permitted_actions_for_subject}`; foreign tenants fail closed with `404 NOT_FOUND`.
//! - `FORUM_TOPIC` (`navigation_only == true`) is strictly navigation-only: NEVER carries
//!   private reading ACL, NEVER reports `GRANTED` access, and ALWAYS has `eligible_for_request = false`.
//! - Active `MANUAL` / `SPAM` / `ABUSE` restrictions in `EntryControlState` set
//!   `has_blocking_sanction = true` and `eligible_for_request = false` without altering sanctions.
//! - Uses caller-supplied UTC `ctx.now_secs` only; zero ambient clock calls, zero let-chains,
//!   zero reserved Rust 2024 `gen` identifiers.

use super::{
    SpaceContext, SpaceOutcome, SpaceSecurityReferencesInput, SpaceWireScope, admission_bridge,
    authz, check_idempotency, ensure_not_bootstrap, format_utc_rfc3339, push_audit_event,
    record_commit_receipt, sha256_payload_hex, store_idempotency, wrap_ok,
    model::{
        InitialSpacePolicyRecord, MAX_INTEREST_TAGS, MemberInterestRecord, PolicyRevisionState,
        SpaceCapability, SpaceKind, SpaceResourceRecord, SpacesError, SpacesState,
        is_valid_opaque_id,
    },
};
use crate::{
    authority::model::AuthorityState,
    core_ops::{
        access_queue::model::{AccessQueueState, AccessRequestState},
        entry::model::{EntryControlState, RestrictionCause, RestrictionState},
        onboarding::model::OnboardingState,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CMD_SPACES_INTEREST: &str = "CR-03.spaces.interest.v1";
const AUDIT_OP_SPACES_INTEREST: &str = "dev31.spaces.interest.v1";
const DEFAULT_PAGE_LIMIT: usize = 50;
const MAX_PAGE_LIMIT: usize = 100;
const MAX_INTEREST_TAG_LEN: usize = 64;
const MAX_QUERY_LEN: usize = 128;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct PageInput {
    #[serde(default)]
    limit: Option<usize>,
    #[serde(default)]
    cursor: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct SpacesListInput {
    #[serde(default)]
    page: Option<PageInput>,
    #[serde(default)]
    community_id: Option<String>,
    #[serde(default)]
    kind: Option<SpaceKind>,
    #[serde(default)]
    interest_tag: Option<String>,
    #[serde(default)]
    tag: Option<String>,
    #[serde(default)]
    query: Option<String>,
    #[serde(default)]
    cursor: Option<String>,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpacesListRequest {
    request_id: String,
    scope: SpaceWireScope,
    #[serde(default)]
    input: SpacesListInput,
    #[serde(default)]
    security_references: Option<SpaceSecurityReferencesInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpacesInterestInput {
    #[serde(default)]
    community_id: Option<String>,
    interest_tags: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpacesInterestRequest {
    request_id: String,
    scope: SpaceWireScope,
    input: SpacesInterestInput,
    #[serde(default)]
    idempotency_key: Option<String>,
    #[serde(default)]
    expected_version: Option<u64>,
    #[serde(default)]
    security_references: Option<SpaceSecurityReferencesInput>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct SpacesProjectionInput {
    #[serde(default)]
    community_id: Option<String>,
    #[serde(default)]
    resource_id: Option<String>,
    #[serde(default)]
    subject_id: Option<String>,
    #[serde(default)]
    kind: Option<SpaceKind>,
    #[serde(default)]
    interest_tag: Option<String>,
    #[serde(default)]
    query: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpacesProjectionRequest {
    request_id: String,
    scope: SpaceWireScope,
    #[serde(default)]
    input: SpacesProjectionInput,
    #[serde(default)]
    security_references: Option<SpaceSecurityReferencesInput>,
}

fn default_community_for_tenant(tenant_id: &str, spaces: &SpacesState) -> String {
    if tenant_id == "proj-alpha" {
        return "comm-alpha".to_owned();
    }
    if tenant_id == "proj-beta" {
        return "comm-beta".to_owned();
    }
    let published_pol = spaces
        .policies
        .values()
        .find(|p| p.tenant_id == tenant_id && p.state == PolicyRevisionState::Published);
    if let Some(pol) = published_pol {
        return pol.community_id.clone();
    }
    if let Some(res) = spaces.resources.values().find(|r| r.tenant_id == tenant_id) {
        return res.community_id.clone();
    }
    "comm-alpha".to_owned()
}

fn has_blocking_entry_sanction(
    entry: &EntryControlState,
    tenant_id: &str,
    subject_id: &str,
) -> bool {
    entry.restrictions.values().any(|r| {
        r.tenant_id == tenant_id
            && r.subject_id == subject_id
            && r.state == RestrictionState::InForce
            && matches!(
                r.cause,
                RestrictionCause::Manual | RestrictionCause::Spam | RestrictionCause::Abuse
            )
    })
}

fn sanitize_optional_filter(
    raw: Option<&str>,
    field: &str,
    max_len: usize,
) -> Result<Option<String>, SpacesError> {
    let Some(val) = raw else {
        return Ok(None);
    };
    if val.contains('<') || val.contains('>') || val.chars().any(char::is_control) {
        return Err(SpacesError::invalid_request_field(
            "FILTER_FORBIDDEN_CHARS",
            field,
            "FORMAT",
        ));
    }
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > max_len {
        return Err(SpacesError::invalid_request_field(
            "FILTER_TOO_LONG",
            field,
            "RANGE",
        ));
    }
    Ok(Some(trimmed.to_ascii_lowercase()))
}

fn sanitize_interest_tags(raw: &[String]) -> Result<Vec<String>, SpacesError> {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut normalized: Vec<String> = Vec::new();
    for tag in raw {
        if tag.contains('<') || tag.contains('>') || tag.chars().any(char::is_control) {
            return Err(SpacesError::invalid_request_field(
                "INTEREST_TAG_FORBIDDEN_CHARS",
                "input.interest_tags",
                "FORMAT",
            ));
        }
        let clean = tag.trim().to_ascii_lowercase();
        if clean.is_empty() {
            return Err(SpacesError::invalid_request_field(
                "INTEREST_TAG_EMPTY",
                "input.interest_tags",
                "FORMAT",
            ));
        }
        if clean.chars().count() > MAX_INTEREST_TAG_LEN {
            return Err(SpacesError::invalid_request_field(
                "INTEREST_TAG_TOO_LONG",
                "input.interest_tags",
                "RANGE",
            ));
        }
        if seen.insert(clean.clone()) {
            normalized.push(clean);
        }
    }
    if normalized.len() > MAX_INTEREST_TAGS {
        return Err(SpacesError::invalid_request_field(
            "TOO_MANY_INTEREST_TAGS",
            "input.interest_tags",
            "RANGE",
        ));
    }
    Ok(normalized)
}

fn parse_cursor_offset(cursor: Option<&str>) -> Result<usize, SpacesError> {
    let Some(raw) = cursor else {
        return Ok(0);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(0);
    }
    let numeric = trimmed.strip_prefix("off:").unwrap_or(trimmed);
    numeric.parse::<usize>().map_err(|_| {
        SpacesError::invalid_request_field("INVALID_CURSOR", "input.page.cursor", "FORMAT")
    })
}

fn topic_navigation_link(resource: &SpaceResourceRecord) -> Option<String> {
    if !resource.navigation_only && !resource.kind.is_navigation_only() {
        return None;
    }
    let parent = resource.parent_resource_id.as_deref()?;
    let thread_id = resource.topic_thread_id?;
    Some(format!("tg://space/{parent}/topic/{thread_id}"))
}

fn active_starter_ids_for_community<'a>(
    spaces: &'a SpacesState,
    tenant_id: &str,
    community_id: &str,
) -> BTreeSet<&'a str> {
    let mut set = BTreeSet::new();
    if let Some(pol) = spaces.current_policy(community_id) {
        if pol.tenant_id == tenant_id && pol.state == PolicyRevisionState::Published {
            for rid in &pol.initial_space_ids {
                set.insert(rid.as_str());
            }
        }
    }
    set
}

fn build_catalog_item(
    resource: &SpaceResourceRecord,
    entry: &EntryControlState,
    access_queue: &AccessQueueState,
    spaces: &SpacesState,
    tenant_id: &str,
    subject_id: &str,
    starter_ids: &BTreeSet<&str>,
    selected_interests: &BTreeSet<String>,
    has_blocking_sanction: bool,
) -> Value {
    let nav_only = resource.navigation_only || resource.kind.is_navigation_only();
    let starter_included = !nav_only && starter_ids.contains(resource.resource_id.as_str());

    let matched_interests: Vec<String> = resource
        .interest_tags
        .iter()
        .filter(|t| selected_interests.contains(&t.to_ascii_lowercase()))
        .cloned()
        .collect();
    let recommended = !matched_interests.is_empty();

    let (grant_state, effective_grant_state, effective_grant_id) = if nav_only {
        // FORUM_TOPIC / navigation-only resources NEVER carry private reading ACL or GRANTED state.
        ("NONE", Value::Null, Value::Null)
    } else if let Some(grant) = spaces.latest_grant_for(tenant_id, &resource.resource_id, subject_id)
    {
        let st = grant.state.as_str();
        (st, json!(st), json!(grant.grant_id))
    } else if access_queue
        .active_pending_for_subject(tenant_id, &resource.resource_id, subject_id)
        .is_some()
    {
        ("PENDING", Value::Null, Value::Null)
    } else {
        ("NONE", Value::Null, Value::Null)
    };

    let external_state = admission_bridge::observe_resource_presence(
        entry,
        tenant_id,
        &resource.resource_id,
        subject_id,
    );

    let eligible_for_request = !nav_only
        && !has_blocking_sanction
        && grant_state != "GRANTED"
        && grant_state != "PENDING";

    let topic_link = topic_navigation_link(resource);

    json!({
        "resource_id": resource.resource_id,
        "tenant_id": resource.tenant_id,
        "community_id": resource.community_id,
        "name": resource.name,
        "description": resource.description,
        "kind": resource.kind.as_str(),
        "acl_scope": resource.acl_scope,
        "navigation_only": nav_only,
        "interest_tags": resource.interest_tags,
        "parent_resource_id": resource.parent_resource_id,
        "topic_thread_id": resource.topic_thread_id,
        "topic_link": topic_link,
        "starter_included": starter_included,
        "starter_default": starter_included,
        "matched_interests": matched_interests,
        "recommended": recommended,
        "grant_state": grant_state,
        "external_state": external_state,
        "effective_grant_state": effective_grant_state,
        "effective_grant_id": effective_grant_id,
        "observation_state": external_state,
        "eligible_for_request": eligible_for_request,
    })
}

/// Narrow the existing list/projection flags using the same admission as request_space.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(super) fn restrict_ft_requests(
    state: &crate::mfa::MfaState,
    ctx: &SpaceContext<'_>,
    request: &Value,
    result: &mut Value,
) {
    use crate::core_ops::{access_queue, ft_projects, spaces::model::SpaceGrantState};

    let Some(project) = request["scope"]["tenant_id"].as_str() else { return };
    if !project.starts_with("ft-project-") {
        return;
    }
    let subject = ctx.subject_id;
    let community = if ctx.session_purpose == "STANDARD"
        && ctx.session_expires_at_secs > ctx.now_secs
        && result.get("target_subject_id").is_none_or(|target| target == subject)
        && ft_projects::is_personal_project(state, project)
    {
        ft_projects::member_catalog_community(state, project, subject, ctx.audience_bot_id, ctx.now_secs)
    } else {
        None
    };

    let eligible = |item: &Value| -> Option<bool> {
        let cid = community.as_deref()?;
        let id = item["resource_id"].as_str()?;
        let space = state.spaces.resources.get(id)?;
        if item["eligible_for_request"] != true || item["community_id"] != cid
            || item["tenant_id"] != project || !access_queue::model::is_valid_opaque_id(id)
            || space.resource_id != id || space.tenant_id != project || space.community_id != cid
            || space.navigation_only || space.kind.is_navigation_only()
            || state.ux_home.communities.get(cid)?.primary_resource_id.as_deref()? == id
            || state.onboarding.communities.get(cid)?.primary_resource_id.as_deref() == Some(id)
            || state.access_queue.active_pending_for_subject(project, id, subject).is_some()
            || state.spaces.grants.values().any(|g| g.tenant_id == project && g.resource_id == id
                && g.subject_id == subject && g.state == SpaceGrantState::Granted)
        {
            return None;
        }
        // Only the ordinary Telegram queue resolves its target from entry metadata.
        Some(match space.kind {
            SpaceKind::AppSection => space.acl_scope == "APP_ACL",
            SpaceKind::PrivateChat | SpaceKind::Channel => {
                let meta = state.entry.resource_meta.get(id)?;
                meta.tenant_id == project && meta.resource_id == id
                    && meta.community_id.as_deref() == Some(cid)
            }
            SpaceKind::ForumTopic => false,
        })
    };
    for key in ["spaces", "items"] {
        if let Some(rows) = result.get_mut(key).and_then(Value::as_array_mut) {
            for item in rows {
                if eligible(item) != Some(true) {
                    item["eligible_for_request"] = json!(false);
                }
            }
        }
    }
}

fn filter_and_sort_resources<'a>(
    spaces: &'a SpacesState,
    tenant_id: &str,
    community_id: &str,
    scope_resource_id: Option<&str>,
    kind_filter: Option<SpaceKind>,
    tag_filter: Option<&str>,
    query_filter: Option<&str>,
    starter_ids: &BTreeSet<&str>,
) -> Vec<&'a SpaceResourceRecord> {
    let mut rows: Vec<&SpaceResourceRecord> = spaces
        .resources
        .values()
        .filter(|r| r.tenant_id == tenant_id && r.community_id == community_id)
        .filter(|r| match scope_resource_id {
            Some(rid) => r.resource_id == rid,
            None => true,
        })
        .filter(|r| match kind_filter {
            Some(k) => r.kind == k,
            None => true,
        })
        .filter(|r| match tag_filter {
            Some(t) => r
                .interest_tags
                .iter()
                .any(|rt| rt.to_ascii_lowercase() == t),
            None => true,
        })
        .filter(|r| match query_filter {
            Some(q) => {
                r.name.to_ascii_lowercase().contains(q)
                    || r.description.to_ascii_lowercase().contains(q)
                    || r.resource_id.to_ascii_lowercase().contains(q)
                    || r.interest_tags
                        .iter()
                        .any(|rt| rt.to_ascii_lowercase().contains(q))
            }
            None => true,
        })
        .collect();

    rows.sort_by(|a, b| {
        let a_nav = a.navigation_only || a.kind.is_navigation_only();
        let b_nav = b.navigation_only || b.kind.is_navigation_only();
        let a_starter = !a_nav && starter_ids.contains(a.resource_id.as_str());
        let b_starter = !b_nav && starter_ids.contains(b.resource_id.as_str());
        a_nav
            .cmp(&b_nav)
            .then_with(|| b_starter.cmp(&a_starter))
            .then_with(|| a.resource_id.cmp(&b.resource_id))
    });
    rows
}

fn policy_to_json(pol: &InitialSpacePolicyRecord) -> Value {
    json!({
        "policy_id": pol.policy_id,
        "tenant_id": pol.tenant_id,
        "community_id": pol.community_id,
        "policy_revision": pol.policy_revision,
        "version": pol.version,
        "state": pol.state.as_str(),
        "initial_space_ids": pol.initial_space_ids,
        "published_by": pol.published_by,
        "created_at": format_utc_rfc3339(pol.created_at_secs),
        "updated_at": format_utc_rfc3339(pol.updated_at_secs),
        "superseded_at": pol.superseded_at_secs.map(format_utc_rfc3339),
    })
}

/// Handles `CR-03.spaces.list.v1` (`SpaceList`).
pub fn handle_spaces_list(
    authority: &AuthorityState,
    entry: &EntryControlState,
    access_queue: &AccessQueueState,
    spaces: &SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    ensure_not_bootstrap(ctx)?;

    let req: SpacesListRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| SpacesError::invalid_request("INVALID_SPACES_LIST_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(SpacesError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    let _sec_refs = &req.security_references;
    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;

    authz::require_space_capability(
        authority,
        spaces,
        &tenant_id,
        ctx.subject_id,
        SpaceCapability::SpaceList,
        ctx.now_secs,
    )?;

    let community_id = match req.input.community_id.as_deref() {
        Some(cid) => {
            if !is_valid_opaque_id(cid) {
                return Err(SpacesError::invalid_request_field(
                    "INVALID_COMMUNITY_ID",
                    "input.community_id",
                    "FORMAT",
                ));
            }
            cid.to_owned()
        }
        None => default_community_for_tenant(&tenant_id, spaces),
    };

    let tag_raw = req
        .input
        .interest_tag
        .as_deref()
        .or(req.input.tag.as_deref());
    let tag_filter = sanitize_optional_filter(tag_raw, "input.interest_tag", MAX_INTEREST_TAG_LEN)?;
    let query_filter =
        sanitize_optional_filter(req.input.query.as_deref(), "input.query", MAX_QUERY_LEN)?;

    let limit = req
        .input
        .page
        .as_ref()
        .and_then(|p| p.limit)
        .or(req.input.limit)
        .unwrap_or(DEFAULT_PAGE_LIMIT);
    if limit == 0 || limit > MAX_PAGE_LIMIT {
        return Err(SpacesError::invalid_request_field(
            "INVALID_PAGE_LIMIT",
            "input.page.limit",
            "RANGE",
        ));
    }
    let cursor_raw = req
        .input
        .page
        .as_ref()
        .and_then(|p| p.cursor.as_deref())
        .or(req.input.cursor.as_deref());
    let offset = parse_cursor_offset(cursor_raw)?;

    let starter_ids = active_starter_ids_for_community(spaces, &tenant_id, &community_id);
    let interest_key = SpacesState::subject_community_key(&tenant_id, &community_id, ctx.subject_id);
    let selected_interests: BTreeSet<String> = spaces
        .interests
        .get(&interest_key)
        .map(|rec| {
            rec.interest_tags
                .iter()
                .map(|t| t.to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();
    let has_blocking_sanction = has_blocking_entry_sanction(entry, &tenant_id, ctx.subject_id);

    let filtered = filter_and_sort_resources(
        spaces,
        &tenant_id,
        &community_id,
        scope_resource_id.as_deref(),
        req.input.kind,
        tag_filter.as_deref(),
        query_filter.as_deref(),
        &starter_ids,
    );
    let total = filtered.len();
    let page_slice: Vec<Value> = filtered
        .into_iter()
        .skip(offset)
        .take(limit)
        .map(|res| {
            build_catalog_item(
                res,
                entry,
                access_queue,
                spaces,
                &tenant_id,
                ctx.subject_id,
                &starter_ids,
                &selected_interests,
                has_blocking_sanction,
            )
        })
        .collect();

    let next_cursor = if offset.saturating_add(page_slice.len()) < total {
        Some(format!("off:{}", offset.saturating_add(page_slice.len())))
    } else {
        None
    };

    let result = json!({
        "items": page_slice,
        "spaces": page_slice,
        "next_cursor": next_cursor,
        "total": total,
    });

    Ok(SpaceOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-03.spaces.interest.v1` (`SpaceList`, saves member interest tags).
pub fn handle_spaces_interest(
    authority: &AuthorityState,
    spaces: &mut SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    ensure_not_bootstrap(ctx)?;

    let req: SpacesInterestRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| SpacesError::invalid_request("INVALID_SPACES_INTEREST_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(SpacesError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    let _sec_refs = &req.security_references;
    let (tenant_id, _scope_resource_id) = req.scope.require_tenant_scope()?;

    authz::require_space_capability(
        authority,
        spaces,
        &tenant_id,
        ctx.subject_id,
        SpaceCapability::SpaceList,
        ctx.now_secs,
    )?;

    let community_id = match req.input.community_id.as_deref() {
        Some(cid) => {
            if !is_valid_opaque_id(cid) {
                return Err(SpacesError::invalid_request_field(
                    "INVALID_COMMUNITY_ID",
                    "input.community_id",
                    "FORMAT",
                ));
            }
            cid.to_owned()
        }
        None => default_community_for_tenant(&tenant_id, spaces),
    };

    let normalized_tags = sanitize_interest_tags(&req.input.interest_tags)?;

    let effective_idem = req
        .idempotency_key
        .as_deref()
        .or(ctx.idempotency_key);
    if let Some(idem) = effective_idem {
        if !is_valid_opaque_id(idem) {
            return Err(SpacesError::invalid_request_field(
                "INVALID_IDEMPOTENCY_KEY",
                "idempotency_key",
                "FORMAT",
            ));
        }
    }

    let effective_expected_version = req.expected_version.or(ctx.expected_version);
    let payload_sha = sha256_payload_hex(
        CMD_SPACES_INTEREST,
        &json!({
            "tenant_id": tenant_id,
            "community_id": community_id,
            "interest_tags": normalized_tags,
            "expected_version": effective_expected_version,
        }),
    );

    if let Some(idem) = effective_idem {
        if let Some(prev) = check_idempotency(
            spaces,
            CMD_SPACES_INTEREST,
            ctx.subject_id,
            idem,
            &payload_sha,
        )? {
            return Ok(SpaceOutcome::read_only(wrap_ok(
                &req.request_id,
                prev,
                ctx.correlation_id,
            )));
        }
    }

    let interest_key = SpacesState::subject_community_key(&tenant_id, &community_id, ctx.subject_id);
    let current_version = spaces
        .interests
        .get(&interest_key)
        .map(|r| r.version)
        .unwrap_or(0);

    if let Some(ev) = effective_expected_version {
        if current_version == 0 {
            if ev > 1 {
                return Err(SpacesError::version_conflict(
                    "INTEREST_VERSION_CONFLICT",
                ));
            }
        } else if ev != current_version {
            return Err(SpacesError::version_conflict(
                "INTEREST_VERSION_CONFLICT",
            ));
        }
    }

    let new_version = current_version.saturating_add(1);
    let record = MemberInterestRecord {
        tenant_id: tenant_id.clone(),
        community_id: community_id.clone(),
        subject_id: ctx.subject_id.to_owned(),
        interest_tags: normalized_tags.clone(),
        version: new_version,
        updated_at_secs: ctx.now_secs,
    };
    spaces.interests.insert(interest_key.clone(), record);

    let tag_set: BTreeSet<String> = normalized_tags.iter().cloned().collect();
    let mut recommended_space_ids: Vec<String> = Vec::new();
    let mut recommended_topics: Vec<Value> = Vec::new();

    for res in spaces
        .resources
        .values()
        .filter(|r| r.tenant_id == tenant_id && r.community_id == community_id)
    {
        let matched: Vec<String> = res
            .interest_tags
            .iter()
            .filter(|t| tag_set.contains(&t.to_ascii_lowercase()))
            .cloned()
            .collect();
        if matched.is_empty() {
            continue;
        }
        if res.navigation_only || res.kind.is_navigation_only() {
            recommended_topics.push(json!({
                "resource_id": res.resource_id,
                "name": res.name,
                "parent_resource_id": res.parent_resource_id,
                "topic_thread_id": res.topic_thread_id,
                "topic_link": topic_navigation_link(res),
                "navigation_only": true,
                "matched_interests": matched,
            }));
        } else {
            recommended_space_ids.push(res.resource_id.clone());
        }
    }

    let commit_receipt_id = record_commit_receipt(
        spaces,
        CMD_SPACES_INTEREST,
        ctx,
        &tenant_id,
        &interest_key,
        new_version,
    );
    push_audit_event(
        spaces,
        ctx,
        AUDIT_OP_SPACES_INTEREST,
        &tenant_id,
        &interest_key,
        "SAVED",
    );

    let result = json!({
        "tenant_id": tenant_id,
        "community_id": community_id,
        "subject_id": ctx.subject_id,
        "interest_tags": normalized_tags,
        "version": new_version,
        "recommended_space_ids": recommended_space_ids,
        "recommended_topics": recommended_topics,
        "commit_receipt_id": commit_receipt_id,
        "updated_at": format_utc_rfc3339(ctx.now_secs),
    });

    if let Some(idem) = effective_idem {
        store_idempotency(
            spaces,
            CMD_SPACES_INTEREST,
            ctx.subject_id,
            idem,
            payload_sha,
            result.clone(),
            ctx.now_secs,
        );
    }

    Ok(SpaceOutcome::mutated(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

/// Handles `CR-03.spaces.projection.v1` (`SpaceList`, full read-only workspace snapshot).
#[allow(clippy::too_many_arguments)]
pub fn handle_spaces_projection(
    authority: &AuthorityState,
    onboarding: &OnboardingState,
    entry: &EntryControlState,
    access_queue: &AccessQueueState,
    spaces: &SpacesState,
    ctx: &SpaceContext<'_>,
    req_val: &Value,
) -> Result<SpaceOutcome, SpacesError> {
    ensure_not_bootstrap(ctx)?;

    let req: SpacesProjectionRequest = serde_json::from_value(req_val.clone())
        .map_err(|_| SpacesError::invalid_request("INVALID_SPACES_PROJECTION_REQUEST"))?;

    if !is_valid_opaque_id(&req.request_id) {
        return Err(SpacesError::invalid_request_field(
            "INVALID_REQUEST_ID",
            "request_id",
            "FORMAT",
        ));
    }
    let _sec_refs = &req.security_references;
    let (tenant_id, scope_resource_id) = req.scope.require_tenant_scope()?;

    authz::require_space_capability(
        authority,
        spaces,
        &tenant_id,
        ctx.subject_id,
        SpaceCapability::SpaceList,
        ctx.now_secs,
    )?;

    let community_id = match req.input.community_id.as_deref() {
        Some(cid) => {
            if !is_valid_opaque_id(cid) {
                return Err(SpacesError::invalid_request_field(
                    "INVALID_COMMUNITY_ID",
                    "input.community_id",
                    "FORMAT",
                ));
            }
            cid.to_owned()
        }
        None => default_community_for_tenant(&tenant_id, spaces),
    };

    if let Some(ref rid) = req.input.resource_id {
        if !is_valid_opaque_id(rid) {
            return Err(SpacesError::invalid_request_field(
                "INVALID_RESOURCE_ID",
                "input.resource_id",
                "FORMAT",
            ));
        }
    }
    if let Some(ref sid) = req.input.subject_id {
        if !is_valid_opaque_id(sid) {
            return Err(SpacesError::invalid_request_field(
                "INVALID_SUBJECT_ID",
                "input.subject_id",
                "FORMAT",
            ));
        }
    }

    let target_subject_id = req.input.subject_id.as_deref().unwrap_or(ctx.subject_id);
    if target_subject_id != ctx.subject_id {
        let can_inspect_other = authz::has_space_capability(
            authority,
            spaces,
            &tenant_id,
            ctx.subject_id,
            SpaceCapability::GrantRead,
            ctx.now_secs,
        ) || authz::has_space_capability(
            authority,
            spaces,
            &tenant_id,
            ctx.subject_id,
            SpaceCapability::AccessManage,
            ctx.now_secs,
        );
        if !can_inspect_other {
            return Err(SpacesError::forbidden("CROSS_SUBJECT_PROJECTION_FORBIDDEN"));
        }
    }

    let tag_filter = sanitize_optional_filter(
        req.input.interest_tag.as_deref(),
        "input.interest_tag",
        MAX_INTEREST_TAG_LEN,
    )?;
    let query_filter =
        sanitize_optional_filter(req.input.query.as_deref(), "input.query", MAX_QUERY_LEN)?;

    let resource_filter = req
        .input
        .resource_id
        .as_deref()
        .or(scope_resource_id.as_deref());

    let starter_policy = spaces
        .current_policy(&community_id)
        .filter(|p| p.tenant_id == tenant_id)
        .map(policy_to_json);

    let mut community_policies: Vec<&InitialSpacePolicyRecord> = spaces
        .policies
        .values()
        .filter(|p| p.tenant_id == tenant_id && p.community_id == community_id)
        .collect();
    community_policies.sort_by(|a, b| {
        b.policy_revision
            .cmp(&a.policy_revision)
            .then_with(|| a.policy_id.cmp(&b.policy_id))
    });
    let policies_json: Vec<Value> = community_policies.into_iter().map(|policy| {
        let mut row = policy_to_json(policy);
        if !spaces.current_policy(&community_id).is_some_and(|p| p.policy_id == policy.policy_id) {
            row["state"] = json!("SUPERSEDED");
        }
        row
    }).collect();

    let starter_ids = active_starter_ids_for_community(spaces, &tenant_id, &community_id);

    let interest_key =
        SpacesState::subject_community_key(&tenant_id, &community_id, target_subject_id);
    let interest_record = spaces.interests.get(&interest_key);
    let selected_interests_vec: Vec<String> = interest_record
        .map(|r| r.interest_tags.clone())
        .unwrap_or_default();
    let selected_interests_set: BTreeSet<String> = selected_interests_vec
        .iter()
        .map(|t| t.to_ascii_lowercase())
        .collect();
    let member_interests_json = json!({
        "interest_tags": selected_interests_vec,
        "version": interest_record.map(|r| r.version).unwrap_or(0),
        "updated_at": interest_record.map(|r| format_utc_rfc3339(r.updated_at_secs)),
    });

    let mut available_tags_set: BTreeSet<String> = BTreeSet::new();
    for res in spaces
        .resources
        .values()
        .filter(|r| r.tenant_id == tenant_id && r.community_id == community_id)
    {
        for tag in &res.interest_tags {
            available_tags_set.insert(tag.to_ascii_lowercase());
        }
    }
    let available_interest_tags: Vec<String> = available_tags_set.into_iter().collect();

    let has_blocking_sanction = has_blocking_entry_sanction(entry, &tenant_id, target_subject_id);

    let catalog_rows: Vec<Value> = filter_and_sort_resources(
        spaces,
        &tenant_id,
        &community_id,
        resource_filter,
        req.input.kind,
        tag_filter.as_deref(),
        query_filter.as_deref(),
        &starter_ids,
    )
    .into_iter()
    .map(|res| {
        build_catalog_item(
            res,
            entry,
            access_queue,
            spaces,
            &tenant_id,
            target_subject_id,
            &starter_ids,
            &selected_interests_set,
            has_blocking_sanction,
        )
    })
    .collect();

    let mut subject_grants: Vec<_> = spaces
        .grants
        .values()
        .filter(|g| g.tenant_id == tenant_id && g.community_id == community_id && g.subject_id == target_subject_id)
        .collect();
    subject_grants.sort_by(|a, b| {
        b.updated_at_secs
            .cmp(&a.updated_at_secs)
            .then_with(|| a.grant_id.cmp(&b.grant_id))
    });
    let grants_json: Vec<Value> = subject_grants
        .into_iter()
        .map(|g| {
            let res_meta = spaces.resources.get(&g.resource_id);
            let op_state = g
                .last_operation_id
                .as_deref()
                .and_then(|oid| entry.operations.get(oid))
                .map(|op| op.state.as_str());
            let obs_state = admission_bridge::observe_resource_presence(
                entry,
                &g.tenant_id,
                &g.resource_id,
                &g.subject_id,
            );
            json!({
                "grant_id": g.grant_id,
                "version": g.version,
                "tenant_id": g.tenant_id,
                "community_id": g.community_id,
                "resource_id": g.resource_id,
                "resource_name": res_meta.map(|r| r.name.as_str()).unwrap_or(g.resource_id.as_str()),
                "resource_kind": res_meta.map(|r| r.kind.as_str()).unwrap_or("PRIVATE_CHAT"),
                "subject_id": g.subject_id,
                "state": g.state.as_str(),
                "reason": g.reason,
                "source_policy_id": g.source_policy_id,
                "source_policy_revision": g.source_policy_revision,
                "source_request_id": g.source_request_id,
                "last_operation_id": g.last_operation_id,
                "operation_state": op_state,
                "observation_state": obs_state,
                "observed_at": g.observed_at_secs.map(format_utc_rfc3339),
                "granted_by": g.granted_by,
                "created_at": format_utc_rfc3339(g.created_at_secs),
                "updated_at": format_utc_rfc3339(g.updated_at_secs),
            })
        })
        .collect();

    let mut pending_requests: Vec<Value> = access_queue
        .requests
        .values()
        .filter(|r| {
            r.tenant_id == tenant_id
                && r.community_id == community_id
                && r.subject_id == target_subject_id
                && r.state == AccessRequestState::Pending
                && catalog_rows.iter().any(|space| space["resource_id"] == r.resource_id.as_str())
        })
        .map(|r| {
            json!({
                "request_id": r.id,
                "resource_id": r.resource_id,
                "kind": r.kind.as_str(),
                "state": r.state.as_str(),
                "version": r.version,
            })
        })
        .collect();
    pending_requests.sort_by(|a, b| a["request_id"].as_str().cmp(&b["request_id"].as_str()));

    let pinned_starter_json = spaces
        .pinned_admissions
        .get(&interest_key)
        .map(|pin| {
            json!({
                "tenant_id": pin.tenant_id,
                "community_id": pin.community_id,
                "subject_id": pin.subject_id,
                "access_request_id": pin.access_request_id,
                "policy_id": pin.policy_id,
                "policy_revision": pin.policy_revision,
                "granted_resource_ids": pin.granted_resource_ids,
                "grant_ids": pin.grant_ids,
                "pinned_at": format_utc_rfc3339(pin.pinned_at_secs),
            })
        })
        .unwrap_or(Value::Null);

    let onboarding_summary = onboarding
        .latest_submission_for_subject(&community_id, target_subject_id)
        .map(|sub| {
            json!({
                "submission_id": sub.submission_id,
                "state": sub.state.as_str(),
            })
        })
        .unwrap_or(Value::Null);

    let mut permitted_actions =
        authz::permitted_actions_for_subject(authority, spaces, &tenant_id, ctx.subject_id, ctx.now_secs);
    if target_subject_id == ctx.subject_id
        && crate::core_ops::access_queue::authz::has_access_capability(
            authority, access_queue, &tenant_id, ctx.subject_id,
            crate::core_ops::access_queue::model::AccessCapability::AccessSelf, ctx.now_secs,
        )
    {
        permitted_actions.push("access.self");
    }

    // Only the unfiltered community workspace may carry management data.
    // Keep the participant projection separate from the actor's own grants.
    use crate::core_ops::access_queue::{
        authz as queue_authz, model::{AccessCapability, AccessRequestKind},
    };
    let workspace = req.input.subject_id.is_none() && resource_filter.is_none()
        && req.input.kind.is_none() && tag_filter.is_none() && query_filter.is_none();
    let eligible = |id: &str| spaces.resources.get(id).is_some_and(|r| {
        r.resource_id == id && r.tenant_id == tenant_id && r.community_id == community_id
            && !r.navigation_only && !r.kind.is_navigation_only()
    });
    let assignments = (workspace && permitted_actions.contains(&authz::ACTION_GRANT_READ)).then(|| {
        spaces.grants.iter().filter(|(id, g)| {
            **id == g.grant_id && g.tenant_id == tenant_id && g.community_id == community_id
                && g.state == super::model::SpaceGrantState::Granted && eligible(&g.resource_id)
        }).map(|(_, g)| json!({
            "grant_id": g.grant_id, "version": g.version,
            "resource_id": g.resource_id, "subject_id": g.subject_id,
            "observation_state": admission_bridge::observe_resource_presence(
                entry, &tenant_id, &g.resource_id, &g.subject_id),
        })).collect::<Vec<_>>()
    });
    let reviews = (workspace && [AccessCapability::AccessRead, AccessCapability::RequestDecide]
        .into_iter().all(|cap| queue_authz::has_access_capability(
            authority, access_queue, &tenant_id, ctx.subject_id, cap, ctx.now_secs,
        ))).then(|| {
        access_queue.requests.iter().filter(|(id, r)| {
            **id == r.id && r.tenant_id == tenant_id && r.community_id == community_id
                && r.kind == AccessRequestKind::Additional && r.state == AccessRequestState::Pending
                && eligible(&r.resource_id)
                && queue_authz::allowed_actions_for_request(authority, access_queue, r, ctx.subject_id,
                    ctx.now_secs).contains(&queue_authz::CMD_REQUEST_DECIDE)
        }).map(|(_, r)| json!({
            "request_id": r.id, "version": r.version,
            "resource_id": r.resource_id, "subject_id": r.subject_id,
        })).collect::<Vec<_>>()
    });

    let result = json!({
        "tenant_id": tenant_id,
        "community_id": community_id,
        "target_subject_id": target_subject_id,
        "community_version": onboarding.communities.get(&community_id)
            .filter(|c| c.tenant_id == tenant_id && c.community_id == community_id)
            .map(|c| c.version),
        "starter_policy": starter_policy,
        "active_assignments": assignments,
        "additional_reviews": reviews,
        "policies": policies_json,
        "selected_interests": selected_interests_vec,
        "member_interests": member_interests_json,
        "available_interest_tags": available_interest_tags,
        "spaces": catalog_rows,
        "grants": grants_json,
        "pending_access_requests": pending_requests,
        "pinned_starter": pinned_starter_json,
        "pinned_admission": pinned_starter_json,
        "has_blocking_sanction": has_blocking_sanction,
        "onboarding_submission": onboarding_summary,
        "permitted_actions": permitted_actions,
        "metadata": {
            "TELEGRAM_LIVE_GUI_NOT_RUN": true,
        },
    });

    Ok(SpaceOutcome::read_only(wrap_ok(
        &req.request_id,
        result,
        ctx.correlation_id,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::{
        entry::model::{ModerationRestrictionRecord, RestrictionDimensions, RESOURCE_ALPHA_PRIMARY},
        spaces::model::{
            DEV31_SEED_TS_SECS, RESOURCE_ALPHA_APP, RESOURCE_ALPHA_NEWS, RESOURCE_ALPHA_TOPIC,
            RESOURCE_ALPHA_VIP, RESOURCE_BETA_APP, SUBJECT_LEGACY_ENTRANT, seed_dev31_fixtures,
        },
    };

    fn seeded() -> (
        AuthorityState,
        OnboardingState,
        EntryControlState,
        AccessQueueState,
        SpacesState,
    ) {
        let authority = AuthorityState::default();
        let onboarding = OnboardingState::default();
        let entry = EntryControlState::default();
        let access_queue = AccessQueueState::default();
        let mut spaces = SpacesState::default();
        seed_dev31_fixtures(&mut spaces, DEV31_SEED_TS_SECS);
        (authority, onboarding, entry, access_queue, spaces)
    }

    fn make_ctx(subject_id: &'static str, now_secs: i64) -> SpaceContext<'static> {
        SpaceContext {
            subject_id,
            session_id: "sess-spaces-cat-1",
            session_purpose: "STANDARD",
            session_expires_at_secs: now_secs + 3600,
            audience_bot_id: "bot-dev25-alpha",
            locale: "ru",
            correlation_id: "corr-spaces-cat",
            now_secs,
            idempotency_key: None,
            expected_version: None,
            security_references: None,
        }
    }

    #[test]
    fn list_filters_catalog_enforces_forum_topic_nav_only_and_tenant_isolation() {
        let (auth, _onb, entry, queue, spaces) = seeded();
        let now = DEV31_SEED_TS_SECS + 60;
        let member_ctx = make_ctx("subj-dev25-member", now);

        // Full list in proj-alpha: strictly zero proj-beta resources, ForumTopic nav-only!
        let out = handle_spaces_list(
            &auth,
            &entry,
            &queue,
            &spaces,
            &member_ctx,
            &json!({
                "request_id": "req-list-1",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "page": { "limit": 50 } },
            }),
        )
        .expect("member with space.list can list catalog");
        assert!(!out.mutated);
        let items = out.envelope["result"]["items"]
            .as_array()
            .expect("items array");
        assert_eq!(items.len(), 6);
        assert!(items.iter().all(|i| i["tenant_id"] == "proj-alpha"));
        assert!(!items.iter().any(|i| i["resource_id"] == RESOURCE_BETA_APP));

        let topic = items
            .iter()
            .find(|i| i["resource_id"] == RESOURCE_ALPHA_TOPIC)
            .expect("topic present");
        assert_eq!(topic["kind"], "FORUM_TOPIC");
        assert_eq!(topic["navigation_only"], true);
        assert_eq!(topic["grant_state"], "NONE");
        assert_eq!(topic["eligible_for_request"], false);
        assert_eq!(topic["starter_included"], false);
        assert_eq!(topic["parent_resource_id"], RESOURCE_ALPHA_PRIMARY);
        assert_eq!(topic["topic_thread_id"], 101);

        // Member has seeded GRANTED on res-alpha-vip -> eligible_for_request == false, external_state == UNKNOWN
        let vip = items
            .iter()
            .find(|i| i["resource_id"] == RESOURCE_ALPHA_VIP)
            .expect("vip present");
        assert_eq!(vip["grant_state"], "GRANTED");
        assert_eq!(vip["external_state"], "UNKNOWN");
        assert_eq!(vip["eligible_for_request"], false);

        // Filter by kind=CHANNEL & query="announcements"
        let filtered = handle_spaces_list(
            &auth,
            &entry,
            &queue,
            &spaces,
            &member_ctx,
            &json!({
                "request_id": "req-list-2",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "kind": "CHANNEL", "query": "Announcements" },
            }),
        )
        .expect("filtered list succeeds");
        let f_items = filtered.envelope["result"]["items"].as_array().unwrap();
        assert_eq!(f_items.len(), 1);
        assert_eq!(f_items[0]["resource_id"], RESOURCE_ALPHA_NEWS);
        assert_eq!(f_items[0]["starter_included"], true);

        // Foreign owner rejected 404 NOT_FOUND on proj-alpha
        let foreign_ctx = make_ctx("subj-dev25-foreign", now);
        let err = handle_spaces_list(
            &auth,
            &entry,
            &queue,
            &spaces,
            &foreign_ctx,
            &json!({
                "request_id": "req-list-foreign",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "page": { "limit": 20 } },
            }),
        )
        .expect_err("foreign tenant must be isolated with 404");
        assert_eq!(err.status, 404);
    }

    #[test]
    fn interest_save_normalizes_matches_replays_idempotently_and_enforces_cas() {
        let (auth, _onb, entry, queue, mut spaces) = seeded();
        let now = DEV31_SEED_TS_SECS + 120;
        let member_ctx = make_ctx("subj-dev25-member", now);

        let save_req = json!({
            "request_id": "req-int-1",
            "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
            "input": {
                "community_id": "comm-alpha",
                "interest_tags": ["  Guides ", "DISCUSSION", "guides"],
            },
            "idempotency_key": "idem-int-1",
            "expected_version": 0,
        });
        let saved = handle_spaces_interest(&auth, &mut spaces, &member_ctx, &save_req)
            .expect("saving normalized interests succeeds");
        assert!(saved.mutated);
        let res = &saved.envelope["result"];
        assert_eq!(res["version"], 1);
        assert_eq!(res["interest_tags"], json!(["guides", "discussion"]));
        assert_eq!(res["recommended_space_ids"], json!([RESOURCE_ALPHA_APP]));
        let rec_topics = res["recommended_topics"].as_array().unwrap();
        assert_eq!(rec_topics.len(), 1);
        assert_eq!(rec_topics[0]["resource_id"], RESOURCE_ALPHA_TOPIC);
        assert_eq!(rec_topics[0]["navigation_only"], true);

        // Idempotent replay returns exact original receipt read-only
        let replay = handle_spaces_interest(&auth, &mut spaces, &member_ctx, &save_req)
            .expect("idempotent replay succeeds");
        assert!(!replay.mutated);
        assert_eq!(replay.envelope["result"], *res);

        // Stale CAS expected_version=9 -> 409 VERSION_CONFLICT
        let stale = handle_spaces_interest(
            &auth,
            &mut spaces,
            &member_ctx,
            &json!({
                "request_id": "req-int-stale",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "interest_tags": ["vip"] },
                "idempotency_key": "idem-int-stale",
                "expected_version": 9,
            }),
        )
        .expect_err("stale version must conflict");
        assert_eq!(stale.status, 409);
        assert_eq!(stale.code, "VERSION_CONFLICT");

        // Catalog list now marks res-alpha-app & res-alpha-topic as recommended!
        let list = handle_spaces_list(
            &auth,
            &entry,
            &queue,
            &spaces,
            &member_ctx,
            &json!({
                "request_id": "req-list-rec",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "interest_tag": "guides" },
            }),
        )
        .expect("tag filtered list succeeds");
        let items = list.envelope["result"]["items"].as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["resource_id"], RESOURCE_ALPHA_APP);
        assert_eq!(items[0]["recommended"], true);
        assert_eq!(items[0]["matched_interests"], json!(["guides"]));
    }

    #[test]
    fn projection_enforces_cross_subject_authz_blocking_sanctions_and_pinned_starter() {
        let (auth, onb, mut entry, queue, spaces) = seeded();
        let now = DEV31_SEED_TS_SECS + 180;

        // Member cannot inspect another subject's projection -> 403 FORBIDDEN
        let member_ctx = make_ctx("subj-dev25-member", now);
        let cross_err = handle_spaces_projection(
            &auth,
            &onb,
            &entry,
            &queue,
            &spaces,
            &member_ctx,
            &json!({
                "request_id": "req-proj-forb",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "subject_id": SUBJECT_LEGACY_ENTRANT },
            }),
        )
        .expect_err("member without grant.read cannot inspect another subject");
        assert_eq!(cross_err.status, 403);

        // Moderator (has grant.read) CAN inspect legacy entrant -> sees pinned_starter rev 1!
        let mod_ctx = make_ctx("subj-dev25-mod", now);
        let mod_proj = handle_spaces_projection(
            &auth,
            &onb,
            &entry,
            &queue,
            &spaces,
            &mod_ctx,
            &json!({
                "request_id": "req-proj-mod",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": { "subject_id": SUBJECT_LEGACY_ENTRANT },
            }),
        )
        .expect("mod with grant.read can inspect legacy entrant");
        let res = &mod_proj.envelope["result"];
        assert_eq!(res["target_subject_id"], SUBJECT_LEGACY_ENTRANT);
        assert_eq!(res["pinned_starter"]["policy_revision"], 1);
        assert_eq!(res["grants"].as_array().unwrap().len(), 1);
        assert_eq!(res["has_blocking_sanction"], false);

        assert!(res["active_assignments"].is_null());
        let workspace = |ctx: &SpaceContext<'_>| handle_spaces_projection(
            &auth, &onb, &entry, &queue, &spaces, ctx,
            &json!({"request_id":"directory","scope":{"kind":"TENANT","tenant_id":"proj-alpha"},
                "input":{"community_id":"comm-alpha"}}),
        ).unwrap().envelope;
        assert!(workspace(&member_ctx)["result"]["active_assignments"].is_null());
        let directory = workspace(&mod_ctx);
        assert!(directory["result"]["additional_reviews"].is_null());
        let rows = directory["result"]["active_assignments"].as_array().unwrap();
        assert!(rows.iter().any(|r| r["subject_id"] == SUBJECT_LEGACY_ENTRANT));
        assert!(rows.iter().all(|r| r.get("reason").is_none()));

        // Active MANUAL sanction blocks eligibility across all spaces
        entry.restrictions.insert(
            "restr-manual-1".to_owned(),
            ModerationRestrictionRecord {
                id: "restr-manual-1".to_owned(),
                version: 1,
                created_at_secs: now,
                updated_at_secs: now,
                tenant_id: "proj-alpha".to_owned(),
                subject_id: "subj-dev25-member".to_owned(),
                resource_id: RESOURCE_ALPHA_PRIMARY.to_owned(),
                rule_version_id: None,
                cause: RestrictionCause::Manual,
                reason_class: "MANUAL".to_owned(),
                reason: "Active sanction test".to_owned(),
                dimensions: RestrictionDimensions {
                    send_messages: false,
                    send_media: false,
                    join: false,
                },
                expires_at_secs: None,
                state: RestrictionState::InForce,
                apply_operation_id: "op-man-1".to_owned(),
                lift_operation_id: None,
            },
        );
        let sanctioned = handle_spaces_projection(
            &auth,
            &onb,
            &entry,
            &queue,
            &spaces,
            &member_ctx,
            &json!({
                "request_id": "req-proj-sanctioned",
                "scope": { "kind": "TENANT", "tenant_id": "proj-alpha" },
                "input": {},
            }),
        )
        .expect("member self projection succeeds");
        let s_res = &sanctioned.envelope["result"];
        assert_eq!(s_res["has_blocking_sanction"], true);
        let s_spaces = s_res["spaces"].as_array().unwrap();
        assert!(s_spaces.iter().all(|s| s["eligible_for_request"] == false));
    }
}
