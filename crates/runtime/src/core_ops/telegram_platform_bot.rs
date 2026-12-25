//! FUNCTIONAL-LIVE-ACTIVATION-01 Wave 1 (S2): Platform Bot (`@GenezisPlatformBot`)
//! webhook verification, `/start` Mini App launch button handler, and menu/webhook setup.
//!
//! Security & architectural invariants:
//! - Constant-time webhook secret verification (`X-Telegram-Bot-Api-Secret-Token`) before
//!   parsing payloads or initiating any outbound Telegram Bot API call; mismatches fail
//!   closed with HTTP `401` and zero outbound requests.
//! - Secrets (`platform_webhook_secret/1`, `platform_bot_token/1`) are resolved strictly
//!   via `telegram_auth::read_runtime_secret` and never echoed in errors, `Debug`, or JSON.
//! - Rust 1.85.0 edition 2024 compatible (zero `let`-chains, zero reserved `gen` idents,
//!   zero ambient wall-clock calls).
#![allow(dead_code)]

use crate::core_ops::{
    telegram_auth::read_runtime_secret,
    telegram_bot_api::{BotApiError, TelegramApiConfig, TelegramBotApiClient},
};
use serde_json::{Value, json};
use std::{fmt, hint::black_box, path::Path};

pub const PLATFORM_BOT_TOKEN_REF: &str = "platform_bot_token/1";
pub const PLATFORM_WEBHOOK_SECRET_REF: &str = "platform_webhook_secret/1";
pub const DEFAULT_MINI_APP_BUTTON_TEXT: &str = "Открыть GENEZIS";
pub const DEFAULT_START_GREETING: &str =
    "Добро пожаловать в GENEZIS!\n\nПодключите бота, управляйте группами и настраивайте автоматические ответы в одном приложении.";

const MAX_WEBHOOK_BODY_BYTES: usize = 262_144;
const REDACTED_MARKER: &str = "[REDACTED_SECRET]";

/// Runtime configuration for `@GenezisPlatformBot` webhook and menu operations.
#[derive(Debug, Clone)]
pub struct PlatformBotConfig {
    pub public_origin: String,
    pub bot_username: String,
    pub mini_app_path: String,
    pub api_config: TelegramApiConfig,
    pub allow_non_owner_uid_fallback: bool,
}

impl PlatformBotConfig {
    /// Builds the canonical Mini App launch URL (`<public_origin><mini_app_path>`).
    pub fn mini_app_url(&self) -> String {
        let origin = self.public_origin.trim().trim_end_matches('/');
        let raw_path = self.mini_app_path.trim();
        let path = if raw_path.is_empty() {
            "/app/"
        } else {
            raw_path
        };
        if path.starts_with('/') {
            format!("{origin}{path}")
        } else {
            format!("{origin}/{path}")
        }
    }
}

/// Structured, secret-safe error returned by platform bot webhook & setup handlers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformBotError {
    pub status_code: u16,
    pub code: &'static str,
    pub message: String,
}

impl PlatformBotError {
    pub fn unauthorized(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status_code: 401,
            code,
            message: message.into(),
        }
    }

    pub fn bad_request(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status_code: 400,
            code,
            message: message.into(),
        }
    }

    pub fn unavailable(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status_code: 503,
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for PlatformBotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}): {}", self.code, self.status_code, self.message)
    }
}

impl std::error::Error for PlatformBotError {}

/// Constant-time comparison for Telegram `X-Telegram-Bot-Api-Secret-Token`.
/// Returns `false` if `expected` is empty, `provided` is `None`, or bytes differ.
pub fn verify_webhook_secret(expected: &str, provided: Option<&str>) -> bool {
    if expected.is_empty() {
        return false;
    }
    let Some(actual) = provided else {
        return false;
    };
    let expected_bytes = expected.as_bytes();
    let actual_bytes = actual.as_bytes();
    if expected_bytes.len() != actual_bytes.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&lhs, &rhs) in expected_bytes.iter().zip(actual_bytes.iter()) {
        diff |= lhs ^ rhs;
    }
    black_box(diff) == 0
}

/// Builds Telegram `InlineKeyboardMarkup` with a single `web_app` button opening `mini_app_url`.
pub fn build_start_reply_markup(mini_app_url: &str) -> Value {
    start_markup(mini_app_url, DEFAULT_MINI_APP_BUTTON_TEXT)
}

fn start_markup(mini_app_url: &str, label: &str) -> Value {
    json!({
        "inline_keyboard": [
            [
                {
                    "text": label,
                    "web_app": {
                        "url": mini_app_url
                    }
                }
            ]
        ]
    })
}

/// Builds Telegram `MenuButtonWebApp` payload opening `mini_app_url`.
pub fn build_menu_button(mini_app_url: &str, text: &str) -> Value {
    let label = if text.trim().is_empty() {
        DEFAULT_MINI_APP_BUTTON_TEXT
    } else {
        text
    };
    json!({
        "type": "web_app",
        "text": label,
        "web_app": {
            "url": mini_app_url
        }
    })
}

/// Matches `/start`, `/start <payload>`, and `/start@<bot_username>` (with optional payload).
pub fn is_start_command(text: &str, bot_username: &str) -> bool {
    let trimmed = text.trim();
    let Some(first_token) = trimmed.split_whitespace().next() else {
        return false;
    };
    if first_token.eq_ignore_ascii_case("/start") {
        return true;
    }
    let Some((cmd, mention)) = first_token.split_once('@') else {
        return false;
    };
    if !cmd.eq_ignore_ascii_case("/start") || mention.is_empty() {
        return false;
    }
    let expected_username = bot_username.trim().trim_start_matches('@');
    if expected_username.is_empty() {
        return false;
    }
    mention.eq_ignore_ascii_case(expected_username)
}

fn redact_secrets(raw: &str, secrets: &[&str]) -> String {
    let mut sanitized = raw.to_owned();
    for &secret in secrets {
        if !secret.is_empty() && sanitized.contains(secret) {
            sanitized = sanitized.replace(secret, REDACTED_MARKER);
        }
    }
    if sanitized.chars().count() > 256 {
        let mut truncated: String = sanitized.chars().take(256).collect();
        truncated.push_str("...");
        return truncated;
    }
    sanitized
}

fn map_bot_api_error(code: &'static str, err: BotApiError, secrets: &[&str]) -> PlatformBotError {
    let msg = redact_secrets(&err.message, secrets);
    let safe_msg = if msg.trim().is_empty() {
        "telegram bot api call failed".to_owned()
    } else {
        msg
    };
    PlatformBotError::unavailable(code, safe_msg)
}

fn load_non_empty_secret(
    secrets_dir: &Path,
    secret_ref: &str,
    allow_non_owner_uid_fallback: bool,
    err_code: &'static str,
    err_message: &'static str,
) -> Result<String, PlatformBotError> {
    let raw = read_runtime_secret(secrets_dir, secret_ref, allow_non_owner_uid_fallback)
        .map_err(|_| PlatformBotError::unavailable(err_code, err_message))?;
    let trimmed = raw.trim_end_matches(['\r', '\n']);
    if trimmed.is_empty() {
        return Err(PlatformBotError::unavailable(err_code, err_message));
    }
    Ok(trimmed.to_owned())
}

fn extract_message_chat_and_text(update: &Value) -> Option<(i64, &str)> {
    let message = update.get("message")?;
    let text = message.get("text")?.as_str()?;
    let chat_id = message.get("chat")?.get("id")?.as_i64()?;
    Some((chat_id, text))
}

/// Handles an incoming Telegram webhook POST for `@GenezisPlatformBot`.
///
/// 1. Resolves `platform_webhook_secret/1` and verifies `provided_secret` in constant time.
///    On mismatch, returns `401` immediately with zero outbound API calls.
/// 2. Parses the Telegram `Update` JSON and requires integer `update_id`.
/// 3. On `/start` (with optional payload or `@<bot_username>`), sends a greeting with the
///    `web_app` inline keyboard button pointing to `<public_origin><mini_app_path>`.
/// 4. On any other valid update, acknowledges cleanly as `"ignored"`.
pub fn handle_webhook_request(
    secrets_dir: &Path,
    config: &PlatformBotConfig,
    provided_secret: Option<&str>,
    body: &[u8],
) -> Result<(u16, Value), PlatformBotError> {
    handle_webhook_with_copy(secrets_dir, config, provided_secret, body, || None)
}

pub(crate) fn handle_webhook_with_copy(
    secrets_dir: &Path,
    config: &PlatformBotConfig,
    provided_secret: Option<&str>,
    body: &[u8],
    read_copy: impl FnOnce() -> Option<(String, String)>,
) -> Result<(u16, Value), PlatformBotError> {
    let expected_secret = load_non_empty_secret(
        secrets_dir,
        PLATFORM_WEBHOOK_SECRET_REF,
        config.allow_non_owner_uid_fallback,
        "WEBHOOK_SECRET_UNAVAILABLE",
        "platform webhook secret is unavailable",
    )?;

    if !verify_webhook_secret(&expected_secret, provided_secret) {
        return Err(PlatformBotError::unauthorized(
            "INVALID_WEBHOOK_SECRET",
            "webhook secret token verification failed",
        ));
    }

    if body.is_empty() || body.len() > MAX_WEBHOOK_BODY_BYTES {
        return Err(PlatformBotError::bad_request(
            "INVALID_WEBHOOK_BODY",
            "webhook request body is empty or exceeds size limit",
        ));
    }

    let update: Value = serde_json::from_slice(body).map_err(|_| {
        PlatformBotError::bad_request("INVALID_WEBHOOK_JSON", "webhook body is not valid JSON")
    })?;

    if !update.is_object() {
        return Err(PlatformBotError::bad_request(
            "INVALID_WEBHOOK_JSON",
            "webhook body must be a JSON object",
        ));
    }

    let Some(update_id) = update.get("update_id").and_then(Value::as_i64) else {
        return Err(PlatformBotError::bad_request(
            "MISSING_UPDATE_ID",
            "webhook update is missing integer update_id",
        ));
    };

    if let Some((chat_id, text)) = extract_message_chat_and_text(&update) {
        if is_start_command(text, &config.bot_username) {
            let bot_token = load_non_empty_secret(
                secrets_dir,
                PLATFORM_BOT_TOKEN_REF,
                config.allow_non_owner_uid_fallback,
                "BOT_TOKEN_UNAVAILABLE",
                "platform bot token is unavailable",
            )?;
            let secrets = [bot_token.as_str(), expected_secret.as_str()];
            let client = TelegramBotApiClient::new(config.api_config.clone())
                .map_err(|err| map_bot_api_error("BOT_API_CLIENT_ERROR", err, &secrets))?;
            let mini_app_url = config.mini_app_url();
            let copy = read_copy();
            let (greeting, label) = copy.as_ref()
                .map(|(text, button)| (text.as_str(), button.as_str()))
                .unwrap_or((DEFAULT_START_GREETING, DEFAULT_MINI_APP_BUTTON_TEXT));
            let reply_markup = start_markup(&mini_app_url, label);
            client
                .send_message(
                    &bot_token,
                    chat_id,
                    greeting,
                    Some(&reply_markup),
                )
                .map_err(|err| map_bot_api_error("BOT_API_SEND_FAILED", err, &secrets))?;

            return Ok((
                200,
                json!({
                    "ok": true,
                    "handled": "start",
                    "update_id": update_id,
                    "outbound_sent": true
                }),
            ));
        }
    }

    Ok((
        200,
        json!({
            "ok": true,
            "handled": "ignored",
            "update_id": update_id,
            "outbound_sent": false
        }),
    ))
}

fn validate_https_url(raw: &str, code: &'static str, label: &'static str) -> Result<String, PlatformBotError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || !trimmed.starts_with("https://")
        || trimmed.len() <= "https://".len()
        || trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(PlatformBotError::bad_request(
            code,
            format!("{label} must be a valid https:// URL"),
        ));
    }
    Ok(trimmed.to_owned())
}

/// Configures `@GenezisPlatformBot`'s global WebApp menu button and Telegram webhook URL
/// using `platform_bot_token/1` and `platform_webhook_secret/1`. Never returns secrets.
pub fn configure_platform_bot_menu_and_webhook(
    secrets_dir: &Path,
    config: &PlatformBotConfig,
    webhook_url: &str,
) -> Result<Value, PlatformBotError> {
    let validated_webhook_url =
        validate_https_url(webhook_url, "INVALID_WEBHOOK_URL", "webhook_url")?;
    let mini_app_url =
        validate_https_url(&config.mini_app_url(), "INVALID_MINI_APP_URL", "mini_app_url")?;

    let bot_token = load_non_empty_secret(
        secrets_dir,
        PLATFORM_BOT_TOKEN_REF,
        config.allow_non_owner_uid_fallback,
        "BOT_TOKEN_UNAVAILABLE",
        "platform bot token is unavailable",
    )?;
    let webhook_secret = load_non_empty_secret(
        secrets_dir,
        PLATFORM_WEBHOOK_SECRET_REF,
        config.allow_non_owner_uid_fallback,
        "WEBHOOK_SECRET_UNAVAILABLE",
        "platform webhook secret is unavailable",
    )?;

    let secrets = [bot_token.as_str(), webhook_secret.as_str()];
    let client = TelegramBotApiClient::new(config.api_config.clone())
        .map_err(|err| map_bot_api_error("BOT_API_CLIENT_ERROR", err, &secrets))?;

    let menu_button = build_menu_button(&mini_app_url, DEFAULT_MINI_APP_BUTTON_TEXT);
    client
        .set_chat_menu_button(&bot_token, None, &menu_button)
        .map_err(|err| map_bot_api_error("SET_MENU_BUTTON_FAILED", err, &secrets))?;

    client
        .set_webhook(&bot_token, &validated_webhook_url, &webhook_secret)
        .map_err(|err| map_bot_api_error("SET_WEBHOOK_FAILED", err, &secrets))?;

    Ok(json!({
        "ok": true,
        "bot_username": config.bot_username,
        "mini_app_url": mini_app_url,
        "webhook_url": validated_webhook_url,
        "menu_button_configured": true,
        "webhook_configured": true
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        io::{Read, Write},
        net::{TcpListener, TcpStream},
        path::PathBuf,
        sync::{
            Arc, Mutex,
            atomic::{AtomicU64, Ordering},
        },
        thread,
        time::Duration,
    };

    static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

    struct TempSecretsDir {
        root: PathBuf,
    }

    impl TempSecretsDir {
        fn new(webhook_secret: Option<&str>, bot_token: Option<&str>) -> Self {
            let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!(
                "genezis-s2-platform-bot-test-{}-{seq}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).expect("create temp secrets root");
            set_dir_mode_0700(&root);

            if let Some(secret) = webhook_secret {
                write_secret_file(&root, "platform_webhook_secret", "1", secret);
            }
            if let Some(token) = bot_token {
                write_secret_file(&root, "platform_bot_token", "1", token);
            }

            Self { root }
        }

        fn path(&self) -> &Path {
            &self.root
        }
    }

    impl Drop for TempSecretsDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[cfg(unix)]
    fn set_dir_mode_0700(path: &Path) {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
    }

    #[cfg(not(unix))]
    fn set_dir_mode_0700(_path: &Path) {}

    #[cfg(unix)]
    fn set_file_mode_0600(path: &Path) {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }

    #[cfg(not(unix))]
    fn set_file_mode_0600(_path: &Path) {}

    fn write_secret_file(root: &Path, name: &str, version: &str, value: &str) {
        let dir = root.join(name);
        fs::create_dir_all(&dir).expect("create secret subdir");
        set_dir_mode_0700(&dir);
        let file_path = dir.join(version);
        fs::write(&file_path, format!("{value}\n")).expect("write secret file");
        set_file_mode_0600(&file_path);
    }

    #[derive(Debug, Clone)]
    struct RecordedHttpRequest {
        path: String,
        body_json: Value,
    }

    fn read_http_request(stream: &mut TcpStream) -> RecordedHttpRequest {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut buf = Vec::new();
        let mut chunk = [0u8; 2048];
        let mut header_end = None;
        while header_end.is_none() {
            let n = stream.read(&mut chunk).expect("read request headers");
            assert!(n > 0, "unexpected EOF reading headers");
            buf.extend_from_slice(&chunk[..n]);
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                header_end = Some(pos + 4);
            }
        }
        let split = header_end.expect("header end");
        let header_str = String::from_utf8_lossy(&buf[..split]).to_string();
        let first_line = header_str.lines().next().expect("request line");
        let path = first_line
            .split_whitespace()
            .nth(1)
            .expect("request path")
            .to_owned();
        let mut content_len: usize = 0;
        for line in header_str.lines().skip(1) {
            if let Some((k, v)) = line.split_once(':') {
                if k.trim().eq_ignore_ascii_case("content-length") {
                    content_len = v.trim().parse::<usize>().unwrap_or(0);
                }
            }
        }
        while buf.len() < split + content_len {
            let n = stream.read(&mut chunk).expect("read request body");
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        let body_bytes = &buf[split..split + content_len];
        let body_json = serde_json::from_slice(body_bytes).unwrap_or_else(|_| json!({}));
        RecordedHttpRequest { path, body_json }
    }

    fn spawn_mock_telegram_server(
        responses: Vec<(u16, String)>,
    ) -> (
        String,
        Arc<Mutex<Vec<RecordedHttpRequest>>>,
        thread::JoinHandle<()>,
    ) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let port = listener.local_addr().expect("local addr").port();
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let recorded_bg = Arc::clone(&recorded);
        let handle = thread::spawn(move || {
            for (status, body) in responses {
                let (mut stream, _) = listener.accept().expect("accept connection");
                let req = read_http_request(&mut stream);
                recorded_bg.lock().expect("lock recorded").push(req);
                let reason = if status == 200 { "OK" } else { "Error" };
                let resp = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        (format!("http://127.0.0.1:{port}"), recorded, handle)
    }

    fn make_config(base_url: String) -> PlatformBotConfig {
        PlatformBotConfig {
            public_origin: "https://genezis.jcmir.ru".to_owned(),
            bot_username: "GenezisPlatformBot".to_owned(),
            mini_app_path: "/app/".to_owned(),
            api_config: TelegramApiConfig {
                base_url,
                ca_cert_path: None,
                timeout_secs: 5,
            },
            allow_non_owner_uid_fallback: true,
        }
    }

    #[test]
    fn verify_webhook_secret_constant_time_behavior() {
        assert!(verify_webhook_secret("whsec-alpha-01", Some("whsec-alpha-01")));
        assert!(!verify_webhook_secret("whsec-alpha-01", Some("whsec-alpha-02")));
        assert!(!verify_webhook_secret("whsec-alpha-01", Some("whsec-alpha-0")));
        assert!(!verify_webhook_secret("whsec-alpha-01", None));
        assert!(!verify_webhook_secret("", Some("")));
        assert!(!verify_webhook_secret("", None));
    }

    #[test]
    fn markup_and_menu_button_builders_match_telegram_webapp_schema() {
        let markup = build_start_reply_markup("https://genezis.jcmir.ru/app/");
        assert_eq!(
            markup["inline_keyboard"][0][0]["web_app"]["url"],
            "https://genezis.jcmir.ru/app/"
        );
        assert_eq!(
            markup["inline_keyboard"][0][0]["text"],
            DEFAULT_MINI_APP_BUTTON_TEXT
        );

        let menu = build_menu_button("https://genezis.jcmir.ru/app/", "Open App");
        assert_eq!(menu["type"], "web_app");
        assert_eq!(menu["text"], "Open App");
        assert_eq!(menu["web_app"]["url"], "https://genezis.jcmir.ru/app/");
    }

    #[test]
    fn start_command_parser_matches_expected_variants_only() {
        assert!(is_start_command("/start", "GenezisPlatformBot"));
        assert!(is_start_command("/start ref_123", "GenezisPlatformBot"));
        assert!(is_start_command(
            "/start@GenezisPlatformBot",
            "GenezisPlatformBot"
        ));
        assert!(is_start_command(
            "/start@genezisplatformbot invite_abc",
            "@GenezisPlatformBot"
        ));
        assert!(!is_start_command("/start@OtherBot", "GenezisPlatformBot"));
        assert!(!is_start_command("/starter", "GenezisPlatformBot"));
        assert!(!is_start_command("/help", "GenezisPlatformBot"));
        assert!(!is_start_command("hello /start", "GenezisPlatformBot"));
    }

    #[test]
    fn webhook_secret_mismatch_returns_401_with_zero_outbound_calls() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind listener");
        listener
            .set_nonblocking(true)
            .expect("set listener nonblocking");
        let port = listener.local_addr().expect("addr").port();

        let expected_secret = "whsec-test-only-never-leak-9911";
        let bot_token = "999000111:TEST_TOKEN_NEVER_LEAK_8822";
        let secrets = TempSecretsDir::new(Some(expected_secret), Some(bot_token));
        let cfg = make_config(format!("http://127.0.0.1:{port}"));
        let body = serde_json::to_vec(&json!({
            "update_id": 1001,
            "message": {
                "message_id": 1,
                "chat": { "id": 424242, "type": "private" },
                "text": "/start"
            }
        }))
        .expect("serialize update");

        let err = handle_webhook_request(secrets.path(), &cfg, Some("wrong-secret"), &body)
            .expect_err("wrong secret must fail closed");
        assert_eq!(err.status_code, 401);
        assert_eq!(err.code, "INVALID_WEBHOOK_SECRET");
        assert!(!err.message.contains(expected_secret));
        assert!(!err.message.contains(bot_token));

        let missing_err = handle_webhook_request(secrets.path(), &cfg, None, &body)
            .expect_err("missing secret must fail closed");
        assert_eq!(missing_err.status_code, 401);

        assert!(
            listener.accept().is_err(),
            "zero outbound TCP connections allowed on secret mismatch"
        );
    }

    #[test]
    fn webhook_start_command_sends_webapp_button_and_returns_200() {
        let (base_url, recorded, handle) = spawn_mock_telegram_server(vec![(
            200,
            r#"{"ok":true,"result":{"message_id":77}}"#.to_owned(),
        )]);
        let expected_secret = "whsec-valid-start-001";
        let bot_token = "123456789:TEST_BOT_TOKEN_START_001";
        let secrets = TempSecretsDir::new(Some(expected_secret), Some(bot_token));
        let cfg = make_config(base_url);

        let body = serde_json::to_vec(&json!({
            "update_id": 5002,
            "message": {
                "message_id": 10,
                "chat": { "id": 777001, "type": "private" },
                "text": "/start@GenezisPlatformBot launch"
            }
        }))
        .expect("serialize update");

        let (status, resp) =
            handle_webhook_request(secrets.path(), &cfg, Some(expected_secret), &body)
                .expect("start webhook succeeds");
        handle.join().expect("mock server thread");

        assert_eq!(status, 200);
        assert_eq!(resp["ok"], true);
        assert_eq!(resp["handled"], "start");
        assert_eq!(resp["update_id"], 5002);
        assert_eq!(resp["outbound_sent"], true);

        let calls = recorded.lock().expect("lock recorded");
        assert_eq!(calls.len(), 1);
        assert!(calls[0].path.ends_with("/sendMessage"));
        assert_eq!(calls[0].body_json["chat_id"], 777001);
        assert_eq!(
            calls[0].body_json["reply_markup"]["inline_keyboard"][0][0]["web_app"]["url"],
            "https://genezis.jcmir.ru/app/"
        );
    }

    #[test]
    fn webhook_non_start_and_malformed_updates_handled_safely() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind listener");
        listener
            .set_nonblocking(true)
            .expect("set listener nonblocking");
        let port = listener.local_addr().expect("addr").port();

        let expected_secret = "whsec-valid-ignored-002";
        let secrets = TempSecretsDir::new(Some(expected_secret), Some("111:TEST_TOKEN"));
        let cfg = make_config(format!("http://127.0.0.1:{port}"));

        let ignored_body = serde_json::to_vec(&json!({
            "update_id": 6003,
            "message": {
                "message_id": 11,
                "chat": { "id": 777002, "type": "private" },
                "text": "/help"
            }
        }))
        .expect("serialize ignored update");

        let (status, resp) =
            handle_webhook_request(secrets.path(), &cfg, Some(expected_secret), &ignored_body)
                .expect("ignored update succeeds");
        assert_eq!(status, 200);
        assert_eq!(resp["ok"], true);
        assert_eq!(resp["handled"], "ignored");
        assert_eq!(resp["update_id"], 6003);
        assert_eq!(resp["outbound_sent"], false);
        assert!(listener.accept().is_err());

        let bad_json = handle_webhook_request(secrets.path(), &cfg, Some(expected_secret), b"{bad")
            .expect_err("invalid JSON fails with 400");
        assert_eq!(bad_json.status_code, 400);

        let missing_id = handle_webhook_request(
            secrets.path(),
            &cfg,
            Some(expected_secret),
            br#"{"message":{}}"#,
        )
        .expect_err("missing update_id fails with 400");
        assert_eq!(missing_id.status_code, 400);
    }

    #[test]
    fn configure_menu_and_webhook_calls_bot_api_without_leaking_secrets() {
        let (base_url, recorded, handle) = spawn_mock_telegram_server(vec![
            (200, r#"{"ok":true,"result":true}"#.to_owned()),
            (200, r#"{"ok":true,"result":true}"#.to_owned()),
        ]);
        let expected_secret = "whsec-setup-secret-7744";
        let bot_token = "555666777:TEST_SETUP_TOKEN_3322";
        let secrets = TempSecretsDir::new(Some(expected_secret), Some(bot_token));
        let cfg = make_config(base_url);
        let webhook_url = "https://genezis.jcmir.ru/v2/telegram/webhook/route-1";

        let summary = configure_platform_bot_menu_and_webhook(secrets.path(), &cfg, webhook_url)
            .expect("setup succeeds");
        handle.join().expect("mock server thread");

        assert_eq!(summary["ok"], true);
        assert_eq!(summary["menu_button_configured"], true);
        assert_eq!(summary["webhook_configured"], true);
        assert_eq!(summary["mini_app_url"], "https://genezis.jcmir.ru/app/");
        assert_eq!(summary["webhook_url"], webhook_url);
        let serialized = summary.to_string();
        assert!(!serialized.contains(bot_token));
        assert!(!serialized.contains(expected_secret));

        let calls = recorded.lock().expect("lock recorded");
        assert_eq!(calls.len(), 2);
        assert!(calls[0].path.ends_with("/setChatMenuButton"));
        assert_eq!(
            calls[0].body_json["menu_button"]["web_app"]["url"],
            "https://genezis.jcmir.ru/app/"
        );
        assert!(calls[1].path.ends_with("/setWebhook"));
        assert_eq!(calls[1].body_json["url"], webhook_url);
        assert_eq!(calls[1].body_json["secret_token"], expected_secret);

        let insecure_err = configure_platform_bot_menu_and_webhook(
            secrets.path(),
            &cfg,
            "http://genezis.jcmir.ru/v2/telegram/webhook/route-1",
        )
        .expect_err("non-https webhook rejected");
        assert_eq!(insecure_err.status_code, 400);
        assert_eq!(insecure_err.code, "INVALID_WEBHOOK_URL");
    }

    #[test]
    fn outbound_error_redacts_secrets_in_error_message() {
        let bot_token = "888999000:SUPER_SECRET_BOT_TOKEN_XYZ";
        let expected_secret = "whsec-super-secret-xyz";
        let (base_url, _recorded, handle) = spawn_mock_telegram_server(vec![(
            500,
            format!(
                r#"{{"ok":false,"error_code":500,"description":"echo {bot_token} {expected_secret}"}}"#
            ),
        )]);
        let secrets = TempSecretsDir::new(Some(expected_secret), Some(bot_token));
        let cfg = make_config(base_url);
        let body = serde_json::to_vec(&json!({
            "update_id": 7001,
            "message": {
                "message_id": 12,
                "chat": { "id": 777003, "type": "private" },
                "text": "/start"
            }
        }))
        .expect("serialize update");

        let err = handle_webhook_request(secrets.path(), &cfg, Some(expected_secret), &body)
            .expect_err("500 from bot api returns 503");
        handle.join().expect("mock server thread");

        assert_eq!(err.status_code, 503);
        assert_eq!(err.code, "BOT_API_SEND_FAILED");
        assert!(!err.message.contains(bot_token));
        assert!(!err.message.contains(expected_secret));
    }
}
