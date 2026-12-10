//! B08-R2 provider source. Network verification happens BEFORE primary SQL locks.
//! A raw JWT/WebApp cookie/client role cannot deserialize this sealed result.
use super::bootstrap_policy::{BootstrapInputError, BootstrapPolicy, Result};

pub(crate) struct VerifiedProviderAssertion {
    provider_subject: String,
    oidc_subject: String,
    nonce_hash: String,
    proof_mac: String,
    policy_fingerprint: String,
    key_id: String,
    key_sha256: String,
    jwks_sha256: String,
    jwks_checked_at: i64,
    issued_at: i64,
    verified_at: i64,
    expires_at: i64,
}
impl std::fmt::Debug for VerifiedProviderAssertion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VerifiedProviderAssertion([sealed private facts])")
    }
}
impl VerifiedProviderAssertion {
    pub(crate) fn provider_subject(&self) -> &str {
        &self.provider_subject
    }
    pub(crate) fn oidc_subject(&self) -> &str {
        &self.oidc_subject
    }
    pub(crate) fn nonce_hash(&self) -> &str {
        &self.nonce_hash
    }
    pub(crate) fn proof_mac(&self) -> &str {
        &self.proof_mac
    }
    pub(crate) fn policy_fingerprint(&self) -> &str {
        &self.policy_fingerprint
    }
    pub(crate) fn key_id(&self) -> &str {
        &self.key_id
    }
    pub(crate) fn key_sha256(&self) -> &str {
        &self.key_sha256
    }
    pub(crate) fn jwks_sha256(&self) -> &str {
        &self.jwks_sha256
    }
    pub(crate) fn jwks_checked_at(&self) -> i64 {
        self.jwks_checked_at
    }
    pub(crate) fn issued_at(&self) -> i64 {
        self.issued_at
    }
    pub(crate) fn verified_at(&self) -> i64 {
        self.verified_at
    }
    pub(crate) fn expires_at(&self) -> i64 {
        self.expires_at
    }
    pub(crate) fn ensure_policy_current(&self, policy: &BootstrapPolicy, now: i64) -> Result<()> {
        if self.policy_fingerprint != policy.fingerprint()
            || now < self.verified_at
            || now >= self.expires_at
        {
            return Err(BootstrapInputError::Stale);
        }
        Ok(())
    }
}

use super::bootstrap_policy::{MAX_SAFE_INTEGER, TELEGRAM_JWKS, sha256, strict_json};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use rustls::{
    ClientConfig, ClientConnection, RootCertStore, StreamOwned,
    pki_types::{CertificateDer, ServerName, pem::PemObject},
};
use serde::Deserialize;
use sha2::Sha256;
use std::{
    io::{self, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

const MAX_JWT: usize = 16_384;
const MAX_JWKS: usize = 65_536;
const MAX_HTTP: usize = MAX_JWKS + 8192;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    alg: String,
    kid: String,
    #[serde(default)]
    typ: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Claims {
    iss: String,
    aud: String,
    sub: String,
    nonce: String,
    iat: u64,
    exp: u64,
    id: u64,
    #[serde(default, rename = "name")]
    _name: Option<String>,
    #[serde(default, rename = "given_name")]
    _given_name: Option<String>,
    #[serde(default, rename = "family_name")]
    _family_name: Option<String>,
    #[serde(default, rename = "preferred_username")]
    _preferred_username: Option<String>,
    #[serde(default, rename = "picture")]
    _picture: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Jwks {
    keys: Vec<Jwk>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Jwk {
    kty: String,
    kid: String,
    n: String,
    e: String,
    #[serde(default)]
    alg: Option<String>,
    #[serde(default, rename = "use")]
    usage: Option<String>,
}
struct RsaKey {
    id: String,
    der: Vec<u8>,
    digest: String,
}
struct Cache {
    keys: Vec<RsaKey>,
    digest: String,
    checked_at: i64,
}
/// Installed server transport, never an assertion-header/body key URL. Only
/// `new` selects the normative endpoint. `isolated_tls` is an explicit trusted
/// loopback TLS test-provider mount, not a bypass of signature/nonce/policy.
pub(crate) struct BootstrapProvider {
    endpoint: url::Url,
    tls: Arc<ClientConfig>,
    cache: Option<Cache>,
}
impl std::fmt::Debug for BootstrapProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BootstrapProvider([fixed TLS source])")
    }
}
impl BootstrapProvider {
    pub(crate) fn new() -> Result<Self> {
        let file = std::fs::File::open("/etc/ssl/certs/ca-certificates.crt")
            .map_err(|_| BootstrapInputError::Unavailable)?;
        let mut pem = Vec::new();
        file.take(1_048_577)
            .read_to_end(&mut pem)
            .map_err(|_| BootstrapInputError::Unavailable)?;
        if pem.len() > 1_048_576 {
            return Err(BootstrapInputError::Invalid);
        }
        Self::from_tls(TELEGRAM_JWKS, &pem)
    }
    pub(crate) fn isolated_tls(endpoint: &str, ca_pem: &[u8]) -> Result<Self> {
        let url = url::Url::parse(endpoint).map_err(|_| BootstrapInputError::Invalid)?;
        let loopback = match url.host() {
            Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
            Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
            _ => false,
        };
        if !loopback || url.port().is_none() {
            return Err(BootstrapInputError::Denied);
        }
        Self::from_tls(endpoint, ca_pem)
    }
    fn from_tls(endpoint: &str, pem: &[u8]) -> Result<Self> {
        let endpoint = url::Url::parse(endpoint).map_err(|_| BootstrapInputError::Invalid)?;
        if endpoint.scheme() != "https"
            || !endpoint.username().is_empty()
            || endpoint.password().is_some()
            || endpoint.query().is_some()
            || endpoint.fragment().is_some()
            || endpoint.path() != "/.well-known/jwks.json"
            || pem.is_empty()
            || pem.len() > 1_048_576
        {
            return Err(BootstrapInputError::Invalid);
        }
        let mut roots = RootCertStore::empty();
        for cert in CertificateDer::pem_slice_iter(pem) {
            roots
                .add(cert.map_err(|_| BootstrapInputError::Invalid)?)
                .map_err(|_| BootstrapInputError::Invalid)?;
        }
        if roots.is_empty() {
            return Err(BootstrapInputError::Invalid);
        }
        let tls =
            ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_safe_default_protocol_versions()
                .map_err(|_| BootstrapInputError::Invalid)?
                .with_root_certificates(roots)
                .with_no_client_auth();
        Ok(Self {
            endpoint,
            tls: Arc::new(tls),
            cache: None,
        })
    }
    /// Convenience entry for callers that already hold the original context
    /// nonce in memory. Persist ONLY its hash; production context reads use
    /// verify_with_nonce_hash instead of recovering an unsigned JWT nonce.
    pub(crate) fn verify(
        &mut self,
        policy: &BootstrapPolicy,
        expected_nonce: &str,
        raw_jwt: &str,
        now: i64,
    ) -> Result<VerifiedProviderAssertion> {
        let nonce = decode(expected_nonce, 32)?;
        if nonce.len() != 32 || expected_nonce.len() != 43 {
            return Err(BootstrapInputError::Invalid);
        }
        self.verify_with_nonce_hash(policy, &sha256(expected_nonce.as_bytes()), raw_jwt, now)
    }
    /// Expected digest comes from the actual stored private context. Its exact
    /// contract is lowercase hex SHA256(canonical base64url nonce ASCII bytes),
    /// NOT SHA256(decoded random bytes). Verify the JWS before examining its
    /// signed nonce; require canonical 32-byte nonce and matching digest before
    /// sealing. Network happens before SQL locks. Owner then rechecks the SAME
    /// current locked context hash/version/policy/generation before any write.
    pub(crate) fn verify_with_nonce_hash(
        &mut self,
        policy: &BootstrapPolicy,
        expected_nonce_hash: &str,
        raw_jwt: &str,
        now: i64,
    ) -> Result<VerifiedProviderAssertion> {
        policy.ensure_valid_at(now)?;
        if now < 0
            || raw_jwt.len() > MAX_JWT
            || raw_jwt.is_empty()
            || expected_nonce_hash.len() != 64
            || !expected_nonce_hash
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(BootstrapInputError::Invalid);
        }
        let mut parts = raw_jwt.split('.');
        let h = parts.next().ok_or(BootstrapInputError::Invalid)?;
        let c = parts.next().ok_or(BootstrapInputError::Invalid)?;
        let s = parts.next().ok_or(BootstrapInputError::Invalid)?;
        if parts.next().is_some() {
            return Err(BootstrapInputError::Invalid);
        }
        let header: Header = strict_json(&decode(h, 2048)?, 2048)?;
        if header.alg != "RS256"
            || header.kid.is_empty()
            || header.kid.chars().count() > 128
            || header.typ.as_deref().is_some_and(|v| v != "JWT")
        {
            return Err(BootstrapInputError::Denied);
        }
        let signature = decode(s, 1024)?;
        let key = self.selected(&header.kid, now)?;
        let algorithms = rustls::crypto::ring::default_provider().signature_verification_algorithms;
        let verifiers = algorithms
            .mapping
            .iter()
            .find(|(scheme, _)| *scheme == rustls::SignatureScheme::RSA_PKCS1_SHA256)
            .ok_or(BootstrapInputError::Unavailable)?
            .1;
        let signed_len = h.len() + 1 + c.len();
        if !verifiers.iter().any(|v| {
            v.verify_signature(&key.der, &raw_jwt.as_bytes()[..signed_len], &signature)
                .is_ok()
        }) {
            return Err(BootstrapInputError::Denied);
        }
        let claims: Claims = strict_json(&decode(c, MAX_JWT)?, MAX_JWT)?;
        let nonce = decode(&claims.nonce, 32)?;
        if nonce.len() != 32 || claims.nonce.len() != 43 {
            return Err(BootstrapInputError::Invalid);
        }
        let nonce_hash = sha256(claims.nonce.as_bytes());
        if claims.iss != policy.document().provider_issuer
            || claims.aud != policy.document().client_id
            || nonce_hash != expected_nonce_hash
            || claims.sub.is_empty()
            || claims.sub.chars().count() > 128
            || claims.iat > MAX_SAFE_INTEGER
            || claims.exp > MAX_SAFE_INTEGER
            || claims.id == 0
            || claims.id > MAX_SAFE_INTEGER
            || claims.iat > now as u64
            || (now as u64).saturating_sub(claims.iat) > 300
            || claims.exp <= now as u64
            || claims.exp <= claims.iat
        {
            return Err(BootstrapInputError::Denied);
        }
        let proof_mac = policy.with_mac_key(|bytes| {
            let mut mac = Hmac::<Sha256>::new_from_slice(bytes).expect("fixed HMAC key size");
            mac.update(b"BOOT_ASSERT_V1\0");
            mac.update(&policy.document().mac_key_version.to_be_bytes());
            mac.update(raw_jwt.as_bytes());
            format!("{:x}", mac.finalize().into_bytes())
        })?;
        let cache = self
            .cache
            .as_ref()
            .ok_or(BootstrapInputError::Unavailable)?;
        Ok(VerifiedProviderAssertion {
            provider_subject: claims.id.to_string(),
            oidc_subject: claims.sub,
            nonce_hash,
            proof_mac,
            policy_fingerprint: policy.fingerprint().into(),
            key_id: key.id,
            key_sha256: key.digest,
            jwks_sha256: cache.digest.clone(),
            jwks_checked_at: cache.checked_at,
            issued_at: claims.iat as i64,
            verified_at: now,
            expires_at: (claims.exp as i64)
                .min(super::bootstrap_policy::utc(&policy.document().expires_at)?)
                .min((claims.iat as i64) + 300),
        })
    }
    /// Network may refresh <=60s current provider keys. Invoke BEFORE SQL locks;
    /// service additionally rechecks current policy/context/generation under UOW.
    pub(crate) fn revalidate(
        &mut self,
        policy: &BootstrapPolicy,
        assertion: &VerifiedProviderAssertion,
        now: i64,
    ) -> Result<()> {
        assertion.ensure_policy_current(policy, now)?;
        self.require_current_key(policy, assertion.key_id(), assertion.key_sha256(), now)
    }
    /// A metadata check, NOT a provider identity/source constructor. Owning
    /// bind/consume service first verifies the signed candidate and exact locked
    /// admission carrying these fields. This enables restart-safe key checks
    /// without persisting JWT or deserializing a VerifiedProviderAssertion.
    /// Like verify/revalidate, refresh/network must finish BEFORE SQL locks.
    pub(crate) fn require_current_key(
        &mut self,
        policy: &BootstrapPolicy,
        key_id: &str,
        key_sha256: &str,
        now: i64,
    ) -> Result<()> {
        policy.ensure_valid_at(now)?;
        if key_id.is_empty()
            || key_id.chars().count() > 128
            || key_sha256.len() != 64
            || !key_sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(BootstrapInputError::Invalid);
        }
        let key = self.selected(key_id, now)?;
        if key.digest != key_sha256 {
            return Err(BootstrapInputError::Stale);
        }
        Ok(())
    }
    fn selected(&mut self, kid: &str, now: i64) -> Result<RsaKey> {
        let refresh = self
            .cache
            .as_ref()
            .is_none_or(|c| now < c.checked_at || now - c.checked_at >= 60);
        if refresh {
            self.refresh(now)?;
        }
        if !refresh
            && !self
                .cache
                .as_ref()
                .is_some_and(|c| c.keys.iter().any(|k| k.id == kid))
        {
            self.refresh(now)?;
        }
        let key = self
            .cache
            .as_ref()
            .and_then(|c| c.keys.iter().find(|k| k.id == kid))
            .ok_or(BootstrapInputError::Denied)?;
        Ok(RsaKey {
            id: key.id.clone(),
            der: key.der.clone(),
            digest: key.digest.clone(),
        })
    }
    fn refresh(&mut self, now: i64) -> Result<()> {
        // Clear first: a failed refresh must never fall back to stale keys.
        self.cache = None;
        let body = fetch_jwks(&self.endpoint, self.tls.clone())?;
        self.install_jwks(&body, now)
    }
    fn install_jwks(&mut self, body: &[u8], now: i64) -> Result<()> {
        let jwks: Jwks = strict_json(body, MAX_JWKS)?;
        if jwks.keys.is_empty() || jwks.keys.len() > 32 {
            return Err(BootstrapInputError::Invalid);
        }
        let mut keys = Vec::new();
        let mut ids = std::collections::BTreeSet::new();
        for key in jwks.keys {
            if key.kid.is_empty() || key.kid.chars().count() > 128 || !ids.insert(key.kid.clone()) {
                return Err(BootstrapInputError::Invalid);
            }
            if key.kty != "RSA"
                || key.alg.as_deref().is_some_and(|a| a != "RS256")
                || key.usage.as_deref().is_some_and(|u| u != "sig")
            {
                return Err(BootstrapInputError::Denied);
            }
            let n = decode(&key.n, 1024)?;
            let e = decode(&key.e, 8)?;
            if n.is_empty()
                || n[0] == 0
                || n.len() < 256
                || (n.len() == 256 && n[0] & 0x80 == 0)
                || n.len() > 1024
                || n.last().is_none_or(|n| n & 1 == 0)
                || e.is_empty()
                || e[0] == 0
                || e.len() > 8
                || e.last().is_none_or(|e| e & 1 == 0)
                || (e.len() == 1 && e[0] < 3)
            {
                return Err(BootstrapInputError::Invalid);
            }
            let der = rsa_der(&n, &e);
            let digest = sha256(&der);
            keys.push(RsaKey {
                id: key.kid,
                der,
                digest,
            });
        }
        self.cache = Some(Cache {
            keys,
            digest: sha256(body),
            checked_at: now,
        });
        Ok(())
    }
}
fn decode(value: &str, max: usize) -> Result<Vec<u8>> {
    if value.is_empty() || value.len() > max.saturating_mul(4).saturating_add(3) / 3 {
        return Err(BootstrapInputError::Invalid);
    }
    let decoded = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| BootstrapInputError::Invalid)?;
    if decoded.len() > max || URL_SAFE_NO_PAD.encode(&decoded) != value {
        return Err(BootstrapInputError::Invalid);
    }
    Ok(decoded)
}
// DER INTEGER/SEQUENCE framing only; RSA signature math is exclusively rustls.
fn rsa_der(n: &[u8], e: &[u8]) -> Vec<u8> {
    fn tlv(tag: u8, body: &[u8]) -> Vec<u8> {
        let mut v = vec![tag];
        if body.len() < 128 {
            v.push(body.len() as u8);
        } else {
            let bytes = body.len().to_be_bytes();
            let start = bytes
                .iter()
                .position(|b| *b != 0)
                .unwrap_or(bytes.len() - 1);
            v.push(0x80 | (bytes.len() - start) as u8);
            v.extend_from_slice(&bytes[start..]);
        }
        v.extend_from_slice(body);
        v
    }
    fn integer(bytes: &[u8]) -> Vec<u8> {
        if bytes[0] & 0x80 != 0 {
            let mut b = vec![0];
            b.extend_from_slice(bytes);
            tlv(2, &b)
        } else {
            tlv(2, bytes)
        }
    }
    let mut body = integer(n);
    body.extend(integer(e));
    tlv(0x30, &body)
}
struct DeadlineSocket {
    socket: TcpStream,
    deadline: Instant,
}
impl DeadlineSocket {
    fn remaining(&self) -> io::Result<Duration> {
        self.deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or_else(|| io::Error::from(io::ErrorKind::TimedOut))
    }
}
impl Read for DeadlineSocket {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        self.socket.set_read_timeout(Some(self.remaining()?))?;
        self.socket.read(bytes)
    }
}
impl Write for DeadlineSocket {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.socket.set_write_timeout(Some(self.remaining()?))?;
        self.socket.write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.socket.flush()
    }
}
fn fetch_jwks(endpoint: &url::Url, tls: Arc<ClientConfig>) -> Result<Vec<u8>> {
    let deadline = Instant::now() + Duration::from_secs(3);
    let host = endpoint
        .host_str()
        .ok_or(BootstrapInputError::Invalid)?
        .trim_matches(['[', ']'])
        .to_owned();
    let port = endpoint
        .port_or_known_default()
        .ok_or(BootstrapInputError::Invalid)?;
    let (sender, receiver) = mpsc::sync_channel(1);
    let dns_host = host.clone();
    std::thread::spawn(move || {
        let result = (dns_host.as_str(), port)
            .to_socket_addrs()
            .map(|a| a.take(16).collect::<Vec<_>>());
        let _ = sender.send(result);
    });
    let dns_budget = deadline
        .checked_duration_since(Instant::now())
        .ok_or(BootstrapInputError::Unavailable)?;
    let addresses = receiver
        .recv_timeout(dns_budget)
        .map_err(|_| BootstrapInputError::Unavailable)?
        .map_err(|_| BootstrapInputError::Unavailable)?;
    let mut socket = None;
    for address in addresses {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .ok_or(BootstrapInputError::Unavailable)?;
        if let Ok(stream) = TcpStream::connect_timeout(&address, remaining) {
            socket = Some(stream);
            break;
        }
    }
    let socket = DeadlineSocket {
        socket: socket.ok_or(BootstrapInputError::Unavailable)?,
        deadline,
    };
    let name = ServerName::try_from(host).map_err(|_| BootstrapInputError::Invalid)?;
    let connection =
        ClientConnection::new(tls, name).map_err(|_| BootstrapInputError::Unavailable)?;
    let mut stream = StreamOwned::new(connection, socket);
    let host_header = &endpoint[url::Position::BeforeHost..url::Position::AfterPort];
    let request = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nAccept: application/json\r\nConnection: close\r\n\r\n",
        endpoint.path(),
        host_header
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|_| BootstrapInputError::Unavailable)?;
    let mut response = Vec::new();
    loop {
        let mut buffer = [0u8; 8192];
        let count = stream
            .read(&mut buffer)
            .map_err(|_| BootstrapInputError::Unavailable)?;
        if count == 0 {
            break;
        }
        if count > MAX_HTTP - response.len() {
            return Err(BootstrapInputError::Invalid);
        }
        response.extend_from_slice(&buffer[..count]);
        if let Some(split) = response.windows(4).position(|w| w == b"\r\n\r\n") {
            if split > 8192 {
                return Err(BootstrapInputError::Invalid);
            }
            let header = std::str::from_utf8(&response[..split])
                .map_err(|_| BootstrapInputError::Invalid)?;
            let body = &response[split + 4..];
            let length = header.split("\r\n").skip(1).find_map(|line| {
                let (name, value) = line.split_once(':')?;
                if name.eq_ignore_ascii_case("content-length") {
                    value.trim().parse::<usize>().ok()
                } else {
                    None
                }
            });
            if length.is_some_and(|size| body.len() >= size)
                || (body.ends_with(b"0\r\n\r\n") && http_body(&response).is_ok())
            {
                break;
            }
        }
    }
    http_body(&response)
}
fn http_body(response: &[u8]) -> Result<Vec<u8>> {
    let split = response
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or(BootstrapInputError::Invalid)?;
    if split > 8192 {
        return Err(BootstrapInputError::Invalid);
    }
    let header =
        std::str::from_utf8(&response[..split]).map_err(|_| BootstrapInputError::Invalid)?;
    let mut lines = header.split("\r\n");
    // No redirect is ever followed, including to a second approved-looking URL.
    if !matches!(
        lines.next().and_then(|s| s.split_whitespace().nth(1)),
        Some("200")
    ) {
        return Err(BootstrapInputError::Unavailable);
    }
    let mut length = None;
    let mut chunked = false;
    for line in lines {
        let (key, value) = line.split_once(':').ok_or(BootstrapInputError::Invalid)?;
        let value = value.trim();
        if key.eq_ignore_ascii_case("content-length") {
            if length.is_some() || value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
                return Err(BootstrapInputError::Invalid);
            }
            length = Some(
                value
                    .parse::<usize>()
                    .map_err(|_| BootstrapInputError::Invalid)?,
            );
        } else if key.eq_ignore_ascii_case("transfer-encoding") {
            if chunked || !value.eq_ignore_ascii_case("chunked") {
                return Err(BootstrapInputError::Invalid);
            }
            chunked = true;
        } else if key.eq_ignore_ascii_case("content-encoding")
            && !value.eq_ignore_ascii_case("identity")
        {
            return Err(BootstrapInputError::Invalid);
        }
    }
    let body = &response[split + 4..];
    if chunked {
        if length.is_some() {
            return Err(BootstrapInputError::Invalid);
        }
        let mut bytes = body;
        let mut decoded = Vec::new();
        loop {
            let end = bytes
                .windows(2)
                .position(|w| w == b"\r\n")
                .ok_or(BootstrapInputError::Invalid)?;
            if end == 0 || end > 8 || !bytes[..end].iter().all(u8::is_ascii_hexdigit) {
                return Err(BootstrapInputError::Invalid);
            }
            let size = usize::from_str_radix(
                std::str::from_utf8(&bytes[..end]).map_err(|_| BootstrapInputError::Invalid)?,
                16,
            )
            .map_err(|_| BootstrapInputError::Invalid)?;
            bytes = &bytes[end + 2..];
            if size == 0 {
                if bytes != b"\r\n" {
                    return Err(BootstrapInputError::Invalid);
                }
                break;
            }
            if size > MAX_JWKS - decoded.len()
                || bytes.len() < size + 2
                || &bytes[size..size + 2] != b"\r\n"
            {
                return Err(BootstrapInputError::Invalid);
            }
            decoded.extend_from_slice(&bytes[..size]);
            bytes = &bytes[size + 2..];
        }
        Ok(decoded)
    } else {
        if length.is_some_and(|n| n != body.len()) || body.len() > MAX_JWKS {
            return Err(BootstrapInputError::Invalid);
        }
        Ok(body.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::super::bootstrap_policy::tests::{NOW, fixture_policy};
    use super::*;
    use std::{path::PathBuf, process::Command};
    fn root() -> PathBuf {
        PathBuf::from(std::env::var("B08_S3_FIXTURES").expect("explicit isolated fixture root"))
    }
    fn jwt(claims: &serde_json::Value, header: serde_json::Value) -> String {
        let signing = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header).unwrap()),
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(claims).unwrap())
        );
        let scratch = std::env::temp_dir().join(format!(
            "b08-rs256-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("unit")
        ));
        std::fs::create_dir_all(&scratch).unwrap();
        let message = scratch.join("message");
        let signature = scratch.join("signature");
        std::fs::write(&message, signing.as_bytes()).unwrap();
        let status = Command::new("openssl")
            .args(["dgst", "-sha256", "-sign"])
            .arg(root().join("rsa_private.pem"))
            .arg("-out")
            .arg(&signature)
            .arg(&message)
            .output()
            .unwrap();
        assert!(status.status.success(), "isolated OpenSSL signing failed");
        format!(
            "{signing}.{}",
            URL_SAFE_NO_PAD.encode(std::fs::read(signature).unwrap())
        )
    }
    fn claims(nonce: &str) -> serde_json::Value {
        serde_json::json!({"iss":"https://oauth.telegram.org","aud":"123","sub":"not-the-telegram-id","nonce":nonce,"iat":NOW-1,"exp":NOW+299,"id":123456,"name":"Test User","given_name":"Test","family_name":"User","preferred_username":"test","picture":"https://example.invalid/avatar"})
    }
    fn provider() -> BootstrapProvider {
        // Construct the exact strict TLS configuration; preinstall bounded
        // current JWKS locally for signature negatives, not a success verifier.
        let ca = std::fs::read(root().join("ca.pem")).unwrap();
        let mut provider =
            BootstrapProvider::isolated_tls("https://127.0.0.1:9/.well-known/jwks.json", &ca)
                .unwrap();
        provider
            .install_jwks(&std::fs::read(root().join("jwks.json")).unwrap(), NOW)
            .unwrap();
        provider
    }
    #[test]
    fn actual_rs256_and_nonce_time_subject_header_negatives() {
        let policy = fixture_policy("valid").unwrap();
        let mut provider = provider();
        let nonce = URL_SAFE_NO_PAD.encode([7u8; 32]);
        let header = serde_json::json!({"alg":"RS256","kid":"rsa-test","typ":"JWT"});
        let raw = jwt(&claims(&nonce), header.clone());
        let verified = provider.verify(&policy, &nonce, &raw, NOW).unwrap();
        assert_eq!(verified.provider_subject(), "123456");
        assert_ne!(verified.provider_subject(), verified.oidc_subject());
        provider.revalidate(&policy, &verified, NOW + 1).unwrap();
        assert!(
            provider
                .verify(&policy, &URL_SAFE_NO_PAD.encode([8u8; 32]), &raw, NOW)
                .is_err()
        );
        let mut tampered = raw.into_bytes();
        let last = tampered.len() - 3;
        tampered[last] = if tampered[last] == b'A' { b'B' } else { b'A' };
        assert!(
            provider
                .verify(
                    &policy,
                    &nonce,
                    std::str::from_utf8(&tampered).unwrap(),
                    NOW
                )
                .is_err()
        );
        for (field, value) in [
            ("iss", serde_json::json!("https://attacker.invalid")),
            ("aud", serde_json::json!("999")),
            ("iat", serde_json::json!(NOW + 1)),
            ("iat", serde_json::json!(NOW - 301)),
            ("exp", serde_json::json!(NOW)),
        ] {
            let mut c = claims(&nonce);
            c[field] = value;
            assert!(
                provider
                    .verify(&policy, &nonce, &jwt(&c, header.clone()), NOW)
                    .is_err()
            );
        }
        let mut nested = claims(&nonce);
        nested.as_object_mut().unwrap().remove("id");
        nested["profile"] = serde_json::json!({"id":123456});
        assert!(provider.verify(&policy, &nonce, &jwt(&nested, header.clone()), NOW).is_err());
        for id in [
            serde_json::json!(0),
            serde_json::json!(9_007_199_254_740_992u64),
            serde_json::json!(123.5),
            serde_json::json!("123"),
        ] {
            let mut c = claims(&nonce);
            c["id"] = id;
            assert!(
                provider
                    .verify(&policy, &nonce, &jwt(&c, header.clone()), NOW)
                    .is_err()
            );
        }
        for h in [
            serde_json::json!({"alg":"none","kid":"rsa-test"}),
            serde_json::json!({"alg":"RS256","kid":"rsa-test","jku":"https://attacker.invalid"}),
            serde_json::json!({"alg":"RS256","kid":"rsa-test","crit":["test"]}),
        ] {
            assert!(
                provider
                    .verify(&policy, &nonce, &jwt(&claims(&nonce), h), NOW)
                    .is_err()
            );
        }
        let changed = fixture_policy("version2").unwrap();
        assert!(provider.revalidate(&changed, &verified, NOW + 1).is_err());
        let mut replacement: serde_json::Value =
            serde_json::from_slice(&std::fs::read(root().join("jwks2.json")).unwrap()).unwrap();
        replacement["keys"][0]["kid"] = serde_json::json!("rsa-test");
        provider
            .install_jwks(&serde_json::to_vec(&replacement).unwrap(), NOW + 1)
            .unwrap();
        assert!(provider.revalidate(&policy, &verified, NOW + 1).is_err());
    }
    #[test]
    fn stored_context_nonce_hash_matching_and_wrong() {
        let policy = fixture_policy("valid").unwrap();
        let mut provider = provider();
        let nonce = URL_SAFE_NO_PAD.encode([7u8; 32]);
        let raw = jwt(
            &claims(&nonce),
            serde_json::json!({"alg":"RS256","kid":"rsa-test"}),
        );
        let stored_hash = sha256(nonce.as_bytes());
        let assertion = provider
            .verify_with_nonce_hash(&policy, &stored_hash, &raw, NOW)
            .unwrap();
        assert_eq!(assertion.nonce_hash(), stored_hash);
        assert!(
            provider
                .verify_with_nonce_hash(
                    &policy,
                    &sha256(URL_SAFE_NO_PAD.encode([8u8; 32]).as_bytes()),
                    &raw,
                    NOW
                )
                .is_err()
        );
    }
    #[test]
    fn bounded_jwks_http_and_key_size_denials() {
        let mut provider = provider();
        let mut small: serde_json::Value =
            serde_json::from_slice(&std::fs::read(root().join("jwks.json")).unwrap()).unwrap();
        small["keys"][0]["n"] = serde_json::json!(URL_SAFE_NO_PAD.encode([255u8; 128]));
        assert!(
            provider
                .install_jwks(&serde_json::to_vec(&small).unwrap(), NOW)
                .is_err()
        );
        assert!(
            provider
                .install_jwks(br#"{"keys":[],"keys":[]}"#, NOW)
                .is_err()
        );
        assert!(http_body(b"HTTP/1.1 302 Found\r\nLocation: https://oauth.telegram.org/.well-known/jwks.json\r\n\r\n").is_err());
        assert!(http_body(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n").is_err());
        assert_eq!(
            http_body(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\n{}\r\n0\r\n\r\n")
                .unwrap(),
            b"{}"
        );
    }
    #[test]
    fn actual_loopback_tls_fetch_unknown_kid_refresh_and_removed_key() {
        let policy = fixture_policy("valid").unwrap();
        let endpoint = std::env::var("B08_S3_TLS_ENDPOINT")
            .expect("explicit isolated HTTPS JWKS test provider");
        let ca = std::fs::read(root().join("ca.pem")).unwrap();
        let mut provider = BootstrapProvider::isolated_tls(&endpoint, &ca).unwrap();
        let nonce = URL_SAFE_NO_PAD.encode([7u8; 32]);
        let raw = jwt(
            &claims(&nonce),
            serde_json::json!({"alg":"RS256","kid":"rsa-test"}),
        );
        let assertion = provider.verify(&policy, &nonce, &raw, NOW).unwrap();
        // Fixture serves key1 initially, then key2 on the one unknown-kid refresh.
        assert!(provider.selected("unknown-kid", NOW + 1).is_err());
        assert!(provider.revalidate(&policy, &assertion, NOW + 2).is_err());
        assert!(
            BootstrapProvider::isolated_tls("http://127.0.0.1:443/.well-known/jwks.json", &ca)
                .is_err()
        );
        assert!(
            BootstrapProvider::isolated_tls(
                "https://example.invalid:443/.well-known/jwks.json",
                &ca
            )
            .is_err()
        );
    }
}
