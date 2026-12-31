//! FUNCTIONAL_TEST only. In browser_session.rs declare
//! #[cfg(feature="ft-provisioning")] #[path="platform_admin.rs"] mod platform_admin;
//! In is_dev25_contract accept only FT.platform.admin.v1 under the same cfg.
//! At the start of BrowserSessionService::dispatch_contract, after corr creation,
//! return self.platform_admin(body,meta,&corr).await.unwrap_or_else(|e|e.to_outcome(&corr))
//! for that ID. In http_server::handle_contract_dispatch require POST, manifest 2,
//! version 1 and browser_boundary_allowed(req, config, true) before dev25 dispatch.
//! Apply scripts/release/ft_platform_admin.sql once as migration owner before use.
//!
//! POST /v2/contracts/FT.platform.admin.v1 with session cookie, Origin and CSRF.
//! JSON {"request_id":"opaque","operation":"context"} returns result containing
//! subject_id, global_owner, rights and spaces (personal, platform if entitled,
//! active member/owner projects). Project resources still require native CR-03.
//! list => {owner_id,admins:[{subject_id,status,rights,version}]}, audit => newest
//! 100 events with optional exclusive before seq. Only the owner manages grants. Reviewers can record audit checks.
//! grant/change require target_id (existing subject), expected_version (0 for new)
//! and unique nonempty rights from registry.read/audit.read/audit.review/help.process. suspend/resume/revoke
//! use same target/version without rights. Regrant revoked with current version.
//! Success returns updated row. Replayed mutation or stale version => 409.
//! No project selector, actor, role, owner UID or authority accepted from client.
//!
//! S3 additions on the same POST, cookies and headers. Send request_id and
//! operation "projects" (registry.read), "resources" (registry.read) or
//! "timeline" (registry.read AND audit.read). For resources and timeline
//! project_id is mandatory, for projects optional exact filter. It selects
//! data only. Optional q (literal substring, <=128 chars), limit (1..100,
//! default 25), offset (default 0). Example request
//! {"request_id":"p1","operation":"projects","q":"north","limit":10}
//! result = {items,total,offset,limit,next_offset}, null next_offset ends.
//! Projects expose project_id,name,status (STAGED/ACTIVE),version,created_at,
//! activated_at and nullable owner_subject_id (optional exact projects filter).
//! Resources expose project_id,resource_id,name,resource_type,
//! state,version,created_at,updated_at. Timeline exposes project_id,event_id,
//! resource_id (nullable),command_id,state,created_at from management operations.
//! "operations" requires both timeline rights. List by optional q and offset
//! or select an exact operation_id + project_id pair. Fixed 25-row pages.
//! FT drafts share the projects page and overview counts. Their created_at and
//! activated_at are null because draft storage has no timestamps. Undated rows
//! sort last by ID. After attachment only the native project is listed.
//! Times are Unix seconds. Newest first, then ID ascending. Pages are live,
//! refresh from offset zero after concurrent changes. Search covers displayed
//! IDs, names, states and command/type. Unknown project returns an empty page.
//! S3: users (registry.read) accepts q/limit/offset, returns the same page
//! with subject_id, global_owner, admin_status and version (0 if never granted).
//! registered_at comes from internal_identity.created_at. identity_state is distinct
//! from admin_status. last_activity_at is the latest retained STANDARD session
//! activity for this application (Unix seconds or null), not a presence indicator.
//! Each user also has registered_at (Unix seconds) and owned_projects (count).
//! Use subject_id as target_id. No Telegram ID parameter. permissions returns
//! effective, assignable and owner_only rights. Only owners see assignable rights.
//! overview (registry.read) returns aggregate counts, no per-user activity.
//! Existing S1 installations install project_rows and replace dispatch and browse in the migration.
//!
//! Proposed offline first grant (not an endpoint): require a separately approved
//! verifier and a dedicated pinned owner signing key. Bind a one-use signed
//! mandate to deployment, existing verified subject and binding, exact rights,
//! expiry, nonce, operation and named authenticated operator. Require an existing
//! owner claim, current allowlist and an empty registry/history. Check revocation,
//! reject operator as target, consume nonce and audit both parties atomically.
//! Installation permits, owner UID and operator access alone never confer rights.
use super::*;

#[path = "platform_usernames.rs"]
pub(crate) mod usernames;

// Separate from staff grants. Keep a version after lifting to reject stale writes.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct UserRestrictions(std::collections::BTreeMap<String, Restriction>);

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Restriction {
    version: i64,
    reason: Option<String>,
    actor: String,
    updated_at: i64,
    request_id: String,
}

impl UserRestrictions {
    pub(crate) fn check_entry(&self, subject: &str) -> Result<(), BrowserSessionError> {
        if self.0.get(subject).is_some_and(|row| row.reason.is_some()) {
            return Err(BrowserSessionError::Forbidden("FT_USER_RESTRICTED"));
        }
        Ok(())
    }

    fn apply(&mut self, req: &Request, actor: &str, now: i64) -> Result<Value, BrowserSessionError> {
        use BrowserSessionError as E;
        let target = req.target_id.as_deref().filter(|id| *id != actor)
            .ok_or(E::Forbidden("PLATFORM_ADMIN_DENIED"))?;
        let current = self.0.get(target);
        let version = current.map_or(0, |row| row.version);
        if req.operation != "user_restriction" {
            if req.expected_version != Some(version)
                || current.is_some_and(|row| row.reason.is_some()) == req.reason.is_some()
                || self.0.values().any(|row| row.actor == actor && row.request_id == req.request_id)
            {
                return Err(E::VersionConflict("PLATFORM_ADMIN_CONFLICT"));
            }
            self.0.insert(target.to_owned(), Restriction {
                version: version + 1,
                reason: req.reason.as_deref().map(|v| v.trim().to_owned()),
                actor: actor.to_owned(), updated_at: now, request_id: req.request_id.clone(),
            });
        }
        let row = self.0.get(target);
        let reason = row.and_then(|v| v.reason.as_deref());
        Ok(json!({"subject_id":target, "restricted":reason.is_some(), "reason":reason,
            "version":row.map_or(0, |v| v.version)}))
    }
}

// Current sessions only need the denial bit. Do not expose the operator's reason.
pub(super) async fn check_restriction(
    uow: &mut IdentityUnitOfWork, subject: &str,
) -> Result<(), BrowserSessionError> {
    let id = subject.to_owned();
    let blocked: bool = uow.mfa_kernel().run(move |conn| Box::pin(async move {
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM dev11_mfa.state
            WHERE id='isolated-functional' AND
            payload->'platform_restrictions'->($1::text)->>'reason' IS NOT NULL)")
            .bind(id).fetch_one(conn).await
    })).await.map_err(|_| BrowserSessionError::Unavailable("PLATFORM_ADMIN_STORAGE"))?;
    if blocked { return Err(BrowserSessionError::Forbidden("FT_USER_RESTRICTED")); }
    Ok(())
}

// Read the current delegation policy again inside the write transaction.
// The dispatcher remains responsible for ownership, target, version and audit.
const DELEGATE_SQL: &str = r#"
WITH policy AS MATERIALIZED (
    SELECT ft_platform.dispatch($1,$2,'{"operation":"permissions"}'::jsonb) AS caps,
           $3::text::jsonb AS req
)
SELECT CASE WHEN caps='denied' THEN 'denied'
    WHEN (caps::jsonb->'effective' ? 'registry.manage')
      AND (caps::jsonb->'assignable' @> (req->'rights'))
      AND NOT (caps::jsonb->'owner_only' ?| ARRAY(SELECT jsonb_array_elements_text(req->'rights')))
    THEN ft_platform.dispatch($1,$2,req)
    ELSE 'denied' END FROM policy
"#;

const RESTRICTION_SQL: &str = r#"
WITH gate AS MATERIALIZED (
    SELECT ft_platform.dispatch($1,$2,'{"operation":"context"}'::jsonb) AS ctx
)
SELECT CASE WHEN ctx='denied' THEN 'denied'
    WHEN (ctx::jsonb->'global_owner') = 'true'::jsonb
      AND (ctx::jsonb->'rights' ? 'registry.manage')
      AND EXISTS (SELECT FROM dev10_identity.session s
          CROSS JOIN LATERAL ft_platform.verified_users(s.audience) u
          WHERE s.id=$1 AND u.subject_id=$3::text AND u.external_id<>$2)
    THEN ctx ELSE 'denied' END FROM gate
"#;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    input: Option<Value>,
    request_id: String,
    operation: String,
    target_id: Option<String>,
    reason: Option<String>,
    expected_version: Option<i64>,
    rights: Option<Vec<String>>,
    before: Option<i64>,
    event_seq: Option<i64>,
    metric: Option<String>,
    project_status: Option<String>,
    period_days: Option<u8>,
    user_window: Option<String>,
    audit_actor: Option<String>,
    audit_target: Option<String>,
    from_secs: Option<i64>,
    until_secs: Option<i64>,
    project_id: Option<String>,
    operation_id: Option<String>,
    team_offset: Option<u32>,
    links_offset: Option<u32>,
    plans_offset: Option<u32>,
    tickets_offset: Option<u32>,
    note_ticket: Option<String>,
    name_query: Option<String>,
    telegram_username: Option<String>,
    binding_id: Option<String>,
    bot_id: Option<String>,
    resource_type: Option<String>,
    resource_id: Option<String>,
    #[serde(default, deserialize_with = "deserialize_owner_filter")]
    owner_subject_id: Option<String>,
    q: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
}

// Absence is allowed, but explicit null must not disable the filter.
fn deserialize_owner_filter<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    <String as serde::Deserialize>::deserialize(d).map(Some)
}

impl Request {
    fn history(&self) -> bool {
        matches!(self.operation.as_str(), "settings_changes" | "rule_publications" | "failed_operations" | "ticket_history")
    }

    fn browse(&self) -> bool {
        matches!(self.operation.as_str(), "projects" | "resources" | "timeline" | "users")
    }

    fn validate(&self) -> Result<bool, BrowserSessionError> {
        let invalid = BrowserSessionError::InvalidRequest("INVALID_PLATFORM_ADMIN_REQUEST");
        let op = self.operation.as_str();
        if self.metric.as_deref().is_some_and(|key| op != "overview"
            || !matches!(key, "known_members" | "active_rules" | "problem_bindings")
            || self.period_days.is_some() || self.from_secs.is_some() || self.until_secs.is_some())
            || self.project_status.as_deref().is_some_and(|status| op != "projects"
                || !matches!(status, "ACTIVE" | "STAGED")) {
            return Err(invalid);
        }
        if self.owner_subject_id.as_deref().is_some_and(|id| op != "projects" || !is_valid_opaque_id(id)) {
            return Err(invalid);
        }
        let details = [self.links_offset, self.plans_offset, self.tickets_offset]
            .into_iter().flatten().count();
        let details = details + usize::from(self.note_ticket.is_some());
        if let Some(window) = &self.user_window {
            if op != "users" || !matches!(window.as_str(), "new" | "active")
                || (self.period_days.is_none() && self.from_secs.is_none()) || self.limit != Some(10) || details != 0
                || self.q.is_some() || self.name_query.is_some() || self.telegram_username.is_some()
            {
                return Err(invalid);
            }
        }
        if self.note_ticket.as_deref().is_some_and(|id| !is_valid_opaque_id(id))
            || self.telegram_username.as_deref().is_some_and(|v|
                op != "users" || self.q.is_some() || self.name_query.is_some() || details != 0
                || self.limit != Some(10) || !usernames::valid(v))
            || self.name_query.as_deref().is_some_and(|q| op != "users" || self.q.is_some()
                || details != 0 || q.trim().is_empty() || q.chars().count() > 128
                || q.chars().any(char::is_control) || self.limit != Some(10))
        {
            return Err(invalid);
        }
        if details > 1 {
            return Err(invalid);
        }
        if details == 1 && (op != "users" || self.limit != Some(1)
            || self.offset != Some(0) || !self.q.as_deref().is_some_and(|q|
                (1..=20).contains(&q.len()) && q.bytes().all(|b| b.is_ascii_digit())))
        {
            return Err(invalid);
        }
        if self.team_offset.is_some() && (op != "projects" || self.project_id.is_none()
            || self.limit != Some(1) || self.offset != Some(0) || self.q.is_some())
        {
            return Err(invalid);
        }
        if self.bot_id.as_deref().is_some_and(|id| op != "bots" || self.binding_id.is_some()
            || !(1..=20).contains(&id.len()) || !id.bytes().all(|c| c.is_ascii_digit()))
        {
            return Err(invalid);
        }
        if self.binding_id.as_deref().is_some_and(|id| op != "bots" || !is_valid_opaque_id(id))
            || (op == "bots" && (self.q.is_some() || self.project_id.is_some() || self.limit.is_some()
                || (self.binding_id.is_some() && self.offset.is_some())))
        {
            return Err(invalid);
        }
        if matches!(op, "support" | "platform_help") != self.input.is_some() {
            return Err(invalid);
        }
        if op == "op_workspace" {
            if !self.resource_id.as_deref().is_some_and(is_valid_opaque_id) {
                return Err(invalid);
            }
        } else if self.resource_id.as_deref().is_some_and(|id| op != "resource_registry"
            || !is_valid_opaque_id(id) || self.offset != Some(0)) {
            return Err(invalid);
        }
        if self.resource_type.as_deref().is_some_and(|kind|
            op != "resource_registry" || !matches!(kind, "GROUP" | "CHANNEL"))
        {
            return Err(invalid);
        }
        if self.operation_id.is_some() && op != "operations" {
            return Err(invalid);
        }
        if (op == "restrict_user") != self.reason.is_some()
            || self.reason.as_deref().is_some_and(|v| v.trim().is_empty()
                || v.chars().count() > 256 || v.chars().any(char::is_control))
        {
            return Err(invalid);
        }
        let mutation = match op {
            "user_restriction" => false,
            "restrict_user" | "unrestrict_user" => true,
            "registrations" | "project_creations" | "appointments" | "rights_changes" | "connections" => false,
            _ if self.history() => false,
            "support" | "platform_help" | "operations" | "op_workspace" => false,
            "projects" | "resources" | "timeline" | "users" => false,
            "context" | "list" | "audit" | "permissions" | "overview" | "bots" | "resource_registry" => false,
            "grant" | "change" | "suspend" | "resume" | "revoke" | "review" => true,
            _ => return Err(invalid),
        };
        if op == "operations" {
            if self.limit.is_some() || self.operation_id.is_some() != self.project_id.is_some()
                || self.operation_id.as_deref().is_some_and(|id|
                    !is_valid_opaque_id(id) || self.offset.is_some() || self.q.is_some())
                || self.project_id.as_deref().is_some_and(|id| !is_valid_opaque_id(id))
                || self.q.as_deref().is_some_and(|q| q.chars().count() > 128 || q.chars().any(char::is_control))
            {
                return Err(invalid);
            }
        } else if self.browse() {
            if (matches!(op, "resources" | "timeline") && self.project_id.is_none())
                || (op == "users" && self.project_id.is_some())
                || self.project_id.as_deref().is_some_and(|v| !is_valid_opaque_id(v))
                || self.q.as_ref().is_some_and(|v| v.chars().count() > 128 || v.chars().any(char::is_control))
                || self.limit.is_some_and(|v| !(1..=100).contains(&v))
            {
                return Err(invalid);
            }
        } else if self.project_id.is_some() || self.q.is_some() || self.limit.is_some() || (!matches!(op, "bots" | "resource_registry" | "registrations" | "project_creations" | "appointments" | "rights_changes" | "connections") && !self.history() && self.metric.is_none() && self.offset.is_some()) {
            return Err(invalid);
        }
        for id in [&self.audit_actor, &self.audit_target].into_iter().flatten() {
            if op != "audit" || !is_valid_opaque_id(id) {
                return Err(invalid);
            }
        }
        let stats = op == "overview" || self.user_window.is_some();
        if stats && (self.from_secs.is_some() != self.until_secs.is_some()
            || (self.from_secs.is_some() && self.period_days.is_some())) {
            return Err(invalid);
        }
        for bound in [self.from_secs, self.until_secs].into_iter().flatten() {
            if (!stats && op != "audit") || !(0..=253402300800).contains(&bound) {
                return Err(invalid);
            }
        }
        if !is_valid_opaque_id(&self.request_id)
            || matches!((self.from_secs, self.until_secs), (Some(a), Some(b)) if a >= b)
            || self.period_days.is_some_and(|d| (op != "overview" && self.user_window.is_none())
                || !matches!(d, 1 | 7 | 30))
            || (op == "review") != self.event_seq.is_some()
            || self.event_seq.is_some_and(|seq| seq <= 0)
            || self.before.is_some_and(|v| op != "audit" || v <= 0)
            || ((mutation && op != "review") || op == "user_restriction") != self.target_id.is_some()
            || (mutation && op != "review") != self.expected_version.is_some()
            || self.expected_version.is_some_and(|v| v < 0 || v == i64::MAX)
            || self.target_id.as_deref().is_some_and(|id| !is_valid_opaque_id(id))
            || matches!(op, "grant" | "change") != self.rights.is_some()
        {
            return Err(invalid);
        }
        if let Some(r) = &self.rights {
            if !(1..=4).contains(&r.len()) || r.iter().enumerate().any(|(i,v)| r[..i].contains(v))
                || (r.iter().any(|v| v == "audit.review") && !r.iter().any(|v| v == "audit.read"))
                || (r.iter().any(|v| v == "help.process") && !r.iter().any(|v| v == "registry.read"))
                || !r.iter().all(|v| matches!(v.as_str(),"registry.read"|"audit.read"|"audit.review"|"help.process"))
            {
                return Err(invalid);
            }
        }
        Ok(mutation)
    }
}

#[cfg(test)]
#[test]
fn r83_help_scopes_projects_on_server() {
    let mut body = serde_json::json!({"request_id":"r83-help","operation":"platform_help",
        "input":{"action":"list","staff":false}});
    assert!(matches!(serde_json::from_value::<Request>(body.clone()).unwrap().validate(), Ok(false)));
    body["projects"] = serde_json::json!(["foreign"]);
    assert!(serde_json::from_value::<Request>(body).is_err());
}

#[cfg(test)]
#[test]
fn r84_help_delegation_requires_registry() {
    let valid = |rights: Value| {
        let body = serde_json::json!({"request_id":"r84-test","operation":"grant",
            "expected_version":0,"target_id":"subj-test","rights":rights});
        matches!(serde_json::from_value::<Request>(body).unwrap().validate(), Ok(true))
    };
    assert!(valid(serde_json::json!(["registry.read","help.process"])));
    assert!(valid(serde_json::json!(["registry.read","audit.read","audit.review","help.process"])));
    assert!(!valid(serde_json::json!(["audit.read","help.process"])));
    assert!(!valid(serde_json::json!(["registry.read","help.process","help.process"])));
}

#[cfg(test)]
#[test]
fn r3_user_period_is_a_scoped_registry_read() {
    let query = serde_json::json!({
        "request_id": "test-period", "operation": "users", "limit": 10,
        "offset": 10, "period_days": 7, "user_window": "active"
    });
    let valid = |body| matches!(serde_json::from_value::<Request>(body).unwrap().validate(), Ok(false));
    assert!(valid(query.clone()));
    for (key, value) in [
        ("operation", serde_json::json!("overview")),
        ("user_window", serde_json::json!("unknown")),
        ("period_days", serde_json::json!(2)),
        ("period_days", serde_json::Value::Null),
        ("user_window", serde_json::Value::Null),
        ("q", serde_json::json!("example")),
    ] {
        let mut invalid = query.clone();
        invalid[key] = value;
        assert!(!valid(invalid));
    }
}

#[cfg(test)]
#[test]
fn r83_stats_bounds_are_paired_and_scoped() {
    use serde_json::json;
    let valid = |v| matches!(serde_json::from_value::<Request>(v).unwrap().validate(), Ok(false));
    let mut req = json!({"request_id":"r83-range","operation":"overview","from_secs":1,"until_secs":60});
    assert!(valid(req.clone()));
    req["operation"] = json!("users");
    assert!(!valid(req.clone()));
    req["user_window"] = json!("new");
    req["limit"] = json!(10);
    assert!(valid(req.clone()));
    for (key, value) in [("from_secs",json!(-1)),("until_secs",json!(1)),
                         ("period_days",json!(7)),("from_secs",Value::Null)] {
        let mut bad = req.clone();
        bad[key] = value;
        assert!(!valid(bad));
    }
}

#[cfg(test)]
#[test]
fn overview_lists_only_accept_registry_metrics() {
    use serde_json::json;
    let valid = |v| matches!(serde_json::from_value::<Request>(v).unwrap().validate(), Ok(false));
    for field in ["known_members","active_rules","problem_bindings"] {
        let mut req = json!({"request_id":"stat-list","operation":"overview","metric":field,"offset":25});
        assert!(valid(req.clone()));
        req["operation"] = json!("users");
        assert!(!valid(req));
    }
    assert!(!valid(json!({"request_id":"stat-list","operation":"overview","metric":"private"})));
    assert!(valid(json!({"request_id":"stat-list","operation":"projects","project_status":"STAGED"})));
    assert!(!valid(json!({"request_id":"stat-list","operation":"projects","project_status":"ALL"})));
}

// Candidate IDs come from visible profiles or a verified exact Telegram username.
// Intersect with verified identities for this audience BEFORE counting/paging.
const NAME_SEARCH_SQL: &str = r#"
WITH gate AS MATERIALIZED (
    SELECT ft_platform.dispatch($1,$2,'{"operation":"context"}'::jsonb) AS ctx,
           $3::text::jsonb AS req
)
SELECT CASE WHEN ctx='denied' THEN 'denied'
    WHEN (ctx::jsonb->'rights' ? 'registry.read') IS NOT TRUE THEN 'denied'
    ELSE (
        WITH matched AS MATERIALIZED (
            SELECT u.subject_id
            FROM dev10_identity.session caller
            CROSS JOIN LATERAL ft_platform.verified_users(caller.audience) u
            WHERE caller.id=$1 AND (req->'ids') ? u.subject_id
        ), page AS (
            SELECT subject_id FROM matched ORDER BY subject_id COLLATE "C"
            LIMIT 10 OFFSET (req->>'offset')::bigint
        ), rows AS MATERIALIZED (
            SELECT subject_id,ft_platform.browse($1,$2,jsonb_build_object(
                'operation','users','q',subject_id,'offset',0,'limit',1
            ))::jsonb #> '{items,0}' AS item FROM page
        )
        SELECT jsonb_build_object('items',coalesce((SELECT jsonb_agg(item ORDER BY subject_id COLLATE "C")
            FROM rows WHERE item->>'subject_id'=subject_id),'[]'::jsonb),
            'offset',(req->>'offset')::bigint,'limit',10,'total',count(*),
            'next_offset',CASE WHEN (req->>'offset')::bigint+10<count(*) THEN (req->>'offset')::bigint+10 END)::text
        FROM matched
    ) END
FROM gate
"#;

// Only public, opted-in display names with CR-15 visibility.
// CR-16 reservations do not grant owner lookup.
fn published_names(
    state: &crate::mfa::MfaState, subject: &str, query: &str, now: i64,
) -> std::collections::BTreeMap<String, String> {
    use crate::core_ops::portal::{authz, model::{PortalCapability, ProfileVisibility}};
    use crate::core_ops::portal::model::{HandleState, normalize_global_handle};
    let needle = query.trim().to_lowercase();
    // CR-15 has no independently publishable handle. A claim alone is private.
    // Require an explicit @token in the published name AND a live CR-16 claim.
    let handle = if query.trim().starts_with('@') {
        let Ok(key) = normalize_global_handle(query) else { return Default::default() };
        Some(key)
    } else { None };
    let mut allowed = std::collections::BTreeMap::new();
    state.portal.profiles.iter().filter_map(|(id, profile)| {
        if id != &profile.subject_id || !profile.opt_in || profile.deleted
            || profile.visibility != ProfileVisibility::Public
            || !profile.published_fields.iter().any(|v| v == "display_name")
        { return None; }
        let visible = allowed.entry(&profile.tenant_id).or_insert_with(||
            authz::require_portal_capability(&state.authority, &state.portal, &profile.tenant_id,
                subject, PortalCapability::PortalProfileVisible, now).is_ok());
        if !*visible { return None; }
        let name = profile.display_name.as_deref()?.trim();
        let matched = if let Some(key) = &handle {
            if !name.split_whitespace().any(|token| token.eq_ignore_ascii_case(&needle)) {
                return None;
            }
            let record = state.portal.handles.get(key)?;
            record.state == HandleState::Claimed && &record.normalized_handle == key
                && record.owner_subject_id.as_ref() == Some(id)
                && record.tenant_id.as_ref() == Some(&profile.tenant_id)
        } else {
            name.to_lowercase().contains(&needle)
        };
        matched.then(|| (id.clone(), name.to_owned()))
    }).collect()
}

// Object history carries only verified identifiers and recorded timestamps.
// A 26th row indicates another page. No inferred actor for creation snapshots.
const OBJECT_HISTORY_SQL: &str = r#"
WITH access_check AS MATERIALIZED (
    SELECT ft_platform.dispatch($1,$2,'{"operation":"context"}'::jsonb) AS ctx,
           $3::text::jsonb AS req
)
SELECT CASE WHEN ctx='denied' THEN 'denied'
    WHEN (ctx::jsonb->'rights' ?& ARRAY['registry.read','audit.read']) IS NOT TRUE THEN 'denied'
    ELSE (
        SELECT coalesce(jsonb_agg(to_jsonb(e) ORDER BY e.at_secs DESC,e.id,e.seq DESC),'[]'::jsonb)::text
        FROM (
            SELECT * FROM (
                SELECT u.subject_id AS id, floor(extract(epoch FROM i.created_at))::bigint AS at_secs,
                       NULL::bigint AS seq, NULL::text AS actor, NULL::text AS action
                FROM dev10_identity.session caller
                CROSS JOIN LATERAL ft_platform.verified_users(caller.audience) u
                JOIN dev10_identity.internal_identity i ON i.id=u.subject_id
                WHERE caller.id=$1 AND req->>'operation'='registrations'
                UNION ALL
                SELECT r.project_id,(r.p->>'created_at')::bigint,NULL,NULL,NULL
                FROM dev11_mfa.state s CROSS JOIN LATERAL ft_platform.project_rows(s.payload) r
                WHERE s.id='isolated-functional' AND req->>'operation'='project_creations'
                UNION ALL
                SELECT a.target,floor(extract(epoch FROM a.occurred_at))::bigint,a.seq,a.actor,a.operation
                FROM ft_platform.audit a
                WHERE (req->>'operation'='appointments' AND a.operation='grant')
                   OR (req->>'operation'='rights_changes' AND a.operation IN ('change','suspend','resume','revoke'))
            ) facts
            WHERE at_secs BETWEEN 1 AND extract(epoch FROM statement_timestamp())
            ORDER BY at_secs DESC,id,seq DESC LIMIT 26 OFFSET coalesce((req->>'offset')::bigint,0)
        ) e
    ) END
FROM access_check
"#;

// Audit predicates select records only. Authority comes from the same locked
// platform context as browse. Apply the half-open UTC window before pagination.
const FILTERED_AUDIT_SQL: &str = r#"
WITH access_check AS MATERIALIZED (
    SELECT ft_platform.dispatch($1,$2,'{"operation":"context"}'::jsonb) AS ctx,
           $3::text::jsonb AS req
)
SELECT CASE WHEN ctx = 'denied' THEN 'denied'
    WHEN (ctx::jsonb->'rights' ? 'audit.read') IS NOT TRUE THEN 'denied'
    ELSE (
        SELECT coalesce(jsonb_agg(to_jsonb(e) ORDER BY e.seq DESC),'[]'::jsonb)::text
        FROM (
            SELECT a.seq,a.actor,a.request_id,a.operation,a.target,r.reviewer,
                CASE WHEN a.operation='grant' AND a.result->>'version'='1'
                     AND a.previous='{"subject_id":null,"rights":null,"status":null,"version":null}'::jsonb
                     THEN NULL ELSE a.previous END AS previous,
                a.result,a.occurred_at
            FROM ft_platform.audit a
            LEFT JOIN ft_platform.audit_review r ON r.event_seq=a.seq
            WHERE a.seq < coalesce((req->>'before')::bigint,9223372036854775807)
              AND (req->>'audit_actor' IS NULL OR a.actor=req->>'audit_actor')
              AND (req->>'audit_target' IS NULL OR a.target=req->>'audit_target')
              AND (req->>'from_secs' IS NULL OR a.occurred_at >= to_timestamp((req->>'from_secs')::double precision))
              AND (req->>'until_secs' IS NULL OR a.occurred_at < to_timestamp((req->>'until_secs')::double precision))
            ORDER BY a.seq DESC LIMIT 100
        ) e
    ) END
FROM access_check
"#;

// UTC half-open intervals. Never interpolate activity between retained session
// endpoints. Membership is a change log with a known initial observation.
const OVERVIEW_SQL: &str = r#"
WITH gate AS MATERIALIZED (
 SELECT ft_platform.dispatch($1,$2,$3::text::jsonb) totals, $3::text::jsonb req
)
SELECT CASE WHEN totals IN ('denied','conflict') THEN totals ELSE (
 WITH bounds AS (
  SELECT coalesce((req->>'from_secs')::bigint,
     floor(extract(epoch FROM statement_timestamp()))::bigint
       - coalesce((req->>'period_days')::int,7)*86400) lo,
    coalesce((req->>'until_secs')::bigint,
      floor(extract(epoch FROM statement_timestamp()))::bigint) hi
 ), span AS (
  SELECT *, CASE WHEN hi-lo <= 86400 THEN 3600::bigint
    ELSE greatest(86400,((hi-lo+31535999)/31536000)*86400) END step FROM bounds
 ), users AS MATERIALIZED (
  SELECT i.id,i.created_at,c.audience,c.audience_binding_id
  FROM dev10_identity.session c
  CROSS JOIN LATERAL ft_platform.verified_users(c.audience) u
  JOIN dev10_identity.internal_identity i ON i.id=u.subject_id WHERE c.id=$1
 ), events AS MATERIALIZED (
  SELECT u.id, floor(extract(epoch FROM e.at_time))::bigint ts
  FROM users u JOIN dev10_identity.session s ON s.subject_id=u.id AND s.purpose='STANDARD'
   AND s.audience=u.audience AND s.audience_binding_id=u.audience_binding_id
  CROSS JOIN LATERAL (VALUES(s.created_at),(s.last_activity_at)) e(at_time)
  WHERE e.at_time BETWEEN u.created_at AND statement_timestamp()
 ), origin AS (
  SELECT (SELECT min(ts) FROM events) activity_since,
    (SELECT floor(extract(epoch FROM min(created_at)))::bigint FROM users) new_since,
    (SELECT floor(extract(epoch FROM min(observed_at)))::bigint FROM ft_platform.member_history) members_since
 ), buckets AS (
  SELECT x,least(x+step,hi) y FROM span CROSS JOIN LATERAL generate_series(lo,hi-1,step) x
 ), activity AS (
  SELECT lo+((ts-lo)/step)*step x,count(DISTINCT id) n FROM events,span
  WHERE ts>=lo AND ts<hi GROUP BY 1
 ), registrations AS (
  SELECT lo+((floor(extract(epoch FROM created_at))::bigint-lo)/step)*step x,count(*) n
  FROM users,span WHERE created_at>=to_timestamp(lo) AND created_at<to_timestamp(hi) GROUP BY 1
 )
 SELECT (totals::jsonb || jsonb_build_object(
   'queue_context',ft_platform.dispatch($1,$2,'{"operation":"context"}'::jsonb)::jsonb,
   'period_days',CASE WHEN req->>'from_secs' IS NULL THEN coalesce((req->>'period_days')::int,7) END,
   'from_secs',lo,'until_secs',hi,'activity_since',activity_since,
   'new_since',new_since,'members_since',members_since,
   'active_users',CASE WHEN hi>activity_since THEN
     (SELECT count(DISTINCT id) FROM events WHERE ts>=lo AND ts<hi) END,
   'new_users',(SELECT count(*) FROM users WHERE created_at>=to_timestamp(lo) AND created_at<to_timestamp(hi)),
   'series',(SELECT jsonb_agg(jsonb_build_object(
      'from_secs',x,'until_secs',y,
      'active_users',CASE WHEN y>activity_since THEN coalesce(a.n,0) END,
      'new_users',coalesce(r.n,0),
      'known_members',(SELECT members FROM ft_platform.member_history
        WHERE observed_at<to_timestamp(y) ORDER BY observed_at DESC LIMIT 1)
    ) ORDER BY x) FROM buckets LEFT JOIN activity a USING(x) LEFT JOIN registrations r USING(x))
 ))::text FROM span,origin
) END FROM gate
"#;

// Registry projection only. A stored binding does not prove provider availability.
// Never return bot/chat identifiers, custody references or raw policy records.
fn resource_facts(state: &crate::mfa::MfaState, project: &str, id: &str, now: i64, link_bot: bool) -> Value {
    use crate::byob::model::BindingStatus;
    let Some(resource) = state.management_ops.resources.get(id)
        .filter(|r| r.resource_id == id && r.tenant_id == project)
    else { return Value::Null };
    let mut facts = json!({});
    if let Some(policy) = state.entry.policies.get(id).filter(|p|
        p.tenant_id == project && p.resource_id == id && p.community_id == resource.community_id
    ) {
        facts["entry"] = json!({"mode":policy.mode.as_str(), "state":policy.state.as_str()});
    }
    let Some(owner) = state.authority.projects.get(project).filter(|p| p.id == project)
    else { return facts };
    let mut matches = state.byob.bindings.values().filter(|b|
        b.project_id == project && b.primary_resource_id == id && b.ownership_epoch == owner.ownership_epoch
    );
    let Some(binding) = matches.next() else { return facts };
    // Historical disabled bindings can coexist with the current binding.
    let mut current = binding;
    for other in matches {
        if other.status == BindingStatus::Disabled { continue; }
        if current.status != BindingStatus::Disabled { return facts; }
        current = other;
    }
    let Some(mirror) = state.management_ops.bindings.get(&current.id) else { return facts };
    let status = match current.status {
        BindingStatus::Active => "ACTIVE",
        BindingStatus::Staged => "STAGED",
        BindingStatus::Disabled => "DISABLED",
    };
    if mirror.binding_id != current.id || mirror.project_id != project
        || mirror.primary_resource_id != id || mirror.bot_id != current.bot_id
        || mirror.binding_state != status || mirror.version != current.version
        || mirror.binding_epoch != current.epoch || mirror.credential_epoch != current.credential_epoch
    { return facts; }
    facts["binding"] = json!(status);
    if link_bot && current.status != BindingStatus::Disabled
        && !current.bot_id.is_empty() && current.bot_id.len() <= 20
        && current.bot_id.bytes().all(|c| c.is_ascii_digit())
        && state.byob.bindings.get(&current.id) == Some(current)
    {
        facts["bot"] = json!({"binding_id":current.id,"bot_id":current.bot_id,
            "resource_id":id,"project_id":project,"version":current.version,"status":status});
    }
    if current.status != BindingStatus::Active { return facts; }
    let Some(record) = state.byob.resources.records.get(id) else { return facts };
    let target = &record.target;
    if target.project_id != project || target.resource_id != id || target.binding_id != current.id
        || target.bot_id != current.bot_id || target.binding_epoch != current.epoch
        || target.binding_version != current.version || record.audience != current.audience
        || resource.provider_chat_id.as_ref() != Some(&record.provider_chat_id)
        || record.observed_at > now || record.observed_at >= record.control_expires_at
    { return facts; }
    facts["observed_at"] = json!(record.observed_at);
    if now >= record.control_expires_at {
        facts["expired"] = json!(true);
        return facts;
    }
    let rights = &record.rights;
    facts["rights"] = json!({
        "admin":rights.is_administrator, "invite":rights.can_invite_users, "restrict":rights.can_restrict_members,
        "delete":rights.can_delete_messages, "post":rights.can_post_messages
    });
    facts
}

fn can_read_bot(state: &crate::mfa::MfaState, subject: &str, project: &str, now: i64) -> bool {
    ["binding.read", "binding.manage"].iter().any(|cap|
        crate::core_ops::management_ops::subject_has_capability(
            &state.authority, &state.management_ops, subject, project, None, cap, now,
        )
    )
}

// Apply the same visibility rules before either counting or paginating.
fn registry_resources(state: &crate::mfa::MfaState) -> impl Iterator<Item = (
    &crate::core_ops::management_ops::ManagedResourceRecord,
    &crate::project_team::model::ProjectRecord,
)> {
    state.management_ops.resources.iter().filter_map(move |(id, r)| {
        if id != &r.resource_id || !matches!(r.resource_type.as_str(), "GROUP" | "CHANNEL") {
            return None;
        }
        let project = state.project_team.projects.get(&r.tenant_id).filter(|p| p.id == r.tenant_id)?;
        Some((r, project))
    })
}

// Read-only FT projection. CR-14 remains the sole mutation path.
fn op_workspace(
    state: &crate::mfa::MfaState, viewer: &crate::core_ops::portal::PortalContext<'_>,
    context: &Value, resource: &str,
) -> Result<Value, BrowserSessionError> {
    use crate::core_ops::portal::{authz, model::PortalCapability, op_case_to_wire, op_jit_grant_to_wire};
    let denied = || BrowserSessionError::Forbidden("PLATFORM_OP_DENIED");
    if context["subject_id"].as_str() != Some(viewer.subject_id)
        || !context["rights"].as_array().is_some_and(|rights| rights.iter().any(|r| r == "registry.read"))
    { return Err(denied()); }
    let (_, project) = registry_resources(state).find(|(r, _)| r.resource_id == resource)
        .ok_or_else(denied)?;
    let tenant = &project.id;
    let portal = &state.portal;
    authz::require_session_portal_capability(&state.authority, portal, viewer, tenant,
        PortalCapability::PortalRead).map_err(|_| denied())?;
    let allowed = |cap| authz::require_op_lane(&state.authority, portal, viewer, tenant, cap).is_ok();
    if !allowed(PortalCapability::PortalOpRead) { return Err(denied()); }
    let can_request = allowed(PortalCapability::PortalOpCase);
    let can_review = allowed(PortalCapability::PortalOpJitAuthorize);
    let tickets: Vec<_> = portal.tickets.iter().filter_map(|(id,t)| {
        (can_request && t.ticket_id == *id && t.tenant_id == *tenant && t.state.as_str() != "CLOSED")
            .then_some(id)
    }).collect();
    let cases: std::collections::BTreeMap<_,_> = portal.op_cases.iter().filter_map(|(id,c)| {
        (c.case_id == *id && c.tenant_id == *tenant && c.target_resource_id == resource
            && c.state.as_str() == "OPEN" && portal.tickets.get(&c.ticket_id)
                .is_some_and(|t| t.ticket_id == c.ticket_id && t.tenant_id == *tenant))
            .then(|| (id, op_case_to_wire(c)))
    }).collect();
    let grants: Vec<_> = portal.jit_grants.iter().filter_map(|(id,g)| {
        (g.jit_id == *id && g.tenant_id == *tenant && cases.contains_key(&g.case_id))
            .then(|| {
                let mut row = op_jit_grant_to_wire(g, viewer.now_secs);
                let permitted = if g.requester_id == viewer.subject_id { can_request } else { can_review };
                row["can_revoke"] = json!(permitted && matches!(row["state"].as_str(),
                    Some("PENDING" | "ACTIVE" | "EXPIRED")));
                row
            })
    }).collect();
    Ok(json!({"subject":viewer.subject_id,"project":tenant,"resource":resource,
        "server_secs":viewer.now_secs,"version":portal.version.max(1),"can_request":can_request,"can_review":can_review,
        "tickets":tickets,"cases":cases.into_values().collect::<Vec<_>>(),"grants":grants}))
}

fn registry_bindings<'a>(
    state: &'a crate::mfa::MfaState, subject: &'a str, now: i64, selected: Option<&'a str>,
) -> impl Iterator<Item = (
    &'a crate::byob::model::BotBinding,
    &'a crate::core_ops::management_ops::BotBindingRecord,
)> + 'a {
    let mut permissions = std::collections::BTreeMap::new();
    state.byob.bindings.iter().filter_map(move |(id, b)| {
        if selected.is_some_and(|wanted| wanted != id.as_str()) || id != &b.id
            || [id, &b.project_id, &b.primary_resource_id].iter().any(|v| !is_valid_opaque_id(v) || v.contains(':'))
            || b.bot_id.is_empty() || b.bot_id.len() > 20
            || !b.bot_id.bytes().all(|c| c.is_ascii_digit())
        { return None; }
        let allowed = permissions.entry(&b.project_id)
            .or_insert_with(|| can_read_bot(state, subject, &b.project_id, now));
        if !*allowed { return None; }
        let mirror = state.management_ops.bindings.get(id)?;
        if mirror.binding_id != b.id || mirror.project_id != b.project_id ||
            mirror.primary_resource_id != b.primary_resource_id || mirror.bot_id != b.bot_id
        { return None; }
        Some((b, mirror))
    })
}

// Scope every page against the locked session. Never return setting values,
// rule specifications, ticket text or diagnostic payloads in this projection.
fn activity_history(
    state: &crate::mfa::MfaState, subject: &str, now: i64, req: &Request, context: &Value,
) -> Result<Value, BrowserSessionError> {
    use crate::core_ops::onboarding::model::{has_capability, has_tenant_capability, OnboardingCapability};
    use crate::core_ops::rule_editor::{authz, model::RuleEditorCapability};
    use crate::core_ops::portal::support::platform;
    if context["subject_id"].as_str() != Some(subject)
        || !context["rights"].as_array().is_some_and(|rights|
            ["registry.read", "audit.read"].iter().all(|cap| rights.iter().any(|r| r == *cap)))
    {
        return Err(BrowserSessionError::Forbidden("PLATFORM_ADMIN_DENIED"));
    }
    let offset = req.offset.unwrap_or(0) as usize;
    if req.operation == "ticket_history" {
        let page = platform::read(state, subject, now, context, &json!({"view":"QUEUE","offset":offset}))
            .map_err(|_| BrowserSessionError::Forbidden("PLATFORM_SUPPORT_DENIED"))?;
        let items: Vec<_> = page["items"].as_array().into_iter().flatten().map(|t| json!({
            "project":t["tenant_id"], "id":t["ticket_id"], "status":t["state"],
            "at_secs":t["updated"], "created":t["created"]
        })).collect();
        return Ok(json!({"items":items,"offset":offset,"limit":page["limit"],"total":page["total"]}));
    }
    let mut rows = Vec::new();
    if req.operation == "settings_changes" {
        let db = &state.onboarding;
        for e in &db.audit_events {
            let tenant = &e.tenant_id;
            if e.command_id != "CR-01.settings.update.v1" || e.outcome != "COMMITTED"
                || !(1..=now).contains(&e.recorded_at_secs) || !db.tenant_presentation.contains_key(tenant)
            { continue; }
            let visible = [OnboardingCapability::HomeRead, OnboardingCapability::SettingsConfigure]
                .into_iter().any(|cap| if e.target_id == *tenant {
                    has_tenant_capability(db, subject, tenant, cap)
                } else {
                    db.communities.get(&e.target_id).is_some_and(|c|
                        c.tenant_id == *tenant && c.community_id == e.target_id)
                        && has_capability(db, subject, tenant, &e.target_id, cap)
                });
            if visible {
                rows.push((e.recorded_at_secs, &e.audit_id, json!({
                    "project":tenant,"id":e.target_id,"actor":e.actor_subject_id,
                    "at_secs":e.recorded_at_secs,"status":e.outcome
                })));
            }
        }
    } else {
        let mut readable = std::collections::BTreeMap::new();
        for e in &state.rule_editor.audit_log {
            if e.command_id != "CR-09.rule.publish.v1" || e.outcome_state != "PUBLISHED"
                || !(1..=now).contains(&e.at_secs) || e.version == 0
            { continue; }
            let allowed = readable.entry(&e.tenant_id).or_insert_with(||
                authz::require_rule_capability(&state.authority, &state.rule_editor, &e.tenant_id,
                    subject, RuleEditorCapability::RuleRead, now).is_ok());
            if *allowed {
                rows.push((e.at_secs, &e.id, json!({
                    "project":e.tenant_id,"id":e.rule_id,"actor":e.actor_id,
                    "at_secs":e.at_secs,"status":e.outcome_state,"version":e.version
                })));
            }
        }
    }
    rows.sort_unstable_by(|a,b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    let total = rows.len();
    let items: Vec<_> = rows.into_iter().skip(offset).take(25).map(|(_,_,row)| row).collect();
    Ok(json!({"items":items,"offset":offset,"limit":25,"total":total}))
}

// Match the native project join and field allowlist of ft_platform.browse("timeline").
// Do not serialize OperationLogRecord, including reasons and diagnostic references.
fn operation_registry(
    state: &crate::mfa::MfaState, subject: &str, req: &Request, context: &Value,
) -> Result<Value, BrowserSessionError> {
    if context["subject_id"].as_str() != Some(subject)
        || !context["rights"].as_array().is_some_and(|rights|
            ["registry.read", "audit.read"].iter().all(|cap| rights.iter().any(|r| r == *cap)))
    {
        return Err(BrowserSessionError::Forbidden("PLATFORM_ADMIN_DENIED"));
    }
    let needle = req.q.as_deref().unwrap_or_default().trim().to_lowercase();
    use crate::core_ops::entry::model::{EntryCapability, EntryOperationState};
    struct Summary<'a> {
        id: &'a str,
        tenant: &'a str,
        resource: Option<&'a str>,
        command: &'a str,
        status: &'a str,
        created: i64,
        action: Option<(&'static str, u64)>,
    }
    // Management logs are never CR-10 mutation targets. Keep ambiguous IDs read-only.
    let logs = state.management_ops.operations.iter().filter_map(|(key, op)| {
        (key == &op.operation_id).then_some(Summary {
            id: key, tenant: &op.tenant_id, resource: op.resource_id.as_deref(),
            command: &op.command_id, status: &op.state, created: op.created_at_secs, action: None,
        })
    });
    let entries = state.entry.operations.iter().filter_map(|(key, op)| {
        if key != &op.id || state.management_ops.operations.contains_key(key)
            || !state.entry.has_entry_capability(&op.tenant_id, subject, EntryCapability::OperationRead)
        {
            return None;
        }
        // A detail-only hint. CR-10 rechecks operation.manage, scope, version and state.
        let action = if req.operation_id.as_ref() == Some(key) && op.version > 0
            && is_valid_opaque_id(&op.resource_id)
            && state.entry.has_entry_capability(&op.tenant_id, subject, EntryCapability::OperationManage)
        {
            match op.state {
                EntryOperationState::Queued if op.dispatched_at_secs.is_none() => Some(("cancel", op.version)),
                EntryOperationState::Unknown | EntryOperationState::Running => Some(("reconcile", op.version)),
                _ => None,
            }
        } else { None };
        Some(Summary {
            id: key, tenant: &op.tenant_id, resource: Some(op.resource_id.as_str()),
            command: &op.command_id, status: op.state.as_str(), created: op.created_at_secs, action,
        })
    });
    let mut rows: Vec<_> = logs.chain(entries).filter(|op| {
        (req.operation != "failed_operations" || op.status == "FAILED")
            && req.operation_id.as_deref().is_none_or(|id| id == op.id)
            && req.project_id.as_deref().is_none_or(|id| id == op.tenant)
            && state.project_team.projects.get(op.tenant).is_some_and(|p| p.id == op.tenant)
            && (needle.is_empty() || [op.id, op.tenant, op.command, op.resource.unwrap_or_default(), op.status]
                .iter().any(|field| field.to_lowercase().contains(&needle)))
    }).collect();
    rows.sort_unstable_by(|a, b| b.created.cmp(&a.created).then_with(|| a.id.cmp(b.id)));
    let offset = req.offset.unwrap_or(0) as usize;
    let total = rows.len();
    let items: Vec<_> = rows.into_iter().skip(offset).take(25).map(|op| {
        let mut row = json!({
            "event_id":op.id,"project_id":op.tenant,"resource_id":op.resource,
            "command_id":op.command,"state":op.status,"created_at":op.created
        });
        if let Some((action, version)) = op.action {
            row["control"] = json!({"action":action,"version":version});
        }
        row
    }).collect();
    let next = (offset + items.len() < total).then_some(offset + items.len());
    Ok(json!({"items":items,"total":total,"offset":offset,"limit":25,"next_offset":next}))
}

// Same resource visibility as ft_platform.browse: verified registry reader,
// native project row, matching resource key and tenant. No provider selectors.
fn resource_registry(
    state: &crate::mfa::MfaState, subject: &str, now: i64, req: &Request, context: &Value,
) -> Result<Value, BrowserSessionError> {
    if context["subject_id"].as_str() != Some(subject)
        || !context["rights"].as_array().is_some_and(|rights| rights.iter().any(|v| v == "registry.read"))
    {
        return Err(BrowserSessionError::Forbidden("PLATFORM_ADMIN_DENIED"));
    }
    let offset = req.offset.unwrap_or(0) as usize;
    let mut items = Vec::new();
    let mut total = 0usize;
    for (r, project) in registry_resources(state) {
        if req.resource_id.as_ref().is_some_and(|id| id != &r.resource_id) { continue; }
        if req.resource_type.as_ref().is_some_and(|kind| kind != &r.resource_type) { continue; }
        let id = &r.resource_id;
        total += 1;
        if total <= offset || items.len() == 25 { continue; }
        let link = can_read_bot(state, subject, &project.id, now);
        items.push(json!({
            "project_id":project.id, "project_name":project.name,
            "resource_id":id, "resource_type":r.resource_type, "name":r.name,
            "state":r.state, "created_at":r.created_at_secs,
            "facts":resource_facts(state, &project.id, id, now, link)
        }));
    }
    let next = (offset + items.len() < total).then_some(offset + items.len());
    Ok(json!({"items":items,"offset":offset,"limit":25,"next_offset":next,"total":total}))
}

// One row per binding. Use the CR-01 binding-list permission check in addition
// to the current platform context. Never serialize a binding or custody record.
fn registry_binding_status(
    state: &crate::mfa::MfaState,
    b: &crate::byob::model::BotBinding,
    mirror: &crate::core_ops::management_ops::BotBindingRecord,
) -> &'static str {
    use crate::byob::model::BindingStatus;
    let status = match b.status {
        BindingStatus::Active => "ACTIVE",
        BindingStatus::Staged => "STAGED",
        BindingStatus::Disabled => "DISABLED",
    };
    let aligned = mirror.binding_state == status && mirror.version == b.version
        && mirror.binding_epoch == b.epoch && mirror.credential_epoch == b.credential_epoch
        && state.authority.projects.get(&b.project_id)
            .is_some_and(|p| p.id == b.project_id && p.ownership_epoch == b.ownership_epoch);
    if aligned { status } else { "UNKNOWN" }
}

// Project membership describes the target. Only the viewer authorizes binding reads.
fn user_links(state: &crate::mfa::MfaState, viewer: &str, target: &str, now: i64, offset: u32) -> Value {
    let authority = &state.authority;
    let joined: std::collections::BTreeSet<_> = authority.memberships.values()
        .filter(|m| m.subject_id == target && m.status == Status::Active && m.role != Role::Owner)
        .map(|m| m.project_id.as_str()).collect();
    let relation = |id: &str| {
        let project = authority.projects.get(id)?;
        let record = state.project_team.projects.get(id)?;
        if crate::core_ops::ft_projects::is_archived(state, id) || project.id != id || record.id != id || project.owner_subject_id.is_empty()
            || project.status != ProjectStatus::Active
            || record.status != crate::project_team::model::ProjectStatus::Active {
            return None;
        }
        let owner = project.owner_subject_id == target;
        (owner || joined.contains(id)).then_some((record, owner))
    };
    let mut seen = std::collections::BTreeSet::new();
    let bots = registry_bindings(state, viewer, now, None).filter_map(|(binding, mirror)| {
        let (project, owner) = relation(&binding.project_id)?;
        if registry_binding_status(state, binding, mirror) != "ACTIVE"
            || !seen.insert((&binding.project_id, &binding.bot_id)) {
            return None;
        }
        Some(json!({"kind":"BOT","id":binding.bot_id,"project":project.name,
            "binding_id":binding.id,"resource_id":binding.primary_resource_id,"version":binding.version,
            "project_id":project.id,"owner":owner}))
    });
    let groups = registry_resources(state).filter_map(|(resource, project)| {
        if resource.resource_type != "GROUP" { return None; }
        let (_, owner) = relation(&project.id)?;
        Some(json!({"kind":"GROUP","id":resource.resource_id,"name":resource.name,
            "project":project.name,"project_id":project.id,"owner":owner}))
    });
    let mut links = bots.chain(groups).skip(offset as usize);
    let items: Vec<_> = links.by_ref().take(25).collect();
    let next = links.next().and_then(|_| offset.checked_add(25));
    json!({"items":items,"offset":offset,"next_offset":next})
}

// Entitlements belong to tenants. Ownership selects candidates only, never the reader.
fn user_plans(
    state: &crate::mfa::MfaState, viewer: &crate::core_ops::portal::PortalContext<'_>,
    target: &str, request_id: &str, offset: u32,
) -> Value {
    let mut plans = state.authority.projects.iter().filter_map(|(id, project)| {
        if crate::core_ops::ft_projects::is_archived(state, id) || project.id != *id || project.owner_subject_id != target
            || project.status != ProjectStatus::Active { return None; }
        let record = state.project_team.projects.get(id)?;
        if record.id != *id || record.status != crate::project_team::model::ProjectStatus::Active {
            return None;
        }
        let result = crate::core_ops::portal::plans::handle_entitlements_read(
            &state.authority, &state.portal, viewer,
            &json!({"request_id":request_id,"scope":{"kind":"TENANT","tenant_id":id},"input":{}}),
        ).ok();
        let authorized = result.as_ref().filter(|r| !r.mutated &&
            r.envelope["result"]["tenant_id"].as_str() == Some(id.as_str()));
        #[cfg(target_os = "linux")]
        let effective;
        #[cfg(target_os = "linux")]
        let plan = if crate::core_ops::ft_projects::is_personal_project(state, id) {
            // Match portal/personal.rs for older personal projects only. A stored
            // capabilities row (even empty) disallows implicit owner access.
            if authorized.is_none() {
                let key = crate::core_ops::portal::model::PortalState::cap_key(id, viewer.subject_id);
                if target != viewer.subject_id || viewer.session_purpose != "STANDARD"
                    || viewer.session_expires_at_secs <= viewer.now_secs
                    || state.portal.capabilities.contains_key(&key) { return None; }
                crate::core_ops::ft_projects::verify_personal(
                    state, target, id, viewer.audience_bot_id, viewer.now_secs,
                ).ok()?;
            }
            effective = crate::core_ops::portal::plans::ft::snapshot(state, id, viewer.now_secs).ok()?;
            &effective
        } else {
            &authorized?.envelope["result"]
        };
        #[cfg(not(target_os = "linux"))]
        let plan = &authorized?.envelope["result"];
        let limits = &plan["limits"];
        Some(json!({
            "project_id":id,"name":record.name,"tier":plan["plan_tier"],
            "default_plan":!state.portal.plans.contains_key(id),
            "rules":[plan["rules_used"],limits["max_rules"]],
            "resources":[plan["resources_used"],limits["max_resources"]],
            "exports":[plan["exports_used"],limits["max_exports_per_day"]]
        }))
    }).skip(offset as usize);
    let items: Vec<_> = plans.by_ref().take(25).collect();
    let next = plans.next().and_then(|_| offset.checked_add(25));
    json!({"items":items,"offset":offset,"next_offset":next})
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn user_plans_checks_reader_before_personal_ft_limits() {
    use crate::core_ops::portal::{PortalContext, model::PortalCapability};
    use crate::project_team::model as team;
    let mut state = crate::mfa::MfaState::default();
    let id = "ft-project-0123456789abcdef0123456789abcdef";
    let viewer = PortalContext {
        subject_id: "reader", session_id: "session", session_purpose: "STANDARD",
        session_expires_at_secs: 200, audience_bot_id: "bot", locale: "ru",
        correlation_id: "corr", now_secs: 100, idempotency_key: None,
        expected_version: None, security_references: None,
    };
    state.authority.projects.insert(id.into(), crate::authority::model::Project {
        id: id.into(), owner_subject_id: "owner".into(), ownership_epoch: 1,
        version: 1, status: ProjectStatus::Active,
    });
    state.project_team.projects.insert(id.into(), team::ProjectRecord {
        id: id.into(), name: "Test".into(), version: 1, status: team::ProjectStatus::Active,
        candidate_owner_subject_id: "owner".into(), bootstrap_session_id: "bootstrap".into(),
        audience: "bot".into(), nomination_id: "nom".into(), nomination_expires_at: 50,
        owner_subject_id: Some("owner".into()), ownership_epoch: 1, created_at: 10, activated_at: Some(20),
    });
    let read = |s: &crate::mfa::MfaState| user_plans(s, &viewer, "owner", "req", 0);
    let defaults = &mut state.platform_settings.defaults;
    defaults.max_resources = Some(1);
    defaults.max_rules = Some(1);
    defaults.exports_enabled = false;
    let rule = state.rule_editor.rules.entry("rule".into()).or_default();
    rule.tenant_id = id.into();
    rule.published_version = Some(1);
    state.ft_projects = serde_json::from_value(json!({"owners":{}, "personal":{
        (id): {"owner":"owner","session":"session","audience":"bot","created_at":10}
    }})).unwrap();
    assert_eq!(read(&state)["items"], json!([]));
    state.portal.grant_capabilities(id, "reader", &[PortalCapability::PortalPlanRead]);
    let row = &read(&state)["items"][0];
    assert_eq!(row["rules"], json!([1,1]));
    assert_eq!(row["resources"], json!([0,1]));
    assert_eq!(row["exports"], json!([0,0]));
    state.ft_projects = Default::default();
    assert_eq!(read(&state)["items"][0]["rules"], json!([0,2]));
}

// Only queue-authorized CR-11 results can contribute rows or affect pagination.
fn user_tickets(
    state: &crate::mfa::MfaState, viewer: &crate::core_ops::portal::PortalContext<'_>,
    target: &str, request_id: &str, offset: u32,
) -> Value {
    let scopes: std::collections::BTreeSet<_> = state.portal.tickets.values()
        .filter(|t| t.author_subject_id == target && state.authority.projects.contains_key(&t.tenant_id))
        .map(|t| (t.tenant_id.as_str(), t.community_id.as_str())).collect();
    let mut visible = Vec::new();
    for (tenant, community) in scopes {
        let request = json!({"request_id":request_id,"scope":{"kind":"TENANT","tenant_id":tenant},
            "input":{"view":"QUEUE","community_id":community}});
        let Ok(queue) = crate::core_ops::portal::support::handle_ticket_list(
            &state.authority, &state.portal, viewer, &request,
        ) else { continue };
        for row in queue.envelope["result"]["tickets"].as_array().into_iter().flatten() {
            if row["author_subject_id"].as_str() != Some(target) { continue; }
            let Some(id) = row["ticket_id"].as_str() else { continue };
            let Some(ticket) = state.portal.tickets.get(id) else { continue };
            if ticket.ticket_id == id && ticket.author_subject_id == target
                && ticket.tenant_id == tenant && ticket.community_id == community {
                visible.push(ticket);
            }
        }
    }
    visible.sort_unstable_by(|a, b| b.updated_at_secs.cmp(&a.updated_at_secs)
        .then_with(|| a.ticket_id.cmp(&b.ticket_id)));
    let mut rows = visible.into_iter().skip(offset as usize);
    let items: Vec<_> = rows.by_ref().take(20).map(|t| json!({
        "id":t.ticket_id,"project":t.tenant_id,"title":t.subject_title,
        "state":t.state.as_str(),"updated":t.updated_at_secs
    })).collect();
    let next = rows.next().and_then(|_| offset.checked_add(20));
    json!({"offset":offset,"next_offset":next,"items":items})
}

fn overview_metrics(state: &crate::mfa::MfaState, subject: &str, now: i64, value: &mut Value,
    metric: Option<&str>, offset: usize,
) -> Vec<Value> {
    let mut rows = Vec::new();
    use crate::core_ops::portal::support::platform;
    use crate::core_ops::rule_editor::{authz, model::{RuleEditorCapability, RuleLifecycleState}};
    use std::collections::BTreeSet;

    let authority = &state.authority;
    let active: BTreeSet<_> = authority.projects.iter()
        .filter(|(id, p)| *id == &p.id && p.status == ProjectStatus::Active
            && !crate::core_ops::ft_projects::is_archived(state, id)
            && state.project_team.projects.get(*id).is_some_and(|record| record.id == p.id))
        .map(|(id, _)| id.as_str()).collect();
    let mut members = std::collections::BTreeMap::<&str, BTreeSet<&str>>::new();
    for m in authority.memberships.values()
        .filter(|m| m.status == Status::Active && active.contains(m.project_id.as_str())
            && !m.subject_id.is_empty())
    {
        members.entry(m.subject_id.as_str()).or_default().insert(m.project_id.as_str());
    }
    if metric == Some("known_members") {
        // Only names already visible via the live public profile projection.
        // Never serialize the membership key or link anonymous rows across requests.
        let names = published_names(state, subject, "", now);
        for (id, projects) in members.iter().skip(offset).take(25) {
            rows.push(json!({"name":names.get(*id).filter(|n| !n.is_empty()),
                "projects":projects.len()}));
        }
    }
    value["known_members"] = json!((!active.is_empty()).then_some(members.len()));

    let readable: BTreeSet<_> = active.into_iter().filter(|id|
        authz::require_rule_capability(authority, &state.rule_editor, id, subject,
            RuleEditorCapability::RuleRead, now).is_ok()).collect();
    let mut published = 0usize;
    for rule in state.rule_editor.rules.values().filter(|rule|
        readable.contains(rule.tenant_id.as_str()) && rule.latest_state != RuleLifecycleState::Disabled
        && rule.published_version.and_then(|v| rule.versions.get(&v))
            .is_some_and(|v| v.state == RuleLifecycleState::Published && v.rule_id == rule.rule_id
                && v.tenant_id == rule.tenant_id)) {
        if metric == Some("active_rules") && published >= offset && rows.len() < 25 {
            rows.push(json!({"id":rule.rule_id,"project":rule.tenant_id,
                "version":rule.published_version}));
        }
        published += 1;
    }
    value["active_rules"] = json!((!readable.is_empty()).then_some(published));

    if metric.is_some() { return rows; }
    // Use the same live context and queue visibility checks as the support screen.
    let context = value["queue_context"].take();
    if let Some(object) = value.as_object_mut() {
        object.remove("queue_context");
    }
    let count = |input: Value| platform::read(state, subject, now, &context, &input)
        .ok().and_then(|page| page["total"].as_u64());
    let open = count(json!({"view":"QUEUE"})).and_then(|all|
        all.checked_sub(count(json!({"view":"QUEUE","state":"CLOSED"}))?));
    value["open_tickets"] = json!(open);
    rows
}

fn bot_registry(
    state: &crate::mfa::MfaState, subject: &str, now: i64, req: &Request, context: &Value,
) -> Result<Value, BrowserSessionError> {
    let denied = || BrowserSessionError::Forbidden("PLATFORM_ADMIN_DENIED");
    let rights = context["rights"].as_array().ok_or_else(denied)?;
    if context["subject_id"].as_str() != Some(subject) || !rights.iter().any(|v| v == "registry.read") {
        return Err(denied());
    }
    let history = req.binding_id.is_some() && rights.iter().any(|v| v == "audit.read");
    let offset = req.offset.unwrap_or(0) as usize;
    let mut items = Vec::new();
    let mut total = 0usize;
    for (b, mirror) in registry_bindings(state, subject, now, req.binding_id.as_deref()) {
        if req.bot_id.as_ref().is_some_and(|id| id != &b.bot_id) { continue; }
        let id = &b.id;
        total += 1;
        if total <= offset || items.len() >= 25 { continue; }
        let status = registry_binding_status(state, b, mirror);
        let aligned = status != "UNKNOWN";
        let mut row = json!({
            "binding_id":id, "bot_id":b.bot_id, "project_id":b.project_id,
            "resource_id":b.primary_resource_id, "status":status,
            "version":b.version
        });
        // Never forward raw provider strings or custody fields.
        if req.binding_id.is_some() && aligned {
            row["observation"] = json!(match mirror.external_state.as_str() {
                "OBSERVED_ONLY" => "OBSERVED_ONLY",
                "CONFIRMED" => "CONFIRMED",
                "UNVERIFIED" => "UNVERIFIED",
                _ => "UNKNOWN",
            });
        }
        if history {
            let valid = |time: i64| b.created_at > 0 && time >= b.created_at && time <= now;
            let checked = mirror.checked_at.as_deref()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|date| date.timestamp()).filter(|t| aligned && valid(*t));
            row["history"] = json!({
                "created_at":valid(b.created_at).then_some(b.created_at),
                "activated_at":b.activated_at.filter(|t| valid(*t)),
                "checked_at":checked,
                "updated_at":(aligned && valid(mirror.updated_at_secs)).then_some(mirror.updated_at_secs)
            });
        }
        items.push(row);
    }
    if req.binding_id.is_some() && items.is_empty() { return Err(denied()); }
    let next = (offset + items.len() < total).then_some(offset + items.len());
    Ok(json!({"items":items, "offset":offset, "limit":25, "next_offset":next, "total":total}))
}

impl BrowserSessionService {
    pub(super) async fn platform_admin(
        &self, body: &[u8], meta: &BrowserRequestMeta, corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        use BrowserSessionError as E;
        verify_browser_origin_and_csrf(meta, true)?;
        let policy = self.ft_access_policy()?.ok_or(E::Forbidden("FT_PROFILE_REQUIRED"))?;
        let owner = policy.owner_id().to_string();
        let req: Request = serde_json::from_slice(body)
            .map_err(|_| E::InvalidRequest("INVALID_PLATFORM_ADMIN_REQUEST"))?;
        let mutation = req.validate()?;
        let raw = meta.session_cookie.as_ref().ok_or(E::Unauthenticated("SESSION_COOKIE_REQUIRED"))?;
        let (mut uow, key) = self.open_uow_and_mac_key().await?;
        fn unavailable<T>(_: T) -> E {
            E::Unavailable("PLATFORM_ADMIN_STORAGE")
        }
        let result = async {
            let (session, _) = self.authenticate_cookie_in_uow(&mut uow, &key, raw).await?;
            if session.purpose != "STANDARD" || session.telegram_user_id.is_none()
                || (mutation && req.operation != "review" && !session.telegram_owner)
            {
                return Err(E::Forbidden("PLATFORM_ADMIN_DENIED"));
            }
            if req.operation != "audit" {
                if let Some(end) = req.until_secs {
                    if end > uow.db_utc().await.map_err(unavailable)?.value().timestamp() {
                        return Err(E::InvalidRequest("INVALID_PLATFORM_ADMIN_REQUEST"));
                    }
                }
            }
            let mut locked = mfa_store::lock_op(&mut uow).await.map_err(unavailable)?;
            let sid = session.session_id.clone();
            // verified_users guarantees subj-tg-<decimal>. With C ordering the
            // exact subject precedes all longer prefix matches on the first page.
            let exact = req.q.as_deref().filter(|q| req.operation == "users"
                && (1..=20).contains(&q.len()) && q.bytes().all(|b| b.is_ascii_digit()))
                .map(|q| format!("subj-tg-{q}"));
            let names = if let Some(q) = req.name_query.as_deref() {
                let now = uow.db_utc().await.map_err(unavailable)?.value().timestamp();
                Some(published_names(&locked.state, &session.subject_id, q, now))
            } else { None };
            let telegram = if let Some(name) = req.telegram_username.as_deref() {
                let now = uow.db_utc().await.map_err(unavailable)?.value().timestamp();
                usernames::lookup(&session.audience_bot_id, name, now)
            } else { None };
            let restriction = matches!(req.operation.as_str(),
                "user_restriction" | "restrict_user" | "unrestrict_user");
            // The project selector and related labels use the same live authority.
            // Neither staff access nor a historical ticket grants project visibility.
            let mut project_names = std::collections::BTreeMap::new();
            let payload = if req.operation == "platform_help" {
                let authority = &locked.state.authority;
                for p in authority.projects.values() {
                    if p.status != ProjectStatus::Active || crate::core_ops::ft_projects::is_archived(&locked.state, &p.id) || !(p.owner_subject_id == session.subject_id ||
                        authority.membership(&p.id, &session.subject_id)
                            .is_some_and(|m| m.status == Status::Active)) { continue; }
                    if let Some(record) = locked.state.project_team.projects.get(&p.id)
                        .filter(|t| t.id == p.id && !t.name.trim().is_empty()) {
                        project_names.insert(p.id.clone(), record.name.clone());
                    }
                }
                let projects = project_names.keys().collect::<Vec<_>>();
                json!({"request_id":req.request_id,"input":req.input,"projects":projects,"include_author":true}).to_string()
            } else if restriction {
                req.target_id.clone().ok_or(E::InvalidRequest("TARGET_REQUIRED"))?
            } else if req.telegram_username.is_some() {
                json!({"ids":telegram.iter().collect::<Vec<_>>(),"offset":req.offset.unwrap_or(0)}).to_string()
            } else if let Some(matches) = &names {
                json!({"ids":matches.keys().collect::<Vec<_>>(),"offset":req.offset.unwrap_or(0)}).to_string()
            } else if let Some(id) = &exact {
                json!({"operation":"users","q":id,"offset":0,"limit":1}).to_string()
            } else if req.history() || matches!(req.operation.as_str(), "bots" | "support" | "resource_registry" | "operations" | "connections" | "op_workspace") {
                json!({"operation":"context"}).to_string()
            } else {
                String::from_utf8(body.to_vec()).map_err(|_| E::InvalidRequest("INVALID_JSON"))?
            };
            let query = if req.operation == "platform_help" {
                "SELECT ft_platform.help_with_files($1,$2,$3::text::jsonb)"
            } else if req.rights.is_some() {
                if req.target_id.as_deref() == Some(session.subject_id.as_str()) {
                    return Err(E::Forbidden("PLATFORM_ADMIN_DENIED"));
                }
                DELEGATE_SQL
            } else if restriction {
                RESTRICTION_SQL
            } else if names.is_some() || req.telegram_username.is_some() {
                NAME_SEARCH_SQL
            } else if matches!(req.operation.as_str(), "registrations" | "project_creations" | "appointments" | "rights_changes") {
                OBJECT_HISTORY_SQL
            } else if req.metric.is_some() {
                "SELECT ft_platform.dispatch($1,$2,$3::text::jsonb)"
            } else if req.operation == "overview" {
                OVERVIEW_SQL
            } else if req.operation == "audit" && (req.audit_actor.is_some() || req.audit_target.is_some()
                || req.from_secs.is_some() || req.until_secs.is_some()) {
                FILTERED_AUDIT_SQL
            } else if req.note_ticket.is_some() {
                r#"WITH gate AS MATERIALIZED (
                    SELECT ft_platform.dispatch($1,$2,'{"operation":"context"}'::jsonb) AS ctx,
                           ft_platform.browse($1,$2,$3::text::jsonb) AS page
                )
                SELECT CASE WHEN ctx='denied' OR page='denied' THEN 'denied'
                    ELSE (page::jsonb || jsonb_build_object('queue_context',ctx::jsonb))::text END FROM gate"#
            } else if req.browse() {
                "SELECT ft_platform.browse($1,$2,$3::text::jsonb)"
            } else {
                "SELECT ft_platform.dispatch($1,$2,$3::text::jsonb)"
            };
            let data: String = uow.mfa_kernel().run(move |conn| Box::pin(async move {
                sqlx::query_scalar(query)
                    .bind(sid).bind(owner).bind(payload).fetch_one(conn).await
            })).await.map_err(|_| E::Unavailable("PLATFORM_ADMIN_STORAGE"))?;
            match data.as_str() {
                "conflict" => return Err(E::VersionConflict("PLATFORM_ADMIN_CONFLICT")),
                "denied" => return Err(E::Forbidden("PLATFORM_ADMIN_DENIED")),
                _ => {}
            }
            let mut value: Value = serde_json::from_str(&data)
                .map_err(|_| E::Unavailable("PLATFORM_ADMIN_STORAGE"))?;
            if req.operation == "platform_help" && (value.get("items").is_some() || value.get("ticket").is_some()) {
                let now = uow.db_utc().await.map_err(unavailable)?.value().timestamp();
                let names = published_names(&locked.state, &session.subject_id, "", now);
                let enrich = |row: &mut Value| {
                    let name = row["project_id"].as_str().and_then(|id| project_names.get(id));
                    row["project_name"] = json!(name);
                    // Never pass internal identity keys through to the browser.
                    if let Some(fields) = row.as_object_mut() {
                        if let Some(author) = fields.remove("_author") {
                            fields.insert("author_name".into(), json!(author.as_str().and_then(|id| names.get(id))));
                        }
                    }
                };
                if let Some(rows) = value.get_mut("items").and_then(Value::as_array_mut) {
                    for row in rows { enrich(row); }
                    value["project_names"] = json!(project_names);
                }
                if let Some(ticket) = value.get_mut("ticket") { enrich(ticket); }
            }
            if restriction {
                if !session.telegram_owner || value["subject_id"].as_str() != Some(session.subject_id.as_str()) {
                    return Err(E::Forbidden("PLATFORM_ADMIN_DENIED"));
                }
                let now = uow.db_utc().await.map_err(unavailable)?.value().timestamp();
                value = locked.state.platform_restrictions.apply(&req, &session.subject_id, now)?;
            }
            if matches!(req.operation.as_str(), "list" | "users") {
                // Enrich only server-authorized rows. Telegram usernames remain
                // exact-match only; do not reverse the signed-login index.
                let now = uow.db_utc().await.map_err(unavailable)?.value().timestamp();
                let visible = published_names(&locked.state, &session.subject_id, "", now);
                let key = if req.operation == "list" { "admins" } else { "items" };
                for row in value[key].as_array_mut().into_iter().flatten() {
                    if let Some(label) = row["subject_id"].as_str().and_then(|id| visible.get(id)) {
                        row["display_name"] = json!(label);
                    }
                }
            }
            if req.operation == "users" {
                let queue_context = value.as_object_mut().and_then(|map| map.remove("queue_context"));
                if let Some(id) = exact {
                    let offset = req.offset.unwrap_or(0);
                    let found = value["items"][0]["subject_id"].as_str() == Some(id.as_str());
                    if !found || offset != 0 {
                        value["items"] = json!([]);
                    }
                    if let Some(key) = req.note_ticket.as_ref().filter(|_| found && offset == 0) {
                        let denied = || E::Forbidden("PLATFORM_SUPPORT_DENIED");
                        let ticket = locked.state.portal.tickets.get(key)
                            .filter(|t| t.ticket_id == *key && t.author_subject_id == id && id != session.subject_id)
                            .ok_or_else(denied)?;
                        let now = uow.db_utc().await.map_err(unavailable)?.value().timestamp();
                        let context = queue_context.ok_or_else(denied)?;
                        let input = json!({"view":"CARD","tenant_id":ticket.tenant_id,"ticket_id":key});
                        let detail = crate::core_ops::portal::support::platform::read(
                            &locked.state, &session.subject_id, now, &context, &input,
                        ).map_err(|_| denied())?;
                        let card = &detail["card"];
                        value["items"][0]["staff_notes"] = json!({
                            "ticket":key, "project":ticket.tenant_id, "version":card["version"],
                            "notes":card["notes"], "can_note":card["can_note"]
                        });
                    }
                    if let Some(start) = req.links_offset.filter(|_| found && offset == 0) {
                        let now = uow.db_utc().await.map_err(unavailable)?.value().timestamp();
                        value["items"][0]["links"] = user_links(
                            &locked.state, &session.subject_id, &id, now, start,
                        );
                    }
                    if let Some(start) = req.plans_offset.or(req.tickets_offset).filter(|_| found && offset == 0) {
                        let viewer = crate::core_ops::portal::PortalContext {
                            subject_id: &session.subject_id, session_id: &session.session_id,
                            session_purpose: &session.purpose, session_expires_at_secs: session.expires_at_secs,
                            audience_bot_id: &session.audience_bot_id, locale: "ru", correlation_id: corr,
                            now_secs: uow.db_utc().await.map_err(unavailable)?.value().timestamp(),
                            idempotency_key: None, expected_version: None, security_references: None,
                        };
                        if req.tickets_offset.is_some() {
                            value["items"][0]["tickets"] = user_tickets(
                                &locked.state, &viewer, &id, &req.request_id, start,
                            );
                        } else {
                            value["items"][0]["plans"] = user_plans(
                                &locked.state, &viewer, &id, &req.request_id, start,
                            );
                        }
                    }
                    value["total"] = json!(u32::from(found));
                    value["offset"] = json!(offset);
                    value["limit"] = json!(req.limit.unwrap_or(25));
                    value["next_offset"] = Value::Null;
                }
                // Only enrich verified rows after browse has checked registry.read.
                // Private profiles and context-specific handles are outside this grant.
                let authority = &locked.state.authority;
                for row in value["items"].as_array_mut().into_iter().flatten() {
                    let Some(subject) = row["subject_id"].as_str() else { continue };
                    let name = names.as_ref().and_then(|m| m.get(subject));
                    let mut projects = authority.memberships.values()
                        .filter(|m| m.subject_id == subject && m.status == Status::Active && m.role != Role::Owner)
                        .filter_map(|m| {
                            let project = authority.projects.get(&m.project_id)?;
                            let record = locked.state.project_team.projects.get(&m.project_id)?;
                            if project.id != m.project_id || record.id != project.id
                                || crate::core_ops::ft_projects::is_archived(&locked.state, &m.project_id)
                                || project.status != ProjectStatus::Active
                                || record.status != crate::project_team::model::ProjectStatus::Active
                                || project.owner_subject_id.is_empty() || project.owner_subject_id == subject {
                                return None;
                            }
                            Some(json!({"id":project.id,"name":record.name,"role":m.role}))
                        });
                    let items: Vec<_> = projects.by_ref().take(25).collect();
                    let more = projects.next().is_some();
                    if telegram.as_deref() == Some(subject) {
                        row["telegram_username"] = json!(req.telegram_username.as_deref().map(str::to_ascii_lowercase));
                    }
                    if let Some(name) = name {
                        row["display_name"] = json!(name);
                        if let Some(q) = req.name_query.as_deref().filter(|q| q.trim().starts_with('@')) {
                            row["public_handle"] = json!(q.trim().to_ascii_lowercase());
                        }
                    }
                    row["participation"] = json!({"items":items,"more":more});
                }
            }
            // dispatch("overview") already checked registry.read. Binding access
            // additionally depends on the live grant for each individual project.
            if req.operation == "overview" {
                let now = uow.db_utc().await.map_err(unavailable)?.value().timestamp();
                let mut bots = std::collections::BTreeSet::new();
                let mut bindings = 0usize;
                let offset = req.offset.unwrap_or(0) as usize;
                let metric = req.metric.as_deref();
                let mut rows = overview_metrics(&locked.state, &session.subject_id, now,
                    &mut value, metric, offset);
                let mut problems = 0usize;
                for (binding, mirror) in registry_bindings(&locked.state, &session.subject_id, now, None) {
                    bots.insert(binding.bot_id.as_str());
                    bindings += 1;
                    if registry_binding_status(&locked.state, binding, mirror) == "UNKNOWN" {
                        if metric == Some("problem_bindings") && problems >= offset && rows.len() < 25 {
                            rows.push(json!({"id":binding.id,"project":binding.project_id}));
                        }
                        problems += 1;
                    }
                }
                let mut groups = 0usize;
                let mut channels = 0usize;
                for (resource, _) in registry_resources(&locked.state) {
                    match resource.resource_type.as_str() {
                        "GROUP" => groups += 1,
                        "CHANNEL" => channels += 1,
                        _ => continue,
                    }
                }
                value["bots"] = json!(bots.len());
                value["problem_bindings"] = json!((bindings > 0).then_some(problems));
                value["bot_bindings"] = json!(bindings);
                value["groups"] = json!(groups);
                value["channels"] = json!(channels);
                value["resources"] = json!(groups + channels);
                if let Some(key) = metric {
                    let total = value[key].as_u64().ok_or(E::Forbidden("PLATFORM_ADMIN_DENIED"))?;
                    let next = offset as u64 + rows.len() as u64;
                    value = json!({"metric":key,"offset":offset,"total":total,"items":rows,
                        "next_offset":(next < total).then_some(next)});
                }
            }
            if matches!(req.operation.as_str(), "context" | "support") {
                use crate::core_ops::portal::support::platform;
                let now = uow.db_utc().await.map_err(unavailable)?.value().timestamp();
                if req.operation == "support" {
                    let input = req.input.as_ref().ok_or(E::InvalidRequest("SUPPORT_INPUT_REQUIRED"))?;
                    value = platform::read(&locked.state, &session.subject_id, now, &value, input)
                        .map_err(|_| E::Forbidden("PLATFORM_SUPPORT_DENIED"))?;
                } else {
                    let visible = platform::available(&locked.state, &session.subject_id, now, &value);
                    value["support_available"] = json!(visible);
                }
            }
            if req.operation == "op_workspace" {
                let viewer = crate::core_ops::portal::PortalContext {
                    subject_id: &session.subject_id, session_id: &session.session_id,
                    session_purpose: &session.purpose, session_expires_at_secs: session.expires_at_secs,
                    audience_bot_id: &session.audience_bot_id, locale: "ru", correlation_id: corr,
                    now_secs: uow.db_utc().await.map_err(unavailable)?.value().timestamp(),
                    idempotency_key: None, expected_version: None, security_references: None,
                };
                let resource = req.resource_id.as_deref().ok_or(E::InvalidRequest("RESOURCE_REQUIRED"))?;
                value = op_workspace(&locked.state, &viewer, &value, resource)?;
            }
            if req.operation == "connections" {
                if value["subject_id"].as_str() != Some(session.subject_id.as_str())
                    || !value["rights"].as_array().is_some_and(|rights|
                        ["registry.read", "audit.read"].iter().all(|cap| rights.iter().any(|r| r == *cap)))
                {
                    return Err(E::Forbidden("PLATFORM_ADMIN_DENIED"));
                }
                let now = uow.db_utc().await.map_err(unavailable)?.value().timestamp();
                let state = &locked.state;
                let resources: std::collections::BTreeSet<_> = registry_resources(state)
                    .map(|(r, _)| (&r.tenant_id, &r.resource_id)).collect();
                let mut rows = Vec::new();
                for (b, mirror) in registry_bindings(state, &session.subject_id, now, None) {
                    if !resources.contains(&(&b.project_id, &b.primary_resource_id))
                        || !matches!(registry_binding_status(state, b, mirror), "ACTIVE" | "DISABLED")
                    { continue; }
                    if let Some(at) = b.activated_at.filter(|t| b.created_at > 0 && *t >= b.created_at && *t <= now) {
                        rows.push((std::cmp::Reverse(at), &b.id, &b.project_id, &b.primary_resource_id));
                    }
                }
                rows.sort_unstable();
                value = Value::Array(rows.into_iter().skip(req.offset.unwrap_or(0) as usize).take(26)
                    .map(|(at, _, project, id)| json!({"id":id,"project":project,"at_secs":at.0}))
                    .collect());
            }
            if matches!(req.operation.as_str(), "operations" | "failed_operations") {
                value = operation_registry(&locked.state, &session.subject_id, &req, &value)?;
            } else if req.history() {
                let now = uow.db_utc().await.map_err(unavailable)?.value().timestamp();
                value = activity_history(&locked.state, &session.subject_id, now, &req, &value)?;
            }
            if matches!(req.operation.as_str(), "bots" | "resource_registry") {
                let now = uow.db_utc().await.map_err(unavailable)?.value().timestamp();
                value = if req.operation == "bots" {
                    bot_registry(&locked.state, &session.subject_id, now, &req, &value)?
                } else {
                    resource_registry(&locked.state, &session.subject_id, now, &req, &value)?
                };
            }
            if matches!(req.operation.as_str(), "resources" | "timeline") {
                let project = req.project_id.as_deref().ok_or(E::InvalidRequest("PROJECT_REQUIRED"))?;
                let now = uow.db_utc().await.map_err(unavailable)?.value().timestamp();
                // UI hint only. CR-10 rechecks the project grant on every diagnostic read.
                if crate::core_ops::management_ops::subject_has_capability(
                    &locked.state.authority, &locked.state.management_ops,
                    &session.subject_id, project, None, "diagnostics.read", now,
                ) {
                    value["diagnostics_project"] = json!(project);
                }
                if req.operation == "resources" {
                    if let Some(rows) = value["items"].as_array_mut() {
                        for row in rows {
                            if row["project_id"].as_str() != Some(project) { continue; }
                            if let Some(id) = row["resource_id"].as_str() {
                                let facts = resource_facts(&locked.state, project, id, now, false);
                                row["facts"] = facts;
                            }
                        }
                    }
                }
            }
            // Only enrich the exact row returned by registry.read under this lock.
            // Project roles are informational and never grant project capabilities.
            if let (Some(offset), Some(id)) = (req.team_offset, req.project_id.as_deref()) {
                let authority = &locked.state.authority;
                if let Some(project) = authority.projects.get(id).filter(|p| p.id == id) {
                    if let Some(row) = value["items"].as_array_mut().and_then(|items| items.first_mut()) {
                        if row["project_id"].as_str() == Some(id)
                            && row["owner_subject_id"].as_str() == Some(project.owner_subject_id.as_str())
                        {
                            let mut members = authority.memberships.values()
                                .filter(|m| m.project_id == id && m.status == Status::Active)
                                .skip(offset as usize);
                            let page: Vec<_> = members.by_ref().take(25)
                                .map(|m| json!({"subject_id":m.subject_id,"role":m.role})).collect();
                            let next = members.next().and_then(|_| offset.checked_add(25));
                            row["team"] = json!({"offset":offset,"items":page,"next_offset":next});
                        }
                    }
                }
            }
            if req.operation == "context" {
                value["support_contacts"] = crate::core_ops::portal::support::support_contacts(&locked.state);
                value["support_default_timezone"] = json!(locked.state.platform_settings.defaults.timezone());
                let mut spaces = vec![json!({"kind":"personal"})];
                if value["rights"].as_array().is_some_and(|r| !r.is_empty()) {
                    spaces.push(json!({"kind":"platform"}));
                }
                let authority = &locked.state.authority;
                for project in authority.projects.values() {
                    if project.status == ProjectStatus::Active && !crate::core_ops::ft_projects::is_archived(&locked.state, &project.id) &&
                        (project.owner_subject_id == session.subject_id ||
                        authority.membership(&project.id,&session.subject_id)
                            .is_some_and(|m| m.status == Status::Active)) {
                        spaces.push(json!({"kind":"project","project_id":project.id}));
                    }
                }
                value["spaces"] = Value::Array(spaces);
            }
            // The SQL function checks staff delegation or ticket authorship.
            // Personal support writes do not require platform administrator rights.
            let help_write = req.operation == "platform_help" && matches!(
                req.input.as_ref().and_then(|i| i["action"].as_str()),
                Some("create" | "reply" | "status" | "upload" | "discard")
            );
            let completion = if mutation || help_write {
                Some(mfa_store::write_op(&mut uow,locked,"FT.platform.admin.v1",
                    fresh_id("ft-admin")?,&session.session_id).await.map_err(unavailable)?.0)
            } else { None };
            Ok((value,completion))
        }.await;
        let (value, completion) = match result {
            Ok(v) => v,
            Err(e) => { let _ = uow.rollback().await; return Err(e); }
        };
        if let Some(c) = completion {
            uow.commit_mfa(c).await.map_err(|_| E::Unavailable("PLATFORM_ADMIN_COMMIT"))?;
        } else {
            let _ = uow.rollback().await;
        }
        Ok(BrowserHttpOutcome::ok(json!({"request_id":req.request_id,"result":value,"correlation_id":corr})))
    }
}
