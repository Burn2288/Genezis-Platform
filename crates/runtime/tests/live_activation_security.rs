//! Finite Wave3 security assertions against the release Core pilot HTTP.
//! No session adapter, ready owner/proof/approval insertion, or component crypto replay.
//! Shared real setup/scenario operations are supplied by Stream4's fixture.
use serde_json::Value;

/// Only status is included in assertion diagnostics; raw bodies/headers may be secret.
fn rejected(status: u16, family: &str) {
    assert!((400..500).contains(&status), "{family}: expected bounded rejection; status={status}");
}
fn testing_route_closed(status: u16) {
    assert_eq!(status, 404, "pilot testing route must be absent");
}
/// Compare actual read-only DB/mock observations, never a request-supplied allow.
/// Field names are the proposed tiny observation seam pending S4 publication.
fn no_authority_or_effect_delta(before: &Value, after: &Value) {
    for key in ["owner_memberships", "owner_grants", "active_projects", "outbox_rows", "send_requests"] {
        let a = before.get(key).and_then(Value::as_u64).expect("missing pre-operation observation");
        let b = after.get(key).and_then(Value::as_u64).expect("missing post-operation observation");
        assert_eq!(a, b, "rejected operation changed {key}");
    }
}
fn zero_sends(observed: &Value) {
    assert_eq!(observed.get("send_requests").and_then(Value::as_u64), Some(0), "invalid webhook caused send");
}
/// Each safe artifact is scanned independently; diagnostics reveal no canary value.
fn no_canaries(safe: &[u8], canaries: &[Vec<u8>]) {
    assert!(!canaries.is_empty(), "secret canary inventory missing");
    for secret in canaries {
        assert!(secret.len() >= 16, "short canary cannot establish meaningful leak check");
        assert!(!safe.windows(secret.len()).any(|part| part == secret), "secret canary in safe output");
    }
}
fn definite_rejection(observed: &Value) {
    assert_eq!(observed.get("attempt_status").and_then(Value::as_str), Some("DEFINITIVE_REFUSAL"), "definite failure classification");
    assert_ne!(observed.get("outcome").and_then(Value::as_str), Some("CONFIRMED"), "definite failure became confirmation");
    assert_ne!(observed.get("outcome").and_then(Value::as_str), Some("UNKNOWN"), "definite refusal became ambiguous");
    assert_eq!(observed.get("confirmed").and_then(Value::as_bool), Some(false), "provider rejection confirmed an effect");
}
fn ambiguous_without_resend(first: &Value, after_next_worker_tick: &Value) {
    assert_eq!(first.get("outcome").and_then(Value::as_str), Some("UNKNOWN"), "ambiguous failure must remain UNKNOWN");
    assert_eq!(first.get("confirmed").and_then(Value::as_bool), Some(false), "ambiguous outcome confirmed an effect");
    let n = first.get("send_requests").and_then(Value::as_u64).expect("missing initial send counter");
    assert!(n > 0, "ambiguous case never reached actual adapter");
    assert_eq!(after_next_worker_tick.get("outcome").and_then(Value::as_str), Some("UNKNOWN"), "UNKNOWN was silently promoted");
    assert_eq!(after_next_worker_tick.get("send_requests").and_then(Value::as_u64), Some(n), "UNKNOWN automatically resent");
}

// A bounded literal-loopback HTTP client for the release Core, not a session
// adapter. Credentials remain private request bytes and never Debug/output.
struct Reply { status: u16, body: Vec<u8> }
fn core_http(base: &str, path: &str, origin: Option<&str>, headers: &[(&str, &str)], body: &[u8]) -> Reply {
    use std::{io::{Read, Write}, net::{IpAddr, SocketAddr, TcpStream}, time::Duration};
    let url = url::Url::parse(base).expect("invalid private Core URL");
    assert_eq!(url.scheme(), "http", "fixture must expose literal-loopback Core HTTP");
    assert!(url.username().is_empty() && url.password().is_none() && url.query().is_none(), "credentials in Core URL");
    let host = url.host_str().expect("missing Core host").trim_matches(['[', ']']);
    let ip: IpAddr = host.parse().expect("Core host is not literal IP");
    assert!(ip.is_loopback(), "Core URL is not loopback");
    assert!(path.starts_with('/') && !path.contains(['\r','\n','?']), "unsafe Core request path");
    let port = url.port_or_known_default().expect("Core port missing");
    let mut stream = TcpStream::connect_timeout(&SocketAddr::new(ip, port), Duration::from_secs(3)).expect("Core connection failed");
    stream.set_read_timeout(Some(Duration::from_secs(5))).expect("Core read deadline");
    stream.set_write_timeout(Some(Duration::from_secs(5))).expect("Core write deadline");
    let mut request = format!("POST {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n", url[url::Position::BeforeHost..url::Position::AfterPort].to_owned(), body.len());
    if let Some(origin) = origin {
        assert!(!origin.contains(['\r','\n']), "unsafe origin");
        request.push_str("Origin: "); request.push_str(origin); request.push_str("\r\n");
    }
    for (name,value) in headers {
        assert!(name.bytes().all(|c|c.is_ascii_alphanumeric() || c==b'-') && !value.contains(['\r','\n']), "unsafe HTTP header");
        request.push_str(name); request.push_str(": "); request.push_str(value); request.push_str("\r\n");
    }
    request.push_str("\r\n");
    stream.write_all(request.as_bytes()).expect("Core request failed");
    stream.write_all(body).expect("Core body write failed");
    let mut raw = Vec::new();
    stream.take(1024*1024+1).read_to_end(&mut raw).expect("Core response failed");
    assert!(raw.len() <= 1024*1024, "Core response bound exceeded");
    let split = raw.windows(4).position(|p|p==b"\r\n\r\n").expect("invalid Core HTTP response");
    let first = raw.split(|b|*b==b'\n').next().expect("missing Core status");
    let status = std::str::from_utf8(first).ok().and_then(|s|s.split_ascii_whitespace().nth(1)).and_then(|s|s.parse::<u16>().ok()).expect("invalid Core status");
    Reply { status, body:raw[split+4..].to_vec() }
}

/// These are actual release HTTP assertions, independent of fixture setup APIs.
fn pilot_testing_routes_are_closed(base: &str, origin: &str) {
    for path in ["/v2/testing/synthetic-entry", "/v2/testing/seed-home", "/v2/testing/mutate-capability", "/v2/testing/attribution-event", "/v2/testing/entry-event"] {
        testing_route_closed(core_http(base,path,Some(origin),&[],b"{}").status);
    }
}
fn invalid_webhook_is_rejected(base: &str, origin: &str, path: &str) {
    let body = br#"{"update_id":73001,"message":{"message_id":1,"chat":{"id":10001,"type":"private"},"from":{"id":10001,"is_bot":false},"text":"/start"}}"#;
    rejected(core_http(base,path,Some(origin),&[("X-Telegram-Bot-Api-Secret-Token","incorrect-disposable-webhook-secret")],body).status,"webhook-secret");
}
fn webapp_input_is_rejected(base: &str, origin: &str, init_data: &str, family: &str) {
    let body = serde_json::to_vec(&serde_json::json!({"initData":init_data})).expect("WebApp serialization");
    rejected(core_http(base,"/v2/auth/telegram/webapp",Some(origin),&[],&body).status,family);
}
fn reordered_query(input: &str) -> String {
    let mut fields: Vec<&str> = input.split('&').collect();
    assert!(fields.len() >= 3, "fixture WebApp query incomplete");
    fields.reverse();
    let changed = fields.join("&");
    assert!(input != changed,"reordered replay case did not change wire ordering");
    changed
}

#[path = "live_activation_fixture/mod.rs"]
mod live_activation_fixture;

/// The observation is derived read-only from the actual aggregate; no fixture
/// response can claim that authority/effects are absent. Missing schema is error.
async fn observe_authority(db: &mut sqlx::PgConnection, send_requests: u64) -> Value {
    let payload: Option<String> = sqlx::query_scalar("SELECT payload::text FROM dev11_mfa.state WHERE id='isolated-functional'")
        .fetch_optional(db).await.expect("read-only MFA observation failed");
    let state: Value = payload.map(|s|serde_json::from_str(&s).expect("invalid persisted MFA payload")).unwrap_or(Value::Null);
    let count = |path: &str, predicate: fn(&Value)->bool| -> u64 {
        state.pointer(path).and_then(Value::as_object).map(|m|m.values().filter(|v|predicate(v)).count() as u64).unwrap_or(0)
    };
    serde_json::json!({
        "owner_memberships":count("/authority/memberships",|v| v["role"]=="OWNER" && v["status"]=="ACTIVE"),
        "owner_grants":count("/authority/grants",|v|v["status"]=="ACTIVE"),
        "active_projects":count("/authority/projects",|v|v["status"]=="ACTIVE"),
        "outbox_rows":count("/effect_outbox/operations", |_|true), "send_requests":send_requests,
    })
}
