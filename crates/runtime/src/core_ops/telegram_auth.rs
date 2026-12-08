//! FUNCTIONAL-LIVE-ACTIVATION-01 Wave 1 (S5): Telegram Mini App `initData`
//! HMAC-SHA256 verification and runtime secret custody reader.
//!
//! Security & architectural invariants:
//! - Implements official Telegram WebApp `initData` validation:
//!   `secret_key = HMAC-SHA256(key = b"WebAppData", msg = bot_token)` and
//!   `mac = HMAC-SHA256(key = secret_key, msg = sorted_url_decoded_key_eq_val_lines)`.
//! - Constant-time 32-byte MAC comparison; verifies signature BEFORE trusting any
//!   `auth_date` or `user` JSON payload.
//! - Rejects missing/malformed `hash`, future skew (`auth_date > now_secs + 60`),
//!   expired payloads (`now_secs - auth_date > max_age_secs`), and missing/zero `user.id`.
//! - `read_runtime_secret` always attempts frozen `crate::secret_resolver::SecretResolver::open`
//!   first on Linux and only uses the strict non-symlink `0700`/`0600` fallback when
//!   `allow_non_owner_uid_fallback == true` (never in VDS `pilot` deployment).
//! - Zero ambient wall-clock calls; zero external `hex` crate; Rust 1.85.0 edition 2024 clean.

use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{error::Error, fmt, path::Path};

type HmacSha256 = Hmac<Sha256>;

pub const DEFAULT_INIT_DATA_MAX_AGE_SECS: i64 = 86_400;
const MAX_FUTURE_SKEW_SECS: i64 = 60;
const MAX_RUNTIME_SECRET_BYTES: u64 = 16_384;

// ============================================================================
// Public Verified Identity & Closed Error Types (`API_SEAMS.md` Section 3)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedTelegramWebAppUser {
    pub user_id: u64,
    pub auth_date: i64,
    pub query_id: Option<String>,
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub init_data_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelegramAuthError {
    MissingHash,
    InvalidHashFormat,
    SignatureMismatch,
    MissingAuthDate,
    ExpiredAuthDate,
    FutureAuthDate,
    MissingUser,
    InvalidUserJson,
}

impl fmt::Display for TelegramAuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TELEGRAM_AUTH:{self:?}")
    }
}

impl Error for TelegramAuthError {}

// ============================================================================
// Telegram WebApp `initData` Verification & Deterministic Identifiers
// ============================================================================

/// Verifies Telegram Mini App `initData` cryptographically per the Telegram WebApp spec.
pub fn verify_telegram_webapp_init_data(
    raw_init_data: &str,
    bot_token: &str,
    now_secs: i64,
    max_age_secs: i64,
) -> Result<VerifiedTelegramWebAppUser, TelegramAuthError> {
    if raw_init_data.trim().is_empty() {
        return Err(TelegramAuthError::MissingHash);
    }

    let mut hash_hex: Option<String> = None;
    let mut check_pairs: Vec<(String, String)> = Vec::new();

    for (k, v) in url::form_urlencoded::parse(raw_init_data.as_bytes()) {
        if k == "hash" {
            if hash_hex.is_some() {
                return Err(TelegramAuthError::InvalidHashFormat);
            }
            hash_hex = Some(v.into_owned());
        } else {
            check_pairs.push((k.into_owned(), v.into_owned()));
        }
    }

    let provided_hash_hex = match hash_hex {
        Some(h) if !h.is_empty() => h,
        _ => return Err(TelegramAuthError::MissingHash),
    };
    let provided_mac = decode_hex_32(&provided_hash_hex).ok_or(TelegramAuthError::InvalidHashFormat)?;

    if bot_token.is_empty() {
        return Err(TelegramAuthError::SignatureMismatch);
    }

    check_pairs.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let data_check_string = build_data_check_string(&check_pairs);

    let expected_mac = compute_webapp_mac(&data_check_string, bot_token)
        .ok_or(TelegramAuthError::SignatureMismatch)?;
    if !constant_time_eq_32(&expected_mac, &provided_mac) {
        return Err(TelegramAuthError::SignatureMismatch);
    }

    let auth_date_raw = find_pair(&check_pairs, "auth_date")
        .filter(|s| !s.is_empty())
        .ok_or(TelegramAuthError::MissingAuthDate)?;
    let auth_date = auth_date_raw
        .parse::<i64>()
        .ok()
        .filter(|&ts| ts > 0)
        .ok_or(TelegramAuthError::MissingAuthDate)?;

    if auth_date > now_secs.saturating_add(MAX_FUTURE_SKEW_SECS) {
        return Err(TelegramAuthError::FutureAuthDate);
    }
    let effective_max_age = if max_age_secs <= 0 {
        DEFAULT_INIT_DATA_MAX_AGE_SECS
    } else {
        max_age_secs
    };
    if now_secs.saturating_sub(auth_date) > effective_max_age {
        return Err(TelegramAuthError::ExpiredAuthDate);
    }

    let user_raw = find_pair(&check_pairs, "user")
        .filter(|s| !s.is_empty())
        .ok_or(TelegramAuthError::MissingUser)?;
    let user_val: Value =
        serde_json::from_str(user_raw).map_err(|_| TelegramAuthError::InvalidUserJson)?;
    let user_obj = user_val
        .as_object()
        .ok_or(TelegramAuthError::InvalidUserJson)?;

    let user_id = user_obj
        .get("id")
        .and_then(Value::as_u64)
        .filter(|&id| id > 0)
        .ok_or(TelegramAuthError::InvalidUserJson)?;
    let username = user_obj
        .get("username")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let first_name = user_obj
        .get("first_name")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let query_id = find_pair(&check_pairs, "query_id")
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    let init_data_digest = Sha256::digest(raw_init_data.as_bytes());
    let init_data_hash = encode_hex(&init_data_digest);

    Ok(VerifiedTelegramWebAppUser {
        user_id,
        auth_date,
        query_id,
        username,
        first_name,
        init_data_hash,
    })
}

pub fn telegram_subject_id(user_id: u64) -> String {
    format!("subj-tg-{user_id}")
}

pub fn owner_session_id(user_id: u64) -> String {
    format!("sess-tg-owner-{user_id}")
}

/// Deterministic Telegram WebApp `initData` signer for unit and functional tests.
pub fn sign_telegram_webapp_init_data_for_test(pairs: &[(&str, &str)], bot_token: &str) -> String {
    let mut filtered: Vec<(String, String)> = pairs
        .iter()
        .filter(|(k, _)| *k != "hash")
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    filtered.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

    let data_check_string = build_data_check_string(&filtered);
    let mac = compute_webapp_mac(&data_check_string, bot_token).unwrap_or([0u8; 32]);
    let hash_hex = encode_hex(&mac);

    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in &filtered {
        serializer.append_pair(k, v);
    }
    serializer.append_pair("hash", &hash_hex);
    serializer.finish()
}

// ============================================================================
// Runtime Secret Custody Reader (`API_SEAMS.md` Section 1)
// ============================================================================

/// Reads a mounted runtime secret from `secrets_dir`.
///
/// Accepts both `<secret_id>/<version>` (e.g., `platform_bot_token/1`) and canonical
/// `file:///<secret_id>?version=<version>` references. Always attempts frozen
/// `SecretResolver::open` first on Linux; only uses the strict non-symlink fallback when
/// `allow_non_owner_uid_fallback == true` (loopback CI/tests). Never leaks secret values
/// in error strings.
pub fn read_runtime_secret(
    secrets_dir: &Path,
    secret_ref: &str,
    allow_non_owner_uid_fallback: bool,
) -> Result<String, String> {
    let (key, version) = parse_secret_id_and_version(secret_ref)?;

    #[cfg(target_os = "linux")]
    {
        let epoch: genezis_contracts::PositiveInteger = "1"
            .parse()
            .map_err(|_| "SECRET_EPOCH_INVALID".to_owned())?;
        let uri = format!("file:///{key}?version={version}");
        let parsed_ref = crate::secret_resolver::SecretRef::parse(&uri)
            .map_err(|_| "SECRET_REF_INVALID".to_owned())?;

        match crate::secret_resolver::SecretResolver::open(secrets_dir, epoch.clone()) {
            Ok(mut resolver) => match resolver.resolve(&parsed_ref, &epoch) {
                Ok(secret_val) => {
                    let trimmed = secret_val.expose(|v| v.trim_end_matches(['\n', '\r']).to_owned());
                    if trimmed.is_empty() {
                        return Err("SECRET_EMPTY".to_owned());
                    }
                    return Ok(trimmed);
                }
                Err(_) if !allow_non_owner_uid_fallback => {
                    return Err("SECRET_RESOLVE_FAILED".to_owned());
                }
                Err(_) => {}
            },
            Err(_) if !allow_non_owner_uid_fallback => {
                return Err("SECRET_CUSTODY_FAILED".to_owned());
            }
            Err(_) => {}
        }
    }

    if !allow_non_owner_uid_fallback {
        return Err("SECRET_CUSTODY_UNAVAILABLE".to_owned());
    }

    read_runtime_secret_fallback(secrets_dir, &key, &version)
}

fn parse_secret_id_and_version(secret_ref: &str) -> Result<(String, String), String> {
    let trimmed = secret_ref.trim();
    let (key, version) = if let Some(rest) = trimmed.strip_prefix("file:///") {
        rest.split_once("?version=")
            .ok_or_else(|| "SECRET_REF_INVALID".to_owned())?
    } else {
        let (k, v) = trimmed
            .split_once('/')
            .ok_or_else(|| "SECRET_REF_INVALID".to_owned())?;
        if v.contains('/') {
            return Err("SECRET_REF_INVALID".to_owned());
        }
        (k, v)
    };

    if !(1..=128).contains(&key.len())
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        || !(1..=16).contains(&version.len())
        || !matches!(version.as_bytes().first(), Some(b'1'..=b'9'))
        || !version.bytes().all(|b| b.is_ascii_digit())
    {
        return Err("SECRET_REF_INVALID".to_owned());
    }

    Ok((key.to_owned(), version.to_owned()))
}

#[cfg(unix)]
fn read_runtime_secret_fallback(
    secrets_dir: &Path,
    key: &str,
    version: &str,
) -> Result<String, String> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    let root_meta = std::fs::symlink_metadata(secrets_dir)
        .map_err(|_| "SECRET_ROOT_MISSING".to_owned())?;
    if root_meta.file_type().is_symlink()
        || !root_meta.file_type().is_dir()
        || (root_meta.permissions().mode() & 0o077) != 0
    {
        return Err("SECRET_ROOT_CUSTODY".to_owned());
    }
    let expected_uid = root_meta.uid();

    let dir_path = secrets_dir.join(key);
    let dir_meta =
        std::fs::symlink_metadata(&dir_path).map_err(|_| "SECRET_DIR_MISSING".to_owned())?;
    if dir_meta.file_type().is_symlink()
        || !dir_meta.file_type().is_dir()
        || (dir_meta.permissions().mode() & 0o077) != 0
        || dir_meta.uid() != expected_uid
    {
        return Err("SECRET_DIR_CUSTODY".to_owned());
    }

    let file_path = dir_path.join(version);
    let file_meta =
        std::fs::symlink_metadata(&file_path).map_err(|_| "SECRET_FILE_MISSING".to_owned())?;
    let file_perm = file_meta.permissions().mode() & 0o777;
    if file_meta.file_type().is_symlink()
        || !file_meta.file_type().is_file()
        || (file_meta.permissions().mode() & 0o077) != 0
        || !matches!(file_perm, 0o600 | 0o400)
        || file_meta.uid() != expected_uid
        || file_meta.len() == 0
        || file_meta.len() > MAX_RUNTIME_SECRET_BYTES
    {
        return Err("SECRET_FILE_CUSTODY".to_owned());
    }

    let raw = std::fs::read_to_string(&file_path).map_err(|_| "SECRET_READ_FAILED".to_owned())?;
    let trimmed = raw.trim_end_matches(['\n', '\r']);
    if trimmed.is_empty() {
        return Err("SECRET_EMPTY".to_owned());
    }
    Ok(trimmed.to_owned())
}

#[cfg(not(unix))]
fn read_runtime_secret_fallback(
    secrets_dir: &Path,
    key: &str,
    version: &str,
) -> Result<String, String> {
    let root_meta = std::fs::symlink_metadata(secrets_dir)
        .map_err(|_| "SECRET_ROOT_MISSING".to_owned())?;
    if root_meta.file_type().is_symlink() || !root_meta.file_type().is_dir() {
        return Err("SECRET_ROOT_CUSTODY".to_owned());
    }

    let dir_path = secrets_dir.join(key);
    let dir_meta =
        std::fs::symlink_metadata(&dir_path).map_err(|_| "SECRET_DIR_MISSING".to_owned())?;
    if dir_meta.file_type().is_symlink() || !dir_meta.file_type().is_dir() {
        return Err("SECRET_DIR_CUSTODY".to_owned());
    }

    let file_path = dir_path.join(version);
    let file_meta =
        std::fs::symlink_metadata(&file_path).map_err(|_| "SECRET_FILE_MISSING".to_owned())?;
    if file_meta.file_type().is_symlink()
        || !file_meta.file_type().is_file()
        || file_meta.len() == 0
        || file_meta.len() > MAX_RUNTIME_SECRET_BYTES
    {
        return Err("SECRET_FILE_CUSTODY".to_owned());
    }

    let raw = std::fs::read_to_string(&file_path).map_err(|_| "SECRET_READ_FAILED".to_owned())?;
    let trimmed = raw.trim_end_matches(['\n', '\r']);
    if trimmed.is_empty() {
        return Err("SECRET_EMPTY".to_owned());
    }
    Ok(trimmed.to_owned())
}

// ============================================================================
// Inline Crypto, Constant-Time & Hex Helpers (Zero External `hex` Crate)
// ============================================================================

fn build_data_check_string(sorted_pairs: &[(String, String)]) -> String {
    let mut out = String::new();
    for (idx, (k, v)) in sorted_pairs.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        out.push_str(k);
        out.push('=');
        out.push_str(v);
    }
    out
}

fn find_pair<'a>(pairs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn compute_webapp_mac(data_check_string: &str, bot_token: &str) -> Option<[u8; 32]> {
    let mut key_mac = HmacSha256::new_from_slice(b"WebAppData").ok()?;
    key_mac.update(bot_token.as_bytes());
    let secret_key = key_mac.finalize().into_bytes();

    let mut data_mac = HmacSha256::new_from_slice(&secret_key).ok()?;
    data_mac.update(data_check_string.as_bytes());
    let digest = data_mac.finalize().into_bytes();

    let mut out = [0u8; 32];
    if digest.len() != 32 {
        return None;
    }
    out.copy_from_slice(&digest);
    Some(out)
}

fn constant_time_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff: u8 = 0;
    let mut i = 0;
    while i < 32 {
        diff |= a[i] ^ b[i];
        i += 1;
    }
    diff == 0
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn decode_hex_32(raw: &str) -> Option<[u8; 32]> {
    let bytes = raw.as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    let mut i = 0;
    while i < 32 {
        let hi = hex_nibble(bytes[i * 2])?;
        let lo = hex_nibble(bytes[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
        i += 1;
    }
    Some(out)
}

// ============================================================================
// Unit Tests (`LIVE-ACTIVATION-01 Wave 1 S5`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_BOT_TOKEN: &str = "123456789:SYNTHETIC_UNIT_TEST_TOKEN";
    const TEST_NOW_SECS: i64 = 1_797_400_000;

    #[test]
    fn valid_init_data_verifies_and_extracts_user_fields() {
        let user_json = r#"{"id":424242,"first_name":"Alice Smith","username":"alice_tg"}"#;
        let auth_date_str = (TEST_NOW_SECS - 30).to_string();
        let raw = sign_telegram_webapp_init_data_for_test(
            &[
                ("query_id", "AAHdF6IQAAAAAN0XohDhrOrc"),
                ("user", user_json),
                ("auth_date", &auth_date_str),
            ],
            TEST_BOT_TOKEN,
        );

        let verified = verify_telegram_webapp_init_data(
            &raw,
            TEST_BOT_TOKEN,
            TEST_NOW_SECS,
            DEFAULT_INIT_DATA_MAX_AGE_SECS,
        )
        .expect("valid initData must verify");

        assert_eq!(verified.user_id, 424242);
        assert_eq!(verified.auth_date, TEST_NOW_SECS - 30);
        assert_eq!(verified.query_id.as_deref(), Some("AAHdF6IQAAAAAN0XohDhrOrc"));
        assert_eq!(verified.username.as_deref(), Some("alice_tg"));
        assert_eq!(verified.first_name.as_deref(), Some("Alice Smith"));
        assert_eq!(verified.init_data_hash.len(), 64);
        assert_eq!(telegram_subject_id(424242), "subj-tg-424242");
        assert_eq!(owner_session_id(424242), "sess-tg-owner-424242");
    }

    #[test]
    fn rejects_missing_invalid_tampered_and_wrong_bot_signatures() {
        assert_eq!(
            verify_telegram_webapp_init_data(
                "auth_date=1797400000&user=%7B%22id%22%3A1%7D",
                TEST_BOT_TOKEN,
                TEST_NOW_SECS,
                DEFAULT_INIT_DATA_MAX_AGE_SECS,
            ),
            Err(TelegramAuthError::MissingHash)
        );

        assert_eq!(
            verify_telegram_webapp_init_data(
                "auth_date=1797400000&hash=not_hex",
                TEST_BOT_TOKEN,
                TEST_NOW_SECS,
                DEFAULT_INIT_DATA_MAX_AGE_SECS,
            ),
            Err(TelegramAuthError::InvalidHashFormat)
        );

        let auth_date_str = TEST_NOW_SECS.to_string();
        let raw = sign_telegram_webapp_init_data_for_test(
            &[
                ("user", r#"{"id":101,"username":"owner"}"#),
                ("auth_date", &auth_date_str),
            ],
            TEST_BOT_TOKEN,
        );

        // Wrong bot token -> SignatureMismatch
        assert_eq!(
            verify_telegram_webapp_init_data(
                &raw,
                "999999:OTHER_BOT_TOKEN",
                TEST_NOW_SECS,
                DEFAULT_INIT_DATA_MAX_AGE_SECS,
            ),
            Err(TelegramAuthError::SignatureMismatch)
        );

        // Tampered payload -> SignatureMismatch
        let tampered = raw.replace("owner", "admin");
        assert_eq!(
            verify_telegram_webapp_init_data(
                &tampered,
                TEST_BOT_TOKEN,
                TEST_NOW_SECS,
                DEFAULT_INIT_DATA_MAX_AGE_SECS,
            ),
            Err(TelegramAuthError::SignatureMismatch)
        );
    }

    #[test]
    fn rejects_expired_future_and_invalid_user_payloads() {
        let expired_ts = (TEST_NOW_SECS - DEFAULT_INIT_DATA_MAX_AGE_SECS - 1).to_string();
        let expired_raw = sign_telegram_webapp_init_data_for_test(
            &[("user", r#"{"id":10}"#), ("auth_date", &expired_ts)],
            TEST_BOT_TOKEN,
        );
        assert_eq!(
            verify_telegram_webapp_init_data(
                &expired_raw,
                TEST_BOT_TOKEN,
                TEST_NOW_SECS,
                DEFAULT_INIT_DATA_MAX_AGE_SECS,
            ),
            Err(TelegramAuthError::ExpiredAuthDate)
        );

        let future_ts = (TEST_NOW_SECS + 61).to_string();
        let future_raw = sign_telegram_webapp_init_data_for_test(
            &[("user", r#"{"id":10}"#), ("auth_date", &future_ts)],
            TEST_BOT_TOKEN,
        );
        assert_eq!(
            verify_telegram_webapp_init_data(
                &future_raw,
                TEST_BOT_TOKEN,
                TEST_NOW_SECS,
                DEFAULT_INIT_DATA_MAX_AGE_SECS,
            ),
            Err(TelegramAuthError::FutureAuthDate)
        );

        let ok_ts = TEST_NOW_SECS.to_string();
        let no_user_raw =
            sign_telegram_webapp_init_data_for_test(&[("auth_date", &ok_ts)], TEST_BOT_TOKEN);
        assert_eq!(
            verify_telegram_webapp_init_data(
                &no_user_raw,
                TEST_BOT_TOKEN,
                TEST_NOW_SECS,
                DEFAULT_INIT_DATA_MAX_AGE_SECS,
            ),
            Err(TelegramAuthError::MissingUser)
        );

        let zero_user_raw = sign_telegram_webapp_init_data_for_test(
            &[("user", r#"{"id":0}"#), ("auth_date", &ok_ts)],
            TEST_BOT_TOKEN,
        );
        assert_eq!(
            verify_telegram_webapp_init_data(
                &zero_user_raw,
                TEST_BOT_TOKEN,
                TEST_NOW_SECS,
                DEFAULT_INIT_DATA_MAX_AGE_SECS,
            ),
            Err(TelegramAuthError::InvalidUserJson)
        );

        let bad_date_raw = sign_telegram_webapp_init_data_for_test(
            &[("user", r#"{"id":10}"#), ("auth_date", "not-a-number")],
            TEST_BOT_TOKEN,
        );
        assert_eq!(
            verify_telegram_webapp_init_data(
                &bad_date_raw,
                TEST_BOT_TOKEN,
                TEST_NOW_SECS,
                DEFAULT_INIT_DATA_MAX_AGE_SECS,
            ),
            Err(TelegramAuthError::MissingAuthDate)
        );
    }

    #[test]
    fn parse_secret_ref_accepts_short_and_uri_and_rejects_traversal() {
        assert_eq!(
            parse_secret_id_and_version("platform_bot_token/1"),
            Ok(("platform_bot_token".to_owned(), "1".to_owned()))
        );
        assert_eq!(
            parse_secret_id_and_version("file:///platform_webhook_secret?version=2"),
            Ok(("platform_webhook_secret".to_owned(), "2".to_owned()))
        );
        assert!(parse_secret_id_and_version("../escape/1").is_err());
        assert!(parse_secret_id_and_version("a/b/1").is_err());
        assert!(parse_secret_id_and_version("platform_bot_token/0").is_err());
        assert!(parse_secret_id_and_version("").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn read_runtime_secret_enforces_custody_and_rejects_symlinks_or_world_readable() {
        use std::os::unix::fs::PermissionsExt;

        let base = std::env::temp_dir().join(format!(
            "genezis-s5-tg-auth-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let sub = base.join("platform_bot_token");
        std::fs::create_dir_all(&sub).expect("create secret dir");
        std::fs::set_permissions(&base, std::fs::Permissions::from_mode(0o700)).expect("chmod root");
        std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(0o700)).expect("chmod sub");
        let secret_file = sub.join("1");
        std::fs::write(&secret_file, "123:TEST_SECRET_VAL\n").expect("write secret");
        std::fs::set_permissions(&secret_file, std::fs::Permissions::from_mode(0o600))
            .expect("chmod file");

        let val = read_runtime_secret(&base, "platform_bot_token/1", true)
            .expect("0700/0600 fallback must succeed");
        assert_eq!(val, "123:TEST_SECRET_VAL");

        let val_uri = read_runtime_secret(&base, "file:///platform_bot_token?version=1", true)
            .expect("URI ref fallback must succeed");
        assert_eq!(val_uri, "123:TEST_SECRET_VAL");

        // World-readable 0644 must fail closed
        std::fs::set_permissions(&secret_file, std::fs::Permissions::from_mode(0o644))
            .expect("chmod 0644");
        assert!(read_runtime_secret(&base, "platform_bot_token/1", true).is_err());

        // Symlink must fail closed
        std::fs::remove_file(&secret_file).expect("rm file");
        let target = base.join("target_file");
        std::fs::write(&target, "123:SYMLINK_VAL\n").expect("write target");
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o600))
            .expect("chmod target");
        std::os::unix::fs::symlink(&target, &secret_file).expect("symlink");
        assert!(read_runtime_secret(&base, "platform_bot_token/1", true).is_err());

        let _ = std::fs::remove_dir_all(&base);
    }
}
