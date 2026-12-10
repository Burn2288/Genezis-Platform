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
    for key in ["owner_memberships", "owner_grants", "active_projects", "outbox_rows", "send_requests", "session_rows", "identity_rows", "source_admissions", "source_receipts", "context_rows"] {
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
struct Reply { status: u16, body: Vec<u8>, cookies: Vec<String> }
fn core_http(base: &str, path: &str, origin: Option<&str>, headers: &[(&str, &str)], body: &[u8]) -> Reply {
    loopback_http("POST",base,path,origin,headers,body)
}
fn loopback_http(method: &str, base: &str, path: &str, origin: Option<&str>, headers: &[(&str, &str)], body: &[u8]) -> Reply {
    assert!(matches!(method,"POST"|"GET"), "unsupported finite HTTP method");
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
    // Public HTTPS Host may differ from the private Core transport port.
    let authority = origin.map(|v|url::Url::parse(v).expect("invalid configured public origin")).unwrap_or_else(||url.clone());
    let host_header = headers.iter().find(|(k,_)|k.eq_ignore_ascii_case("host")).map(|(_,v)|*v)
        .unwrap_or(&authority[url::Position::BeforeHost..url::Position::AfterPort]);
    assert!(!host_header.contains(['\r','\n']), "unsafe public Host");
    let mut request = format!("{method} {path} HTTP/1.1\r\nHost: {host_header}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n", body.len());
    if let Some(origin) = origin {
        assert!(!origin.contains(['\r','\n']), "unsafe origin");
        request.push_str("Origin: "); request.push_str(origin); request.push_str("\r\n");
    }
    for (name,value) in headers {
        assert!(name.bytes().all(|c|c.is_ascii_alphanumeric() || c==b'-') && !value.contains(['\r','\n']), "unsafe HTTP header");
        if name.eq_ignore_ascii_case("host") { continue; }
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
    let head = std::str::from_utf8(&raw[..split]).expect("invalid Core HTTP headers");
    let cookies = head.lines().filter_map(|line|line.split_once(':')).filter(|(k,_)|k.eq_ignore_ascii_case("set-cookie"))
        .map(|(_,v)|v.trim().split(';').next().expect("cookie pair missing").to_owned()).collect();
    Reply { status, body:raw[split+4..].to_vec(), cookies }
}

/// These are actual release HTTP assertions, independent of fixture setup APIs.
fn pilot_testing_routes_are_closed(base: &str, origin: &str) {
    for path in ["/v2/testing/synthetic-entry", "/v2/testing/seed-home", "/v2/testing/mutate-capability", "/v2/testing/attribution-event", "/v2/testing/entry-event"] {
        testing_route_closed(core_http(base,path,Some(origin),&[],b"{}").status);
    }
}
fn invalid_webhook_is_rejected(base: &str, origin: &str, path: &str) {
    let body = br#"{"update_id":73001,"message":{"message_id":1,"chat":{"id":10001,"type":"private"},"from":{"id":10001,"is_bot":false},"text":"/start"}}"#;
    let response = core_http(base,path,Some(origin),&[("X-Telegram-Bot-Api-Secret-Token","incorrect-disposable-webhook-secret")],body);
    assert_eq!(response.status,401,"wrong webhook secret must reach actual secret guard");
    assert!(response.body.windows(b"INVALID_WEBHOOK_SECRET".len()).any(|p|p==b"INVALID_WEBHOOK_SECRET"),"wrong webhook failure family");
}
fn webapp_input_is_rejected(base: &str, origin: &str, init_data: &str, family: &str) {
    let body = serde_json::to_vec(&serde_json::json!({"initData":init_data})).expect("WebApp serialization");
    let response = core_http(base,"/v2/auth/telegram/webapp",Some(origin),&[],&body);
    let (status,code) = if family=="webapp-reordered-replay" {(409,b"INIT_DATA_REPLAYED".as_slice())} else {(403,b"TELEGRAM_INIT_DATA_REJECTED".as_slice())};
    assert_eq!(response.status,status,"WebApp rejection reached wrong guard");
    assert!(response.body.windows(code.len()).any(|p|p==code),"WebApp rejection code mismatch");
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
    sqlx::query("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY").execute(&mut *db).await.expect("read-only observation begin failed");
    let payload: Option<String> = sqlx::query_scalar("SELECT payload::text FROM dev11_mfa.state WHERE id='isolated-functional'")
        .fetch_optional(&mut *db).await.expect("read-only MFA observation failed");
    let state: Value = payload.map(|s|serde_json::from_str(&s).expect("invalid persisted MFA payload")).unwrap_or(Value::Null);
    let count = |path: &str, predicate: fn(&Value)->bool| -> u64 {
        if state.is_null() { return 0; }
        state.pointer(path).and_then(Value::as_object).expect("persisted observation shape changed").values().filter(|v|predicate(v)).count() as u64
    };
    let (sessions, identities, admissions, receipts, contexts): (i64,i64,i64,i64,i64) = sqlx::query_as("SELECT (SELECT count(*) FROM dev10_identity.session), (SELECT count(*) FROM dev10_identity.internal_identity), (SELECT count(*) FROM identity_private.bootstrap_telegram_admission), (SELECT count(*) FROM identity_private.bootstrap_receipt), (SELECT count(*) FROM identity_private.bootstrap_telegram_context)")
        .fetch_one(&mut *db).await.expect("read-only identity observation failed");
    sqlx::query("COMMIT").execute(&mut *db).await.expect("read-only observation close failed");
    serde_json::json!({
        "session_rows":sessions,"identity_rows":identities,"source_admissions":admissions,"source_receipts":receipts,"context_rows":contexts,
        "owner_memberships":count("/authority/memberships",|v| v["role"]=="OWNER" && v["status"]=="ACTIVE"),
        "owner_grants":count("/authority/grants",|v|v["status"]=="ACTIVE"),
        "active_projects":count("/authority/projects",|v|v["status"]=="ACTIVE"),
        "outbox_rows":count("/effect_outbox/operations", |_|true), "send_requests":send_requests,
    })
}

/// Simulated external Telegram SDK input only. It must still be verified by the
/// actual release Core endpoint; this does not create identity/session state.
fn signed_webapp(token: &str, user: u64, auth_date: i64, query_id: &str) -> String {
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    let user_json = serde_json::json!({"id":user,"first_name":"Disposable"}).to_string();
    let fields = [("auth_date",auth_date.to_string()),("query_id",query_id.into()),("user",user_json)];
    let checked = fields.iter().map(|(k,v)|format!("{k}={v}")).collect::<Vec<_>>().join("\n");
    let mut secret = Hmac::<Sha256>::new_from_slice(b"WebAppData").expect("WebApp fixture MAC initialization");
    secret.update(token.as_bytes());
    let mut mac = Hmac::<Sha256>::new_from_slice(&secret.finalize().into_bytes()).expect("WebApp fixture data MAC initialization");
    mac.update(checked.as_bytes());
    let hash = mac.finalize().into_bytes().iter().map(|b|format!("{b:02x}")).collect::<String>();
    let mut url = url::form_urlencoded::Serializer::new(String::new());
    for (k,v) in fields { url.append_pair(k,&v); }
    url.append_pair("hash",&hash);
    url.finish()
}
fn tampered_hash(input: &str) -> String {
    let mut fields: Vec<(String,String)> = url::form_urlencoded::parse(input.as_bytes()).into_owned().collect();
    let hash = fields.iter_mut().find(|(k,_)|k=="hash").expect("signed WebApp hash missing");
    assert_eq!(hash.1.len(),64,"signed WebApp hash length");
    hash.1.replace_range(0..1,if hash.1.starts_with('0') {"1"} else {"0"});
    url::form_urlencoded::Serializer::new(String::new()).extend_pairs(fields).finish()
}
fn actual_send_count(mock: &str) -> u64 {
    let response = loopback_http("GET",mock,"/__fixture/counts",None,&[],b"");
    assert_eq!(response.status,200,"actual mock counter read failed");
    let counts: Value = serde_json::from_slice(&response.body).expect("invalid actual mock counters");
    // The real S4 server has no method entry until the first request.
    match counts.get("sendMessage") { None=>0, Some(v)=>v.as_u64().expect("actual send counter type") }
}
/// Ready to join S4's actual installed/admitted Core setup; no fabricated status.
async fn bounded_ingress_checks(fixture: &live_activation_fixture::TargetFixture, core: &str, origin: &str, mock: &str, webhook: &str) {
    let mut db = fixture.connect().await.expect("security read-only connection failed");
    let before = observe_authority(&mut db,actual_send_count(mock)).await;
    zero_sends(&before);
    invalid_webhook_is_rejected(core,origin,webhook);
    pilot_testing_routes_are_closed(core,origin);
    let token = fixture.inputs.get("PLATFORM_BOT_TOKEN").expect("platform input missing");
    let user = fixture.inputs.get("OWNER_TELEGRAM_USER_ID").expect("owner selector missing").parse().expect("owner selector type");
    let now = i64::try_from(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("SDK fixture clock").as_secs()).expect("SDK fixture clock range");
    let mut entropy = [0u8;16]; getrandom::getrandom(&mut entropy).expect("security query entropy failed");
    let nonce = entropy.iter().map(|b|format!("{b:02x}")).collect::<String>();
    let good = signed_webapp(token,user,now,&nonce);
    webapp_input_is_rejected(core,origin,&tampered_hash(&good),"webapp-tampered");
    webapp_input_is_rejected(core,origin,&signed_webapp("disposable-wrong-platform-key",user,now,&nonce),"webapp-wrong-key");
    webapp_input_is_rejected(core,origin,&signed_webapp(token,user,now-86400,&nonce),"webapp-stale");
    let after = observe_authority(&mut db,actual_send_count(mock)).await;
    no_authority_or_effect_delta(&before,&after);
    let body = serde_json::to_vec(&serde_json::json!({"initData":good})).expect("WebApp serialization");
    let admitted = core_http(core,"/v2/auth/telegram/webapp",Some(origin),&[],&body);
    assert_eq!(admitted.status,200,"positive WebApp control did not reach actual session operation");
    let admitted_counts = observe_authority(&mut db,actual_send_count(mock)).await;
    assert_eq!(admitted_counts["session_rows"].as_u64(), before["session_rows"].as_u64().map(|v|v+1),"actual WebApp control did not create exactly one Session");
    // No original cookie accompanies this reordered replay: reject rather than
    // issue another cookie/session. Existing authenticated replay is separate.
    webapp_input_is_rejected(core,origin,&reordered_query(&good),"webapp-reordered-replay");
    let replayed = observe_authority(&mut db,actual_send_count(mock)).await;
    no_authority_or_effect_delta(&admitted_counts,&replayed);
}

// A private browser context obtained ONLY from actual HTTP Set-Cookie/Begin.
// This object is not a trusted backend Session/authority constructor.
struct BootstrapContext { reference: String, nonce: String, csrf: String, cookie: String }
fn response_json(response: &Reply) -> Value {
    serde_json::from_slice(&response.body).expect("Core JSON response invalid")
}
fn field(value: &Value, name: &str) -> String {
    value.get(name).and_then(Value::as_str).filter(|s|!s.is_empty()).expect("Core required response field missing").to_owned()
}
fn fresh_request() -> String {
    let mut bytes=[0u8;16];getrandom::getrandom(&mut bytes).expect("request entropy failed");
    format!("security-{}",bytes.iter().map(|b|format!("{b:02x}")).collect::<String>())
}
fn begin_context(core: &str, origin: &str, audience: &str) -> BootstrapContext {
    let body=serde_json::to_vec(&serde_json::json!({"request_id":fresh_request(),"bootstrap_audience":audience})).expect("begin serialization");
    let response=core_http(core,"/v2/identity/bootstrap/telegram/begin",Some(origin),&[],&body);
    assert_eq!(response.status,200,"actual bootstrap begin positive control failed");
    let json=response_json(&response);
    let cookie=response.cookies.iter().find(|v|v.starts_with("__Host-genezis_bootstrap_context=")).expect("actual private context cookie missing").clone();
    BootstrapContext { reference:field(&json,"pre_session_context_ref"),nonce:field(&json,"nonce"),csrf:field(&json,"csrf_token"),cookie }
}
async fn bounded_context_checks(fixture: &live_activation_fixture::TargetFixture, core: &str, origin: &str, audience: &str, mock: &str) {
    let context=begin_context(core,origin,audience);
    let mut db=fixture.connect().await.expect("security read-only connection failed");
    let before=observe_authority(&mut db,actual_send_count(mock)).await;
    let body=serde_json::to_vec(&serde_json::json!({"request_id":fresh_request(),"pre_session_context_ref":context.reference})).expect("status serialization");
    let good=[("Cookie",context.cookie.as_str()),("x-csrf-token",context.csrf.as_str())];
    assert_eq!(core_http(core,"/v2/identity/bootstrap/telegram/status",Some(origin),&good,&body).status,200,"actual context status positive control failed");
    let authority=url::Url::parse(origin).expect("configured Origin invalid");
    let host=&authority[url::Position::BeforeHost..url::Position::AfterPort];
    let bad_origin=[("Host",host),("Cookie",context.cookie.as_str()),("x-csrf-token",context.csrf.as_str())];
    rejected(core_http(core,"/v2/identity/bootstrap/telegram/status",Some("https://invalid-origin.example"),&bad_origin,&body).status,"wrong-Origin");
    for (cookie,csrf,family) in [
        (context.cookie.as_str(),"wrong-disposable-context-csrf","wrong-CSRF"),
        ("__Host-genezis_bootstrap_context=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",context.csrf.as_str(),"wrong-context-cookie"),
        ("",context.csrf.as_str(),"missing-context-cookie"),
    ] {
        let response=core_http(core,"/v2/identity/bootstrap/telegram/status",Some(origin),&[("Cookie",cookie),("x-csrf-token",csrf)],&body);
        rejected(response.status,family);
        no_canaries(&response.body,&[context.cookie.as_bytes().to_vec(),context.csrf.as_bytes().to_vec()]);
    }
    let foreign=serde_json::to_vec(&serde_json::json!({"request_id":fresh_request(),"pre_session_context_ref":fresh_request()})).expect("foreign context serialization");
    rejected(core_http(core,"/v2/identity/bootstrap/telegram/status",Some(origin),&good,&foreign).status,"foreign-context");
    let after=observe_authority(&mut db,actual_send_count(mock)).await;
    no_authority_or_effect_delta(&before,&after);
}
/// Uses the ACTUAL published S4 signer as explicitly simulated provider input;
/// real backend HTTP subsequently verifies RS256/JWKS/nonce/current context.
fn provider_token(fixture: &live_activation_fixture::TargetFixture, config: &std::path::Path, nonce: &str, options: Value) -> String {
    use std::{io::Write,process::{Command,Stdio}};
    let script=fixture.inputs.path("REPO_ROOT").expect("repo input missing").join("docs/development/LIVE-ACTIVATION-01/live_activation_fixture.mjs");
    let code="import fs from 'node:fs';import{pathToFileURL}from'node:url';let raw='';for await(const c of process.stdin)raw+=c;const x=JSON.parse(raw);const m=await import(pathToFileURL(x.script));process.stdout.write(m.signProviderAssertion(m.readPrivateJson(x.config),x.nonce,x.options));";
    let mut child=Command::new(fixture.inputs.get("NODE_BIN").expect("Node input missing")).args(["--input-type=module","-e",code]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().expect("provider fixture process failed");
    let input=serde_json::to_vec(&serde_json::json!({"script":script,"config":config,"nonce":nonce,"options":options})).expect("provider private input serialization");
    child.stdin.take().expect("provider private stdin missing").write_all(&input).expect("provider private input write failed");
    let result=child.wait_with_output().expect("provider fixture wait failed");
    assert!(result.status.success(),"actual provider fixture signer failed");
    assert!(result.stdout.len()<=16384,"provider assertion bound exceeded");
    String::from_utf8(result.stdout).expect("provider assertion encoding")
}
async fn bounded_oidc_checks(fixture: &live_activation_fixture::TargetFixture, core: &str, origin: &str, audience: &str, mock: &str, private_mock_config: &std::path::Path) {
    use base64::Engine;
    let mut bytes=[0u8;32];getrandom::getrandom(&mut bytes).expect("foreign nonce entropy failed");
    let foreign_nonce=base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
    for (options,family) in [
        (serde_json::json!({"bad_signature":true}),"OIDC-signature"),
        (serde_json::json!({"nonce":foreign_nonce}),"OIDC-nonce"),
        (serde_json::json!({"audience":"wrong-disposable-client"}),"OIDC-client"),
    ] {
        let context=begin_context(core,origin,audience);
        let token=provider_token(fixture,private_mock_config,&context.nonce,options);
        let mut db=fixture.connect().await.expect("security read-only connection failed");
        let before=observe_authority(&mut db,actual_send_count(mock)).await;
        let body=serde_json::to_vec(&serde_json::json!({"request_id":fresh_request(),"pre_session_context_ref":context.reference,"id_token":token})).expect("verify serialization");
        let response=core_http(core,"/v2/identity/bootstrap/telegram/verify",Some(origin),&[("Cookie",context.cookie.as_str()),("x-csrf-token",context.csrf.as_str())],&body);
        rejected(response.status,family);
        assert!(response.body.windows(b"BOOTSTRAP_PROVIDER_DENIED".len()).any(|p|p==b"BOOTSTRAP_PROVIDER_DENIED"),"OIDC case did not reach actual provider denial");
        no_canaries(&response.body,&[token.as_bytes().to_vec(),context.csrf.as_bytes().to_vec(),context.cookie.as_bytes().to_vec()]);
        let after=observe_authority(&mut db,actual_send_count(mock)).await;
        no_authority_or_effect_delta(&before,&after);
    }
}

/// Actual persisted operation/last attempt, read-only. This is not a fabricated
/// adapter observation or a mock's claim that Core recorded an outcome.
async fn observe_effect(db: &mut sqlx::PgConnection, operation_id: &str, send_requests: u64) -> Value {
    let payload: String=sqlx::query_scalar("SELECT payload::text FROM dev11_mfa.state WHERE id='isolated-functional'")
        .fetch_one(db).await.expect("read-only effect observation failed");
    let state: Value=serde_json::from_str(&payload).expect("persisted effect aggregate invalid");
    let outbox=state.get("effect_outbox").expect("outbox aggregate missing");
    let operation=outbox.get("operations").and_then(|v|v.get(operation_id)).expect("actual operation missing");
    let status=operation.get("status").and_then(Value::as_str).expect("actual operation status missing");
    let effect=outbox.get("effects").and_then(|v|operation.get("effect_id").and_then(Value::as_str).and_then(|id|v.get(id))).expect("actual effect missing");
    let attempt_id=effect.get("attempt_ids").and_then(Value::as_array).and_then(|v|v.last()).and_then(Value::as_str).expect("actual adapter attempt missing");
    let attempt=outbox.get("attempts").and_then(|v|v.get(attempt_id)).expect("actual adapter attempt row missing");
    assert!(attempt.get("operation_id").and_then(Value::as_str)==Some(operation_id),"effect attempt refers to foreign operation");
    serde_json::json!({"outcome":status,"confirmed":status=="CONFIRMED","attempt_status":attempt.get("status").and_then(Value::as_str).expect("attempt status missing"),"send_requests":send_requests})
}
