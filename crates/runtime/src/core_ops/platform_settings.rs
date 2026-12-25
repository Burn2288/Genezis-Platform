//! FT.platform.admin.v1 settings_read / settings_update. Include beside platform_admin.
//! Persist Settings as #[serde(default)] MfaState.platform_settings. No provider calls.
use super::*;
use crate::core_ops::telegram_platform_bot::{DEFAULT_MINI_APP_BUTTON_TEXT, DEFAULT_START_GREETING};

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Presentation {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) greeting: String,
    pub(crate) launch_label: String,
    pub(crate) default_locale: String,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    pub(crate) version: u64,
    pub(crate) presentation: Presentation,
    #[serde(default)]
    pub(crate) access: Access,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            access: Access::default(),
            presentation: Presentation {
                name: "GENEZIS".into(),
                description: String::new(),
                greeting: DEFAULT_START_GREETING.into(),
                launch_label: DEFAULT_MINI_APP_BUTTON_TEXT.into(),
                default_locale: "ru".into(),
            },
        }
    }
}

// Additional restrictions only. The mounted FT policy always applies first.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Access {
    registration_open: bool,
    closed_testing: bool,
    allowed_ids: Vec<String>,
    maintenance: bool,
    maintenance_message: String,
}

impl Default for Access {
    fn default() -> Self {
        Self {
            registration_open: true, closed_testing: false, allowed_ids: Vec::new(),
            maintenance: false, maintenance_message: String::new(),
        }
    }
}

impl Access {
    fn valid(&self) -> bool {
        let mut unique = std::collections::BTreeSet::new();
        let message = &self.maintenance_message;
        self.allowed_ids.len() <= 100 && self.allowed_ids.iter().all(|s|
            s.parse::<u64>().is_ok_and(|id| id > 0 && id.to_string() == *s && unique.insert(id)))
            && (!self.maintenance || !message.is_empty()) && message.trim() == message
            && message.encode_utf16().count() <= 512
            && !message.chars().any(|c| (c.is_control() && c != '\n')
                || matches!(c, '<' | '>' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
    }

    pub(crate) fn notice(&self) -> Option<&str> {
        (self.maintenance && self.valid()).then_some(self.maintenance_message.as_str())
    }

    fn check(&self, uid: u64, verified_owner: bool, registered: bool) -> Result<(), BrowserSessionError> {
        use BrowserSessionError as E;
        if uid == 0 || !self.valid() { return Err(E::Unavailable("PLATFORM_ACCESS_INVALID")); }
        if verified_owner { return Ok(()); }
        if self.maintenance { return Err(E::Unavailable("PLATFORM_MAINTENANCE")); }
        if self.closed_testing && !self.allowed_ids.contains(&uid.to_string()) {
            return Err(E::Forbidden("PLATFORM_CLOSED_TEST"));
        }
        if !registered && !self.registration_open {
            return Err(E::Forbidden("PLATFORM_REGISTRATION_CLOSED"));
        }
        Ok(())
    }

    // Under the admission lock, before admit_telegram_identity creates records.
    pub(crate) async fn admit_login(
        &self, uow: &mut IdentityUnitOfWork, source: &crate::identity::audience::TelegramProviderAdmission,
        policy: &crate::core_ops::ft_access::FtAccessPolicy,
    ) -> Result<(), BrowserSessionError> {
        let uid = source.user_id();
        if source.configured_owner() != policy.owner_id() || policy.authorize(uid).is_err() {
            return Err(BrowserSessionError::Forbidden("FT_ACCESS_DENIED"));
        }
        self.check(uid, uid == policy.owner_id(), true)?;
        if self.registration_open || uid == policy.owner_id() { return Ok(()); }
        let subject = source.subject_id();
        let audience = source.subject().audience().as_str().to_owned();
        let registered: bool = uow.mfa_kernel().run(move |conn| Box::pin(async move {
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM ft_platform.verified_users($1) WHERE subject_id=$2)")
                .bind(audience).bind(subject).fetch_one(conn).await
        })).await.map_err(|_| BrowserSessionError::Unavailable("PLATFORM_ACCESS_LOOKUP"))?;
        self.check(uid, false, registered)
    }
}

// Check current settings after provider verification, before remembering assurance.
pub(crate) async fn admit_session(
    uow: &mut IdentityUnitOfWork, policy: &crate::core_ops::ft_access::FtAccessPolicy, uid: u64,
) -> Result<(), BrowserSessionError> {
    policy.authorize(uid).map_err(|e| BrowserSessionError::Forbidden(e.code()))?;
    read_access(uow).await?.check(uid, uid == policy.owner_id(), true)
}

// For FT launch/maintenance responses expose only the public notice.
pub(crate) async fn maintenance_notice(uow: &mut IdentityUnitOfWork) -> Result<Option<String>, BrowserSessionError> {
    Ok(read_access(uow).await?.notice().map(str::to_owned))
}

async fn read_access(uow: &mut IdentityUnitOfWork) -> Result<Access, BrowserSessionError> {
    let raw: Option<String> = uow.mfa_kernel().run(move |conn| Box::pin(async move {
        sqlx::query_scalar("SELECT (payload#>'{platform_settings,access}')::text
            FROM dev11_mfa.state WHERE id='isolated-functional'").fetch_one(conn).await
    })).await.map_err(|_| BrowserSessionError::Unavailable("PLATFORM_ACCESS_LOOKUP"))?;
    let access: Access = raw.as_deref().map(serde_json::from_str).transpose()
        .map_err(|_| BrowserSessionError::Unavailable("PLATFORM_ACCESS_INVALID"))?.unwrap_or_default();
    if !access.valid() { return Err(BrowserSessionError::Unavailable("PLATFORM_ACCESS_INVALID")); }
    Ok(access)
}

impl Presentation {
    fn valid(&self) -> bool {
        let plain = |s: &str, limit: usize, multiline: bool| {
            s == s.trim() && s.encode_utf16().count() <= limit
                && !s.chars().any(|ch| (ch.is_control() && !(multiline && ch == '\n'))
                    || matches!(ch, '<' | '>' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        };
        !self.name.is_empty() && plain(&self.name, 64, false)
            && plain(&self.description, 512, true)
            && !self.greeting.is_empty() && plain(&self.greeting, 1024, true)
            && !self.launch_label.is_empty() && plain(&self.launch_label, 64, false)
            && matches!(self.default_locale.as_str(), "ru" | "en")
    }
}

#[derive(serde::Deserialize)]
#[serde(tag = "operation", deny_unknown_fields)]
enum Command {
    #[serde(rename = "settings_read")]
    Read { request_id: String },
    #[serde(rename = "settings_update")]
    Update { request_id: String, expected_version: u64, input: Presentation, access: Option<Access> },
}

pub(super) fn handles(body: &[u8]) -> bool {
    serde_json::from_slice::<Value>(body).is_ok_and(|v|
        matches!(v["operation"].as_str(), Some("settings_read" | "settings_update")))
}

impl BrowserSessionService {
    pub(crate) async fn start_copy(&self) -> Option<(String, String)> {
        self.ft_access_policy().ok()??;
        let (mut uow, _) = self.open_uow_and_mac_key().await.ok()?;
        let locked = mfa_store::lock_op(&mut uow).await.ok()?;
        let copy = locked.state.platform_settings.presentation.clone();
        drop(locked);
        uow.rollback().await.ok()?;
        copy.valid().then_some((copy.greeting, copy.launch_label))
    }

    pub(super) async fn platform_settings(
        &self, body: &[u8], meta: &BrowserRequestMeta, corr: &str,
    ) -> Result<BrowserHttpOutcome, BrowserSessionError> {
        use BrowserSessionError as E;
        verify_browser_origin_and_csrf(meta, true)?;
        let policy = self.ft_access_policy()?.ok_or(E::Forbidden("FT_PROFILE_REQUIRED"))?;
        let owner = policy.owner_id().to_string();
        let command: Command = serde_json::from_slice(body)
            .map_err(|_| E::InvalidRequest("INVALID_PLATFORM_SETTINGS"))?;
        let (request_id, update) = match command {
            Command::Read { request_id } => (request_id, None),
            Command::Update { request_id, expected_version, input, access }
                if input.valid() && access.as_ref().is_none_or(Access::valid) =>
                (request_id, Some((expected_version, input, access))),
            _ => return Err(E::InvalidRequest("INVALID_PLATFORM_SETTINGS")),
        };
        if !is_valid_opaque_id(&request_id) {
            return Err(E::InvalidRequest("INVALID_REQUEST_ID"));
        }
        let raw = meta.session_cookie.as_ref().ok_or(E::Unauthenticated("SESSION_COOKIE_REQUIRED"))?;
        let (mut uow, key) = self.open_uow_and_mac_key().await?;
        let result = async {
            let (session, _) = self.authenticate_cookie_in_uow(&mut uow, &key, raw).await?;
            let denied = || E::Forbidden("PLATFORM_SETTINGS_DENIED");
            if session.purpose != "STANDARD" || session.telegram_user_id.is_none() {
                return Err(denied());
            }
            let mut locked = mfa_store::lock_op(&mut uow).await
                .map_err(|_| E::Unavailable("PLATFORM_SETTINGS_STORAGE"))?;
            let sid = session.session_id.clone();
            let data: String = uow.mfa_kernel().run(move |conn| Box::pin(async move {
                sqlx::query_scalar(r#"SELECT ft_platform.dispatch($1,$2,'{"operation":"context"}'::jsonb)"#)
                    .bind(sid).bind(owner).fetch_one(conn).await
            })).await.map_err(|_| E::Unavailable("PLATFORM_SETTINGS_STORAGE"))?;
            let ctx: Value = serde_json::from_str(&data).map_err(|_| denied())?;
            let rights = ctx["rights"].as_array().ok_or_else(denied)?;
            if ctx["subject_id"].as_str() != Some(session.subject_id.as_str())
                || !rights.iter().any(|r| r == "registry.read") {
                return Err(denied());
            }
            let can_edit = session.telegram_owner && ctx["global_owner"] == true
                && rights.iter().any(|r| r == "registry.manage");
            let saved = &mut locked.state.platform_settings;
            let writing = update.is_some();
            if let Some((expected, input, access)) = update {
                if !can_edit { return Err(denied()); }
                if expected != saved.version || !(1..9_007_199_254_740_991).contains(&expected) {
                    return Err(E::VersionConflict("PLATFORM_SETTINGS_CONFLICT"));
                }
                if let Some(access) = access { saved.access = access; }
                saved.presentation = input;
                saved.version += 1;
            }
            let mut value = json!({"subject_id":session.subject_id,"can_edit":can_edit,
                "settings":{"version":saved.version,"presentation":saved.presentation}});
            if can_edit { value["settings"]["access"] = json!(&saved.access); }
            let completion = if writing {
                Some(mfa_store::write_op(&mut uow, locked, "FT.platform.settings.update",
                    fresh_id("ft-settings")?, &session.session_id).await
                    .map_err(|_| E::Unavailable("PLATFORM_SETTINGS_STORAGE"))?.0)
            } else { None };
            Ok((value, completion))
        }.await;
        let (value, completion) = match result {
            Ok(pair) => pair,
            Err(e) => { let _ = uow.rollback().await; return Err(e); }
        };
        if let Some(c) = completion {
            uow.commit_mfa(c).await.map_err(|_| E::Unavailable("PLATFORM_SETTINGS_COMMIT"))?;
        } else {
            let _ = uow.rollback().await;
        }
        Ok(BrowserHttpOutcome::ok(json!({"request_id":request_id,"result":value,"correlation_id":corr})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_gates_are_additional_and_registration_only_affects_new_identities() {
        let mut a = Access::default();
        assert!(a.check(8, false, false).is_ok());
        a.registration_open = false;
        assert!(a.check(8, false, false).is_err());
        assert!(a.check(8, false, true).is_ok());
        a.closed_testing = true;
        assert!(a.check(8, false, true).is_err());
        a.allowed_ids.push("8".into());
        assert!(a.check(8, false, true).is_ok());
        assert!(a.check(8, false, false).is_err());
        a.maintenance = true;
        assert!(!a.valid());
        a.maintenance_message = "Maintenance".into();
        assert_eq!(a.notice(), Some("Maintenance"));
        assert!(a.check(8, false, true).is_err());
        assert!(a.check(9, true, true).is_ok());
        a.allowed_ids.push("8".into());
        assert!(!a.valid());
    }
}
