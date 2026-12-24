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
//! 100 events with optional exclusive before seq. Only owner can mutate.
//! grant/change require target_id (existing subject), expected_version (0 for new)
//! and unique nonempty rights from registry.read/audit.read. suspend/resume/revoke
//! use same target/version without rights. Regrant revoked with current version.
//! Success returns updated row. Replayed mutation or stale version => 409.
//! No project selector, actor, role, owner UID or authority accepted from client.
use super::*;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    request_id: String,
    operation: String,
    target_id: Option<String>,
    expected_version: Option<i64>,
    rights: Option<Vec<String>>,
    before: Option<i64>,
}

impl Request {
    fn validate(&self) -> Result<bool, BrowserSessionError> {
        let invalid = BrowserSessionError::InvalidRequest("INVALID_PLATFORM_ADMIN_REQUEST");
        let op = self.operation.as_str();
        let mutation = match op {
            "context" | "list" | "audit" => false,
            "grant" | "change" | "suspend" | "resume" | "revoke" => true,
            _ => return Err(invalid),
        };
        if !is_valid_opaque_id(&self.request_id)
            || self.before.is_some_and(|v| op != "audit" || v <= 0)
            || mutation != self.target_id.is_some()
            || mutation != self.expected_version.is_some()
            || self.expected_version.is_some_and(|v| v < 0 || v == i64::MAX)
            || self.target_id.as_deref().is_some_and(|id| !is_valid_opaque_id(id))
            || matches!(op, "grant" | "change") != self.rights.is_some()
        {
            return Err(invalid);
        }
        if let Some(r) = &self.rights {
            if !(1..=2).contains(&r.len()) || (r.len()==2 && r[0]==r[1])
                || !r.iter().all(|v| matches!(v.as_str(),"registry.read"|"audit.read"))
            {
                return Err(invalid);
            }
        }
        Ok(mutation)
    }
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
        let unavailable = |_| E::Unavailable("PLATFORM_ADMIN_STORAGE");
        let result = async {
            let (session, _) = self.authenticate_cookie_in_uow(&mut uow, &key, raw).await?;
            if session.purpose != "STANDARD" || session.telegram_user_id.is_none()
                || (mutation && !session.telegram_owner)
            {
                return Err(E::Forbidden("PLATFORM_ADMIN_DENIED"));
            }
            let locked = mfa_store::lock_op(&mut uow).await.map_err(unavailable)?;
            let sid = session.session_id.clone();
            let payload = String::from_utf8(body.to_vec()).map_err(|_| E::InvalidRequest("INVALID_JSON"))?;
            let data: String = uow.mfa_kernel().run(move |conn| Box::pin(async move {
                sqlx::query_scalar("SELECT ft_platform.dispatch($1,$2,$3::text::jsonb)")
                    .bind(sid).bind(owner).bind(payload).fetch_one(conn).await
            })).await.map_err(|_| E::Unavailable("PLATFORM_ADMIN_STORAGE"))?;
            match data.as_str() {
                "conflict" => return Err(E::VersionConflict("PLATFORM_ADMIN_CONFLICT")),
                "denied" => return Err(E::Forbidden("PLATFORM_ADMIN_DENIED")),
                _ => {}
            }
            let mut value: Value = serde_json::from_str(&data)
                .map_err(|_| E::Unavailable("PLATFORM_ADMIN_STORAGE"))?;
            if req.operation == "context" {
                let mut spaces = vec![json!({"kind":"personal"})];
                if value["rights"].as_array().is_some_and(|r| !r.is_empty()) {
                    spaces.push(json!({"kind":"platform"}));
                }
                let authority = &locked.state.authority;
                for project in authority.projects.values() {
                    if project.status == ProjectStatus::Active &&
                        (project.owner_subject_id == session.subject_id ||
                        authority.membership(&project.id,&session.subject_id)
                            .is_some_and(|m| m.status == Status::Active)) {
                        spaces.push(json!({"kind":"project","project_id":project.id}));
                    }
                }
                value["spaces"] = Value::Array(spaces);
            }
            let completion = if mutation {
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
