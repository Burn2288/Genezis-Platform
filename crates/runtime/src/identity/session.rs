//! Session data and private credential machinery. Metadata never creates authority.
//! Producer/current-store bindings are sealed and supplied by the actual owners.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Utc};
use genezis_contracts::{OpaqueId, PositiveInteger};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::fmt;

type Result<T> = std::result::Result<T, SessionError>;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionError {
    AuthorityUnavailable,
    InvalidRecord,
    InvalidCredential,
    InvalidProfile,
    Expired,
    Revoked,
    StaleGeneration,
    SourceMismatch,
    UnsupportedTransition,
    PhysicalRepresentationUnavailable,
    CryptoUnavailable,
    BindingMismatch,
    CommitNotConfirmed,
    OutputUnavailable,
}
impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SESSION:{self:?}")
    }
}
impl std::error::Error for SessionError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoredSessionState {
    Active,
    Bootstrap,
    Revoked,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionPurpose {
    Standard,
    BootstrapRestricted,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthorityClass {
    Privileged,
    Member,
    Bootstrap,
}
impl AuthorityClass {
    pub(crate) fn hard_seconds(self) -> i64 {
        match self {
            Self::Member => 604800,
            _ => 28800,
        }
    }
    pub(crate) fn idle_seconds(self) -> i64 {
        match self {
            Self::Member => 86400,
            _ => 900,
        }
    }
}
#[derive(Clone, Eq, PartialEq)]
pub enum SessionAudienceLineage {
    BotBinding {
        binding_id: OpaqueId,
        binding_epoch: PositiveInteger,
    },
    IndependentBootstrap {
        nomination_id: OpaqueId,
    },
}
#[derive(Clone, Eq, PartialEq)]
pub struct SessionEpochs {
    pub(crate) session: PositiveInteger,
    pub(crate) identity: PositiveInteger,
    pub(crate) binding: Option<PositiveInteger>,
    pub(crate) privacy: PositiveInteger,
}

/// All canonical persisted fields. This is a data row, never verified provenance.
#[derive(Clone)]
pub struct SessionRecord {
    pub(crate) id: OpaqueId,
    pub(crate) version: PositiveInteger,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) updated_at: DateTime<Utc>,
    pub(crate) tenant_id: Option<OpaqueId>,
    pub(crate) subject_id: OpaqueId,
    pub(crate) audience: String,
    pub(crate) session_epoch: PositiveInteger,
    pub(crate) expires_at: DateTime<Utc>,
    pub(crate) state: StoredSessionState,
    pub(crate) scope_kind: SessionScopeKind,
    pub(crate) global_owner_id: Option<OpaqueId>,
    pub(crate) purpose: SessionPurpose,
    pub(crate) bootstrap_nomination_id: Option<OpaqueId>,
    pub(crate) last_activity_at: DateTime<Utc>,
    pub(crate) hard_expires_at: DateTime<Utc>,
    pub(crate) inactivity_seconds: i64,
    pub(crate) authority_class: AuthorityClass,
    pub(crate) access_token_hash: [u8; 32],
    pub(crate) refresh_token_hash: [u8; 32],
    pub(crate) credential_hash_key_version: PositiveInteger,
    pub(crate) refresh_generation: PositiveInteger,
    pub(crate) identity_epoch: PositiveInteger,
    pub(crate) binding_epoch: Option<PositiveInteger>,
    pub(crate) privacy_epoch: PositiveInteger,
    pub(crate) audience_source_kind: AudienceSourceKind,
    pub(crate) audience_binding_id: Option<OpaqueId>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionScopeKind {
    Tenant,
    GlobalOwner,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AudienceSourceKind {
    BotBinding,
    IndependentBootstrap,
}
macro_rules! redacted {
    ($($t:ty),* $(,)?) => { $(impl fmt::Debug for $t {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(concat!(stringify!($t), "([REDACTED])")) }
    })* };
}
redacted!(SessionRecord, SessionEpochs, SessionAudienceLineage);
impl SessionRecord {
    pub fn id(&self) -> &OpaqueId {
        &self.id
    }
    pub fn version(&self) -> &PositiveInteger {
        &self.version
    }
    pub fn state(&self) -> StoredSessionState {
        self.state
    }
    pub fn purpose(&self) -> SessionPurpose {
        self.purpose
    }
    pub fn expires_at(&self) -> DateTime<Utc> {
        self.expires_at
    }
    pub(crate) fn epochs(&self) -> SessionEpochs {
        SessionEpochs {
            session: self.session_epoch.clone(),
            identity: self.identity_epoch.clone(),
            binding: self.binding_epoch.clone(),
            privacy: self.privacy_epoch.clone(),
        }
    }
    pub(crate) fn lineage(&self) -> Result<SessionAudienceLineage> {
        match self.audience_source_kind {
            AudienceSourceKind::BotBinding => Ok(SessionAudienceLineage::BotBinding {
                binding_id: self
                    .audience_binding_id
                    .clone()
                    .ok_or(SessionError::InvalidRecord)?,
                binding_epoch: self
                    .binding_epoch
                    .clone()
                    .ok_or(SessionError::InvalidRecord)?,
            }),
            AudienceSourceKind::IndependentBootstrap
                if self.audience_binding_id.is_none() && self.binding_epoch.is_none() =>
            {
                Ok(SessionAudienceLineage::IndependentBootstrap {
                    nomination_id: self
                        .bootstrap_nomination_id
                        .clone()
                        .ok_or(SessionError::InvalidRecord)?,
                })
            }
            _ => Err(SessionError::InvalidRecord),
        }
    }
    pub(crate) fn validate_shape(&self) -> Result<()> {
        let scope_ok = match self.scope_kind {
            SessionScopeKind::Tenant => self.tenant_id.is_some() && self.global_owner_id.is_none(),
            SessionScopeKind::GlobalOwner => {
                self.tenant_id.is_none() && self.global_owner_id.as_ref() == Some(&self.subject_id)
            }
        };
        let bootstrap = self.purpose == SessionPurpose::BootstrapRestricted;
        if !scope_ok
            || self.audience.chars().count() > 2048
            || self.created_at > self.last_activity_at
            || self.created_at > self.updated_at
            || self.last_activity_at > self.hard_expires_at
            || self.expires_at > self.hard_expires_at
            || self.inactivity_seconds != self.authority_class.idle_seconds()
            || (self.state == StoredSessionState::Bootstrap && !bootstrap)
            || (bootstrap
                && (self.scope_kind != SessionScopeKind::GlobalOwner
                    || self.bootstrap_nomination_id.is_none()
                    || self.authority_class != AuthorityClass::Bootstrap))
            || (self.state == StoredSessionState::Active && bootstrap)
            || self.privacy_epoch != self.identity_epoch
        {
            return Err(SessionError::InvalidRecord);
        }
        if self.hard_expires_at > add_seconds(self.created_at, self.authority_class.hard_seconds())?
        {
            return Err(SessionError::InvalidRecord);
        }
        self.lineage()?;
        Ok(())
    }
    pub(crate) fn check_deadlines(&self, now: DateTime<Utc>, access: bool) -> Result<()> {
        self.validate_shape()?;
        if self.state == StoredSessionState::Revoked {
            return Err(SessionError::Revoked);
        }
        if now < self.created_at
            || now < self.last_activity_at
            || now >= self.hard_expires_at
            || now >= add_seconds(self.last_activity_at, self.inactivity_seconds)?
            || (access && now >= self.expires_at)
        {
            return Err(SessionError::Expired);
        }
        Ok(())
    }
}
fn add_seconds(now: DateTime<Utc>, seconds: i64) -> Result<DateTime<Utc>> {
    now.checked_add_signed(Duration::seconds(seconds))
        .ok_or(SessionError::PhysicalRepresentationUnavailable)
}
pub(crate) fn access_deadline(
    issue: DateTime<Utc>,
    hard: DateTime<Utc>,
    last: DateTime<Utc>,
    idle: i64,
) -> Result<DateTime<Utc>> {
    Ok(add_seconds(issue, 900)?
        .min(hard)
        .min(add_seconds(last, idle)?))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CookiePurpose {
    Access,
    Refresh,
}
/// Validated syntax, not trusted production configuration. No default names.
#[derive(Clone, Eq, PartialEq)]
pub struct CookieName(String);
impl CookieName {
    pub fn parse(name: &str) -> Result<Self> {
        if name.is_empty()
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
        {
            return Err(SessionError::InvalidProfile);
        }
        Ok(Self(name.to_owned()))
    }
}
redacted!(CookieName);
/// Move-only private transport value. No Serialize/Clone/raw accessor.
pub struct PrivateCookieFrame {
    session_id: OpaqueId,
    secret: [u8; 32],
    credential_generation: PositiveInteger,
    purpose: CookiePurpose,
}
redacted!(PrivateCookieFrame);
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FrameWire {
    codec: u8,
    session_id: OpaqueId,
    secret: String,
    credential_generation: PositiveInteger,
}
fn canonical_decimal(value: &PositiveInteger) -> Result<String> {
    let text = value.to_string();
    let (digits, exp) = text
        .split_once('e')
        .ok_or(SessionError::PhysicalRepresentationUnavailable)?;
    let exp: usize = exp
        .parse()
        .map_err(|_| SessionError::PhysicalRepresentationUnavailable)?;
    let size = digits
        .len()
        .checked_add(exp)
        .ok_or(SessionError::PhysicalRepresentationUnavailable)?;
    // The fixed frame budget is a physical encoding bound, not a logical numeric cap.
    if size > 512 {
        return Err(SessionError::PhysicalRepresentationUnavailable);
    }
    Ok(format!("{digits}{}", "0".repeat(exp)))
}
fn canonical_frame(wire: &FrameWire) -> Result<Vec<u8>> {
    // Canonical key order and positive decimal number, independent of serde exponent spelling.
    let id =
        serde_json::to_string(&wire.session_id).map_err(|_| SessionError::InvalidCredential)?;
    let secret =
        serde_json::to_string(&wire.secret).map_err(|_| SessionError::InvalidCredential)?;
    Ok(format!(
        "{{\"codec\":1,\"credential_generation\":{},\"secret\":{secret},\"session_id\":{id}}}",
        canonical_decimal(&wire.credential_generation)?
    )
    .into_bytes())
}
impl PrivateCookieFrame {
    pub(crate) fn decode(encoded: &str, purpose: CookiePurpose) -> Result<Self> {
        if encoded.len() > 512 {
            return Err(SessionError::InvalidCredential);
        }
        let bytes = URL_SAFE_NO_PAD
            .decode(encoded)
            .map_err(|_| SessionError::InvalidCredential)?;
        if bytes.len() > 512 || URL_SAFE_NO_PAD.encode(&bytes) != encoded {
            return Err(SessionError::InvalidCredential);
        }
        let wire: FrameWire =
            serde_json::from_slice(&bytes).map_err(|_| SessionError::InvalidCredential)?;
        let secret = decode_secret(&wire.secret)?;
        if wire.codec != 1 || canonical_frame(&wire)? != bytes {
            return Err(SessionError::InvalidCredential);
        }
        Ok(Self {
            session_id: wire.session_id,
            secret,
            credential_generation: wire.credential_generation,
            purpose,
        })
    }
    fn encode(&self) -> Result<String> {
        let bytes = canonical_frame(&FrameWire {
            codec: 1,
            session_id: self.session_id.clone(),
            secret: URL_SAFE_NO_PAD.encode(self.secret),
            credential_generation: self.credential_generation.clone(),
        })?;
        let encoded = URL_SAFE_NO_PAD.encode(&bytes);
        if bytes.len() > 512 || encoded.len() > 512 {
            return Err(SessionError::PhysicalRepresentationUnavailable);
        }
        Ok(encoded)
    }
    fn generate(id: OpaqueId, generation: PositiveInteger, purpose: CookiePurpose) -> Result<Self> {
        let mut secret = [0; 32];
        getrandom::getrandom(&mut secret).map_err(|_| SessionError::CryptoUnavailable)?;
        Ok(Self {
            session_id: id,
            secret,
            credential_generation: generation,
            purpose,
        })
    }
}
fn decode_secret(text: &str) -> Result<[u8; 32]> {
    if text.len() != 43 {
        return Err(SessionError::InvalidCredential);
    }
    let raw = URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|_| SessionError::InvalidCredential)?;
    if URL_SAFE_NO_PAD.encode(&raw) != text {
        return Err(SessionError::InvalidCredential);
    }
    raw.try_into().map_err(|_| SessionError::InvalidCredential)
}
fn credential_mac(
    key: &[u8; 32],
    name: &CookieName,
    frame: &PrivateCookieFrame,
) -> Result<Hmac<Sha256>> {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(key).map_err(|_| SessionError::CryptoUnavailable)?;
    mac.update(match frame.purpose {
        CookiePurpose::Access => b"SESSION_ACCESS_V1\0",
        CookiePurpose::Refresh => b"SESSION_REFRESH_V1\0",
    });
    fn part(mac: &mut Hmac<Sha256>, bytes: &[u8]) -> Result<()> {
        let len = u32::try_from(bytes.len())
            .map_err(|_| SessionError::PhysicalRepresentationUnavailable)?;
        mac.update(&len.to_be_bytes());
        mac.update(bytes);
        Ok(())
    }
    part(&mut mac, name.0.as_bytes())?;
    mac.update(&[1]);
    part(&mut mac, frame.session_id.as_str().as_bytes())?;
    part(
        &mut mac,
        canonical_decimal(&frame.credential_generation)?.as_bytes(),
    )?;
    mac.update(&frame.secret);
    Ok(mac)
}
fn verify_mac(
    key: &[u8; 32],
    name: &CookieName,
    frame: &PrivateCookieFrame,
    expected: &[u8; 32],
) -> Result<()> {
    credential_mac(key, name, frame)?
        .verify_slice(expected)
        .map_err(|_| SessionError::InvalidCredential)
}

/// A sealed authentication result. The store/current-source operation will mint it;
/// the row alone and client selectors cannot construct one.
pub struct AuthenticatedSession {
    record: SessionRecord,
}
impl AuthenticatedSession {
    pub fn session_id(&self) -> &OpaqueId {
        &self.record.id
    }
    pub fn subject_id(&self) -> &OpaqueId {
        &self.record.subject_id
    }
    pub fn purpose(&self) -> SessionPurpose {
        self.record.purpose
    }
}
redacted!(AuthenticatedSession);
/// Pending changes are not committed success. Constructors remain owner-private.
pub struct VerifiedSessionChange {
    record: SessionRecord,
    kind: SessionChangeKind,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SessionChangeKind {
    Establish,
    Refresh,
    Revoke,
    ReuseRevoke,
}
redacted!(VerifiedSessionChange);
/// No header material is available before actual confirmed commit/current output.
pub struct PendingCookieDelivery {
    access: PrivateCookieFrame,
    refresh: PrivateCookieFrame,
}
redacted!(PendingCookieDelivery);
