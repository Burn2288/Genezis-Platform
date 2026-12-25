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
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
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
    Update { request_id: String, expected_version: u64, input: Presentation },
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
            Command::Update { request_id, expected_version, input } if input.valid() =>
                (request_id, Some((expected_version, input))),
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
            if let Some((expected, input)) = update {
                if !can_edit { return Err(denied()); }
                if expected != saved.version || !(1..9_007_199_254_740_991).contains(&expected) {
                    return Err(E::VersionConflict("PLATFORM_SETTINGS_CONFLICT"));
                }
                saved.presentation = input;
                saved.version += 1;
            }
            let value = json!({"subject_id":session.subject_id,"can_edit":can_edit,"settings":saved});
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
