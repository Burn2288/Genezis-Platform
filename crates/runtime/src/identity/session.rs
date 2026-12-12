//! Session data and private credential machinery. Metadata never creates authority.
//! Producer/current-store bindings are sealed and supplied by the actual owners.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Utc};
use genezis_contracts::{OpaqueId, PositiveInteger};
use hmac::{Hmac, Mac};
use serde::Deserialize;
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
            || self.hard_expires_at <= self.created_at
            || self.expires_at <= self.created_at
            || self.expires_at > add_seconds(self.last_activity_at, self.inactivity_seconds)?
            || self.expires_at > add_seconds(self.updated_at, 900)?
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
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameWire {
    codec: u8,
    session_id: OpaqueId,
    secret: String,
    #[serde(deserialize_with = "positive_from_raw")]
    credential_generation: PositiveInteger,
}
fn positive_from_raw<'de, D: serde::Deserializer<'de>>(
    decoder: D,
) -> std::result::Result<PositiveInteger, D::Error> {
    let raw = Box::<serde_json::value::RawValue>::deserialize(decoder)?;
    raw.get().parse().map_err(serde::de::Error::custom)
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
    // Comparison selectors only; neither getter returns bearer material.
    pub(crate) fn session_id(&self) -> &OpaqueId {
        &self.session_id
    }
    pub(crate) fn generation(&self) -> &PositiveInteger {
        &self.credential_generation
    }
    pub(crate) fn purpose(&self) -> CookiePurpose {
        self.purpose
    }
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
    let seed = Hmac::<Sha256>::new_from_slice(key).map_err(|_| SessionError::CryptoUnavailable)?;
    credential_mac_from_seed(seed, name, frame)
}
fn credential_mac_from_seed(
    mut mac: Hmac<Sha256>,
    name: &CookieName,
    frame: &PrivateCookieFrame,
) -> Result<Hmac<Sha256>> {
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
    binding: super::store::UowBinding,
    credential_purpose: CookiePurpose,
}
impl AuthenticatedSession {
    pub(super) fn from_native_current(
        current: &super::store::CurrentNativeBootstrapSession,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> Result<Self> {
        current
            .ensure_uow(uow, clock)
            .map_err(|_| SessionError::BindingMismatch)?;
        let record = current.record();
        record.check_deadlines(clock.value(), true)?;
        Ok(Self {
            record: record.clone(),
            binding: uow.binding(),
            credential_purpose: CookiePurpose::Access,
        })
    }

    pub(super) fn record_for_transition(&self) -> &SessionRecord {
        &self.record
    }

    /// Only the sealed, current Telegram store proof can enter this access path.
    pub(super) fn from_current_telegram(
        current: super::store::CurrentTelegramSession,
        uow: &super::store::IdentityUnitOfWork,
        clock: &super::store::DbUtc,
    ) -> Result<Self> {
        current
            .ensure_uow(uow, clock)
            .map_err(|_| SessionError::BindingMismatch)?;
        let record = current.record();
        record.validate_shape()?;
        record.check_deadlines(clock.value(), true)?;
        if record.purpose != SessionPurpose::Standard || record.state != StoredSessionState::Active
        {
            return Err(SessionError::InvalidCredential);
        }
        Ok(Self {
            record: record.clone(),
            binding: uow.binding(),
            credential_purpose: CookiePurpose::Access,
        })
    }

    pub(crate) fn bootstrap_nomination_id(&self) -> Option<&OpaqueId> {
        self.record.bootstrap_nomination_id.as_ref()
    }
    pub(crate) fn mfa_not_after(&self) -> DateTime<Utc> {
        self.record.expires_at
    }
    pub(crate) fn matches_mfa_uow(&self, uow: &super::store::IdentityUnitOfWork) -> bool {
        uow.matches_binding(&self.binding)
    }
    pub fn session_id(&self) -> &OpaqueId {
        &self.record.id
    }
    pub fn subject_id(&self) -> &OpaqueId {
        &self.record.subject_id
    }
    pub fn purpose(&self) -> SessionPurpose {
        self.record.purpose
    }
    pub(crate) fn scope_kind(&self) -> SessionScopeKind {
        self.record.scope_kind
    }
    pub(crate) fn tenant_id(&self) -> Option<&OpaqueId> {
        self.record.tenant_id.as_ref()
    }
    pub(crate) fn global_owner_id(&self) -> Option<&OpaqueId> {
        self.record.global_owner_id.as_ref()
    }
    pub(crate) fn audience(&self) -> &str {
        &self.record.audience
    }
    pub(crate) fn epochs(&self) -> SessionEpochs {
        self.record.epochs()
    }
    pub(crate) fn version(&self) -> &PositiveInteger {
        &self.record.version
    }
    pub(crate) fn generation(&self) -> &PositiveInteger {
        &self.record.refresh_generation
    }
    pub(crate) fn credential_purpose(&self) -> CookiePurpose {
        self.credential_purpose
    }
}
redacted!(AuthenticatedSession);
/// Pending changes are not committed success. Constructors remain owner-private.
pub struct VerifiedSessionChange {
    basis: CommitCredentialBasis,
    record: SessionRecord,
    kind: SessionChangeKind,
    binding: super::store::UowBinding,
    expected_version: Option<PositiveInteger>,
    refresh_use: Option<SessionRefreshUse>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SessionChangeKind {
    ProjectTransition,
    Establish,
    Refresh,
    Revoke,
    ReuseRevoke,
}
// Minted only by the actual successful source/credential verification paths.
#[derive(Clone, Copy)]
enum CommitCredentialBasis {
    ProjectTransition { not_after: DateTime<Utc> },
    VerifiedEstablish,
    Access,
    CurrentRefresh,
    ConsumedRefresh,
}
redacted!(VerifiedSessionChange);
/// No header material is available before actual confirmed commit/current output.
pub struct PendingCookieDelivery {
    access: PrivateCookieFrame,
    refresh: PrivateCookieFrame,
    binding: super::store::UowBinding,
    version: PositiveInteger,
    operation: super::store::SessionOperation,
}
redacted!(PendingCookieDelivery);

#[cfg(test)]
mod tests {
    use super::*;
    fn n(v: &str) -> PositiveInteger {
        v.parse().unwrap()
    }
    fn id(v: &str) -> OpaqueId {
        v.to_owned().try_into().unwrap()
    }
    fn now() -> DateTime<Utc> {
        "2026-12-03T10:00:00Z".parse().unwrap()
    }
    fn frame(p: CookiePurpose) -> PrivateCookieFrame {
        PrivateCookieFrame {
            session_id: id("synthetic-session"),
            secret: [0x42; 32],
            credential_generation: n("1"),
            purpose: p,
        }
    }
    fn name() -> CookieName {
        CookieName::parse("__Host-synthetic-access").unwrap()
    }
    pub(super) fn row() -> SessionRecord {
        let t = now();
        SessionRecord {
            id: id("synthetic-session"),
            version: n("1"),
            created_at: t,
            updated_at: t,
            tenant_id: Some(id("synthetic-tenant")),
            subject_id: id("synthetic-identity"),
            audience: "synthetic-audience".to_owned(),
            session_epoch: n("1"),
            expires_at: t + Duration::seconds(900),
            state: StoredSessionState::Active,
            scope_kind: SessionScopeKind::Tenant,
            global_owner_id: None,
            purpose: SessionPurpose::Standard,
            bootstrap_nomination_id: None,
            last_activity_at: t,
            hard_expires_at: t + Duration::hours(8),
            inactivity_seconds: 900,
            authority_class: AuthorityClass::Privileged,
            access_token_hash: [0; 32],
            refresh_token_hash: [1; 32],
            credential_hash_key_version: n("1"),
            refresh_generation: n("1"),
            identity_epoch: n("1"),
            binding_epoch: Some(n("1")),
            privacy_epoch: n("1"),
            audience_source_kind: AudienceSourceKind::BotBinding,
            audience_binding_id: Some(id("synthetic-binding")),
        }
    }
    #[test]
    fn private_codec_roundtrip_and_canonical_number() {
        let mut f = frame(CookiePurpose::Access);
        f.credential_generation = n("1e2");
        let wire = f.encode().unwrap();
        let decoded = PrivateCookieFrame::decode(&wire, CookiePurpose::Access).unwrap();
        assert_eq!(decoded.credential_generation, n("100"));
        assert_eq!(decoded.secret, f.secret);
        let raw = String::from_utf8(URL_SAFE_NO_PAD.decode(wire).unwrap()).unwrap();
        assert!(raw.contains("\"credential_generation\":100"));
    }
    #[test]
    fn codec_rejects_duplicates_extras_padding_trailing_bits_and_noncanonical_json() {
        let wire = frame(CookiePurpose::Access).encode().unwrap();
        let raw = String::from_utf8(URL_SAFE_NO_PAD.decode(&wire).unwrap()).unwrap();
        for text in [
            raw.replacen("{", "{\"codec\":1,", 1),
            raw.replacen("{", "{\"extra\":1,", 1),
            format!("{raw} "),
            raw.replace("\"codec\":1", "\"codec\":2"),
            raw.replace(
                "\"credential_generation\":1",
                "\"credential_generation\":1e0",
            ),
            raw.replace("\"credential_generation\":1", "\"credential_generation\":0"),
        ] {
            assert!(
                PrivateCookieFrame::decode(&URL_SAFE_NO_PAD.encode(text), CookiePurpose::Access)
                    .is_err()
            );
        }
        assert!(PrivateCookieFrame::decode(&(wire + "="), CookiePurpose::Access).is_err());
        let secret = URL_SAFE_NO_PAD.encode([0u8; 32]);
        let mut bad = secret.clone();
        bad.pop();
        bad.push('B');
        assert!(decode_secret(&bad).is_err());
        assert_eq!(decode_secret(&secret).unwrap(), [0; 32]);
    }
    #[test]
    fn codec_budget_and_huge_logical_generation_fail_without_truncation() {
        assert!(PrivateCookieFrame::decode(&"A".repeat(513), CookiePurpose::Access).is_err());
        let mut f = frame(CookiePurpose::Access);
        f.credential_generation = n("1e999999999999999999");
        assert_eq!(
            f.encode().unwrap_err(),
            SessionError::PhysicalRepresentationUnavailable
        );
        assert_eq!(canonical_decimal(&n("100e2")).unwrap(), "10000");
    }
    #[test]
    fn mac_binds_purpose_name_id_generation_secret_and_key() {
        let f = frame(CookiePurpose::Access);
        let key = [7; 32];
        let digest: [u8; 32] = credential_mac(&key, &name(), &f)
            .unwrap()
            .finalize()
            .into_bytes()
            .into();
        verify_mac(&key, &name(), &f, &digest).unwrap();
        assert!(verify_mac(&[8; 32], &name(), &f, &digest).is_err());
        assert!(
            verify_mac(
                &key,
                &CookieName::parse("__Host-synthetic-refresh").unwrap(),
                &f,
                &digest
            )
            .is_err()
        );
        for edit in 0..4 {
            let mut changed = frame(CookiePurpose::Access);
            match edit {
                0 => changed.purpose = CookiePurpose::Refresh,
                1 => changed.session_id = id("other"),
                2 => changed.credential_generation = n("2"),
                _ => changed.secret[0] ^= 1,
            };
            assert!(verify_mac(&key, &name(), &changed, &digest).is_err());
        }
        assert!(CookieName::parse("bad;name").is_err());
        assert!(CookieName::parse("").is_err());
    }
    #[test]
    fn codec_v1_matches_independent_length_framed_hmac() {
        let f = frame(CookiePurpose::Access);
        let mut reference = Hmac::<Sha256>::new_from_slice(&[7; 32]).unwrap();
        let mut bytes = b"SESSION_ACCESS_V1\0".to_vec();
        for part in [name().0.as_bytes()] {
            bytes.extend_from_slice(&(part.len() as u32).to_be_bytes());
            bytes.extend_from_slice(part);
        }
        bytes.push(1);
        for part in [f.session_id.as_str().as_bytes(), b"1"] {
            bytes.extend_from_slice(&(part.len() as u32).to_be_bytes());
            bytes.extend_from_slice(part);
        }
        bytes.extend_from_slice(&[0x42; 32]);
        reference.update(&bytes);
        assert_eq!(
            credential_mac(&[7; 32], &name(), &f)
                .unwrap()
                .finalize()
                .into_bytes(),
            reference.finalize().into_bytes()
        );
    }
    #[test]
    fn csprng_generates_distinct_access_refresh_and_roundtrips() {
        let a =
            PrivateCookieFrame::generate(id("synthetic"), n("1"), CookiePurpose::Access).unwrap();
        let b =
            PrivateCookieFrame::generate(id("synthetic"), n("1"), CookiePurpose::Refresh).unwrap();
        assert!(a.secret != b.secret, "private credential collision");
        assert!(
            PrivateCookieFrame::decode(&a.encode().unwrap(), CookiePurpose::Access)
                .unwrap()
                .secret
                == a.secret,
            "private credential roundtrip mismatch"
        );
    }
    #[test]
    fn class_deadlines_have_exact_exclusive_boundaries_and_no_hard_renewal() {
        let mut r = row();
        r.check_deadlines(now() + Duration::seconds(899), true)
            .unwrap();
        assert_eq!(
            r.check_deadlines(now() + Duration::seconds(900), true),
            Err(SessionError::Expired)
        );
        r.last_activity_at = r.hard_expires_at - Duration::seconds(1);
        r.updated_at = r.last_activity_at;
        r.expires_at = r.hard_expires_at;
        assert_eq!(
            r.check_deadlines(r.hard_expires_at, true),
            Err(SessionError::Expired)
        );
        assert_eq!(
            access_deadline(
                now() + Duration::hours(7) + Duration::seconds(3599),
                r.hard_expires_at,
                r.last_activity_at,
                900
            )
            .unwrap(),
            r.hard_expires_at
        );
        assert_eq!(AuthorityClass::Member.hard_seconds(), 604800);
        assert_eq!(AuthorityClass::Member.idle_seconds(), 86400);
        assert_eq!(AuthorityClass::Bootstrap.hard_seconds(), 28800);
    }
    #[test]
    fn row_scope_lineage_revocation_and_bootstrap_are_not_public_state_aliases() {
        let mut r = row();
        r.state = StoredSessionState::Revoked;
        assert_eq!(r.check_deadlines(now(), true), Err(SessionError::Revoked));
        r.state = StoredSessionState::Active;
        r.global_owner_id = Some(id("x"));
        assert!(r.validate_shape().is_err());
        r.global_owner_id = None;
        r.binding_epoch = None;
        assert!(r.validate_shape().is_err());
        r.audience_source_kind = AudienceSourceKind::IndependentBootstrap;
        r.audience_binding_id = None;
        r.bootstrap_nomination_id = Some(id("nomination"));
        r.validate_shape().unwrap();
        r.purpose = SessionPurpose::BootstrapRestricted;
        r.state = StoredSessionState::Bootstrap;
        r.scope_kind = SessionScopeKind::GlobalOwner;
        r.tenant_id = None;
        r.global_owner_id = Some(r.subject_id.clone());
        r.authority_class = AuthorityClass::Bootstrap;
        r.validate_shape().unwrap();
        r.state = StoredSessionState::Active;
        assert_eq!(r.validate_shape(), Err(SessionError::InvalidRecord));
    }
    #[test]
    fn stored_member_access_cannot_use_idle_window_as_access_ttl() {
        let mut r = row();
        r.authority_class = AuthorityClass::Member;
        r.inactivity_seconds = 86400;
        r.hard_expires_at = r.created_at + Duration::days(7);
        r.expires_at = r.updated_at + Duration::seconds(901);
        assert_eq!(r.validate_shape(), Err(SessionError::InvalidRecord));
        r.expires_at = r.updated_at + Duration::seconds(900);
        r.validate_shape().unwrap();
    }
    #[test]
    fn privacy_epoch_is_identity_alias_not_profile_and_clock_rollback_denies() {
        let mut r = row();
        r.privacy_epoch = n("2");
        assert_eq!(r.validate_shape(), Err(SessionError::InvalidRecord));
        r.privacy_epoch = n("1");
        assert_eq!(
            r.check_deadlines(now() - Duration::seconds(1), true),
            Err(SessionError::Expired)
        );
    }
    #[test]
    fn debug_redacts_records_keys_and_cookie_material() {
        let f = frame(CookiePurpose::Access);
        let r = row();
        let text = format!("{f:?}{r:?}{:?}{:?}", r.epochs(), name());
        for private in [
            "synthetic-session",
            "synthetic-identity",
            "synthetic-audience",
            &URL_SAFE_NO_PAD.encode([0x42; 32]),
        ] {
            assert!(!text.contains(private));
        }
        assert!(text.contains("REDACTED"));
    }
}

// The following adapters consume the real published S1/S2/S4 owner types.
use super::{
    audience::{BoundBootstrapSubject, SourceProvenance, TrustedSessionIngress},
    principal::{IdentityState, ProviderBindingState, ResolvedSubject, positive_to_pg_i64},
    store::{
        CookieConfiguration, CookiePreflight, CurrentSources, DbUtc, IdentityUnitOfWork,
        LockedRefreshUse, LockedSessionRows, SessionCommitReceipt, SessionOperation, UowBinding,
    },
};
#[cfg(target_os = "linux")]
use crate::secret_resolver::SecretResolver;

fn opaque(value: &str) -> Result<OpaqueId> {
    value
        .to_owned()
        .try_into()
        .map_err(|_| SessionError::InvalidRecord)
}
fn positive(value: i64) -> Result<PositiveInteger> {
    if value < 1 {
        return Err(SessionError::InvalidRecord);
    }
    value
        .to_string()
        .parse()
        .map_err(|_| SessionError::InvalidRecord)
}
fn increment(value: &PositiveInteger) -> Result<PositiveInteger> {
    let next = positive_to_pg_i64(value)
        .map_err(|_| SessionError::PhysicalRepresentationUnavailable)?
        .checked_add(1)
        .ok_or(SessionError::PhysicalRepresentationUnavailable)?;
    positive(next)
}
fn hash_bytes(value: &str) -> Result<[u8; 32]> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(SessionError::InvalidRecord);
    }
    let mut out = [0; 32];
    for (i, pair) in value.as_bytes().chunks_exact(2).enumerate() {
        let h = |b: u8| if b <= b'9' { b - b'0' } else { b - b'a' + 10 };
        out[i] = (h(pair[0]) << 4) | h(pair[1]);
    }
    Ok(out)
}
impl SessionRecord {
    pub(crate) fn from_locked(locked: &LockedSessionRows) -> Result<Self> {
        let r = locked.row();
        let row = Self {
            id: opaque(&r.id)?,
            version: positive(r.version)?,
            created_at: r.created_at,
            updated_at: r.updated_at,
            tenant_id: r.tenant_id.as_deref().map(opaque).transpose()?,
            subject_id: opaque(&r.subject_id)?,
            audience: r.audience.clone(),
            session_epoch: positive(r.session_epoch)?,
            expires_at: r.expires_at,
            state: match r.state.as_str() {
                "ACTIVE" => StoredSessionState::Active,
                "BOOTSTRAP" => StoredSessionState::Bootstrap,
                "REVOKED" => StoredSessionState::Revoked,
                _ => return Err(SessionError::InvalidRecord),
            },
            scope_kind: match r.scope_kind.as_str() {
                "TENANT" => SessionScopeKind::Tenant,
                "GLOBAL_OWNER" => SessionScopeKind::GlobalOwner,
                _ => return Err(SessionError::InvalidRecord),
            },
            global_owner_id: r.global_owner_id.as_deref().map(opaque).transpose()?,
            purpose: match r.purpose.as_str() {
                "STANDARD" => SessionPurpose::Standard,
                "BOOTSTRAP_RESTRICTED" => SessionPurpose::BootstrapRestricted,
                _ => return Err(SessionError::InvalidRecord),
            },
            bootstrap_nomination_id: r
                .bootstrap_nomination_id
                .as_deref()
                .map(opaque)
                .transpose()?,
            last_activity_at: r.last_activity_at,
            hard_expires_at: r.hard_expires_at,
            inactivity_seconds: r.inactivity_seconds,
            authority_class: match r.authority_class.as_str() {
                "PRIVILEGED" => AuthorityClass::Privileged,
                "MEMBER" => AuthorityClass::Member,
                "BOOTSTRAP" => AuthorityClass::Bootstrap,
                _ => return Err(SessionError::InvalidRecord),
            },
            access_token_hash: hash_bytes(&r.access_token_hash)?,
            refresh_token_hash: hash_bytes(&r.refresh_token_hash)?,
            credential_hash_key_version: positive(r.credential_hash_key_version)?,
            refresh_generation: positive(r.refresh_generation)?,
            identity_epoch: positive(r.identity_epoch)?,
            binding_epoch: r.binding_epoch.map(positive).transpose()?,
            privacy_epoch: positive(r.privacy_epoch)?,
            audience_source_kind: match r.audience_source_kind.as_str() {
                "BOT_BINDING" => AudienceSourceKind::BotBinding,
                "INDEPENDENT_BOOTSTRAP" => AudienceSourceKind::IndependentBootstrap,
                _ => return Err(SessionError::InvalidRecord),
            },
            audience_binding_id: r.audience_binding_id.as_deref().map(opaque).transpose()?,
        };
        row.validate_shape()?;
        Ok(row)
    }
}

/// Trusted production configuration is absent. No default profile/names/key route.
pub fn require_production_session_source() -> Result<std::convert::Infallible> {
    Err(SessionError::AuthorityUnavailable)
}
/// Move-only operation HMAC service prepared BEFORE opening SQL UOW/locks.
/// The resolver borrow fences changes through this resolver until operation end;
/// actual source/config/current authority checks remain mandatory on every use.
#[cfg(target_os = "linux")]
pub(crate) struct PreparedSessionMac<'operation> {
    preflight: CookiePreflight,
    access: CookieName,
    refresh: CookieName,
    seed: Hmac<Sha256>,
    _resolver: &'operation mut SecretResolver,
}
#[cfg(target_os = "linux")]
impl fmt::Debug for PreparedSessionMac<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PreparedSessionMac([REDACTED])")
    }
}
#[cfg(target_os = "linux")]
impl<'operation> PreparedSessionMac<'operation> {
    pub(crate) fn prepare(
        preflight: CookiePreflight,
        resolver: &'operation mut SecretResolver,
    ) -> Result<Self> {
        if !matches!(
            preflight.profile_id(),
            "DEV10_ISOLATED_CODEC_V1" | "BOOTSTRAP_TELEGRAM_V2_CODEC_V1"
        ) || preflight.key_ref().version() != preflight.key_version()
        {
            return Err(SessionError::InvalidProfile);
        }
        let access = CookieName::parse(preflight.access_name())?;
        let refresh = CookieName::parse(preflight.refresh_name())?;
        if access == refresh {
            return Err(SessionError::InvalidProfile);
        }
        let value = resolver
            .resolve(preflight.key_ref(), &preflight.authority_epoch())
            .map_err(|_| SessionError::AuthorityUnavailable)?;
        let seed = value.expose(|text| {
            let key = decode_secret(text).map_err(|_| SessionError::InvalidProfile)?;
            Hmac::<Sha256>::new_from_slice(&key).map_err(|_| SessionError::CryptoUnavailable)
        })?;
        drop(value);
        Ok(Self {
            preflight,
            access,
            refresh,
            seed,
            _resolver: resolver,
        })
    }
    pub(crate) fn preflight(&self) -> &CookiePreflight {
        &self.preflight
    }
    pub(crate) fn check_configuration(
        &self,
        config: &CookieConfiguration,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
        ingress: &TrustedSessionIngress,
    ) -> Result<()> {
        if !uow.matches_binding(config.binding())
            || !uow.matches_binding(clock.binding())
            || !self.preflight.matches_configuration(config)
            || self.preflight.key_ref() != config.key_ref()
            || config.audience() != ingress.audience()
            || !(ingress.provenance() == SourceProvenance::IsolatedNonProduction
                || ingress.is_verified_bootstrap_source())
        {
            return Err(SessionError::SourceMismatch);
        }
        ingress
            .ensure_current(clock.value())
            .map_err(|_| SessionError::SourceMismatch)
    }
    fn version(&self) -> &PositiveInteger {
        self.preflight.key_version()
    }
    fn name(&self, purpose: CookiePurpose) -> &CookieName {
        match purpose {
            CookiePurpose::Access => &self.access,
            CookiePurpose::Refresh => &self.refresh,
        }
    }
    fn mac(&self, frame: &PrivateCookieFrame) -> Result<Hmac<Sha256>> {
        credential_mac_from_seed(self.seed.clone(), self.name(frame.purpose), frame)
    }
    fn verify(
        &self,
        frame: &PrivateCookieFrame,
        hash: &[u8; 32],
        version: &PositiveInteger,
    ) -> Result<()> {
        if self.version() != version {
            return Err(SessionError::StaleGeneration);
        }
        self.mac(frame)?
            .verify_slice(hash)
            .map_err(|_| SessionError::InvalidCredential)
    }
    fn pair(
        &self,
        id: &OpaqueId,
        generation: &PositiveInteger,
    ) -> Result<(PrivateCookieFrame, PrivateCookieFrame, [u8; 32], [u8; 32])> {
        let access =
            PrivateCookieFrame::generate(id.clone(), generation.clone(), CookiePurpose::Access)?;
        let refresh =
            PrivateCookieFrame::generate(id.clone(), generation.clone(), CookiePurpose::Refresh)?;
        access.encode()?;
        refresh.encode()?;
        let a = self.mac(&access)?.finalize().into_bytes().into();
        let r = self.mac(&refresh)?.finalize().into_bytes().into();
        Ok((access, refresh, a, r))
    }
}
fn same_transaction(
    uow: &IdentityUnitOfWork,
    sources: &CurrentSources,
    clock: &DbUtc,
) -> Result<()> {
    if !uow.matches_binding(sources.binding())
        || !uow.matches_binding(clock.binding())
        || clock.value() < sources.now()
    {
        return Err(SessionError::BindingMismatch);
    }
    Ok(())
}
fn check_current(
    row: &SessionRecord,
    sources: &CurrentSources,
    clock: &DbUtc,
    ingress: &TrustedSessionIngress,
) -> Result<()> {
    if !sources.binding().matches(clock.binding()) || clock.value() < sources.now() {
        return Err(SessionError::BindingMismatch);
    }
    ingress
        .ensure_current(clock.value())
        .map_err(|_| SessionError::SourceMismatch)?;
    if ingress.audience() != sources.audience() || row.audience != sources.audience().as_str() {
        return Err(SessionError::SourceMismatch);
    }
    let identity = sources
        .identity()
        .ok_or(SessionError::AuthorityUnavailable)?;
    let binding = sources
        .provider_binding()
        .ok_or(SessionError::AuthorityUnavailable)?;
    if identity.state() != IdentityState::Established
        || identity.id().as_str() != row.subject_id.as_str()
        || identity.epoch().value() != &row.identity_epoch
        || row.privacy_epoch != row.identity_epoch
        || binding.identity_id() != identity.id()
        || binding.state() != ProviderBindingState::Verified
        || binding.tuple() != sources.tuple()
    {
        return Err(SessionError::SourceMismatch);
    }
    match row.lineage()? {
        SessionAudienceLineage::BotBinding {
            binding_id,
            binding_epoch,
        } => {
            if sources.audience().application_binding()
                != Some((binding_id.as_str(), &binding_epoch))
            {
                return Err(SessionError::SourceMismatch);
            }
        }
        SessionAudienceLineage::IndependentBootstrap { .. } => {
            if !sources.audience().is_bootstrap() {
                return Err(SessionError::SourceMismatch);
            }
        }
    }
    Ok(())
}
#[cfg(target_os = "linux")]
fn authenticate(
    uow: &IdentityUnitOfWork,
    sources: &CurrentSources,
    locked: &LockedSessionRows,
    clock: &DbUtc,
    ingress: &TrustedSessionIngress,
    frame: &PrivateCookieFrame,
    service: &PreparedSessionMac<'_>,
    config: &CookieConfiguration,
) -> Result<AuthenticatedSession> {
    same_transaction(uow, sources, clock)?;
    service.check_configuration(config, uow, clock, ingress)?;
    if !uow.matches_binding(locked.binding()) {
        return Err(SessionError::BindingMismatch);
    }
    let row = SessionRecord::from_locked(locked)?;
    row.check_deadlines(clock.value(), frame.purpose == CookiePurpose::Access)?;
    check_current(&row, sources, clock, ingress)?;
    if frame.session_id != row.id || frame.credential_generation != row.refresh_generation {
        return Err(SessionError::StaleGeneration);
    }
    let hash = match frame.purpose {
        CookiePurpose::Access => &row.access_token_hash,
        CookiePurpose::Refresh => &row.refresh_token_hash,
    };
    service.verify(frame, hash, &row.credential_hash_key_version)?;
    Ok(AuthenticatedSession {
        record: row,
        binding: uow.binding(),
        credential_purpose: frame.purpose,
    })
}
#[cfg(target_os = "linux")]
pub(crate) fn authenticate_access(
    uow: &IdentityUnitOfWork,
    sources: &CurrentSources,
    locked: &LockedSessionRows,
    clock: &DbUtc,
    ingress: &TrustedSessionIngress,
    frame: &PrivateCookieFrame,
    service: &PreparedSessionMac<'_>,
    config: &CookieConfiguration,
) -> Result<AuthenticatedSession> {
    if frame.purpose != CookiePurpose::Access {
        return Err(SessionError::InvalidCredential);
    }
    authenticate(uow, sources, locked, clock, ingress, frame, service, config)
}

/// Immutable consumed-refresh metadata. Never a bearer/permit/authority witness.
#[derive(Clone)]
pub(crate) struct SessionRefreshUse {
    pub(crate) session_id: OpaqueId,
    pub(crate) generation: PositiveInteger,
    pub(crate) token_hash: [u8; 32],
    pub(crate) hash_key_version: PositiveInteger,
    pub(crate) request_key_digest: [u8; 32],
    pub(crate) request_payload_digest: [u8; 32],
    pub(crate) result_generation: PositiveInteger,
    pub(crate) used_at: DateTime<Utc>,
    pub(crate) expires_at: DateTime<Utc>,
}
redacted!(SessionRefreshUse);
impl VerifiedSessionChange {
    pub(crate) fn record(&self) -> &SessionRecord {
        &self.record
    }
    pub(crate) fn binding(&self) -> &UowBinding {
        &self.binding
    }
    pub(crate) fn expected_version(&self) -> Option<&PositiveInteger> {
        self.expected_version.as_ref()
    }
    pub(crate) fn refresh_use(&self) -> Option<&SessionRefreshUse> {
        self.refresh_use.as_ref()
    }
    pub(crate) fn operation(&self) -> SessionOperation {
        match self.kind {
            SessionChangeKind::Establish => {
                if self.record.purpose == SessionPurpose::BootstrapRestricted {
                    SessionOperation::BootstrapConsume
                } else {
                    SessionOperation::Establish
                }
            }
            SessionChangeKind::Refresh => SessionOperation::Refresh,
            SessionChangeKind::ProjectTransition => SessionOperation::ProjectTransition,
            _ => SessionOperation::Revoke,
        }
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn plan_bootstrap_establish(
    uow: &IdentityUnitOfWork,
    resolved: &ResolvedSubject,
    source: &BoundBootstrapSubject,
    sources: &CurrentSources,
    clock: &DbUtc,
    ingress: &TrustedSessionIngress,
    service: &PreparedSessionMac<'_>,
    config: &CookieConfiguration,
) -> Result<(VerifiedSessionChange, PendingCookieDelivery)> {
    same_transaction(uow, sources, clock)?;
    service.check_configuration(config, uow, clock, ingress)?;
    if !resolved.matches_uow(&uow.binding())
        || resolved.audience() != sources.audience()
        || source.subject().audience() != resolved.audience()
        || ingress.audience() != resolved.audience()
        || source.reserved_identity_id() != resolved.identity_id().as_str()
        || resolved.provenance() != ingress.provenance()
    {
        return Err(SessionError::BindingMismatch);
    }
    source
        .ensure_current(clock.value())
        .map_err(|_| SessionError::SourceMismatch)?;
    source
        .subject()
        .ensure_ingress(ingress, clock.value())
        .map_err(|_| SessionError::SourceMismatch)?;
    ingress
        .ensure_current(clock.value())
        .map_err(|_| SessionError::SourceMismatch)?;
    if resolved.provider_binding().tuple() != sources.tuple()
        || resolved.source_context() != source.subject().context_id()
    {
        return Err(SessionError::SourceMismatch);
    }
    if clock.value() >= resolved.expires_at() {
        return Err(SessionError::Expired);
    }
    let mut raw = [0; 32];
    getrandom::getrandom(&mut raw).map_err(|_| SessionError::CryptoUnavailable)?;
    let id = opaque(&format!(
        "session-{}",
        raw.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))?;
    let generation = positive(1)?;
    let (access, refresh, ah, rh) = service.pair(&id, &generation)?;
    let now = clock.value();
    let hard = add_seconds(now, 28800)?;
    let subject = opaque(resolved.identity_id().as_str())?;
    let epoch = resolved.identity_epoch().value().clone();
    let row = SessionRecord {
        id: id.clone(),
        version: positive(1)?,
        created_at: now,
        updated_at: now,
        tenant_id: None,
        subject_id: subject.clone(),
        audience: resolved.audience().as_str().to_owned(),
        session_epoch: positive(1)?,
        expires_at: access_deadline(now, hard, now, 900)?,
        state: StoredSessionState::Bootstrap,
        scope_kind: SessionScopeKind::GlobalOwner,
        global_owner_id: Some(subject),
        purpose: SessionPurpose::BootstrapRestricted,
        bootstrap_nomination_id: Some(opaque(source.nomination_id())?),
        last_activity_at: now,
        hard_expires_at: hard,
        inactivity_seconds: 900,
        authority_class: AuthorityClass::Bootstrap,
        access_token_hash: ah,
        refresh_token_hash: rh,
        credential_hash_key_version: service.version().clone(),
        refresh_generation: generation,
        identity_epoch: epoch.clone(),
        binding_epoch: None,
        privacy_epoch: epoch,
        audience_source_kind: AudienceSourceKind::IndependentBootstrap,
        audience_binding_id: None,
    };
    row.validate_shape()?;
    Ok((
        VerifiedSessionChange {
            record: row,
            kind: SessionChangeKind::Establish,
            basis: CommitCredentialBasis::VerifiedEstablish,
            binding: uow.binding(),
            expected_version: None,
            refresh_use: None,
        },
        PendingCookieDelivery {
            access,
            refresh,
            binding: uow.binding(),
            version: positive(1)?,
            operation: SessionOperation::BootstrapConsume,
        },
    ))
}
/// Narrow DEV13 transition: no caller tenant selector or in-memory actor rewrite.
#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub(crate) fn plan_project_transition(
    uow: &IdentityUnitOfWork,
    authenticated: &AuthenticatedSession,
    admission: crate::project_team::shared::ProjectSessionAdmission,
    sources: &CurrentSources,
    clock: &DbUtc,
    ingress: &TrustedSessionIngress,
    service: &PreparedSessionMac<'_>,
    config: &CookieConfiguration,
) -> Result<(VerifiedSessionChange, PendingCookieDelivery)> {
    admission
        .check(uow, authenticated)
        .map_err(|_| SessionError::AuthorityUnavailable)?;
    same_transaction(uow, sources, clock)?;
    service.check_configuration(config, uow, clock, ingress)?;
    if authenticated.credential_purpose != CookiePurpose::Access
        || ingress.provenance() != SourceProvenance::IsolatedNonProduction
    {
        return Err(SessionError::AuthorityUnavailable);
    }
    let mut row = authenticated.record.clone();
    row.check_deadlines(clock.value(), true)?;
    let previous = row.version.clone();
    let generation = increment(&row.refresh_generation)?;
    let (access, refresh, ah, rh) = service.pair(&row.id, &generation)?;
    row.version = increment(&row.version)?;
    row.session_epoch = increment(&row.session_epoch)?;
    row.refresh_generation = generation;
    row.updated_at = clock.value();
    row.last_activity_at = clock.value();
    row.state = StoredSessionState::Active;
    row.purpose = SessionPurpose::Standard;
    row.scope_kind = SessionScopeKind::Tenant;
    row.tenant_id = Some(opaque(admission.project_id())?);
    row.global_owner_id = None;
    row.authority_class = if admission.owner() {
        AuthorityClass::Privileged
    } else {
        AuthorityClass::Member
    };
    row.inactivity_seconds = row.authority_class.idle_seconds();
    row.expires_at = access_deadline(
        clock.value(),
        row.hard_expires_at,
        row.last_activity_at,
        row.inactivity_seconds,
    )?;
    row.access_token_hash = ah;
    row.refresh_token_hash = rh;
    row.credential_hash_key_version = service.version().clone();
    row.validate_shape()?;
    check_current(&row, sources, clock, ingress)?;
    let pending = PendingCookieDelivery {
        access,
        refresh,
        binding: uow.binding(),
        version: row.version.clone(),
        operation: SessionOperation::ProjectTransition,
    };
    Ok((
        VerifiedSessionChange {
            record: row,
            kind: SessionChangeKind::ProjectTransition,
            basis: CommitCredentialBasis::ProjectTransition {
                not_after: authenticated.record.expires_at,
            },
            binding: uow.binding(),
            expected_version: Some(previous),
            refresh_use: None,
        },
        pending,
    ))
}
pub(crate) fn plan_revoke(
    uow: &IdentityUnitOfWork,
    authenticated: &AuthenticatedSession,
    clock: &DbUtc,
) -> Result<VerifiedSessionChange> {
    if !uow.matches_binding(&authenticated.binding) || !uow.matches_binding(clock.binding()) {
        return Err(SessionError::BindingMismatch);
    }
    if authenticated.credential_purpose != CookiePurpose::Access {
        return Err(SessionError::InvalidCredential);
    }
    let mut row = authenticated.record.clone();
    if row.state != StoredSessionState::Active {
        return Err(SessionError::UnsupportedTransition);
    }
    let previous = row.version.clone();
    row.version = increment(&previous)?;
    row.session_epoch = increment(&row.session_epoch)?;
    row.updated_at = clock.value();
    row.state = StoredSessionState::Revoked;
    Ok(VerifiedSessionChange {
        record: row,
        kind: SessionChangeKind::Revoke,
        basis: CommitCredentialBasis::Access,
        binding: uow.binding(),
        expected_version: Some(previous),
        refresh_use: None,
    })
}

/// Safe historical outcome only. It contains neither cookies nor renewed TTL.
pub(crate) struct RefreshReplay {
    session_id: OpaqueId,
    generation: PositiveInteger,
}
impl RefreshReplay {
    pub(crate) fn session_id(&self) -> &OpaqueId {
        &self.session_id
    }
    pub(crate) fn generation(&self) -> &PositiveInteger {
        &self.generation
    }
}
redacted!(RefreshReplay);
#[cfg(target_os = "linux")]
pub(crate) fn plan_refresh(
    uow: &IdentityUnitOfWork,
    sources: &CurrentSources,
    locked: &LockedSessionRows,
    clock: &DbUtc,
    ingress: &TrustedSessionIngress,
    frame: &PrivateCookieFrame,
    service: &PreparedSessionMac<'_>,
    config: &CookieConfiguration,
    request_key_digest: [u8; 32],
    request_payload_digest: [u8; 32],
) -> Result<(VerifiedSessionChange, PendingCookieDelivery)> {
    if frame.purpose != CookiePurpose::Refresh {
        return Err(SessionError::InvalidCredential);
    }
    let authenticated = authenticate(uow, sources, locked, clock, ingress, frame, service, config)?;
    let mut row = authenticated.record;
    // ST-111 is ACTIVE only. No limited-reauth/MFA or bootstrap transition here.
    if row.state != StoredSessionState::Active || row.purpose != SessionPurpose::Standard {
        return Err(SessionError::UnsupportedTransition);
    }
    let previous = row.version.clone();
    let next_generation = increment(&row.refresh_generation)?;
    let ledger = SessionRefreshUse {
        session_id: row.id.clone(),
        generation: row.refresh_generation.clone(),
        token_hash: row.refresh_token_hash,
        hash_key_version: row.credential_hash_key_version.clone(),
        request_key_digest,
        request_payload_digest,
        result_generation: next_generation.clone(),
        used_at: clock.value(),
        expires_at: add_seconds(row.hard_expires_at, 604800)?,
    };
    let (access, refresh, ah, rh) = service.pair(&row.id, &next_generation)?;
    row.version = increment(&row.version)?;
    row.refresh_generation = next_generation;
    row.access_token_hash = ah;
    row.refresh_token_hash = rh;
    row.credential_hash_key_version = service.version().clone();
    row.updated_at = clock.value();
    // Refresh is not BUSINESS activity; preserve last_activity_at and original hard.
    row.expires_at = access_deadline(
        clock.value(),
        row.hard_expires_at,
        row.last_activity_at,
        row.inactivity_seconds,
    )?;
    row.validate_shape()?;
    let version = row.version.clone();
    Ok((
        VerifiedSessionChange {
            record: row,
            kind: SessionChangeKind::Refresh,
            basis: CommitCredentialBasis::CurrentRefresh,
            binding: uow.binding(),
            expected_version: Some(previous),
            refresh_use: Some(ledger),
        },
        PendingCookieDelivery {
            access,
            refresh,
            binding: uow.binding(),
            version,
            operation: SessionOperation::Refresh,
        },
    ))
}

/// Sink output is crate-private and only reachable after confirmed receipt AND a
/// real new locked/current-source authentication of these exact pending secrets.
pub(crate) struct PrivateCookieHeaders {
    access: String,
    refresh: String,
}
redacted!(PrivateCookieHeaders);
impl PrivateCookieHeaders {
    pub(crate) fn deliver(self, sink: impl FnOnce(&str, &str)) {
        sink(&self.access, &self.refresh)
    }
}
impl PendingCookieDelivery {
    #[cfg(target_os = "linux")]
    pub(crate) fn release(
        self,
        receipt: &SessionCommitReceipt,
        output_uow: &IdentityUnitOfWork,
        sources: &CurrentSources,
        locked: &LockedSessionRows,
        clock: &DbUtc,
        ingress: &TrustedSessionIngress,
        service: &PreparedSessionMac<'_>,
        config: &CookieConfiguration,
    ) -> Result<PrivateCookieHeaders> {
        if receipt.commit_status() != crate::postgres::unit_of_work::CommitStatus::Confirmed
            || !receipt.matches_binding(&self.binding)
            || receipt.session_id() != self.access.session_id.as_str()
            || receipt.operation() != self.operation
            || positive(receipt.session_version())? != self.version
        {
            return Err(SessionError::CommitNotConfirmed);
        }
        let current = authenticate_access(
            output_uow,
            sources,
            locked,
            clock,
            ingress,
            &self.access,
            service,
            config,
        )?;
        if current.record.version != self.version
            || current.record.refresh_generation != self.access.credential_generation
        {
            return Err(SessionError::OutputUnavailable);
        }
        service.verify(
            &self.refresh,
            &current.record.refresh_token_hash,
            &current.record.credential_hash_key_version,
        )?;
        let attrs = "; Secure; HttpOnly; SameSite=Strict; Path=/";
        Ok(PrivateCookieHeaders {
            access: format!("{}={}{attrs}", service.access.0, self.access.encode()?),
            refresh: format!("{}={}{attrs}", service.refresh.0, self.refresh.encode()?),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ConsumedRefreshDecision {
    ExactSafeReplay,
    AuthenticatedChangedReuse,
}
/// Pure verification/classification only. This cannot mint a revoke plan: the
/// actual owner still must supply a sealed locked ledger/current-source witness.
fn inspect_consumed_refresh(
    frame: &PrivateCookieFrame,
    key: &[u8; 32],
    name: &CookieName,
    history: &SessionRefreshUse,
    now: DateTime<Utc>,
    request_key_digest: &[u8; 32],
    request_payload_digest: &[u8; 32],
) -> Result<ConsumedRefreshDecision> {
    if frame.purpose != CookiePurpose::Refresh
        || frame.session_id != history.session_id
        || frame.credential_generation != history.generation
        || history.result_generation != increment(&history.generation)?
    {
        return Err(SessionError::InvalidCredential);
    }
    if now < history.used_at || now >= history.expires_at {
        return Err(SessionError::Expired);
    }
    verify_mac(key, name, frame, &history.token_hash)?;
    Ok(
        if &history.request_key_digest == request_key_digest
            && &history.request_payload_digest == request_payload_digest
        {
            ConsumedRefreshDecision::ExactSafeReplay
        } else {
            ConsumedRefreshDecision::AuthenticatedChangedReuse
        },
    )
}
#[cfg(test)]
mod replay_tests {
    use super::*;
    #[test]
    fn actual_old_hmac_precedes_replay_or_reuse_and_never_returns_a_bearer() {
        let id = opaque("synthetic-refresh-session").unwrap();
        let generation = positive(1).unwrap();
        let key = [13; 32];
        let name = CookieName::parse("__Host-synthetic-refresh").unwrap();
        let mut frame = PrivateCookieFrame {
            session_id: id.clone(),
            secret: [9; 32],
            credential_generation: generation.clone(),
            purpose: CookiePurpose::Refresh,
        };
        let now: DateTime<Utc> = "2026-12-03T10:00:00Z".parse().unwrap();
        let history = SessionRefreshUse {
            session_id: id,
            generation,
            token_hash: credential_mac(&key, &name, &frame)
                .unwrap()
                .finalize()
                .into_bytes()
                .into(),
            hash_key_version: positive(1).unwrap(),
            request_key_digest: [1; 32],
            request_payload_digest: [2; 32],
            result_generation: positive(2).unwrap(),
            used_at: now,
            expires_at: now + Duration::days(7),
        };
        assert_eq!(
            inspect_consumed_refresh(&frame, &key, &name, &history, now, &[1; 32], &[2; 32])
                .unwrap(),
            ConsumedRefreshDecision::ExactSafeReplay
        );
        assert_eq!(
            inspect_consumed_refresh(&frame, &key, &name, &history, now, &[3; 32], &[2; 32])
                .unwrap(),
            ConsumedRefreshDecision::AuthenticatedChangedReuse
        );
        assert_eq!(
            inspect_consumed_refresh(
                &frame,
                &key,
                &name,
                &history,
                history.expires_at,
                &[1; 32],
                &[2; 32]
            ),
            Err(SessionError::Expired)
        );
        frame.secret[0] ^= 1;
        assert_eq!(
            inspect_consumed_refresh(&frame, &key, &name, &history, now, &[3; 32], &[2; 32]),
            Err(SessionError::InvalidCredential)
        );
    }
    #[test]
    fn malformed_physical_hashes_and_overflow_do_not_truncate() {
        assert!(hash_bytes(&"A".repeat(64)).is_err());
        assert!(hash_bytes(&"0".repeat(63)).is_err());
        assert_eq!(hash_bytes(&"ab".repeat(32)).unwrap(), [0xab; 32]);
        assert_eq!(
            increment(&"9223372036854775807".parse().unwrap()),
            Err(SessionError::PhysicalRepresentationUnavailable)
        );
        assert_eq!(
            increment(&"1e999999".parse().unwrap()),
            Err(SessionError::PhysicalRepresentationUnavailable)
        );
    }
}

#[cfg(all(
    test,
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
mod prepared_tests {
    use super::super::audience::isolated::{FixtureAuthority, FixtureChange, FixtureProfile};
    use super::*;
    use std::os::fd::AsFd;
    #[test]
    fn current_preflight_cannot_bypass_resolver_custody_and_revoked_ingress() {
        let authority = FixtureAuthority::new(FixtureProfile::ApplicationTenantA).unwrap();
        let ingress = authority.ingress().unwrap();
        let _preflight = CookiePreflight::from_ingress(&ingress).unwrap();
        use std::os::unix::fs::PermissionsExt;
        let path =
            std::env::temp_dir().join(format!("dev10-s3-denied-custody-{}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o777)).unwrap();
        let root = std::fs::File::open(&path).unwrap();
        let result = SecretResolver::new(root.as_fd(), positive(1).unwrap());
        std::fs::remove_dir(&path).unwrap();
        assert!(matches!(
            result,
            Err(crate::secret_resolver::SecretError::Custody)
        ));
        authority.transition(FixtureChange::Revoke).unwrap();
        assert!(CookiePreflight::from_ingress(&ingress).is_err());
        assert_eq!(
            require_production_session_source().unwrap_err(),
            SessionError::AuthorityUnavailable
        );
    }
    #[test]
    #[ignore = "requires explicit isolated UID10001 mounted key fixture; no env skip"]
    fn actual_custody_prepares_mac_without_raw_key_and_retired_resolver_epoch_denies() {
        use std::os::unix::fs::MetadataExt;
        let path = "/run/dev10-s3-secret-fixture";
        let metadata = std::fs::metadata(format!("{path}/dev10_session_mac/1")).unwrap();
        assert_eq!(metadata.uid(), 10001);
        assert_eq!(metadata.mode() & 0o7777, 0o600);
        let root = std::fs::File::open(path).unwrap();
        let mut resolver = SecretResolver::new(root.as_fd(), positive(1).unwrap()).unwrap();
        let authority = FixtureAuthority::new(FixtureProfile::ApplicationTenantA).unwrap();
        let ingress = authority.ingress().unwrap();
        let empty = std::fs::File::open(format!("{path}/empty")).unwrap();
        let mut missing = SecretResolver::new(empty.as_fd(), positive(1).unwrap()).unwrap();
        assert_eq!(
            PreparedSessionMac::prepare(
                CookiePreflight::from_ingress(&ingress).unwrap(),
                &mut missing
            )
            .unwrap_err(),
            SessionError::AuthorityUnavailable
        );
        let service = PreparedSessionMac::prepare(
            CookiePreflight::from_ingress(&ingress).unwrap(),
            &mut resolver,
        )
        .unwrap();
        let frame = PrivateCookieFrame::generate(
            opaque("synthetic-service-session").unwrap(),
            positive(1).unwrap(),
            CookiePurpose::Access,
        )
        .unwrap();
        let digest: [u8; 32] = service.mac(&frame).unwrap().finalize().into_bytes().into();
        service
            .verify(&frame, &digest, &positive(1).unwrap())
            .unwrap();
        let mut other =
            PrivateCookieFrame::decode(&frame.encode().unwrap(), CookiePurpose::Refresh).unwrap();
        assert_eq!(
            service.verify(&other, &digest, &positive(1).unwrap()),
            Err(SessionError::InvalidCredential)
        );
        other.purpose = CookiePurpose::Access;
        other.credential_generation = positive(2).unwrap();
        assert_eq!(
            service.verify(&other, &digest, &positive(1).unwrap()),
            Err(SessionError::InvalidCredential)
        );
        assert_eq!(
            service.verify(&frame, &digest, &positive(2).unwrap()),
            Err(SessionError::StaleGeneration)
        );
        let text = format!("{service:?}");
        assert_eq!(text, "PreparedSessionMac([REDACTED])");
        drop(service);
        resolver
            .revoke(&positive(1).unwrap(), positive(2).unwrap())
            .unwrap();
        assert_eq!(
            PreparedSessionMac::prepare(
                CookiePreflight::from_ingress(&ingress).unwrap(),
                &mut resolver
            )
            .unwrap_err(),
            SessionError::AuthorityUnavailable
        );
    }
}

/// Authenticated saved-request marker or denial-only owner plan. Neither arm
/// contains credentials; replay requires S4's actual saved receipt projection.
pub(crate) enum RefreshReuseDisposition {
    Replay(RefreshReplay),
    Revoke(VerifiedSessionChange),
}
redacted!(RefreshReuseDisposition);
#[cfg(target_os = "linux")]
pub(crate) fn plan_consumed_refresh(
    uow: &IdentityUnitOfWork,
    sources: &CurrentSources,
    locked: &LockedSessionRows,
    history: &LockedRefreshUse,
    clock: &DbUtc,
    ingress: &TrustedSessionIngress,
    frame: &PrivateCookieFrame,
    service: &PreparedSessionMac<'_>,
    config: &CookieConfiguration,
    request_key_digest: [u8; 32],
    request_payload_digest: [u8; 32],
) -> Result<RefreshReuseDisposition> {
    same_transaction(uow, sources, clock)?;
    service.check_configuration(config, uow, clock, ingress)?;
    if !uow.matches_binding(locked.binding()) || !uow.matches_binding(history.binding()) {
        return Err(SessionError::BindingMismatch);
    }
    let mut row = SessionRecord::from_locked(locked)?;
    row.check_deadlines(clock.value(), false)?;
    check_current(&row, sources, clock, ingress)?;
    let used = history.record();
    if positive(history.session_version())? != row.version
        || frame.purpose != CookiePurpose::Refresh
        || frame.session_id != row.id
        || used.session_id != row.id
        || frame.credential_generation != used.generation
        || used.result_generation != increment(&used.generation)?
        || row.refresh_generation < used.result_generation
        || used.expires_at != add_seconds(row.hard_expires_at, 604800)?
    {
        return Err(SessionError::InvalidCredential);
    }
    if clock.value() < used.used_at || clock.value() >= used.expires_at {
        return Err(SessionError::Expired);
    }
    // MUST precede either replay marker or revocation. A guessed victim ID/hash
    // lookup alone cannot reach a VerifiedSessionChange constructor.
    service.verify(frame, &used.token_hash, &used.hash_key_version)?;
    if request_key_digest == used.request_key_digest
        && request_payload_digest == used.request_payload_digest
    {
        return Ok(RefreshReuseDisposition::Replay(RefreshReplay {
            session_id: row.id,
            generation: used.result_generation.clone(),
        }));
    }
    let previous = row.version.clone();
    row.version = increment(&previous)?;
    row.session_epoch = increment(&row.session_epoch)?;
    row.state = StoredSessionState::Revoked;
    row.updated_at = clock.value();
    // ST-274 includes BOOTSTRAP. Hashes/generation/last activity/hard deadlines
    // are preserved nonauthorizing history, never new bearer material.
    Ok(RefreshReuseDisposition::Revoke(VerifiedSessionChange {
        record: row,
        kind: SessionChangeKind::ReuseRevoke,
        basis: CommitCredentialBasis::ConsumedRefresh,
        binding: uow.binding(),
        expected_version: Some(previous),
        refresh_use: None,
    }))
}

/// The ONE finite application Session profile for isolated qualification only.
/// No production/BYOB/tenant authorization or arbitrary caller scope/class arm.
#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
pub(crate) fn plan_isolated_application_establish(
    uow: &IdentityUnitOfWork,
    resolved: &ResolvedSubject,
    subject: &super::audience::ServerVerifiedSubject,
    sources: &CurrentSources,
    clock: &DbUtc,
    ingress: &TrustedSessionIngress,
    service: &PreparedSessionMac<'_>,
    config: &CookieConfiguration,
) -> Result<(VerifiedSessionChange, PendingCookieDelivery)> {
    same_transaction(uow, sources, clock)?;
    service.check_configuration(config, uow, clock, ingress)?;
    subject
        .ensure_ingress(ingress, clock.value())
        .map_err(|_| SessionError::SourceMismatch)?;
    if ingress.provenance() != SourceProvenance::IsolatedNonProduction
        || resolved.provenance() != SourceProvenance::IsolatedNonProduction
        || !resolved.matches_uow(&uow.binding())
        || subject.audience().is_bootstrap()
        || subject.audience() != resolved.audience()
        || resolved.audience() != sources.audience()
        || resolved.provider_binding().tuple() != sources.tuple()
        || subject.context_id() != resolved.source_context()
        || clock.value() >= resolved.expires_at()
    {
        return Err(SessionError::SourceMismatch);
    }
    let (binding_id, binding_epoch) = resolved
        .audience()
        .application_binding()
        .ok_or(SessionError::SourceMismatch)?;
    let mut random = [0; 32];
    getrandom::getrandom(&mut random).map_err(|_| SessionError::CryptoUnavailable)?;
    let id = opaque(&format!(
        "session-{}",
        random
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    ))?;
    let generation = positive(1)?;
    let (access, refresh, ah, rh) = service.pair(&id, &generation)?;
    let now = clock.value();
    let hard = add_seconds(now, 604800)?;
    let epoch = resolved.identity_epoch().value().clone();
    let row = SessionRecord {
        id,
        version: positive(1)?,
        created_at: now,
        updated_at: now,
        tenant_id: Some(opaque("dev10.fixture.tenant.a")?),
        subject_id: opaque(resolved.identity_id().as_str())?,
        audience: resolved.audience().as_str().to_owned(),
        session_epoch: positive(1)?,
        expires_at: access_deadline(now, hard, now, 86400)?,
        state: StoredSessionState::Active,
        scope_kind: SessionScopeKind::Tenant,
        global_owner_id: None,
        purpose: SessionPurpose::Standard,
        bootstrap_nomination_id: None,
        last_activity_at: now,
        hard_expires_at: hard,
        inactivity_seconds: 86400,
        authority_class: AuthorityClass::Member,
        access_token_hash: ah,
        refresh_token_hash: rh,
        credential_hash_key_version: service.version().clone(),
        refresh_generation: generation,
        identity_epoch: epoch.clone(),
        binding_epoch: Some(binding_epoch.clone()),
        privacy_epoch: epoch,
        audience_source_kind: AudienceSourceKind::BotBinding,
        audience_binding_id: Some(opaque(binding_id)?),
    };
    row.validate_shape()?;
    check_current(&row, sources, clock, ingress)?;
    Ok((
        VerifiedSessionChange {
            record: row,
            kind: SessionChangeKind::Establish,
            basis: CommitCredentialBasis::VerifiedEstablish,
            binding: uow.binding(),
            expected_version: None,
            refresh_use: None,
        },
        PendingCookieDelivery {
            access,
            refresh,
            binding: uow.binding(),
            version: positive(1)?,
            operation: SessionOperation::Establish,
        },
    ))
}

#[cfg(target_os = "linux")]
impl VerifiedSessionChange {
    /// Call with freshly obtained actual DB UTC/current source/config immediately
    /// before the owner commit gate. No cached MAC/config is authority by itself.
    pub(crate) fn revalidate_for_commit(
        &self,
        uow: &IdentityUnitOfWork,
        sources: &CurrentSources,
        clock: &DbUtc,
        ingress: &TrustedSessionIngress,
        service: &PreparedSessionMac<'_>,
        config: &CookieConfiguration,
    ) -> Result<()> {
        same_transaction(uow, sources, clock)?;
        if !uow.matches_binding(&self.binding) {
            return Err(SessionError::BindingMismatch);
        }
        service.check_configuration(config, uow, clock, ingress)?;
        self.record.validate_shape()?;
        check_current(&self.record, sources, clock, ingress)?;
        if service.version() != &self.record.credential_hash_key_version {
            return Err(SessionError::StaleGeneration);
        }
        check_commit_deadlines(&self.record, self.basis, clock.value())?;
        Ok(())
    }
}

#[cfg(all(
    test,
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
mod refresh_native_tests {
    use super::super::audience::{
        ServerVerifiedSubject,
        isolated::{FixtureAuthority, FixtureProbe, FixtureProfile},
    };
    use super::*;
    use crate::{
        postgres::{ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy},
        secret_resolver::SecretRef,
    };
    use tokio::time::Instant;
    async fn connection() -> PostgresConnection {
        let mut resolver = SecretResolver::open(
            std::path::Path::new("/run/dev10-secrets"),
            positive(1).unwrap(),
        )
        .unwrap();
        let secret = resolver
            .resolve(
                &SecretRef::parse("file:///database?version=1").unwrap(),
                &positive(1).unwrap(),
            )
            .unwrap();
        let target = PrimaryTarget::new("dev10-s4-db", 5432, "postgres").unwrap();
        let tls = TlsPolicy::verify_full(&std::fs::read("/ca.crt").unwrap()).unwrap();
        PostgresConnection::connect(
            ConnectionParameters::from_resolved(&secret, &target, &tls).unwrap(),
        )
        .await
        .unwrap()
    }
    async fn begin() -> IdentityUnitOfWork {
        IdentityUnitOfWork::begin_isolated(
            connection().await,
            Instant::now() + std::time::Duration::from_secs(20),
        )
        .await
        .unwrap()
    }
    async fn open(
        subject: &ServerVerifiedSubject,
        ingress: &TrustedSessionIngress,
        id: &str,
    ) -> (
        IdentityUnitOfWork,
        CurrentSources,
        LockedSessionRows,
        DbUtc,
        CookieConfiguration,
    ) {
        let mut uow = begin().await;
        let sources = uow.lock_identity_sources(subject).await.unwrap();
        let locked = uow.lock_session(id).await.unwrap().unwrap();
        let clock = uow.db_utc().await.unwrap();
        let config = uow.cookie_configuration(&sources, ingress).unwrap();
        (uow, sources, locked, clock, config)
    }
    async fn delivery(
        pending: PendingCookieDelivery,
        receipt: &SessionCommitReceipt,
        subject: &ServerVerifiedSubject,
        ingress: &TrustedSessionIngress,
        service: &PreparedSessionMac<'_>,
    ) -> (PrivateCookieFrame, PrivateCookieFrame) {
        let (uow, sources, locked, clock, config) =
            open(subject, ingress, receipt.session_id()).await;
        let headers = pending
            .release(
                receipt, &uow, &sources, &locked, &clock, ingress, service, &config,
            )
            .unwrap();
        let mut access = String::new();
        let mut refresh = String::new();
        headers.deliver(|a, r| {
            access = a
                .split_once('=')
                .unwrap()
                .1
                .split(';')
                .next()
                .unwrap()
                .to_owned();
            refresh = r
                .split_once('=')
                .unwrap()
                .1
                .split(';')
                .next()
                .unwrap()
                .to_owned();
        });
        let frames = (
            PrivateCookieFrame::decode(&access, CookiePurpose::Access).unwrap(),
            PrivateCookieFrame::decode(&refresh, CookiePurpose::Refresh).unwrap(),
        );
        uow.rollback().await.unwrap();
        frames
    }
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires explicit isolated real PG/TLS/mounted-key driver"]
    async fn actual_locked_ledger_replay_and_unknown_token_cannot_revoke_victim() {
        run_replay_case(false).await;
    }
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "requires explicit INT05 expiry observer driver"]
    async fn expired_access_genuine_refresh_reuse_revokes_but_unknown_token_cannot() {
        run_replay_case(true).await;
    }
    async fn run_replay_case(expire_access: bool) {
        let authority = FixtureAuthority::new(FixtureProfile::ApplicationTenantA).unwrap();
        let subject = authority.verify_case(FixtureProbe::Valid).unwrap();
        let ingress = authority.ingress().unwrap();
        let mut resolver = SecretResolver::open(
            std::path::Path::new("/run/dev10-secrets"),
            positive(1).unwrap(),
        )
        .unwrap();
        let service = PreparedSessionMac::prepare(
            CookiePreflight::from_ingress(&ingress).unwrap(),
            &mut resolver,
        )
        .unwrap();
        let mut uow = begin().await;
        let (resolved, sources) = uow.resolve_application(&subject).await.unwrap();
        let clock = uow.db_utc().await.unwrap();
        let config = uow.cookie_configuration(&sources, &ingress).unwrap();
        let (plan, pending) = plan_isolated_application_establish(
            &uow, &resolved, &subject, &sources, &clock, &ingress, &service, &config,
        )
        .unwrap();
        let original_hard = plan.record.hard_expires_at;
        let original_activity = plan.record.last_activity_at;
        let completion = uow
            .write_isolated_application_session(
                plan, &resolved, &sources, &subject, &ingress, [51; 32], [52; 32], &service,
                &config,
            )
            .await
            .unwrap();
        let receipt = uow
            .commit_current(completion, &subject, &ingress, None, &service)
            .await
            .unwrap();
        let (old_access, old_refresh) =
            delivery(pending, &receipt, &subject, &ingress, &service).await;
        let (mut uow, sources, locked, clock, config) =
            open(&subject, &ingress, receipt.session_id()).await;
        let (plan, pending) = plan_refresh(
            &uow,
            &sources,
            &locked,
            &clock,
            &ingress,
            &old_refresh,
            &service,
            &config,
            [61; 32],
            [62; 32],
        )
        .unwrap();
        assert_eq!(plan.record.hard_expires_at, original_hard);
        assert_eq!(plan.record.last_activity_at, original_activity);
        let completion = uow
            .write_session_update(
                plan, &sources, &subject, &ingress, [61; 32], [62; 32], &service, &config,
            )
            .await
            .unwrap();
        let refreshed = uow
            .commit_current(completion, &subject, &ingress, None, &service)
            .await
            .unwrap();
        let (new_access, new_refresh) =
            delivery(pending, &refreshed, &subject, &ingress, &service).await;
        if expire_access {
            std::fs::write("/tmp/dev10-int05-expire-ready", b"ready").unwrap();
            let mut observed = false;
            for _ in 0..200 {
                if std::path::Path::new("/tmp/dev10-int05-expire-done").exists() {
                    observed = true;
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
            assert!(observed, "expiry observer did not acknowledge actual SQL");
        }
        // Actual old access denies; actual rotated access authenticates.
        let (mut uow, sources, locked, clock, config) =
            open(&subject, &ingress, receipt.session_id()).await;
        assert!(
            authenticate_access(
                &uow,
                &sources,
                &locked,
                &clock,
                &ingress,
                &old_access,
                &service,
                &config
            )
            .is_err()
        );
        if expire_access {
            assert!(matches!(
                authenticate_access(
                    &uow,
                    &sources,
                    &locked,
                    &clock,
                    &ingress,
                    &new_access,
                    &service,
                    &config
                ),
                Err(SessionError::Expired)
            ));
            let current = authenticate_refresh(
                &uow,
                &sources,
                &locked,
                &clock,
                &ingress,
                &new_refresh,
                &service,
                &config,
            )
            .unwrap();
            assert!(matches!(
                plan_revoke(&uow, &current, &clock),
                Err(SessionError::InvalidCredential)
            ));
            assert!(
                authenticate_refresh(
                    &uow,
                    &sources,
                    &locked,
                    &clock,
                    &ingress,
                    &old_refresh,
                    &service,
                    &config
                )
                .is_err()
            );
        } else {
            assert!(
                authenticate_access(
                    &uow,
                    &sources,
                    &locked,
                    &clock,
                    &ingress,
                    &new_access,
                    &service,
                    &config
                )
                .is_ok()
            );
        }
        let history = uow
            .lock_refresh_use(&sources, &locked, old_refresh.generation())
            .await
            .unwrap()
            .unwrap();
        let clock = uow.db_utc().await.unwrap();
        let marker = match plan_consumed_refresh(
            &uow,
            &sources,
            &locked,
            &history,
            &clock,
            &ingress,
            &old_refresh,
            &service,
            &config,
            [61; 32],
            [62; 32],
        )
        .unwrap()
        {
            RefreshReuseDisposition::Replay(m) => m,
            _ => panic!("safe original replay required"),
        };
        let saved = uow
            .saved_refresh_result(marker, &history, &sources)
            .await
            .unwrap();
        assert_eq!(saved.receipt_id(), refreshed.receipt_id());
        assert_eq!(saved.generation(), 2);
        assert_eq!(saved.session_version(), 2);
        uow.rollback().await.unwrap();
        // A REAL new random unknown secret for the exact victim ID/old generation
        // must never mint the otherwise valid ST-274 revocation plan.
        let guessed = PrivateCookieFrame::generate(
            old_refresh.session_id.clone(),
            old_refresh.credential_generation.clone(),
            CookiePurpose::Refresh,
        )
        .unwrap();
        let (mut uow, sources, locked, _, config) =
            open(&subject, &ingress, receipt.session_id()).await;
        let history = uow
            .lock_refresh_use(&sources, &locked, old_refresh.generation())
            .await
            .unwrap()
            .unwrap();
        let clock = uow.db_utc().await.unwrap();
        assert!(matches!(
            plan_consumed_refresh(
                &uow, &sources, &locked, &history, &clock, &ingress, &guessed, &service, &config,
                [63; 32], [62; 32]
            ),
            Err(SessionError::InvalidCredential)
        ));
        uow.rollback().await.unwrap();
        let (mut uow, sources, locked, clock, config) =
            open(&subject, &ingress, receipt.session_id()).await;
        assert_eq!(locked.row().state, "ACTIVE");
        assert_eq!(locked.row().version, 2);
        assert_eq!(locked.row().session_epoch, 1);
        if expire_access {
            assert!(matches!(
                authenticate_access(
                    &uow,
                    &sources,
                    &locked,
                    &clock,
                    &ingress,
                    &new_access,
                    &service,
                    &config
                ),
                Err(SessionError::Expired)
            ));
            let current = authenticate_refresh(
                &uow,
                &sources,
                &locked,
                &clock,
                &ingress,
                &new_refresh,
                &service,
                &config,
            )
            .unwrap();
            assert!(matches!(
                plan_revoke(&uow, &current, &clock),
                Err(SessionError::InvalidCredential)
            ));
            assert!(
                authenticate_refresh(
                    &uow,
                    &sources,
                    &locked,
                    &clock,
                    &ingress,
                    &old_refresh,
                    &service,
                    &config
                )
                .is_err()
            );
        } else {
            assert!(
                authenticate_access(
                    &uow,
                    &sources,
                    &locked,
                    &clock,
                    &ingress,
                    &new_access,
                    &service,
                    &config
                )
                .is_ok()
            );
        }
        let history = uow
            .lock_refresh_use(&sources, &locked, old_refresh.generation())
            .await
            .unwrap()
            .unwrap();
        let clock = uow.db_utc().await.unwrap();
        let plan = match plan_consumed_refresh(
            &uow,
            &sources,
            &locked,
            &history,
            &clock,
            &ingress,
            &old_refresh,
            &service,
            &config,
            [63; 32],
            [62; 32],
        )
        .unwrap()
        {
            RefreshReuseDisposition::Revoke(plan) => plan,
            _ => panic!("authenticated changed reuse must revoke"),
        };
        plan.revalidate_for_commit(&uow, &sources, &clock, &ingress, &service, &config)
            .unwrap();
        let retained = plan.retain_commit_guard(&uow).unwrap();
        let completion = uow
            .write_session_update(
                plan, &sources, &subject, &ingress, [63; 32], [62; 32], &service, &config,
            )
            .await
            .unwrap();
        let final_sources = uow.lock_identity_sources(&subject).await.unwrap();
        let final_locked = uow
            .lock_session(receipt.session_id())
            .await
            .unwrap()
            .unwrap();
        let final_clock = uow.db_utc().await.unwrap();
        let final_config = uow.cookie_configuration(&final_sources, &ingress).unwrap();
        retained
            .revalidate(
                &uow,
                &final_sources,
                &final_locked,
                &final_clock,
                &ingress,
                &service,
                &final_config,
            )
            .unwrap();
        let revoked = uow
            .commit_current(completion, &subject, &ingress, None, &service)
            .await
            .unwrap();
        assert_eq!(revoked.session_version(), 3);
        let (uow, sources, locked, clock, config) =
            open(&subject, &ingress, receipt.session_id()).await;
        assert_eq!(locked.row().state, "REVOKED");
        assert_eq!(locked.row().session_epoch, 2);
        assert_eq!(locked.row().refresh_generation, 2);
        assert_eq!(locked.row().hard_expires_at, original_hard);
        assert_eq!(locked.row().last_activity_at, original_activity);
        assert!(
            authenticate_access(
                &uow,
                &sources,
                &locked,
                &clock,
                &ingress,
                &new_access,
                &service,
                &config
            )
            .is_err()
        );
        uow.rollback().await.unwrap();
        println!("DEV10_S3_REAL_REFRESH_SAVED_REPLAY_UNKNOWN_TOKEN_NO_REVOKE_CHANGED_REUSE_REVOKE");
    }
}

/// CURRENT refresh credential authentication only. Consumed old credentials can
/// never use this path; they require sealed LockedRefreshUse and a disposition.
#[cfg(target_os = "linux")]
pub(crate) fn authenticate_refresh(
    uow: &IdentityUnitOfWork,
    sources: &CurrentSources,
    locked: &LockedSessionRows,
    clock: &DbUtc,
    ingress: &TrustedSessionIngress,
    frame: &PrivateCookieFrame,
    service: &PreparedSessionMac<'_>,
    config: &CookieConfiguration,
) -> Result<AuthenticatedSession> {
    if frame.purpose != CookiePurpose::Refresh {
        return Err(SessionError::InvalidCredential);
    }
    authenticate(uow, sources, locked, clock, ingress, frame, service, config)
}

/// Retained actual plan, not a caller deadline/epoch boolean. No constructor,
/// Clone or serialization; S4 carries it in its actual SessionCompletion.
pub(crate) struct SessionCommitGuard {
    plan: VerifiedSessionChange,
}
redacted!(SessionCommitGuard);
impl VerifiedSessionChange {
    pub(crate) fn retain_commit_guard(
        &self,
        uow: &IdentityUnitOfWork,
    ) -> Result<SessionCommitGuard> {
        if !uow.matches_binding(&self.binding) {
            return Err(SessionError::BindingMismatch);
        }
        Ok(SessionCommitGuard {
            plan: Self {
                record: self.record.clone(),
                kind: self.kind,
                basis: self.basis,
                binding: uow.binding(),
                expected_version: self.expected_version.clone(),
                refresh_use: self.refresh_use.clone(),
            },
        })
    }
}
#[cfg(target_os = "linux")]
impl SessionCommitGuard {
    pub(crate) fn revalidate(
        &self,
        uow: &IdentityUnitOfWork,
        sources: &CurrentSources,
        locked: &LockedSessionRows,
        clock: &DbUtc,
        ingress: &TrustedSessionIngress,
        service: &PreparedSessionMac<'_>,
        config: &CookieConfiguration,
    ) -> Result<()> {
        if !uow.matches_binding(locked.binding()) {
            return Err(SessionError::BindingMismatch);
        }
        let actual = SessionRecord::from_locked(locked)?;
        if !same_record(&self.plan.record, &actual) {
            return Err(SessionError::BindingMismatch);
        }
        self.plan
            .revalidate_for_commit(uow, sources, clock, ingress, service, config)
    }
}
fn same_record(a: &SessionRecord, b: &SessionRecord) -> bool {
    a.id == b.id
        && a.version == b.version
        && a.created_at == b.created_at
        && a.updated_at == b.updated_at
        && a.tenant_id == b.tenant_id
        && a.subject_id == b.subject_id
        && a.audience == b.audience
        && a.session_epoch == b.session_epoch
        && a.expires_at == b.expires_at
        && a.state == b.state
        && a.scope_kind == b.scope_kind
        && a.global_owner_id == b.global_owner_id
        && a.purpose == b.purpose
        && a.bootstrap_nomination_id == b.bootstrap_nomination_id
        && a.last_activity_at == b.last_activity_at
        && a.hard_expires_at == b.hard_expires_at
        && a.inactivity_seconds == b.inactivity_seconds
        && a.authority_class == b.authority_class
        && a.access_token_hash == b.access_token_hash
        && a.refresh_token_hash == b.refresh_token_hash
        && a.credential_hash_key_version == b.credential_hash_key_version
        && a.refresh_generation == b.refresh_generation
        && a.identity_epoch == b.identity_epoch
        && a.binding_epoch == b.binding_epoch
        && a.privacy_epoch == b.privacy_epoch
        && a.audience_source_kind == b.audience_source_kind
        && a.audience_binding_id == b.audience_binding_id
}

fn check_commit_deadlines(
    row: &SessionRecord,
    basis: CommitCredentialBasis,
    now: DateTime<Utc>,
) -> Result<()> {
    if let CommitCredentialBasis::ProjectTransition { not_after } = basis {
        if now >= not_after {
            return Err(SessionError::Expired);
        }
    }
    if now < row.created_at
        || now >= row.hard_expires_at
        || now >= add_seconds(row.last_activity_at, row.inactivity_seconds)?
        || (!matches!(basis, CommitCredentialBasis::ConsumedRefresh) && now >= row.expires_at)
    {
        return Err(SessionError::Expired);
    }
    Ok(())
}
#[cfg(test)]
mod int05_deadline_tests {
    use super::*;
    #[test]
    fn access_logout_and_refresh_reuse_have_different_deadline_bases() {
        let t: DateTime<Utc> = "2026-12-03T10:00:00Z".parse().unwrap();
        let row = super::tests::row();
        let mut row = row;
        row.authority_class = AuthorityClass::Member;
        row.inactivity_seconds = 86400;
        row.hard_expires_at = t + Duration::days(7);
        let now = t + Duration::seconds(901);
        row.validate_shape().unwrap();
        assert_eq!(
            check_commit_deadlines(&row, CommitCredentialBasis::Access, now),
            Err(SessionError::Expired)
        );
        check_commit_deadlines(&row, CommitCredentialBasis::ConsumedRefresh, now).unwrap();
        // A refresh target contains NEW access expiry. Its new credential must
        // still be live at commit; CURRENT refresh authentication of the OLD
        // expired-access row is a separate, read-only path tested in real PG.
        assert_eq!(
            check_commit_deadlines(&row, CommitCredentialBasis::CurrentRefresh, now),
            Err(SessionError::Expired)
        );
        let mut refreshed = row.clone();
        refreshed.updated_at = now;
        refreshed.expires_at = now + Duration::seconds(900);
        check_commit_deadlines(&refreshed, CommitCredentialBasis::CurrentRefresh, now).unwrap();
        assert_eq!(
            check_commit_deadlines(
                &row,
                CommitCredentialBasis::ConsumedRefresh,
                row.hard_expires_at
            ),
            Err(SessionError::Expired)
        );
        assert_eq!(
            check_commit_deadlines(
                &row,
                CommitCredentialBasis::ConsumedRefresh,
                t + Duration::seconds(86400)
            ),
            Err(SessionError::Expired)
        );
    }
}

/// Real platform admission uses the EXISTING browser cookie codec and normal
/// SessionRecord states/epochs. No deterministic Telegram ID is a credential.
pub(crate) struct TelegramSessionPlan {
    binding: UowBinding,
    record: SessionRecord,
    cookie: String,
    csrf: String,
}
impl TelegramSessionPlan {
    pub(crate) fn matches_uow(&self, uow: &IdentityUnitOfWork) -> bool {
        uow.matches_binding(&self.binding)
    }
    pub(crate) fn record(&self) -> &SessionRecord {
        &self.record
    }
}
pub(crate) struct PendingTelegramSession {
    plan: TelegramSessionPlan,
    binding: UowBinding,
}
/// Credentials cannot leave the PG writer before its matching real UOW commit.
impl PendingTelegramSession {
    pub(super) fn staged(plan: TelegramSessionPlan, uow: &IdentityUnitOfWork) -> Self {
        Self {
            plan,
            binding: uow.binding(),
        }
    }
    pub(crate) fn release(
        self,
        commit: &crate::postgres::unit_of_work::CommitReceipt,
    ) -> Result<TelegramSessionDelivery> {
        if !self.binding.matches_commit(commit) {
            return Err(SessionError::BindingMismatch);
        }
        Ok(TelegramSessionDelivery {
            session_id: self.plan.record.id.as_str().into(),
            subject_id: self.plan.record.subject_id.as_str().into(),
            cookie: self.plan.cookie,
            csrf: self.plan.csrf,
        })
    }
}
pub(crate) struct TelegramSessionDelivery {
    pub(crate) session_id: String,
    pub(crate) subject_id: String,
    pub(crate) cookie: String,
    pub(crate) csrf: String,
}
fn platform_cookie(
    mac_key: &[u8],
    id: &str,
    generation: i64,
) -> Result<(String, String, [u8; 32])> {
    let mut nonce = [0u8; 32];
    let mut csrf = [0u8; 32];
    getrandom::getrandom(&mut nonce).map_err(|_| SessionError::CryptoUnavailable)?;
    getrandom::getrandom(&mut csrf).map_err(|_| SessionError::CryptoUnavailable)?;
    let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let cookie = crate::core_ops::browser_session::sign_session_cookie(
        mac_key,
        id,
        generation,
        &hex(&nonce),
    )
    .map_err(|_| SessionError::CryptoUnavailable)?;
    use sha2::Digest;
    let hash = sha2::Sha256::digest(cookie.as_bytes()).into();
    Ok((cookie, hex(&csrf), hash))
}
pub(crate) fn plan_telegram_establish(
    uow: &IdentityUnitOfWork,
    source: &super::audience::TelegramProviderAdmission,
    identity: &super::store::TelegramIdentity,
    clock: &DbUtc,
    mac_key: &[u8],
    key_version: PositiveInteger,
) -> Result<TelegramSessionPlan> {
    if !uow.matches_binding(identity.binding())
        || !uow.matches_binding(clock.binding())
        || source.ensure_current(clock.value()).is_err()
        || identity.subject_id() != source.subject_id()
    {
        return Err(SessionError::SourceMismatch);
    }
    let mut random = [0u8; 32];
    getrandom::getrandom(&mut random).map_err(|_| SessionError::CryptoUnavailable)?;
    let id = opaque(&format!(
        "tg-session-{}",
        random
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    ))?;
    let (cookie, csrf, hash) = platform_cookie(mac_key, id.as_str(), 1)?;
    let now = clock.value();
    let owner = identity.is_owner();
    #[cfg(feature = "ft-provisioning")]
    let owner = owner || uow.ft_initial_owner_matches(source);
    let class = if owner {
        AuthorityClass::Privileged
    } else {
        AuthorityClass::Member
    };
    let hard = add_seconds(now, class.hard_seconds())?;
    let epoch = positive(identity.epoch())?;
    let row = SessionRecord {
        id,
        version: positive(1)?,
        created_at: now,
        updated_at: now,
        tenant_id: None,
        subject_id: opaque(identity.subject_id())?,
        audience: source.subject().audience().as_str().into(),
        session_epoch: positive(1)?,
        expires_at: access_deadline(now, hard, now, class.idle_seconds())?,
        state: StoredSessionState::Active,
        scope_kind: SessionScopeKind::GlobalOwner,
        global_owner_id: Some(opaque(identity.subject_id())?),
        purpose: SessionPurpose::Standard,
        bootstrap_nomination_id: None,
        last_activity_at: now,
        hard_expires_at: hard,
        inactivity_seconds: class.idle_seconds(),
        authority_class: class,
        access_token_hash: hash,
        refresh_token_hash: hash,
        credential_hash_key_version: key_version,
        refresh_generation: positive(1)?,
        identity_epoch: epoch.clone(),
        binding_epoch: Some(positive(1)?),
        privacy_epoch: epoch,
        audience_source_kind: AudienceSourceKind::BotBinding,
        audience_binding_id: Some(opaque(super::audience::TELEGRAM_PLATFORM_BINDING_ID)?),
    };
    row.validate_shape()?;
    Ok(TelegramSessionPlan {
        binding: uow.binding(),
        record: row,
        cookie,
        csrf,
    })
}
pub(crate) fn plan_telegram_owner_promotion(
    uow: &IdentityUnitOfWork,
    current: &super::store::CurrentTelegramSession,
    clock: &DbUtc,
    mac_key: &[u8],
) -> Result<TelegramSessionPlan> {
    current
        .ensure_uow(uow, clock)
        .map_err(|_| SessionError::SourceMismatch)?;
    let mut row = current.record().clone();
    row.check_deadlines(clock.value(), true)?;
    row.version = increment(&row.version)?;
    row.session_epoch = increment(&row.session_epoch)?;
    row.refresh_generation = increment(&row.refresh_generation)?;
    row.updated_at = clock.value();
    row.last_activity_at = clock.value();
    row.authority_class = AuthorityClass::Privileged;
    row.inactivity_seconds = 900;
    row.hard_expires_at = std::cmp::min(row.hard_expires_at, add_seconds(row.created_at, 28800)?);
    row.expires_at = access_deadline(clock.value(), row.hard_expires_at, clock.value(), 900)?;
    let generation = positive_to_pg_i64(&row.refresh_generation)
        .map_err(|_| SessionError::PhysicalRepresentationUnavailable)?;
    let (cookie, csrf, hash) = platform_cookie(mac_key, row.id.as_str(), generation)?;
    row.access_token_hash = hash;
    row.refresh_token_hash = hash;
    row.validate_shape()?;
    Ok(TelegramSessionPlan {
        binding: uow.binding(),
        record: row,
        cookie,
        csrf,
    })
}

/// Pending native FIRST_OWNER transition. This does not create bootstrap
/// admission: the source must already have legitimately issued an authenticated
/// restricted Access session and the native lifecycle must supply sealed admission.
/// No production source/callsite is installed by this helper.
pub(crate) fn plan_native_first_owner_tenant_transition(
    uow: &IdentityUnitOfWork,
    authenticated: &AuthenticatedSession,
    admission: crate::project_team::shared::ProjectSessionAdmission,
    clock: &DbUtc,
    mac_key: &[u8],
) -> Result<TelegramSessionPlan> {
    if !authenticated.matches_mfa_uow(uow)
        || !uow.matches_binding(clock.binding())
        || authenticated.credential_purpose() != CookiePurpose::Access
        || authenticated.purpose() != SessionPurpose::BootstrapRestricted
        || authenticated.scope_kind() != SessionScopeKind::GlobalOwner
        || !admission.owner()
    {
        return Err(SessionError::AuthorityUnavailable);
    }
    admission
        .check(uow, authenticated)
        .map_err(|_| SessionError::AuthorityUnavailable)?;
    let mut row = authenticated.record.clone();
    row.check_deadlines(clock.value(), true)?;
    if row.audience_source_kind != AudienceSourceKind::IndependentBootstrap {
        return Err(SessionError::SourceMismatch);
    }
    row.version = increment(&row.version)?;
    row.session_epoch = increment(&row.session_epoch)?;
    row.refresh_generation = increment(&row.refresh_generation)?;
    row.updated_at = clock.value();
    row.last_activity_at = clock.value();
    row.state = StoredSessionState::Active;
    row.purpose = SessionPurpose::Standard;
    row.authority_class = AuthorityClass::Privileged;
    row.scope_kind = SessionScopeKind::Tenant;
    row.tenant_id = Some(opaque(admission.project_id())?);
    row.global_owner_id = None;
    // Retain nomination ID: it is the IndependentBootstrap lineage anchor.
    row.inactivity_seconds = row.authority_class.idle_seconds();
    // Keep the original Session hard deadline. The short nomination/access
    // deadline gates admission, not the lifetime of the resulting Tenant session.
    row.expires_at = access_deadline(
        clock.value(),
        row.hard_expires_at,
        row.last_activity_at,
        row.inactivity_seconds,
    )?;
    let generation = positive_to_pg_i64(&row.refresh_generation)
        .map_err(|_| SessionError::PhysicalRepresentationUnavailable)?;
    let (cookie, csrf, hash) = platform_cookie(mac_key, row.id.as_str(), generation)?;
    row.access_token_hash = hash;
    row.refresh_token_hash = hash;
    row.validate_shape()?;
    Ok(TelegramSessionPlan {
        binding: uow.binding(),
        record: row,
        cookie,
        csrf,
    })
}

/// Canonical normal native Access frame digest for the existing browser cookie
/// verifier. Only the server-resolved current key is accepted by the caller.
pub(crate) fn native_browser_access_digest(
    raw: &str,
    key_text: &[u8],
) -> Result<(String, i64, String)> {
    let frame = PrivateCookieFrame::decode(raw, CookiePurpose::Access)?;
    let text = std::str::from_utf8(key_text).map_err(|_| SessionError::InvalidProfile)?;
    let key = decode_secret(text.trim())?;
    let name = CookieName::parse("genezis_session")?;
    let hash = credential_mac(&key, &name, &frame)?.finalize().into_bytes();
    let generation =
        positive_to_pg_i64(frame.generation()).map_err(|_| SessionError::InvalidRecord)?;
    Ok((
        frame.session_id().as_str().to_owned(),
        generation,
        hash.iter().map(|b| format!("{b:02x}")).collect(),
    ))
}
