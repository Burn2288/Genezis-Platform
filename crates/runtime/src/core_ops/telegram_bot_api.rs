//! FUNCTIONAL-LIVE-ACTIVATION-01 Wave 1 (S5): Synchronous Telegram Bot API client
//! using `std::net::TcpStream` + `rustls = "=0.23.23"`.
//!
//! Security & architectural invariants:
//! - Plaintext `http://` is strictly forbidden for non-loopback endpoints
//!   (`BotApiErrorKind::InsecureRemoteUrl`); loopback `http://` is permitted ONLY for
//!   `127.0.0.1` (loopback IPv4), `[::1]`, or `localhost` in isolated mock tests.
//! - Uses explicit `rustls::crypto::ring::default_provider()` + PEM CA loading via
//!   `CertificateDer::pem_slice_iter` (never disables TLS certificate verification).
//! - Custom `Debug` and error sanitization strictly mask bot tokens (`[REDACTED_SECRET]`).
//! - Handles `Connection: close`, `Content-Length`, and `Transfer-Encoding: chunked`.
//! - Zero ambient wall-clock calls; Rust 1.85.0 edition 2024 clean (no let-chains, no `gen`).

use rustls::{
    ClientConfig, ClientConnection, RootCertStore, StreamOwned,
    pki_types::{CertificateDer, ServerName, pem::PemObject},
};
use serde_json::{Map, Value, json};
use std::{
    error::Error,
    fmt,
    io::{self, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};
use url::{Host, Url};

const DEFAULT_CA_BUNDLE_PATHS: [&str; 3] = [
    "/etc/ssl/certs/ca-certificates.crt",
    "/etc/pki/tls/certs/ca-bundle.crt",
    "/etc/ssl/cert.pem",
];
const MAX_HEADER_BYTES: usize = 64 * 1024;
const MAX_RESPONSE_BODY_BYTES: usize = 4 * 1024 * 1024;
const REDACTED_SECRET: &str = "[REDACTED_SECRET]";

// ============================================================================
// Public Configuration & Error Types (`API_SEAMS.md` Section 2)
// ============================================================================

#[derive(Clone)]
pub struct TelegramApiConfig {
    pub base_url: String,
    pub ca_cert_path: Option<PathBuf>,
    pub timeout_secs: u64,
}

impl fmt::Debug for TelegramApiConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let safe_origin = sanitize_base_url_for_debug(&self.base_url);
        f.debug_struct("TelegramApiConfig")
            .field("base_url", &safe_origin)
            .field("has_ca_cert_path", &self.ca_cert_path.is_some())
            .field("timeout_secs", &self.timeout_secs)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BotApiErrorKind {
    InvalidConfig,
    InsecureRemoteUrl,
    Network,
    Tls,
    HttpStatus(u16),
    TelegramRejected { error_code: i64, description: String },
    InvalidJson,
}

#[derive(Debug, Clone)]
pub struct BotApiError {
    pub kind: BotApiErrorKind,
    pub message: String,
}

impl BotApiError {
    fn new(kind: BotApiErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl fmt::Display for BotApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TELEGRAM_BOT_API:{:?}:{}", self.kind, self.message)
    }
}

impl Error for BotApiError {}

// ============================================================================
// Telegram Bot API Client
// ============================================================================

#[derive(Clone)]
pub struct TelegramBotApiClient {
    use_tls: bool,
    host: String,
    host_header: String,
    port: u16,
    base_path: String,
    timeout: Duration,
    tls_config: Option<Arc<ClientConfig>>,
}

impl fmt::Debug for TelegramBotApiClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TelegramBotApiClient")
            .field("scheme", &if self.use_tls { "https" } else { "http" })
            .field("host", &self.host)
            .field("port", &self.port)
            .field("timeout_secs", &self.timeout.as_secs())
            .field("has_tls_config", &self.tls_config.is_some())
            .finish()
    }
}

impl TelegramBotApiClient {
    pub fn new(config: TelegramApiConfig) -> Result<Self, BotApiError> {
        if config.timeout_secs == 0 || config.timeout_secs > 300 {
            return Err(BotApiError::new(
                BotApiErrorKind::InvalidConfig,
                "timeout_secs must be within 1..=300",
            ));
        }

        let raw_url = config.base_url.trim();
        if raw_url.is_empty() || raw_url.chars().any(char::is_control) {
            return Err(BotApiError::new(
                BotApiErrorKind::InvalidConfig,
                "base_url must be a valid non-empty URL",
            ));
        }

        let parsed = Url::parse(raw_url).map_err(|_| {
            BotApiError::new(BotApiErrorKind::InvalidConfig, "invalid base_url syntax")
        })?;

        if !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.query().is_some()
            || parsed.fragment().is_some()
        {
            return Err(BotApiError::new(
                BotApiErrorKind::InvalidConfig,
                "base_url must not contain userinfo, query, or fragment",
            ));
        }

        let host_parsed = parsed.host().ok_or_else(|| {
            BotApiError::new(BotApiErrorKind::InvalidConfig, "base_url missing host")
        })?;
        let is_loopback = is_loopback_host(&host_parsed);

        let use_tls = match parsed.scheme() {
            "https" => true,
            "http" => {
                if !is_loopback {
                    return Err(BotApiError::new(
                        BotApiErrorKind::InsecureRemoteUrl,
                        "plaintext http:// is forbidden for non-loopback Telegram API URLs",
                    ));
                }
                false
            }
            _ => {
                return Err(BotApiError::new(
                    BotApiErrorKind::InvalidConfig,
                    "unsupported URL scheme (only https or loopback http allowed)",
                ));
            }
        };

        let port = parsed.port_or_known_default().ok_or_else(|| {
            BotApiError::new(BotApiErrorKind::InvalidConfig, "base_url missing port")
        })?;

        let (host, raw_host_for_header) = match host_parsed {
            Host::Domain(d) => (d.to_owned(), d.to_owned()),
            Host::Ipv4(ip) => (ip.to_string(), ip.to_string()),
            Host::Ipv6(ip) => (ip.to_string(), format!("[{ip}]")),
        };

        let default_port = if use_tls { 443 } else { 80 };
        let host_header = if port == default_port {
            raw_host_for_header
        } else {
            format!("{raw_host_for_header}:{port}")
        };

        let base_path = parsed.path().trim_end_matches('/').to_owned();
        let tls_config = if use_tls {
            Some(build_tls_client_config(config.ca_cert_path.as_ref())?)
        } else {
            None
        };

        Ok(Self {
            use_tls,
            host,
            host_header,
            port,
            base_path,
            timeout: Duration::from_secs(config.timeout_secs),
            tls_config,
        })
    }

    pub fn call_method(
        &self,
        bot_token: &str,
        method: &str,
        params: &Value,
    ) -> Result<Value, BotApiError> {
        validate_bot_token(bot_token)?;
        validate_method_name(method)?;

        let payload_bytes = serde_json::to_vec(params).map_err(|_| {
            BotApiError::new(
                BotApiErrorKind::InvalidJson,
                format!("failed to serialize JSON params for {method}"),
            )
        })?;

        let path = format!("{}/bot{bot_token}/{method}", self.base_path);
        let mut request_bytes = Vec::with_capacity(256 + path.len() + payload_bytes.len());
        let header_block = format!(
            "POST {path} HTTP/1.1\r\nHost: {}\r\nUser-Agent: genezis-core/0.1\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            self.host_header,
            payload_bytes.len()
        );
        request_bytes.extend_from_slice(header_block.as_bytes());
        request_bytes.extend_from_slice(&payload_bytes);

        let tcp_stream = self.connect_tcp(bot_token)?;
        let raw_response = if self.use_tls {
            let tls_cfg = self.tls_config.as_ref().ok_or_else(|| {
                BotApiError::new(BotApiErrorKind::Tls, "missing rustls client config")
            })?;
            let server_name = ServerName::try_from(self.host.clone()).map_err(|_| {
                BotApiError::new(BotApiErrorKind::Tls, "invalid TLS server name")
            })?;
            let conn = ClientConnection::new(Arc::clone(tls_cfg), server_name).map_err(|e| {
                BotApiError::new(
                    BotApiErrorKind::Tls,
                    format!("TLS handshake setup failed: {}", sanitize_secret(&e.to_string(), bot_token)),
                )
            })?;
            let mut tls_stream = StreamOwned::new(conn, tcp_stream);
            execute_http_exchange(&mut tls_stream, &request_bytes, bot_token, true)?
        } else {
            let mut plain_stream = tcp_stream;
            execute_http_exchange(&mut plain_stream, &request_bytes, bot_token, false)?
        };

        parse_telegram_api_response(method, raw_response.status_code, &raw_response.body, bot_token)
    }

    pub fn get_me(&self, bot_token: &str) -> Result<Value, BotApiError> {
        self.call_method(bot_token, "getMe", &json!({}))
    }

    pub fn get_chat(&self, bot_token: &str, chat_id: i64) -> Result<Value, BotApiError> {
        self.call_method(bot_token, "getChat", &json!({ "chat_id": chat_id }))
    }

    pub fn get_chat_member(
        &self,
        bot_token: &str,
        chat_id: i64,
        user_id: u64,
    ) -> Result<Value, BotApiError> {
        self.call_method(
            bot_token,
            "getChatMember",
            &json!({ "chat_id": chat_id, "user_id": user_id }),
        )
    }

    pub fn send_message(
        &self,
        bot_token: &str,
        chat_id: i64,
        text: &str,
        reply_markup: Option<&Value>,
    ) -> Result<Value, BotApiError> {
        let mut params = Map::new();
        params.insert("chat_id".to_owned(), json!(chat_id));
        params.insert("text".to_owned(), json!(text));
        if let Some(markup) = reply_markup {
            params.insert("reply_markup".to_owned(), markup.clone());
        }
        self.call_method(bot_token, "sendMessage", &Value::Object(params))
    }

    pub fn set_chat_menu_button(
        &self,
        bot_token: &str,
        chat_id: Option<i64>,
        menu_button: &Value,
    ) -> Result<Value, BotApiError> {
        let mut params = Map::new();
        if let Some(cid) = chat_id {
            params.insert("chat_id".to_owned(), json!(cid));
        }
        params.insert("menu_button".to_owned(), menu_button.clone());
        self.call_method(bot_token, "setChatMenuButton", &Value::Object(params))
    }

    pub fn set_webhook(
        &self,
        bot_token: &str,
        url: &str,
        secret_token: &str,
    ) -> Result<Value, BotApiError> {
        self.call_method(
            bot_token,
            "setWebhook",
            &json!({
                "url": url,
                "secret_token": secret_token,
            }),
        )
    }

    pub fn approve_chat_join_request(
        &self,
        bot_token: &str,
        chat_id: i64,
        user_id: u64,
    ) -> Result<Value, BotApiError> {
        self.call_method(
            bot_token,
            "approveChatJoinRequest",
            &json!({ "chat_id": chat_id, "user_id": user_id }),
        )
    }

    pub fn decline_chat_join_request(
        &self,
        bot_token: &str,
        chat_id: i64,
        user_id: u64,
    ) -> Result<Value, BotApiError> {
        self.call_method(
            bot_token,
            "declineChatJoinRequest",
            &json!({ "chat_id": chat_id, "user_id": user_id }),
        )
    }

    pub fn restrict_chat_member(
        &self,
        bot_token: &str,
        chat_id: i64,
        user_id: u64,
        permissions: &Value,
        until_date: Option<i64>,
    ) -> Result<Value, BotApiError> {
        let mut params = Map::new();
        params.insert("chat_id".to_owned(), json!(chat_id));
        params.insert("user_id".to_owned(), json!(user_id));
        params.insert("permissions".to_owned(), permissions.clone());
        if let Some(until) = until_date {
            params.insert("until_date".to_owned(), json!(until));
        }
        self.call_method(bot_token, "restrictChatMember", &Value::Object(params))
    }

    pub fn delete_message(
        &self,
        bot_token: &str,
        chat_id: i64,
        message_id: i64,
    ) -> Result<Value, BotApiError> {
        self.call_method(
            bot_token,
            "deleteMessage",
            &json!({ "chat_id": chat_id, "message_id": message_id }),
        )
    }

    fn connect_tcp(&self, bot_token: &str) -> Result<TcpStream, BotApiError> {
        let addrs: Vec<_> = (self.host.as_str(), self.port)
            .to_socket_addrs()
            .map_err(|e| {
                BotApiError::new(
                    BotApiErrorKind::Network,
                    format!(
                        "DNS resolution failed for {}:{}: {}",
                        self.host,
                        self.port,
                        sanitize_secret(&e.to_string(), bot_token)
                    ),
                )
            })?
            .collect();

        if addrs.is_empty() {
            return Err(BotApiError::new(
                BotApiErrorKind::Network,
                format!("no socket addresses resolved for {}:{}", self.host, self.port),
            ));
        }

        let mut last_err: Option<io::Error> = None;
        for addr in addrs {
            match TcpStream::connect_timeout(&addr, self.timeout) {
                Ok(stream) => {
                    stream.set_read_timeout(Some(self.timeout)).map_err(|e| {
                        BotApiError::new(
                            BotApiErrorKind::Network,
                            format!(
                                "failed to set socket read timeout: {}",
                                sanitize_secret(&e.to_string(), bot_token)
                            ),
                        )
                    })?;
                    stream.set_write_timeout(Some(self.timeout)).map_err(|e| {
                        BotApiError::new(
                            BotApiErrorKind::Network,
                            format!(
                                "failed to set socket write timeout: {}",
                                sanitize_secret(&e.to_string(), bot_token)
                            ),
                        )
                    })?;
                    return Ok(stream);
                }
                Err(err) => {
                    last_err = Some(err);
                }
            }
        }

        let detail = last_err
            .map(|e| sanitize_secret(&e.to_string(), bot_token))
            .unwrap_or_else(|| "connection refused".to_owned());
        Err(BotApiError::new(
            BotApiErrorKind::Network,
            format!("TCP connect failed for {}:{}: {detail}", self.host, self.port),
        ))
    }
}

// ============================================================================
// TLS, HTTP/1.1 Framing, Chunked Decoding & Sanitization Helpers
// ============================================================================

fn is_loopback_host(host: &Host<&str>) -> bool {
    match host {
        Host::Ipv4(ip) => ip.is_loopback(),
        Host::Ipv6(ip) => ip.is_loopback(),
        Host::Domain(domain) => domain.eq_ignore_ascii_case("localhost"),
    }
}

fn sanitize_base_url_for_debug(raw: &str) -> String {
    match Url::parse(raw.trim()) {
        Ok(u) => {
            let host = u.host_str().unwrap_or("<unknown>");
            match u.port() {
                Some(p) => format!("{}://{host}:{p}", u.scheme()),
                None => format!("{}://{host}", u.scheme()),
            }
        }
        Err(_) => "<invalid-url>".to_owned(),
    }
}

fn sanitize_secret(text: &str, bot_token: &str) -> String {
    if bot_token.is_empty() {
        return text.to_owned();
    }
    text.replace(bot_token, REDACTED_SECRET)
}

fn validate_bot_token(bot_token: &str) -> Result<(), BotApiError> {
    if bot_token.is_empty()
        || bot_token.len() > 256
        || bot_token
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '/' | '?' | '#' | '@' | '\\'))
    {
        return Err(BotApiError::new(
            BotApiErrorKind::InvalidConfig,
            "invalid Telegram bot token format",
        ));
    }
    Ok(())
}

fn validate_method_name(method: &str) -> Result<(), BotApiError> {
    if method.is_empty()
        || method.len() > 64
        || !method
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(BotApiError::new(
            BotApiErrorKind::InvalidConfig,
            "invalid Telegram Bot API method name",
        ));
    }
    Ok(())
}

fn build_tls_client_config(ca_cert_path: Option<&PathBuf>) -> Result<Arc<ClientConfig>, BotApiError> {
    let (ca_pem, strict_all) = match ca_cert_path {
        Some(path) => {
            let bytes = std::fs::read(path).map_err(|_| {
                BotApiError::new(BotApiErrorKind::Tls, "failed to read configured CA bundle")
            })?;
            (bytes, true)
        }
        None => {
            let mut loaded: Option<Vec<u8>> = None;
            for candidate in DEFAULT_CA_BUNDLE_PATHS {
                if let Ok(bytes) = std::fs::read(candidate) {
                    if !bytes.is_empty() {
                        loaded = Some(bytes);
                        break;
                    }
                }
            }
            let bytes = loaded.ok_or_else(|| {
                BotApiError::new(BotApiErrorKind::Tls, "system CA certificate bundle not found")
            })?;
            (bytes, false)
        }
    };

    let mut roots = RootCertStore::empty();
    for cert_res in CertificateDer::pem_slice_iter(&ca_pem) {
        match cert_res {
            Ok(cert) => {
                if roots.add(cert).is_err() && strict_all {
                    return Err(BotApiError::new(
                        BotApiErrorKind::Tls,
                        "configured CA bundle contains invalid certificate",
                    ));
                }
            }
            Err(_) => {
                if strict_all {
                    return Err(BotApiError::new(
                        BotApiErrorKind::Tls,
                        "configured CA bundle PEM parsing failed",
                    ));
                }
            }
        }
    }

    if roots.is_empty() {
        return Err(BotApiError::new(
            BotApiErrorKind::Tls,
            "no valid root CA certificates loaded",
        ));
    }

    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let cfg = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| {
            BotApiError::new(BotApiErrorKind::Tls, "failed to configure TLS protocol versions")
        })?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(cfg))
}

struct RawHttpResponse {
    status_code: u16,
    body: Vec<u8>,
}

fn map_io_err(err: &io::Error, bot_token: &str, is_tls: bool, stage: &str) -> BotApiError {
    let kind = if is_tls
        && err
            .get_ref()
            .is_some_and(|inner| inner.is::<rustls::Error>())
    {
        BotApiErrorKind::Tls
    } else {
        BotApiErrorKind::Network
    };
    BotApiError::new(
        kind,
        format!("{stage} failed: {}", sanitize_secret(&err.to_string(), bot_token)),
    )
}

fn execute_http_exchange<S: Read + Write>(
    stream: &mut S,
    request_bytes: &[u8],
    bot_token: &str,
    is_tls: bool,
) -> Result<RawHttpResponse, BotApiError> {
    stream
        .write_all(request_bytes)
        .map_err(|e| map_io_err(&e, bot_token, is_tls, "HTTP write"))?;
    stream
        .flush()
        .map_err(|e| map_io_err(&e, bot_token, is_tls, "HTTP flush"))?;

    let mut raw = Vec::with_capacity(4096);
    let mut header_end: Option<usize> = None;
    let mut buf = [0u8; 4096];

    while header_end.is_none() {
        match stream.read(&mut buf) {
            Ok(0) => {
                return Err(BotApiError::new(
                    BotApiErrorKind::Network,
                    "connection closed before HTTP response headers completed",
                ));
            }
            Ok(n) => {
                raw.extend_from_slice(&buf[..n]);
                if let Some(pos) = find_subslice(&raw, b"\r\n\r\n") {
                    header_end = Some(pos + 4);
                } else if raw.len() > MAX_HEADER_BYTES {
                    return Err(BotApiError::new(
                        BotApiErrorKind::Network,
                        "HTTP response headers exceeded maximum size",
                    ));
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(map_io_err(&e, bot_token, is_tls, "HTTP header read")),
        }
    }

    let body_start = header_end.ok_or_else(|| {
        BotApiError::new(BotApiErrorKind::Network, "missing HTTP header terminator")
    })?;
    let header_text = std::str::from_utf8(&raw[..body_start]).map_err(|_| {
        BotApiError::new(BotApiErrorKind::Network, "HTTP response headers are not UTF-8")
    })?;

    let mut lines = header_text.split("\r\n");
    let status_line = lines.next().ok_or_else(|| {
        BotApiError::new(BotApiErrorKind::Network, "missing HTTP status line")
    })?;
    let status_code = parse_http_status_line(status_line)?;

    let mut is_chunked = false;
    let mut content_length: Option<usize> = None;
    for line in lines {
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            let trimmed_name = name.trim();
            let trimmed_val = value.trim();
            if trimmed_name.eq_ignore_ascii_case("transfer-encoding")
                && trimmed_val.to_ascii_lowercase().contains("chunked")
            {
                is_chunked = true;
            } else if trimmed_name.eq_ignore_ascii_case("content-length") {
                if let Ok(len) = trimmed_val.parse::<usize>() {
                    content_length = Some(len);
                }
            }
        }
    }

    let mut tail = raw[body_start..].to_vec();

    let body = if is_chunked {
        read_chunked_body(stream, &mut tail, bot_token, is_tls)?
    } else if let Some(expected_len) = content_length {
        if expected_len > MAX_RESPONSE_BODY_BYTES {
            return Err(BotApiError::new(
                BotApiErrorKind::Network,
                "HTTP response body Content-Length exceeds limit",
            ));
        }
        while tail.len() < expected_len {
            let remaining = expected_len - tail.len();
            let to_read = remaining.min(buf.len());
            match stream.read(&mut buf[..to_read]) {
                Ok(0) => {
                    return Err(BotApiError::new(
                        BotApiErrorKind::Network,
                        "unexpected EOF before Content-Length satisfied",
                    ));
                }
                Ok(n) => tail.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(map_io_err(&e, bot_token, is_tls, "HTTP body read")),
            }
        }
        tail.truncate(expected_len);
        tail
    } else {
        loop {
            match stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if tail.len().saturating_add(n) > MAX_RESPONSE_BODY_BYTES {
                        return Err(BotApiError::new(
                            BotApiErrorKind::Network,
                            "HTTP response body exceeded maximum size",
                        ));
                    }
                    tail.extend_from_slice(&buf[..n]);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) if is_tls && e.kind() == io::ErrorKind::UnexpectedEof && !tail.is_empty() => {
                    break;
                }
                Err(e) => return Err(map_io_err(&e, bot_token, is_tls, "HTTP body read")),
            }
        }
        tail
    };

    Ok(RawHttpResponse { status_code, body })
}

fn parse_http_status_line(line: &str) -> Result<u16, BotApiError> {
    let mut parts = line.split_whitespace();
    let version = parts.next().unwrap_or("");
    if !version.starts_with("HTTP/1.") {
        return Err(BotApiError::new(
            BotApiErrorKind::Network,
            "unexpected HTTP response version",
        ));
    }
    let code_str = parts.next().ok_or_else(|| {
        BotApiError::new(BotApiErrorKind::Network, "missing HTTP status code")
    })?;
    code_str.parse::<u16>().map_err(|_| {
        BotApiError::new(BotApiErrorKind::Network, "invalid HTTP status code")
    })
}

fn read_chunked_body<S: Read>(
    stream: &mut S,
    buffer: &mut Vec<u8>,
    bot_token: &str,
    is_tls: bool,
) -> Result<Vec<u8>, BotApiError> {
    let mut decoded = Vec::new();
    let mut cursor: usize = 0;

    loop {
        let line_end = loop {
            if let Some(rel) = find_subslice(&buffer[cursor..], b"\r\n") {
                break cursor + rel;
            }
            read_more_into(stream, buffer, bot_token, is_tls)?;
        };

        let size_line = std::str::from_utf8(&buffer[cursor..line_end]).map_err(|_| {
            BotApiError::new(BotApiErrorKind::Network, "invalid UTF-8 in chunk size line")
        })?;
        let hex_part = size_line.split(';').next().unwrap_or("").trim();
        let chunk_size = usize::from_str_radix(hex_part, 16).map_err(|_| {
            BotApiError::new(BotApiErrorKind::Network, "invalid hex chunk size")
        })?;
        cursor = line_end + 2;

        if chunk_size == 0 {
            // Consume optional trailers ending in CRLF (best effort).
            break;
        }

        if decoded.len().saturating_add(chunk_size) > MAX_RESPONSE_BODY_BYTES {
            return Err(BotApiError::new(
                BotApiErrorKind::Network,
                "chunked HTTP response exceeded maximum size",
            ));
        }

        let needed = cursor.saturating_add(chunk_size).saturating_add(2);
        while buffer.len() < needed {
            read_more_into(stream, buffer, bot_token, is_tls)?;
        }

        decoded.extend_from_slice(&buffer[cursor..cursor + chunk_size]);
        if &buffer[cursor + chunk_size..cursor + chunk_size + 2] != b"\r\n" {
            return Err(BotApiError::new(
                BotApiErrorKind::Network,
                "missing CRLF after HTTP chunk payload",
            ));
        }
        cursor = needed;

        if cursor > 8192 {
            buffer.drain(..cursor);
            cursor = 0;
        }
    }

    Ok(decoded)
}

fn read_more_into<S: Read>(
    stream: &mut S,
    buffer: &mut Vec<u8>,
    bot_token: &str,
    is_tls: bool,
) -> Result<(), BotApiError> {
    let mut tmp = [0u8; 4096];
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => {
                return Err(BotApiError::new(
                    BotApiErrorKind::Network,
                    "unexpected EOF while decoding chunked HTTP body",
                ));
            }
            Ok(n) => {
                if buffer.len().saturating_add(n) > MAX_RESPONSE_BODY_BYTES + MAX_HEADER_BYTES {
                    return Err(BotApiError::new(
                        BotApiErrorKind::Network,
                        "chunked buffer exceeded maximum size",
                    ));
                }
                buffer.extend_from_slice(&tmp[..n]);
                return Ok(());
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(map_io_err(&e, bot_token, is_tls, "HTTP chunk read")),
        }
    }
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn parse_telegram_api_response(
    method: &str,
    status_code: u16,
    body: &[u8],
    bot_token: &str,
) -> Result<Value, BotApiError> {
    let parsed_res: Result<Value, _> = serde_json::from_slice(body);
    match parsed_res {
        Ok(Value::Object(mut obj)) => match obj.get("ok").and_then(Value::as_bool) {
            Some(true) if (200..=299).contains(&status_code) => {
                Ok(obj.remove("result").unwrap_or(Value::Null))
            }
            Some(false) => {
                let error_code = obj
                    .get("error_code")
                    .and_then(Value::as_i64)
                    .unwrap_or(i64::from(status_code));
                let raw_desc = obj
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or("telegram api rejected request");
                let safe_desc = sanitize_secret(raw_desc, bot_token);
                Err(BotApiError::new(
                    BotApiErrorKind::TelegramRejected {
                        error_code,
                        description: safe_desc.clone(),
                    },
                    format!("telegram rejected {method}: code={error_code} {safe_desc}"),
                ))
            }
            _ => {
                if !(200..=299).contains(&status_code) {
                    Err(BotApiError::new(
                        BotApiErrorKind::HttpStatus(status_code),
                        format!("telegram api HTTP {status_code} for {method}"),
                    ))
                } else {
                    Err(BotApiError::new(
                        BotApiErrorKind::InvalidJson,
                        format!("telegram api response missing boolean ok field for {method}"),
                    ))
                }
            }
        },
        Ok(_) => {
            if !(200..=299).contains(&status_code) {
                Err(BotApiError::new(
                    BotApiErrorKind::HttpStatus(status_code),
                    format!("telegram api HTTP {status_code} for {method}"),
                ))
            } else {
                Err(BotApiError::new(
                    BotApiErrorKind::InvalidJson,
                    format!("telegram api response is not a JSON object for {method}"),
                ))
            }
        }
        Err(_) => {
            if !(200..=299).contains(&status_code) {
                Err(BotApiError::new(
                    BotApiErrorKind::HttpStatus(status_code),
                    format!("telegram api HTTP {status_code} for {method}"),
                ))
            } else {
                Err(BotApiError::new(
                    BotApiErrorKind::InvalidJson,
                    format!("telegram api returned invalid JSON for {method}"),
                ))
            }
        }
    }
}

// ============================================================================
// Unit Tests (`LIVE-ACTIVATION-01 Wave 1 S5`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    fn spawn_single_response_server(
        response_bytes: Vec<u8>,
    ) -> (String, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let addr = listener.local_addr().expect("local addr");
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut req_buf = Vec::new();
            let mut tmp = [0u8; 4096];
            loop {
                let n = stream.read(&mut tmp).expect("read req");
                if n == 0 {
                    break;
                }
                req_buf.extend_from_slice(&tmp[..n]);
                if let Some(pos) = find_subslice(&req_buf, b"\r\n\r\n") {
                    let hdr = std::str::from_utf8(&req_buf[..pos]).unwrap_or("");
                    let mut cl = 0usize;
                    for line in hdr.split("\r\n") {
                        if let Some((k, v)) = line.split_once(':') {
                            if k.trim().eq_ignore_ascii_case("content-length") {
                                cl = v.trim().parse().unwrap_or(0);
                            }
                        }
                    }
                    if req_buf.len() >= pos + 4 + cl {
                        break;
                    }
                }
            }
            stream.write_all(&response_bytes).expect("write resp");
            stream.flush().expect("flush resp");
            String::from_utf8_lossy(&req_buf).into_owned()
        });
        (format!("http://127.0.0.1:{}", addr.port()), handle)
    }

    #[test]
    fn rejects_non_loopback_http_and_invalid_configs() {
        let err = TelegramBotApiClient::new(TelegramApiConfig {
            base_url: "http://api.telegram.org".to_owned(),
            ca_cert_path: None,
            timeout_secs: 5,
        })
        .expect_err("non-loopback http must be rejected");
        assert_eq!(err.kind, BotApiErrorKind::InsecureRemoteUrl);

        let bad_timeout = TelegramBotApiClient::new(TelegramApiConfig {
            base_url: "http://127.0.0.1:9999".to_owned(),
            ca_cert_path: None,
            timeout_secs: 0,
        })
        .expect_err("zero timeout must fail");
        assert_eq!(bad_timeout.kind, BotApiErrorKind::InvalidConfig);

        let userinfo = TelegramBotApiClient::new(TelegramApiConfig {
            base_url: "http://user:pass@127.0.0.1:9999".to_owned(),
            ca_cert_path: None,
            timeout_secs: 5,
        })
        .expect_err("userinfo in base_url must fail");
        assert_eq!(userinfo.kind, BotApiErrorKind::InvalidConfig);

        let cfg = TelegramApiConfig {
            base_url: "http://127.0.0.1:18089/secret-path".to_owned(),
            ca_cert_path: None,
            timeout_secs: 5,
        };
        let dbg = format!("{cfg:?}");
        assert!(!dbg.contains("secret-path"));
    }

    #[test]
    fn loopback_content_length_and_methods_work_without_leaking_token() {
        let token = "999999:SYNTHETIC_TEST_TOKEN_DO_NOT_LEAK";
        let body = r#"{"ok":true,"result":{"id":777,"is_bot":true,"username":"GenezisPlatformBot"}}"#;
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let (base_url, srv) = spawn_single_response_server(resp.into_bytes());
        let client = TelegramBotApiClient::new(TelegramApiConfig {
            base_url,
            ca_cert_path: None,
            timeout_secs: 5,
        })
        .expect("loopback client");

        let client_dbg = format!("{client:?}");
        assert!(!client_dbg.contains(token));

        let me = client.get_me(token).expect("getMe succeeds");
        assert_eq!(me["id"], 777);
        assert_eq!(me["username"], "GenezisPlatformBot");

        let raw_req = srv.join().expect("server thread");
        assert!(raw_req.starts_with(&format!("POST /bot{token}/getMe HTTP/1.1\r\n")));
    }

    #[test]
    fn loopback_chunked_response_and_send_message_payload() {
        let token = "123456:CHUNKED_TEST_TOKEN";
        let part1 = r#"{"ok":true,"result":{"message_id":"#;
        let part2 = r#"42,"chat":{"id":555}}}"#;
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{:x}\r\n{}\r\n{:x}\r\n{}\r\n0\r\n\r\n",
            part1.len(),
            part1,
            part2.len(),
            part2
        );
        let (base_url, srv) = spawn_single_response_server(resp.into_bytes());
        let client = TelegramBotApiClient::new(TelegramApiConfig {
            base_url,
            ca_cert_path: None,
            timeout_secs: 5,
        })
        .expect("loopback client");

        let markup = json!({
            "inline_keyboard": [[{ "text": "Open", "web_app": { "url": "https://genezis.jcmir.ru/app/" } }]]
        });
        let res = client
            .send_message(token, 555, "Welcome", Some(&markup))
            .expect("chunked sendMessage succeeds");
        assert_eq!(res["message_id"], 42);

        let raw_req = srv.join().expect("server thread");
        assert!(raw_req.contains("sendMessage"));
        assert!(raw_req.contains("\"chat_id\":555"));
        assert!(raw_req.contains("reply_markup"));
    }

    #[test]
    fn telegram_rejected_and_http_error_scrub_bot_token() {
        let token = "555555:SUPER_SECRET_TOKEN_VALUE";
        let err_body = format!(
            r#"{{"ok":false,"error_code":403,"description":"Forbidden: token {token} blocked"}}"#
        );
        let resp = format!(
            "HTTP/1.1 403 Forbidden\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            err_body.len(),
            err_body
        );
        let (base_url, srv) = spawn_single_response_server(resp.into_bytes());
        let client = TelegramBotApiClient::new(TelegramApiConfig {
            base_url,
            ca_cert_path: None,
            timeout_secs: 5,
        })
        .expect("loopback client");

        let err = client
            .delete_message(token, -1001, 99)
            .expect_err("403 must map to TelegramRejected");
        let _ = srv.join();
        match &err.kind {
            BotApiErrorKind::TelegramRejected {
                error_code,
                description,
            } => {
                assert_eq!(*error_code, 403);
                assert!(!description.contains(token));
                assert!(description.contains(REDACTED_SECRET));
            }
            other => panic!("expected TelegramRejected, got {other:?}"),
        }
        assert!(!err.message.contains(token));
        assert!(!format!("{err:?}").contains(token));

        // Non-JSON 502 maps to HttpStatus(502)
        let bad_gw = "HTTP/1.1 502 Bad Gateway\r\nContent-Length: 11\r\nConnection: close\r\n\r\nBad Gateway";
        let (base_url_2, srv_2) = spawn_single_response_server(bad_gw.as_bytes().to_vec());
        let client_2 = TelegramBotApiClient::new(TelegramApiConfig {
            base_url: base_url_2,
            ca_cert_path: None,
            timeout_secs: 5,
        })
        .expect("loopback client 2");
        let err_502 = client_2
            .approve_chat_join_request(token, -1001, 88)
            .expect_err("502 must fail");
        let _ = srv_2.join();
        assert_eq!(err_502.kind, BotApiErrorKind::HttpStatus(502));
        assert!(!err_502.message.contains(token));
    }
}
