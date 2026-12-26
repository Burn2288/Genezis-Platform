//! Live Telegram BYOB resource control probe and effect outbox execution adapter.
//!
//! Uses `crate::core_ops::telegram_bot_api::TelegramBotApiClient` strictly over
//! HTTPS (or loopback HTTP in isolated tests). Never fabricates missing admin
//! rights and never leaks `bot_token` in errors, `detail_code`, `Debug`, or JSON.

use crate::{
    byob::resources::BotRights,
    core_ops::telegram_bot_api::{BotApiError, BotApiErrorKind, TelegramBotApiClient},
    effect_outbox::executor::AdapterOutcome,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const REDACTED_SECRET: &str = "[REDACTED_SECRET]";
const DEFAULT_SEND_MESSAGE_TEXT: &str = "GENEZIS automated moderation notice";

/// Observed Telegram bot administrator capabilities for a target chat.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveBotRights {
    pub is_administrator: bool,
    pub can_invite_users: bool,
    pub can_restrict_members: bool,
    pub can_delete_messages: bool,
    pub can_post_messages: bool,
    pub can_manage_chat: bool,
}

impl LiveBotRights {
    #[allow(dead_code)]
    pub(crate) fn to_byob_rights(&self) -> BotRights {
        BotRights {
            is_administrator: self.is_administrator,
            can_invite_users: self.can_invite_users,
            can_restrict_members: self.can_restrict_members,
            can_delete_messages: self.can_delete_messages,
            can_post_messages: self.can_post_messages,
        }
    }
}

/// Live Telegram Bot API control probe snapshot for a BYOB resource.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveControlProbeObservation {
    pub bot_id: u64,
    pub bot_username: String,
    pub chat_id: i64,
    pub chat_type: String,
    pub member_status: String,
    pub rights: LiveBotRights,
    pub observed_at_utc: String,
}

/// Public reconciliation classification mirroring `effect_outbox::executor::AdapterOutcome`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LiveAdapterOutcome {
    Confirmed,
    TemporaryNonApplication,
    AmbiguousPossibleExecution,
}

impl LiveAdapterOutcome {
    #[allow(dead_code)]
    pub(crate) fn to_executor_outcome(self) -> AdapterOutcome {
        match self {
            Self::Confirmed => AdapterOutcome::Confirmed,
            Self::TemporaryNonApplication => AdapterOutcome::TemporaryNonApplication,
            Self::AmbiguousPossibleExecution => AdapterOutcome::AmbiguousPossibleExecution,
        }
    }
}

/// Structured outcome from live Telegram Bot API effect execution and reconciliation.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct LiveEffectOutcome {
    pub outcome: LiveAdapterOutcome,
    pub detail_code: String,
    pub telegram_response: Option<Value>,
}

impl LiveEffectOutcome {
    #[allow(dead_code)]
    pub(crate) fn executor_outcome(&self) -> AdapterOutcome {
        self.outcome.to_executor_outcome()
    }
}

fn unwrap_telegram_result<'a>(value: &'a Value) -> &'a Value {
    if let Some(obj) = value.as_object() {
        if obj.get("ok").and_then(Value::as_bool) == Some(true) {
            if let Some(result) = obj.get("result") {
                return result;
            }
        }
    }
    value
}

fn sanitize_error_text(raw: &str, bot_token: &str) -> String {
    let mut cleaned = raw.to_owned();
    let trimmed_token = bot_token.trim();
    if !trimmed_token.is_empty() {
        cleaned = cleaned.replace(trimmed_token, REDACTED_SECRET);
    }
    if let Some(colon_idx) = trimmed_token.find(':') {
        let secret_part = &trimmed_token[(colon_idx + 1)..];
        if !secret_part.is_empty() {
            cleaned = cleaned.replace(secret_part, REDACTED_SECRET);
        }
    }
    cleaned
}

fn sanitize_json_value(value: Value, bot_token: &str) -> Value {
    match value {
        Value::String(s) => Value::String(sanitize_error_text(&s, bot_token)),
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| sanitize_json_value(item, bot_token))
                .collect(),
        ),
        Value::Object(map) => {
            let mut sanitized = serde_json::Map::with_capacity(map.len());
            for (k, v) in map {
                sanitized.insert(k, sanitize_json_value(v, bot_token));
            }
            Value::Object(sanitized)
        }
        other => other,
    }
}

fn bot_api_error_code(err: &BotApiError) -> String {
    match &err.kind {
        BotApiErrorKind::InvalidConfig => "INVALID_CONFIG".to_owned(),
        BotApiErrorKind::InsecureRemoteUrl => "INSECURE_REMOTE_URL".to_owned(),
        BotApiErrorKind::Network => "NETWORK_ERROR".to_owned(),
        BotApiErrorKind::Tls => "TLS_ERROR".to_owned(),
        BotApiErrorKind::HttpStatus(status) => format!("HTTP_{status}"),
        BotApiErrorKind::TelegramRejected { error_code, .. } => {
            format!("TELEGRAM_REJECTED_{error_code}")
        }
        BotApiErrorKind::InvalidJson => "INVALID_JSON".to_owned(),
    }
}

fn classify_telegram_error_code(error_code: i64) -> (LiveAdapterOutcome, String) {
    match error_code {
        400 | 401 | 403 | 404 => (
            LiveAdapterOutcome::TemporaryNonApplication,
            format!("TELEGRAM_REJECTED_{error_code}"),
        ),
        429 => (
            LiveAdapterOutcome::AmbiguousPossibleExecution,
            "TELEGRAM_RATE_LIMITED_429".to_owned(),
        ),
        _ => (
            LiveAdapterOutcome::AmbiguousPossibleExecution,
            format!("TELEGRAM_AMBIGUOUS_{error_code}"),
        ),
    }
}

fn classify_bot_api_error(err: &BotApiError) -> LiveEffectOutcome {
    let (outcome, detail_code) = match &err.kind {
        BotApiErrorKind::TelegramRejected { error_code, .. } => {
            classify_telegram_error_code(*error_code)
        }
        BotApiErrorKind::HttpStatus(status) => match *status {
            400 | 401 | 403 | 404 => (
                LiveAdapterOutcome::TemporaryNonApplication,
                format!("TELEGRAM_HTTP_{status}"),
            ),
            429 => (
                LiveAdapterOutcome::AmbiguousPossibleExecution,
                "TELEGRAM_RATE_LIMITED_429".to_owned(),
            ),
            _ => (
                LiveAdapterOutcome::AmbiguousPossibleExecution,
                format!("TELEGRAM_HTTP_{status}"),
            ),
        },
        BotApiErrorKind::InvalidConfig => (
            LiveAdapterOutcome::TemporaryNonApplication,
            "TELEGRAM_INVALID_CONFIG".to_owned(),
        ),
        BotApiErrorKind::InsecureRemoteUrl => (
            LiveAdapterOutcome::TemporaryNonApplication,
            "TELEGRAM_INSECURE_REMOTE_URL".to_owned(),
        ),
        BotApiErrorKind::Network => (
            LiveAdapterOutcome::AmbiguousPossibleExecution,
            "TELEGRAM_NETWORK_AMBIGUOUS".to_owned(),
        ),
        BotApiErrorKind::Tls => (
            LiveAdapterOutcome::AmbiguousPossibleExecution,
            "TELEGRAM_TLS_AMBIGUOUS".to_owned(),
        ),
        BotApiErrorKind::InvalidJson => (
            LiveAdapterOutcome::AmbiguousPossibleExecution,
            "TELEGRAM_INVALID_JSON_AMBIGUOUS".to_owned(),
        ),
    };
    LiveEffectOutcome {
        outcome,
        detail_code,
        telegram_response: None,
    }
}

/// Probes a Telegram chat via `getMe`, `getChat`, and `getChatMember` to obtain
/// an accurate live observation of bot identity, chat type, and admin rights.
///
/// Missing permissions and non-admin statuses map strictly to `false` flags.
/// Never fabricates granted rights and never leaks `bot_token` in error strings.
pub fn probe_byob_resource_control(
    client: &TelegramBotApiClient,
    bot_token: &str,
    chat_id: i64,
    observed_at_utc: &str,
) -> Result<LiveControlProbeObservation, String> {
    if bot_token.trim().is_empty() {
        return Err("LIVE_PROBE_INVALID_TOKEN".to_owned());
    }
    let observed_at = observed_at_utc.trim();
    if observed_at.is_empty() {
        return Err("LIVE_PROBE_MISSING_OBSERVED_AT".to_owned());
    }

    let me_raw = client
        .get_me(bot_token)
        .map_err(|err| format!("LIVE_PROBE_GET_ME_FAILED:{}", bot_api_error_code(&err)))?;
    let me = unwrap_telegram_result(&me_raw);
    let bot_id = me
        .get("id")
        .and_then(Value::as_u64)
        .filter(|id| *id > 0)
        .ok_or_else(|| "LIVE_PROBE_INVALID_BOT_ID".to_owned())?;
    let bot_username = me
        .get("username")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "LIVE_PROBE_MISSING_BOT_USERNAME".to_owned())?
        .to_owned();

    let chat_raw = client
        .get_chat(bot_token, chat_id)
        .map_err(|err| format!("LIVE_PROBE_GET_CHAT_FAILED:{}", bot_api_error_code(&err)))?;
    let chat = unwrap_telegram_result(&chat_raw);
    if let Some(resp_chat_id) = chat.get("id").and_then(Value::as_i64) {
        if resp_chat_id != chat_id {
            return Err("LIVE_PROBE_CHAT_ID_MISMATCH".to_owned());
        }
    }
    let chat_type = chat
        .get("type")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|kind| matches!(*kind, "group" | "supergroup" | "channel"))
        .ok_or_else(|| "LIVE_PROBE_UNSUPPORTED_CHAT_TYPE".to_owned())?
        .to_owned();

    let member_raw = client
        .get_chat_member(bot_token, chat_id, bot_id)
        .map_err(|err| {
            format!(
                "LIVE_PROBE_GET_CHAT_MEMBER_FAILED:{}",
                bot_api_error_code(&err)
            )
        })?;
    let member = unwrap_telegram_result(&member_raw);
    if let Some(user_obj) = member.get("user") {
        if let Some(member_user_id) = user_obj.get("id").and_then(Value::as_u64) {
            if member_user_id != bot_id {
                return Err("LIVE_PROBE_MEMBER_USER_MISMATCH".to_owned());
            }
        }
    }
    let member_status = member
        .get("status")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "LIVE_PROBE_MISSING_MEMBER_STATUS".to_owned())?
        .to_owned();

    let is_admin = matches!(member_status.as_str(), "administrator" | "creator");
    let rights = if is_admin {
        LiveBotRights {
            is_administrator: true,
            can_invite_users: member
                .get("can_invite_users")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            can_restrict_members: member
                .get("can_restrict_members")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            can_delete_messages: member
                .get("can_delete_messages")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            can_post_messages: member
                .get("can_post_messages")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            can_manage_chat: member
                .get("can_manage_chat")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }
    } else {
        LiveBotRights::default()
    };

    Ok(LiveControlProbeObservation {
        bot_id,
        bot_username,
        chat_id,
        chat_type,
        member_status,
        rights,
        observed_at_utc: observed_at.to_owned(),
    })
}

fn extract_send_message_args<'a>(
    permissions: Option<&'a Value>,
) -> (&'a str, Option<&'a Value>) {
    if let Some(val) = permissions {
        if let Some(text) = val.as_str() {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                return (trimmed, None);
            }
        }
        if let Some(obj) = val.as_object() {
            let text = obj
                .get("text")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(DEFAULT_SEND_MESSAGE_TEXT);
            let reply_markup = obj.get("reply_markup");
            return (text, reply_markup);
        }
    }
    (DEFAULT_SEND_MESSAGE_TEXT, None)
}

/// Executes a live Telegram Bot API effect and reconciles the transport/API
/// result into `LiveAdapterOutcome` (`Confirmed`, `TemporaryNonApplication`,
/// or `AmbiguousPossibleExecution`).
///
/// Supported `action_kind` values:
/// - `"approve_join_request"`
/// - `"decline_join_request"`
/// - `"restrict_chat_member"`
/// - `"delete_message"`
/// - `"send_message"`
#[allow(clippy::too_many_arguments)]
pub fn execute_and_reconcile_live_effect(
    client: &TelegramBotApiClient,
    bot_token: &str,
    action_kind: &str,
    chat_id: i64,
    target_user_id: Option<u64>,
    message_id: Option<i64>,
    permissions: Option<&Value>,
    until_date: Option<i64>,
) -> LiveEffectOutcome {
    if bot_token.trim().is_empty() {
        return LiveEffectOutcome {
            outcome: LiveAdapterOutcome::TemporaryNonApplication,
            detail_code: "INVALID_BOT_TOKEN".to_owned(),
            telegram_response: None,
        };
    }

    let api_result = match action_kind.trim() {
        "approve_join_request" => {
            let user_id = match target_user_id.filter(|id| *id > 0) {
                Some(id) => id,
                None => {
                    return LiveEffectOutcome {
                        outcome: LiveAdapterOutcome::TemporaryNonApplication,
                        detail_code: "MISSING_TARGET_USER_ID".to_owned(),
                        telegram_response: None,
                    };
                }
            };
            client.approve_chat_join_request(bot_token, chat_id, user_id)
        }
        "decline_join_request" => {
            let user_id = match target_user_id.filter(|id| *id > 0) {
                Some(id) => id,
                None => {
                    return LiveEffectOutcome {
                        outcome: LiveAdapterOutcome::TemporaryNonApplication,
                        detail_code: "MISSING_TARGET_USER_ID".to_owned(),
                        telegram_response: None,
                    };
                }
            };
            client.decline_chat_join_request(bot_token, chat_id, user_id)
        }
        "restrict_chat_member" => {
            let user_id = match target_user_id.filter(|id| *id > 0) {
                Some(id) => id,
                None => {
                    return LiveEffectOutcome {
                        outcome: LiveAdapterOutcome::TemporaryNonApplication,
                        detail_code: "MISSING_TARGET_USER_ID".to_owned(),
                        telegram_response: None,
                    };
                }
            };
            let default_perms = json!({ "can_send_messages": false });
            let effective_perms = permissions.unwrap_or(&default_perms);
            client.restrict_chat_member(bot_token, chat_id, user_id, effective_perms, until_date)
        }
        "delete_message" => {
            let msg_id = match message_id.filter(|id| *id > 0) {
                Some(id) => id,
                None => {
                    return LiveEffectOutcome {
                        outcome: LiveAdapterOutcome::TemporaryNonApplication,
                        detail_code: "MISSING_MESSAGE_ID".to_owned(),
                        telegram_response: None,
                    };
                }
            };
            client.delete_message(bot_token, chat_id, msg_id)
        }
        "send_message" => {
            let (text, reply_markup) = extract_send_message_args(permissions);
            client.send_message(bot_token, chat_id, text, reply_markup)
        }
        _ => {
            return LiveEffectOutcome {
                outcome: LiveAdapterOutcome::TemporaryNonApplication,
                detail_code: "UNSUPPORTED_ACTION_KIND".to_owned(),
                telegram_response: None,
            };
        }
    };

    match api_result {
        Ok(val) => {
            if let Some(obj) = val.as_object() {
                if obj.get("ok").and_then(Value::as_bool) == Some(false) {
                    let error_code = obj
                        .get("error_code")
                        .and_then(Value::as_i64)
                        .unwrap_or(500);
                    let (outcome, detail_code) = classify_telegram_error_code(error_code);
                    return LiveEffectOutcome {
                        outcome,
                        detail_code,
                        telegram_response: None,
                    };
                }
            }
            LiveEffectOutcome {
                outcome: LiveAdapterOutcome::Confirmed,
                detail_code: "TELEGRAM_CONFIRMED".to_owned(),
                telegram_response: Some(sanitize_json_value(val, bot_token)),
            }
        }
        Err(err) => classify_bot_api_error(&err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::telegram_bot_api::TelegramApiConfig;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    fn spawn_mock_telegram_server(
        responses: Vec<(u16, &'static str, String)>,
    ) -> (String, thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback mock");
        let addr = listener.local_addr().expect("local_addr");
        let handle = thread::spawn(move || {
            let mut seen_paths = Vec::with_capacity(responses.len());
            for (status, reason, body) in responses {
                let (mut stream, _) = listener.accept().expect("accept");
                let mut raw = Vec::new();
                let mut buf = [0u8; 2048];
                let mut header_end = None;
                let mut content_length: usize = 0;

                loop {
                    let n = stream.read(&mut buf).expect("read request");
                    if n == 0 {
                        break;
                    }
                    raw.extend_from_slice(&buf[..n]);
                    if header_end.is_none() {
                        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                            let end = pos + 4;
                            header_end = Some(end);
                            let header_text = String::from_utf8_lossy(&raw[..end]);
                            for line in header_text.lines() {
                                if let Some((k, v)) = line.split_once(':') {
                                    if k.trim().eq_ignore_ascii_case("content-length") {
                                        content_length = v.trim().parse().unwrap_or(0);
                                    }
                                }
                            }
                        }
                    }
                    if let Some(end) = header_end {
                        if raw.len() >= end + content_length {
                            break;
                        }
                    }
                }

                let req_text = String::from_utf8_lossy(&raw);
                let first_line = req_text.lines().next().unwrap_or("");
                let path = first_line
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("")
                    .to_owned();
                seen_paths.push(path);

                let reply = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(reply.as_bytes()).expect("write response");
                let _ = stream.flush();
            }
            seen_paths
        });
        (format!("http://{addr}"), handle)
    }

    fn make_client(base_url: String) -> TelegramBotApiClient {
        TelegramBotApiClient::new(TelegramApiConfig {
            base_url,
            ca_cert_path: None,
            timeout_secs: 5,
        })
        .expect("construct loopback TelegramBotApiClient")
    }

    #[test]
    fn ft2012_warn_without_delivery_intent_never_uses_default_message() {
        use crate::effect_outbox::{executor::live_rights_allow, model::EffectIntent};

        // The persisted action identifies a subject, not a TG-M08 delivery route.
        let intent: EffectIntent = serde_json::from_value(json!({
            "kind": "AUTOMATIC_RULE", "provider_user_id": "42",
            "action": {"type": "warn"},
            "attribution": {
                "root_id": "root", "evaluation_id": "eval", "plan_id": "plan",
                "item_id": "item", "rule_id": "rule", "rule_version": "1e0",
                "input_id": "input", "kill_epoch": 1
            }
        })).unwrap();
        assert!(intent.validate());
        assert_eq!(intent.semantic_kind(), "automation.warn");
        let rights = BotRights {
            is_administrator: true, can_invite_users: true, can_restrict_members: true,
            can_delete_messages: true, can_post_messages: true,
        };
        assert!(!live_rights_allow(&intent, &rights));

        // Even a direct adapter call must not substitute the group or DM the UID.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let client = make_client(format!("http://{}", listener.local_addr().unwrap()));
        let result = execute_and_reconcile_live_effect(
            &client, "isolated-mock-credential", intent.semantic_kind(), -1001,
            Some(intent.provider_user_id().parse().unwrap()), None, None, None,
        );
        assert_eq!(result.detail_code, "UNSUPPORTED_ACTION_KIND");
        assert_ne!(result.outcome, LiveAdapterOutcome::Confirmed);
        assert!(result.telegram_response.is_none());
        assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
    }

    #[test]
    fn probe_maps_true_admin_rights_and_never_fabricates_missing_flags() {
        let token = "123456:SYNTHETIC_UNIT_TOKEN_ALPHA";
        let responses = vec![
            (
                200,
                "OK",
                json!({
                    "ok": true,
                    "result": {
                        "id": 9001,
                        "is_bot": true,
                        "username": "demo_byob_bot"
                    }
                })
                .to_string(),
            ),
            (
                200,
                "OK",
                json!({
                    "ok": true,
                    "result": {
                        "id": -100123456,
                        "type": "supergroup",
                        "title": "Demo Supergroup"
                    }
                })
                .to_string(),
            ),
            (
                200,
                "OK",
                json!({
                    "ok": true,
                    "result": {
                        "status": "administrator",
                        "user": { "id": 9001, "is_bot": true },
                        "can_restrict_members": true,
                        "can_delete_messages": true,
                        "can_invite_users": false,
                        "can_manage_chat": true
                    }
                })
                .to_string(),
            ),
        ];
        let (base_url, server) = spawn_mock_telegram_server(responses);
        let client = make_client(base_url);

        let obs = probe_byob_resource_control(
            &client,
            token,
            -100123456,
            "2026-12-08T20:00:00Z",
        )
        .expect("probe should succeed");

        assert_eq!(obs.bot_id, 9001);
        assert_eq!(obs.bot_username, "demo_byob_bot");
        assert_eq!(obs.chat_id, -100123456);
        assert_eq!(obs.chat_type, "supergroup");
        assert_eq!(obs.member_status, "administrator");
        assert_eq!(obs.observed_at_utc, "2026-12-08T20:00:00Z");
        assert!(obs.rights.is_administrator);
        assert!(!obs.rights.can_invite_users);
        assert!(obs.rights.can_restrict_members);
        assert!(obs.rights.can_delete_messages);
        assert!(!obs.rights.can_post_messages);
        assert!(obs.rights.can_manage_chat);

        let byob_rights = obs.rights.to_byob_rights();
        assert_eq!(
            byob_rights,
            BotRights {
                is_administrator: true,
                can_invite_users: false,
                can_restrict_members: true,
                can_delete_messages: true,
                can_post_messages: false,
            }
        );

        let paths = server.join().expect("server thread");
        assert_eq!(paths.len(), 3);
        assert!(paths[0].ends_with("/getMe"));
        assert!(paths[1].ends_with("/getChat"));
        assert!(paths[2].ends_with("/getChatMember"));
    }

    #[test]
    fn probe_maps_non_admin_member_strictly_to_all_false_rights() {
        let token = "123456:SYNTHETIC_UNIT_TOKEN_BETA";
        let responses = vec![
            (
                200,
                "OK",
                json!({
                    "ok": true,
                    "result": { "id": 9002, "is_bot": true, "username": "non_admin_bot" }
                })
                .to_string(),
            ),
            (
                200,
                "OK",
                json!({
                    "ok": true,
                    "result": { "id": -100777, "type": "group", "title": "NonAdmin Group" }
                })
                .to_string(),
            ),
            (
                200,
                "OK",
                json!({
                    "ok": true,
                    "result": {
                        "status": "member",
                        "user": { "id": 9002, "is_bot": true },
                        "can_delete_messages": true,
                        "can_restrict_members": true
                    }
                })
                .to_string(),
            ),
        ];
        let (base_url, server) = spawn_mock_telegram_server(responses);
        let client = make_client(base_url);

        let obs = probe_byob_resource_control(&client, token, -100777, "2026-12-08T20:01:00Z")
            .expect("probe should return non-admin observation");

        assert_eq!(obs.member_status, "member");
        assert_eq!(obs.rights, LiveBotRights::default());
        assert!(!obs.rights.to_byob_rights().is_administrator);
        let _ = server.join().expect("server thread");
    }

    #[test]
    fn probe_error_never_leaks_bot_token() {
        let token = "999999:SUPER_SECRET_SHOULD_NOT_LEAK";
        let responses = vec![(
            401,
            "Unauthorized",
            json!({
                "ok": false,
                "error_code": 401,
                "description": "Unauthorized"
            })
            .to_string(),
        )];
        let (base_url, server) = spawn_mock_telegram_server(responses);
        let client = make_client(base_url);

        let err = probe_byob_resource_control(&client, token, -1001, "2026-12-08T20:02:00Z")
            .expect_err("probe must fail on 401");
        assert!(err.contains("LIVE_PROBE_GET_ME_FAILED"));
        assert!(!err.contains(token));
        assert!(!err.contains("SUPER_SECRET_SHOULD_NOT_LEAK"));
        let _ = server.join().expect("server thread");
    }

    #[test]
    fn execute_reconciles_confirmed_temporary_and_ambiguous_outcomes() {
        let token = "555111:SYNTHETIC_EFFECT_TOKEN";
        let responses = vec![
            (
                200,
                "OK",
                json!({ "ok": true, "result": true }).to_string(),
            ),
            (
                200,
                "OK",
                json!({ "ok": true, "result": true }).to_string(),
            ),
            (
                200,
                "OK",
                json!({ "ok": true, "result": true }).to_string(),
            ),
            (
                200,
                "OK",
                json!({ "ok": true, "result": true }).to_string(),
            ),
            (
                200,
                "OK",
                json!({ "ok": true, "result": { "message_id": 42 } }).to_string(),
            ),
            (
                403,
                "Forbidden",
                json!({
                    "ok": false,
                    "error_code": 403,
                    "description": "Forbidden: not enough rights"
                })
                .to_string(),
            ),
            (
                400,
                "Bad Request",
                json!({
                    "ok": false,
                    "error_code": 400,
                    "description": "Bad Request: message to delete not found"
                })
                .to_string(),
            ),
            (
                429,
                "Too Many Requests",
                json!({
                    "ok": false,
                    "error_code": 429,
                    "description": "Too Many Requests: retry after 5"
                })
                .to_string(),
            ),
            (
                503,
                "Service Unavailable",
                json!({
                    "ok": false,
                    "error_code": 503,
                    "description": "Service Unavailable"
                })
                .to_string(),
            ),
        ];
        let (base_url, server) = spawn_mock_telegram_server(responses);
        let client = make_client(base_url);

        let r1 = execute_and_reconcile_live_effect(
            &client,
            token,
            "approve_join_request",
            -1001,
            Some(7001),
            None,
            None,
            None,
        );
        assert_eq!(r1.outcome, LiveAdapterOutcome::Confirmed);
        assert_eq!(r1.executor_outcome(), AdapterOutcome::Confirmed);

        let r2 = execute_and_reconcile_live_effect(
            &client,
            token,
            "decline_join_request",
            -1001,
            Some(7002),
            None,
            None,
            None,
        );
        assert_eq!(r2.outcome, LiveAdapterOutcome::Confirmed);

        let perms = json!({ "can_send_messages": false });
        let r3 = execute_and_reconcile_live_effect(
            &client,
            token,
            "restrict_chat_member",
            -1001,
            Some(7003),
            None,
            Some(&perms),
            Some(1_800_000_000),
        );
        assert_eq!(r3.outcome, LiveAdapterOutcome::Confirmed);

        let r4 = execute_and_reconcile_live_effect(
            &client,
            token,
            "delete_message",
            -1001,
            None,
            Some(88),
            None,
            None,
        );
        assert_eq!(r4.outcome, LiveAdapterOutcome::Confirmed);

        let msg_payload = json!({ "text": "Notice for chat" });
        let r5 = execute_and_reconcile_live_effect(
            &client,
            token,
            "send_message",
            -1001,
            None,
            None,
            Some(&msg_payload),
            None,
        );
        assert_eq!(r5.outcome, LiveAdapterOutcome::Confirmed);
        assert!(r5.telegram_response.is_some());

        let r6 = execute_and_reconcile_live_effect(
            &client,
            token,
            "restrict_chat_member",
            -1001,
            Some(7004),
            None,
            Some(&perms),
            None,
        );
        assert_eq!(r6.outcome, LiveAdapterOutcome::TemporaryNonApplication);
        assert_eq!(
            r6.executor_outcome(),
            AdapterOutcome::TemporaryNonApplication
        );
        assert!(!r6.detail_code.contains(token));
        assert!(r6.telegram_response.is_none());

        let r7 = execute_and_reconcile_live_effect(
            &client,
            token,
            "delete_message",
            -1001,
            None,
            Some(89),
            None,
            None,
        );
        assert_eq!(r7.outcome, LiveAdapterOutcome::TemporaryNonApplication);

        let r8 = execute_and_reconcile_live_effect(
            &client,
            token,
            "approve_join_request",
            -1001,
            Some(7005),
            None,
            None,
            None,
        );
        assert_eq!(r8.outcome, LiveAdapterOutcome::AmbiguousPossibleExecution);
        assert_eq!(
            r8.executor_outcome(),
            AdapterOutcome::AmbiguousPossibleExecution
        );

        let r9 = execute_and_reconcile_live_effect(
            &client,
            token,
            "decline_join_request",
            -1001,
            Some(7006),
            None,
            None,
            None,
        );
        assert_eq!(r9.outcome, LiveAdapterOutcome::AmbiguousPossibleExecution);

        // Input validation & unknown action stay local TemporaryNonApplication (no HTTP).
        let r_bad_action = execute_and_reconcile_live_effect(
            &client,
            token,
            "promote_chat_member",
            -1001,
            Some(7007),
            None,
            None,
            None,
        );
        assert_eq!(
            r_bad_action.outcome,
            LiveAdapterOutcome::TemporaryNonApplication
        );
        assert_eq!(r_bad_action.detail_code, "UNSUPPORTED_ACTION_KIND");

        let r_missing_uid = execute_and_reconcile_live_effect(
            &client,
            token,
            "approve_join_request",
            -1001,
            None,
            None,
            None,
            None,
        );
        assert_eq!(
            r_missing_uid.outcome,
            LiveAdapterOutcome::TemporaryNonApplication
        );
        assert_eq!(r_missing_uid.detail_code, "MISSING_TARGET_USER_ID");

        let paths = server.join().expect("server thread");
        assert_eq!(paths.len(), 9);
    }

    #[test]
    fn sanitize_helpers_mask_token_fragments() {
        let token = "777888:SECRET_PART_XYZ";
        let masked = sanitize_error_text(
            "url=https://api.telegram.org/bot777888:SECRET_PART_XYZ/getMe failed SECRET_PART_XYZ",
            token,
        );
        assert!(!masked.contains(token));
        assert!(!masked.contains("SECRET_PART_XYZ"));
        assert!(masked.contains(REDACTED_SECRET));

        let val = sanitize_json_value(
            json!({ "note": "leaked 777888:SECRET_PART_XYZ", "nested": ["SECRET_PART_XYZ"] }),
            token,
        );
        let serialized = val.to_string();
        assert!(!serialized.contains("SECRET_PART_XYZ"));
    }

    #[test]
    fn classify_bot_api_error_covers_all_transport_and_status_variants() {
        let cases = [
            (
                BotApiErrorKind::Network,
                LiveAdapterOutcome::AmbiguousPossibleExecution,
            ),
            (
                BotApiErrorKind::Tls,
                LiveAdapterOutcome::AmbiguousPossibleExecution,
            ),
            (
                BotApiErrorKind::InvalidJson,
                LiveAdapterOutcome::AmbiguousPossibleExecution,
            ),
            (
                BotApiErrorKind::HttpStatus(429),
                LiveAdapterOutcome::AmbiguousPossibleExecution,
            ),
            (
                BotApiErrorKind::HttpStatus(500),
                LiveAdapterOutcome::AmbiguousPossibleExecution,
            ),
            (
                BotApiErrorKind::HttpStatus(400),
                LiveAdapterOutcome::TemporaryNonApplication,
            ),
            (
                BotApiErrorKind::HttpStatus(403),
                LiveAdapterOutcome::TemporaryNonApplication,
            ),
            (
                BotApiErrorKind::TelegramRejected {
                    error_code: 400,
                    description: "Bad Request".to_owned(),
                },
                LiveAdapterOutcome::TemporaryNonApplication,
            ),
            (
                BotApiErrorKind::TelegramRejected {
                    error_code: 403,
                    description: "Forbidden".to_owned(),
                },
                LiveAdapterOutcome::TemporaryNonApplication,
            ),
            (
                BotApiErrorKind::TelegramRejected {
                    error_code: 429,
                    description: "Too Many Requests".to_owned(),
                },
                LiveAdapterOutcome::AmbiguousPossibleExecution,
            ),
            (
                BotApiErrorKind::TelegramRejected {
                    error_code: 502,
                    description: "Bad Gateway".to_owned(),
                },
                LiveAdapterOutcome::AmbiguousPossibleExecution,
            ),
            (
                BotApiErrorKind::InvalidConfig,
                LiveAdapterOutcome::TemporaryNonApplication,
            ),
            (
                BotApiErrorKind::InsecureRemoteUrl,
                LiveAdapterOutcome::TemporaryNonApplication,
            ),
        ];

        for (kind, expected) in cases {
            let out = classify_bot_api_error(&BotApiError {
                kind,
                message: "synthetic".to_owned(),
            });
            assert_eq!(out.outcome, expected);
            assert!(out.telegram_response.is_none());
            assert!(!out.detail_code.is_empty());
        }
    }
}
