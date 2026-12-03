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
    fn row() -> SessionRecord {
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
        assert_ne!(a.secret, b.secret);
        assert_eq!(
            PrivateCookieFrame::decode(&a.encode().unwrap(), CookiePurpose::Access)
                .unwrap()
                .secret,
            a.secret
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
        r.expires_at = r.hard_expires_at;
        r.last_activity_at = r.hard_expires_at - Duration::seconds(1);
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
