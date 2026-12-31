//! FT.platform.admin.v1 settings_read / settings_update. Include beside platform_admin.
//! Persist Settings as #[serde(default)] MfaState.platform_settings. No provider calls.
use super::*;

#[path = "platform_module_gate.rs"]
mod platform_module_gate;
use crate::core_ops::portal::model::{PlanQuotaLimits, PlanTier};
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
    #[serde(default)]
    pub(crate) defaults: PlatformDefaults,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            access: Access::default(),
            defaults: PlatformDefaults::default(),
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

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TierCaps {
    max_rules: Option<u32>,
    max_resources: Option<u32>,
    max_exports_per_day: Option<u32>,
}

// Product defaults only. No role grants, provider actions or changes to running services.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlatformDefaults {
    pub(crate) timezone_minutes: i16,
    pub(crate) support_email: String,
    pub(crate) support_handle: String,
    pub(crate) rules_enabled: bool,
    pub(crate) spaces_enabled: bool,
    pub(crate) exports_enabled: bool,
    pub(crate) notify_tickets: bool,
    pub(crate) notify_failures: bool,
    #[serde(default)]
    tier_caps: std::collections::BTreeMap<PlanTier, TierCaps>,
    #[serde(default)]
    telegram_group: String,
    #[serde(default)]
    telegram_topic: String,
    #[serde(default)]
    pub(crate) max_projects: Option<u32>,
    pub(crate) max_rules: Option<u32>,
    pub(crate) max_resources: Option<u32>,
    pub(crate) max_exports_per_day: Option<u32>,
}

impl Default for PlatformDefaults {
    fn default() -> Self {
        Self {
            timezone_minutes: 0, support_email: String::new(), support_handle: String::new(),
            rules_enabled: true, spaces_enabled: true, exports_enabled: true,
            notify_tickets: false, notify_failures: false,
            tier_caps: Default::default(), telegram_group: String::new(), telegram_topic: String::new(),
            max_projects: None, max_rules: None, max_resources: None, max_exports_per_day: None,
        }
    }
}

impl PlatformDefaults {
    fn valid(&self) -> bool {
        let email = &self.support_email;
        let handle = &self.support_handle;
        let valid_email = email.is_empty() || (email.len() <= 254 && email.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty() && local.len() <= 64 && !local.starts_with('.') && !local.ends_with('.')
                && !local.contains("..") && local.bytes().all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
                && domain.contains('.') && domain.split('.').all(|label|
                    (1..=63).contains(&label.len()) && !label.starts_with('-') && !label.ends_with('-')
                        && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        }));
        let valid_handle = handle.is_empty() || handle.strip_prefix('@').is_some_and(|id|
            (5..=32).contains(&id.len()) && id.as_bytes()[0].is_ascii_alphabetic()
                && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'));
        let ceiling = PlanTier::Enterprise.limits();
        let group = &self.telegram_group;
        let topic = &self.telegram_topic;
        let destination_valid = (group.is_empty() && topic.is_empty()) ||
            (group.parse::<i64>().is_ok_and(|id| (-(1_i64 << 52) + 1..0).contains(&id) && id.to_string() == *group)
             && (topic.is_empty() || topic.parse::<i32>().is_ok_and(|id| id > 0 && id.to_string() == *topic)));
        destination_valid && self.tier_caps.iter().all(|(tier, caps)| {
            let base = tier.limits();
            [(caps.max_rules, base.max_rules), (caps.max_resources, base.max_resources),
                (caps.max_exports_per_day, base.max_exports_per_day)]
                .into_iter().all(|(n, max)| n.is_none_or(|v| (1..=max).contains(&v)))
        }) && valid_email && valid_handle && (-720..=840).contains(&self.timezone_minutes)
            && self.max_projects != Some(0)
            && self.timezone_minutes % 15 == 0
            && [(self.max_rules, ceiling.max_rules), (self.max_resources, ceiling.max_resources),
                (self.max_exports_per_day, ceiling.max_exports_per_day)]
                .into_iter().all(|(value, max)| value.is_none_or(|n| (1..=max).contains(&n)))
    }

    pub(crate) fn timezone(&self) -> String {
        let minutes = self.timezone_minutes.unsigned_abs();
        format!("UTC{}{:02}:{:02}", if self.timezone_minutes < 0 { "-" } else { "+" },
            minutes / 60, minutes % 60)
    }

    // Consumers must still enforce capability, plan, and operational checks.
    pub(crate) fn effective_tier(&self, tier: PlanTier) -> PlanQuotaLimits {
        let mut limits = tier.limits();
        if let Some(cap) = self.tier_caps.get(&tier) {
            if let Some(n) = cap.max_rules { limits.max_rules = limits.max_rules.min(n); }
            if let Some(n) = cap.max_resources { limits.max_resources = limits.max_resources.min(n); }
            if let Some(n) = cap.max_exports_per_day { limits.max_exports_per_day = limits.max_exports_per_day.min(n); }
        }
        self.restrict(limits)
    }

    pub(crate) fn restrict(&self, mut limits: PlanQuotaLimits) -> PlanQuotaLimits {
        if let Some(n) = self.max_resources { limits.max_resources = limits.max_resources.min(n); }
        if let Some(n) = self.max_rules { limits.max_rules = limits.max_rules.min(n); }
        if let Some(n) = self.max_exports_per_day { limits.max_exports_per_day = limits.max_exports_per_day.min(n); }
        if !self.rules_enabled { limits.max_rules = 0; }
        if !self.exports_enabled { limits.max_exports_per_day = 0; }
        limits.custom_spaces_enabled &= self.spaces_enabled;
        limits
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
    Update { request_id: String, expected_version: u64, input: Presentation, access: Option<Access>, defaults: Option<PlatformDefaults> },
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

    /// Apply after authentication and lock_op, before preflight or dispatch.
    /// A successful check only permits continuing to normal authorization.
    pub(super) fn check_ft_module(
        &self, settings: &Settings, command_id: &str,
    ) -> Result<(), BrowserSessionError> {
        if self.ft_operator_profile()? {
            settings.defaults.check_module(command_id).map_err(BrowserSessionError::Forbidden)?;
        }
        Ok(())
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
            Command::Update { request_id, expected_version, input, access, defaults }
                if input.valid() && access.as_ref().is_none_or(Access::valid)
                    && defaults.as_ref().is_none_or(PlatformDefaults::valid) =>
                (request_id, Some((expected_version, input, access, defaults))),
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
            if let Some((expected, input, access, defaults)) = update {
                if !can_edit { return Err(denied()); }
                if expected != saved.version || !(1..9_007_199_254_740_991).contains(&expected) {
                    return Err(E::VersionConflict("PLATFORM_SETTINGS_CONFLICT"));
                }
                if let Some(access) = access { saved.access = access; }
                if let Some(defaults) = defaults { saved.defaults = defaults; }
                saved.presentation = input;
                saved.version += 1;
            }
            let mut value = json!({"subject_id":session.subject_id,"can_edit":can_edit,
                "settings":{"version":saved.version,"presentation":saved.presentation,
                    "defaults":saved.defaults,"ceiling":PlanTier::Enterprise.limits()}});
            value["settings"]["ceiling"]["max_projects"] = json!(u32::MAX);
            value["settings"]["catalog"] = json!([PlanTier::Free, PlanTier::Pro, PlanTier::Enterprise]
                .map(|tier| json!({"tier":tier, "base":tier.limits(), "effective":saved.defaults.effective_tier(tier)})));
            if !can_edit {
                if let Some(d) = value["settings"]["defaults"].as_object_mut() {
                    d.remove("telegram_group");
                    d.remove("telegram_topic");
                }
            }
            if can_edit { value["settings"]["access"] = json!(&saved.access); }
            // Optional in-app summaries only. History endpoints retain independent ACLs.
            let mut sources = Vec::new();
            if rights.iter().any(|r| r == "audit.read") {
                if saved.defaults.notify_failures {
                    sources.push("failed_operations");
                }
                if saved.defaults.notify_tickets {
                    let now = uow.db_utc().await.map_err(|_| E::Unavailable("DB_CLOCK_FAILED"))?
                        .value().timestamp();
                    if crate::core_ops::portal::support::platform::available(
                        &locked.state, &session.subject_id, now, &ctx,
                    ) {
                        sources.push("ticket_history");
                    }
                }
            }
            value["notification_sources"] = json!(sources);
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
    fn r85_caps_and_destination() {
        let mut d = PlatformDefaults::default();
        d.tier_caps.insert(PlanTier::Pro, TierCaps { max_rules: Some(8), ..Default::default() });
        assert!(d.valid());
        assert_eq!(d.effective_tier(PlanTier::Pro).max_rules, 8);
        assert_eq!(d.effective_tier(PlanTier::Free), PlanTier::Free.limits());
        d.max_rules = Some(4);
        assert_eq!(d.effective_tier(PlanTier::Pro).max_rules, 4);
        d.telegram_topic = "17".into();
        assert!(!d.valid());
        d.telegram_group = "-100123".into();
        assert!(d.valid());
        d.tier_caps.get_mut(&PlanTier::Pro).unwrap().max_rules = Some(21);
        assert!(!d.valid());
    }

    #[test]
    fn defaults_never_expand_plan_limits() {
        let mut d = PlatformDefaults::default();
        assert_eq!(d.restrict(PlanTier::Free.limits()), PlanTier::Free.limits());
        d.timezone_minutes = -345;
        assert_eq!(d.timezone(), "UTC-05:45");
        d.max_rules = Some(12);
        d.max_resources = Some(1);
        d.exports_enabled = false;
        assert!(d.valid());
        let effective = d.restrict(PlanTier::Free.limits());
        assert_eq!((effective.max_rules, effective.max_resources, effective.max_exports_per_day), (2,1,0));
        d.max_rules = Some(0);
        assert!(!d.valid());
    }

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
