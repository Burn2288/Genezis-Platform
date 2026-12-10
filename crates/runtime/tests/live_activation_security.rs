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
    assert!(before.get("state_digest").and_then(Value::as_str)==after.get("state_digest").and_then(Value::as_str)
        && before.get("state_digest").and_then(Value::as_str).is_some(),"rejected operation changed native aggregate");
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
    use sha2::Digest;
    let state_digest = sha2::Sha256::digest(payload.as_deref().unwrap_or("null").as_bytes()).iter().map(|b|format!("{b:02x}")).collect::<String>();
    let state: Value = payload.map(|s|serde_json::from_str(&s).expect("invalid persisted MFA payload")).unwrap_or(Value::Null);
    let count = |path: &str, predicate: fn(&Value)->bool| -> u64 {
        if state.is_null() { return 0; }
        state.pointer(path).and_then(Value::as_object).expect("persisted observation shape changed").values().filter(|v|predicate(v)).count() as u64
    };
    let (sessions, identities, admissions, receipts, contexts): (i64,i64,i64,i64,i64) = sqlx::query_as("SELECT (SELECT count(*) FROM dev10_identity.session), (SELECT count(*) FROM dev10_identity.internal_identity), (SELECT count(*) FROM identity_private.bootstrap_telegram_admission), (SELECT count(*) FROM identity_private.bootstrap_receipt), (SELECT count(*) FROM identity_private.bootstrap_telegram_context)")
        .fetch_one(&mut *db).await.expect("read-only identity observation failed");
    sqlx::query("COMMIT").execute(&mut *db).await.expect("read-only observation close failed");
    serde_json::json!({
        "state_digest":state_digest,"session_rows":sessions,"identity_rows":identities,"source_admissions":admissions,"source_receipts":receipts,"context_rows":contexts,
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
    ["sendMessage","approveChatJoinRequest","declineChatJoinRequest","restrictChatMember","deleteMessage"].iter()
        .map(|k|match counts.get(*k) {None=>0,Some(v)=>v.as_u64().expect("actual send counter type")}).sum()
}
/// Ready to join S4's actual installed/admitted Core setup; no fabricated status.
async fn bounded_ingress_checks(fixture: &live_activation_fixture::TargetFixture, core: &str, origin: &str, mock: &str, webhook: &str) {
    live_activation_fixture::diagnostic_phase("sec_webhook");
    let mut db = fixture.connect().await.expect("security read-only connection failed");
    let before = observe_authority(&mut db,actual_send_count(mock)).await;
    zero_sends(&before);
    invalid_webhook_is_rejected(core,origin,webhook);
    pilot_testing_routes_are_closed(core,origin);
    live_activation_fixture::diagnostic_phase("sec_webapp_replay");
    let token = fixture.inputs.get("PLATFORM_BOT_TOKEN").expect("platform input missing");
    let owner: u64 = fixture.inputs.get("OWNER_TELEGRAM_USER_ID").expect("owner selector missing").parse().expect("owner selector type");
    let user = owner.checked_add(1000).filter(|v|*v<=9_007_199_254_740_991).expect("foreign platform control ID range");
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

#[path="live_activation_fixture/reviewer.rs"]
mod reviewer;
use live_activation_fixture::{PreparedPilot,FixtureError};

// Private HTTP cookie context, populated only from actual Set-Cookie.
#[derive(Default)]
struct Browser { cookies:std::collections::BTreeMap<String,String>, csrf:String }
impl Browser {
    fn reviewer(r:&reviewer::PreinstalledReviewer)->Self {
        let mut b=Self::default();for pair in r.cookie().split("; ") {let (k,v)=pair.split_once('=').expect("actual reviewer cookie pair");b.cookies.insert(k.into(),v.into());}b.csrf=r.csrf().into();b
    }
    fn call(&mut self,p:&PreparedPilot,path:&str,body:Value)->Value {
        let cookie=self.cookies.iter().map(|(k,v)|format!("{k}={v}")).collect::<Vec<_>>().join("; ");
        let response=p.fixture.request(&serde_json::json!({"url":format!("{}{path}",p.origin),"method":"POST","ca_file":p.ca_path,
            "headers":{"content-type":"application/json","Origin":p.origin,"Cookie":cookie,"x-csrf-token":self.csrf,"X-Contract-Manifest":"2","X-Contract-Version":"1"},"body":body})).expect("actual private browser HTTP failed");
        if let Some(set)=response.pointer("/headers/set-cookie").and_then(Value::as_array) {for raw in set {let pair=raw.as_str().expect("actual cookie encoding").split(';').next().expect("actual cookie pair");let(k,v)=pair.split_once('=').expect("actual cookie delimiter");self.cookies.insert(k.into(),v.into());}}
        if let Some(csrf)=self.cookies.get("genezis_csrf") {self.csrf=csrf.clone();}
        else if let Some(csrf)=response.pointer("/body/csrf_token").and_then(Value::as_str) {self.csrf=csrf.into();}
        response
    }
    fn contract(&mut self,p:&PreparedPilot,command:&str,body:Value)->Value {self.call(p,&format!("/v2/contracts/{command}"),body)}
    fn session_cookie(&self)->&str {self.cookies.get("genezis_session").expect("actual owner access cookie missing")}
}
fn ok(response:&Value)->Value {
    assert!(response.get("status").and_then(Value::as_u64)==Some(200),"actual positive HTTP control failed");
    response.get("body").expect("actual response body missing").clone()
}
fn result(response:&Value)->Value {ok(response).get("result").expect("actual result missing").clone()}
fn number(value:&Value,name:&str)->u64 {value.get(name).and_then(Value::as_u64).filter(|v|*v>0).expect("actual positive version missing")}
fn mutation(project:&str,version:u64,input:Value)->Value {serde_json::json!({"request_id":fresh_request(),"idempotency_key":fresh_request(),"expected_version":version,"scope":{"kind":"TENANT","tenant_id":project},"input":input})}
async fn snapshot(p:&PreparedPilot)->Value {let mut db=p.fixture.connect().await.expect("read-only negative snapshot connection");observe_authority(&mut db,actual_send_count(&p.mock_ready.bot_api_url)).await}
async fn denied_unchanged(p:&PreparedPilot,browser:&mut Browser,path:&str,body:Value,family:&str) {
    let before=snapshot(p).await;let response=browser.call(p,path,body);let status=response["status"].as_u64().expect("actual rejection status") as u16;rejected(status,family);
    let after=snapshot(p).await;no_authority_or_effect_delta(&before,&after);
}
struct OwnerFlow {browser:Browser,context:String,subject:String,project:String,community:String,enrollment:String,factor:String,version:u64}
async fn establish_restricted_owner(p:&PreparedPilot)->(Browser,String) {
    let mut b=Browser::default();
    let begun=ok(&b.call(p,"/v2/identity/bootstrap/telegram/begin",serde_json::json!({"request_id":fresh_request(),"bootstrap_audience":p.bootstrap_audience})));
    let context=field(&begun,"pre_session_context_ref");let nonce=field(&begun,"nonce");
    let token=ok(&p.fixture.request(&serde_json::json!({"url":format!("{}/__fixture/oidc",p.mock_ready.oidc_url),"method":"POST","ca_file":p.ca_path,"headers":{"content-type":"application/json"},"body":{"nonce":nonce}})).expect("actual external provider callback"));
    let candidate=ok(&b.call(p,"/v2/identity/bootstrap/telegram/verify",serde_json::json!({"request_id":fresh_request(),"pre_session_context_ref":context,"id_token":field(&token,"id_token")})));
    let candidate_id=field(&candidate,"candidate_receipt_id");
    let mut db=p.fixture.connect().await.expect("read-only actual admission version connection");
    let admission_version:i64=sqlx::query_scalar("SELECT a.version FROM identity_private.bootstrap_telegram_admission a JOIN identity_private.bootstrap_telegram_context c ON c.admission_id=a.id WHERE c.id=$1 AND c.candidate_receipt_id=$2 AND a.context_id=c.id AND c.state='VERIFIED'")
        .bind(&context).bind(&candidate_id).fetch_one(&mut db).await.expect("actual current admission version missing");
    assert!(admission_version>0,"actual admission version invalid");
    let nominated=ok(&b.call(p,"/v2/identity/bootstrap/telegram/nomination",serde_json::json!({"candidate_receipt_id":candidate_id,"expected_admission_version":admission_version})));
    let nomination=field(&nominated,"nomination_receipt_id");
    let bound=ok(&b.call(p,"/v2/identity/bootstrap/telegram/bind",serde_json::json!({"request_id":fresh_request(),"pre_session_context_ref":context,"candidate_receipt_id":candidate_id,"nomination_receipt_id":nomination})));
    let consumed=result(&b.contract(p,"CR-02.bootstrap.session.establish.v1",serde_json::json!({"request_id":fresh_request(),"idempotency_key":fresh_request(),"expected_version":1,"scope":{"kind":"GLOBAL_OWNER"},"input":{"provider_assertion_receipt_id":field(&bound,"provider_assertion_receipt_id"),"bootstrap_audience":p.bootstrap_audience,"nomination_receipt_id":nomination}})));
    assert!(consumed["purpose"]=="BOOTSTRAP_RESTRICTED","genuine source did not establish restricted Session");
    assert!(!field(&consumed,"subject_id").starts_with("subj-tg-"),"owner was replaced with platform identity");
    (b,context)
}
fn first_request(context:&str,command:Value)->Value {serde_json::json!({"request_id":fresh_request(),"pre_session_context_ref":context,"command":command})}
async fn native_owner_and_review_checks(p:&PreparedPilot,r:&reviewer::PreinstalledReviewer)->OwnerFlow {
    let (mut owner,context)=establish_restricted_owner(p).await;let mut review=Browser::reviewer(r);
    let path="/v2/identity/bootstrap/first-owner";
    let created=result(&owner.call(p,path,first_request(&context,serde_json::json!({"op":"create","name":"Security actual native project"}))));
    let project=field(&created,"project_id");let community=field(&created,"community_id");
    denied_unchanged(p,&mut owner,path,first_request(&context,serde_json::json!({"op":"review_first","credential":r.credential()})),"self-review/wrong-executing-owner").await;
    denied_unchanged(p,&mut review,path,first_request(&context,serde_json::json!({"op":"review_first","credential":"incorrect-disposable-reviewer-credential"})),"reviewer-wrong-credential").await;
    let admitted=result(&review.call(p,path,first_request(&context,serde_json::json!({"op":"review_first","credential":r.credential()}))));
    let begun=result(&owner.call(p,path,first_request(&context,serde_json::json!({"op":"begin_first","admission_id":field(&admitted,"admission_id")}))));
    let enrollment=field(&begun,"enrollment_id");
    denied_unchanged(p,&mut owner,path,first_request(&context,serde_json::json!({"op":"complete_factor","enrollment_id":enrollment,"challenge_response":"incorrect-native-challenge-response","credential":p.owner_credential})),"owner-wrong-challenge").await;
    let completed=result(&owner.call(p,path,first_request(&context,serde_json::json!({"op":"complete_factor","enrollment_id":enrollment,"challenge_response":field(&begun,"challenge"),"credential":p.owner_credential}))));
    let factor=field(&completed,"factor_id");
    let confirmed=result(&owner.call(p,path,first_request(&context,serde_json::json!({"op":"confirm","project_id":project,"enrollment_id":enrollment}))));
    let challenge=field(&confirmed,"challenge_id");
    denied_unchanged(p,&mut owner,path,first_request(&context,serde_json::json!({"op":"prove","project_id":project,"enrollment_id":enrollment,"challenge_id":challenge,"factor_id":factor,"credential":"incorrect-native-owner-credential"})),"owner-wrong-factor-credential").await;
    let proof=result(&owner.call(p,path,first_request(&context,serde_json::json!({"op":"prove","project_id":project,"enrollment_id":enrollment,"challenge_id":challenge,"factor_id":factor,"credential":p.owner_credential}))));
    let proof_id=field(&proof,"proof_id");let approval=field(&proof,"approval_id");
    let activate=serde_json::json!({"op":"activate","project_id":project,"enrollment_id":enrollment,"proof_id":proof_id,"approval_id":approval});
    denied_unchanged(p,&mut owner,path,first_request(&context,activate.clone()),"incomplete-independent-approval").await;
    denied_unchanged(p,&mut owner,path,first_request(&context,serde_json::json!({"op":"approve","project_id":project,"enrollment_id":enrollment,"approval_id":approval,"credential":r.credential()})),"wrong-executing-reviewer").await;
    denied_unchanged(p,&mut review,path,first_request(&context,serde_json::json!({"op":"approve","project_id":project,"enrollment_id":enrollment,"approval_id":approval,"credential":"incorrect-reviewer-approval-credential"})),"approval-wrong-credential").await;
    let approved=result(&review.call(p,path,first_request(&context,serde_json::json!({"op":"approve","project_id":project,"enrollment_id":enrollment,"approval_id":approval,"credential":r.credential()}))));
    assert!(approved["state"]=="APPROVED","actual reviewer approval missing");
    let activated=result(&owner.call(p,path,first_request(&context,activate)));
    assert!(activated["scope_kind"]=="TENANT"&&activated["tenant_id"]==project&&activated["tenant_authority"]==true,"native Tenant commit missing");
    let session=result(&owner.contract(p,"CR-02.session.read.v1",serde_json::json!({"request_id":fresh_request(),"scope":{"kind":"TENANT","tenant_id":project},"input":{}})));
    assert!(session["scope_kind"]=="TENANT"&&session["purpose"]=="STANDARD"&&session["tenant_id"]==project,"actual Tenant cookie read failed");
    OwnerFlow {browser:owner,context,subject:field(&session,"subject_id"),project,community,enrollment,factor,version:number(&activated,"version")}
}
fn approved_mutation(p:&PreparedPilot,flow:&mut OwnerFlow,r:&reviewer::PreinstalledReviewer,command:&str,request:Value)->Value {
    let mut review=Browser::reviewer(r);
    let project=flow.project.clone();
    let envelope=|input|mutation(&project,1,input);
    let confirmed=result(&flow.browser.contract(p,"CR-14.assurance.establish.v1",envelope(serde_json::json!({"op":"confirm","command_id":command,"request":request}))));
    let proof=result(&flow.browser.contract(p,"CR-14.assurance.establish.v1",envelope(serde_json::json!({"op":"prove","command_id":command,"request":request,"challenge_id":field(&confirmed,"challenge_id"),"factor_id":flow.factor,"credential":p.owner_credential}))));
    let approval=field(&proof,"approval_id");
    let approved=result(&review.contract(p,"CR-14.assurance.approve.v1",envelope(serde_json::json!({"op":"approve","approval_id":approval,"credential":r.credential()}))));
    assert!(approved["state"]=="APPROVED","native standard approval positive control failed");
    let mut request=request;request["security_references"]=serde_json::json!({"proof_id":field(&proof,"proof_id"),"approval_ids":[approval]});request
}
fn actual_mutation(p:&PreparedPilot,flow:&mut OwnerFlow,r:&reviewer::PreinstalledReviewer,command:&str,request:Value)->Value {
    let request=approved_mutation(p,flow,r,command,request);result(&flow.browser.contract(p,command,request))
}
struct RestorePrivate {path:std::path::PathBuf,bytes:Vec<u8>}
impl Drop for RestorePrivate {fn drop(&mut self) {let _=std::fs::write(&self.path,&self.bytes);self.bytes.fill(0);}}
async fn current_trust_check(p:&PreparedPilot) {
    let context=begin_context(&p.core_http_url,&p.origin,&p.bootstrap_audience);
    let config:Value=serde_json::from_slice(&std::fs::read(p.fixture.work.join("pilot.json")).expect("actual config read")).expect("actual config JSON");
    let path=std::path::PathBuf::from(field(&config,"secrets_root")).join("bootstrap_trusted_issuers/1");
    assert!(path.starts_with(&p.fixture.work),"current-trust test escaped disposable fixture");
    let bytes=std::fs::read(&path).expect("current trust input read");let restore=RestorePrivate {path:path.clone(),bytes:bytes.clone()};
    let mut trust:Value=serde_json::from_slice(&bytes).expect("current trust JSON");
    let issuer=trust["issuers"].as_array_mut().and_then(|v|v.first_mut()).expect("actual verifier issuer missing");issuer["revoked"]=Value::Bool(true);
    let before=snapshot(p).await;std::fs::write(&path,serde_json::to_vec(&trust).expect("revoked trust serialization")).expect("disposable current trust update");
    let body=serde_json::to_vec(&serde_json::json!({"request_id":fresh_request(),"pre_session_context_ref":context.reference})).expect("status serialization");
    let response=core_http(&p.core_http_url,"/v2/identity/bootstrap/telegram/status",Some(&p.origin),&[("Cookie",context.cookie.as_str()),("x-csrf-token",context.csrf.as_str())],&body);
    assert_eq!(response.status,503,"changed current registry must fail policy readiness");
    assert!(response.body.windows(b"BOOTSTRAP_POLICY_UNAVAILABLE".len()).any(|v|v==b"BOOTSTRAP_POLICY_UNAVAILABLE"),"changed trust reached wrong denial");
    no_authority_or_effect_delta(&before,&snapshot(p).await);
    drop(restore);
    assert_eq!(core_http(&p.core_http_url,"/v2/identity/bootstrap/telegram/status",Some(&p.origin),&[("Cookie",context.cookie.as_str()),("x-csrf-token",context.csrf.as_str())],&body).status,200,"restored actual current trust failed positive control");
}

struct ByobFlow {resource:String,resource_version:u64,binding:String,binding_version:u64,receipt:String,bot:String}
fn mock_mode(p:&PreparedPilot,bot:&str,mode:&str,rights:Option<bool>) {
    ok(&p.fixture.request(&serde_json::json!({"url":format!("{}/__fixture/mode",p.mock_ready.bot_api_url),"method":"POST","headers":{"content-type":"application/json"},"body":{"bot_id":bot,"mode":mode}})).expect("actual mock outcome control failed"));
    if let Some(rights)=rights {ok(&p.fixture.request(&serde_json::json!({"url":format!("{}/__fixture/rights",p.mock_ready.bot_api_url),"method":"POST","headers":{"content-type":"application/json"},"body":{"bot_id":bot,"rights":rights}})).expect("actual mock rights control failed"));}
}
async fn native_byob_checks(p:&PreparedPilot,flow:&mut OwnerFlow,r:&reviewer::PreinstalledReviewer)->ByobFlow {
    let registered=actual_mutation(p,flow,r,"CR-01.resource.register.v1",mutation(&flow.project,flow.version,serde_json::json!({"community_id":flow.community,"name":"Actual security resource","resource_type":"GROUP"})));
    let resource=field(&registered,"resource_id");let mut resource_version=number(&registered,"version");
    let foreign=mutation(&fresh_request(),resource_version,serde_json::json!({"resource_id":resource,"token":p.byob_token,"purpose":"STAGE"}));
    let envelope=mutation(&flow.project,1,serde_json::json!({"op":"confirm","command_id":"CR-01.custody.intake.v1","request":foreign}));
    denied_unchanged(p,&mut flow.browser,"/v2/contracts/CR-14.assurance.establish.v1",envelope,"foreign-BYOB-tenant").await;
    let custody=actual_mutation(p,flow,r,"CR-01.custody.intake.v1",mutation(&flow.project,resource_version,serde_json::json!({"resource_id":resource,"token":p.byob_token,"purpose":"STAGE"})));
    let receipt=field(&custody,"custody_receipt_id");let bot=field(&custody,"bot_id");
    let staged=actual_mutation(p,flow,r,"CR-01.binding.stage.v1",mutation(&flow.project,resource_version,serde_json::json!({"resource_id":resource,"custody_receipt_id":receipt,"expected_receipt_version":number(&custody,"receipt_version")})));
    let binding=field(&staged,"binding_id");let binding_version=number(&staged,"version");
    // External mock rights change is a fixture input, never a stored signed
    // rights edit. A missing mock capability must FAIL the positive control.
    mock_mode(p,&bot,"ok",Some(false));
    let denied_request=approved_mutation(p,flow,r,"CR-01.resource.control.verify.v1",mutation(&flow.project,resource_version,serde_json::json!({"resource_id":resource,"provider_chat_id":p.byob_chat_id.to_string()})));
    let denied_proof=field(&denied_request["security_references"],"proof_id");
    let before=snapshot(p).await;let before_state=p.read_aggregate_private().await.expect("actual before-rights observation");
    let denied_control=flow.browser.contract(p,"CR-01.resource.control.verify.v1",denied_request);
    rejected(denied_control["status"].as_u64().expect("actual missing-rights HTTP status") as u16,"missing-real-bot-rights");
    let after=snapshot(p).await;
    // External probe follows a committed native proof consumption. That normal
    // phase receipt/proof binding is expected; no authority/BYOB/effect may change.
    let mut before_counts=before.clone();before_counts["state_digest"]=after["state_digest"].clone();
    no_authority_or_effect_delta(&before_counts,&after);
    let after_state=p.read_aggregate_private().await.expect("actual after-rights observation");
    let mut expected=before_state;
    let old=expected["step_up"]["proofs"][&denied_proof].clone();let bound=&after_state["step_up"]["proofs"][&denied_proof];
    assert!(bound["state"]=="BOUND"&&bound["mutation_receipt_id"].as_str().is_some_and(|v|!v.is_empty())&&bound["bound_at"].as_str().is_some(),"actual preparing proof was not commit-bound");
    let mut permitted=old;for key in ["state","mutation_receipt_id","bound_at"] {permitted[key]=bound[key].clone();}
    assert!(permitted==*bound,"missing rights changed proof beyond expected consumption");
    expected["step_up"]["proofs"][&denied_proof]=bound.clone();
    assert!(expected==after_state,"missing rights changed state beyond actual committed proof consumption");
    mock_mode(p,&bot,"ok",Some(true));
    let control=actual_mutation(p,flow,r,"CR-01.resource.control.verify.v1",mutation(&flow.project,resource_version,serde_json::json!({"resource_id":resource,"provider_chat_id":p.byob_chat_id.to_string()})));
    assert!(control["bot_rights"]["can_invite_users"]==true,"real rights positive control failed");
    resource_version=number(&control,"version");
    let stale=mutation(&flow.project,resource_version-1,serde_json::json!({"resource_id":resource,"provider_chat_id":p.byob_chat_id.to_string()}));
    let envelope=mutation(&flow.project,1,serde_json::json!({"op":"confirm","command_id":"CR-01.resource.control.verify.v1","request":stale}));
    denied_unchanged(p,&mut flow.browser,"/v2/contracts/CR-14.assurance.establish.v1",envelope,"stale-BYOB-resource-version").await;
    let active=actual_mutation(p,flow,r,"CR-01.binding.activate.v1",mutation(&flow.project,binding_version,serde_json::json!({"intent":"BINDING","binding_id":binding,"verification_id":field(&control,"evidence_id")})));
    assert!(active["state"]=="ACTIVE","actual BYOB activation positive control failed");
    ByobFlow {resource,resource_version,binding,binding_version:number(&active,"version"),receipt,bot}
}
fn token_file(root:&std::path::Path,receipt:&str)->std::path::PathBuf {
    let name=format!("{receipt}.token");let mut pending=vec![root.to_path_buf()];let mut matches=Vec::new();let mut visited=0;
    while let Some(dir)=pending.pop() {for entry in std::fs::read_dir(dir).expect("private custody search") {let entry=entry.expect("private custody entry");visited+=1;assert!(visited<=512,"private custody search exceeded finite fixture bound");let m=std::fs::symlink_metadata(entry.path()).expect("private custody metadata");assert!(!m.is_symlink(),"symlink in owned private fixture");if m.is_dir(){pending.push(entry.path());}else if entry.file_name()==name.as_str(){matches.push(entry.path());}}}
    assert_eq!(matches.len(),1,"actual private BYOB credential file must be unique");matches.remove(0)
}
async fn byob_credential_and_outcome_checks(p:&PreparedPilot,flow:&OwnerFlow,byob:&ByobFlow) {
    let state=p.read_aggregate_private().await.expect("read-only actual grant observation");
    let grants=state["authority"]["grants"].as_object().expect("actual native grant map missing");
    let grant=grants.values().find(|g|g["subject_id"]==flow.subject&&g["status"]=="ACTIVE"&&g["actions"].as_array().is_some_and(|a|a.iter().any(|v|v=="moderation.restrict"))).expect("actual owner native moderation grant missing");
    let binding=&state["byob"]["bindings"][&byob.binding];
    let base=serde_json::json!({"binding_id":byob.binding,"custody_receipt_id":byob.receipt,"binding_epoch":number(binding,"epoch"),"credential_epoch":number(binding,"credential_epoch"),"resource_id":byob.resource,"grant_id":field(grant,"id")});
    let rule=serde_json::json!({"ruleId":"live-membership-security","tenantId":flow.project,"resourceId":byob.resource,"version":1,"enabled":true,"trigger":"MODERATION_FACT","predicate":{"op":"eq","field":"fact.kind","value":"TELEGRAM_MEMBERSHIP_PRESENT"},"actions":[{"type":"restrict","durationSeconds":30,"dimension":"sendMessages"}],"limitsVersion":2});
    let mut config=base.clone();config["op"]=serde_json::json!("configure_membership_rule");config["rule_json"]=serde_json::json!(serde_json::to_string(&rule).expect("declared RuleSpec configuration"));
    let saved=ok(&p.worker(flow.browser.session_cookie(),config).expect("actual RuleSpec save"));
    assert!(saved["status"]=="RULE_SAVED","actual rule configuration did not save");
    let mut poll=base;poll["op"]=serde_json::json!("poll_membership_event");poll["rule_id"]=saved["rule_id"].clone();poll["rule_version"]=serde_json::from_str(&field(&saved,"rule_version")).expect("actual canonical saved rule version");
    for (field_name,replacement,family) in [("resource_id",serde_json::json!(fresh_request()),"foreign-BYOB-resource"),("binding_id",serde_json::json!(fresh_request()),"foreign-BYOB-binding"),("credential_epoch",serde_json::json!(number(binding,"credential_epoch")+1),"wrong-BYOB-credential-epoch")] {
        let mut denied=poll.clone();denied[field_name]=replacement;
        let before=snapshot(p).await;let response=p.worker(flow.browser.session_cookie(),denied).expect("actual foreign/stale worker response");
        rejected(response["status"].as_u64().expect("worker HTTP status") as u16,family);no_authority_or_effect_delta(&before,&snapshot(p).await);
    }
    let path=token_file(&p.fixture.work,&byob.receipt);let original=std::fs::read(&path).expect("actual private credential read");
    let restore=RestorePrivate {path:path.clone(),bytes:original};
    std::fs::write(&path,[]).expect("disposable missing credential input");
    let before=snapshot(p).await;let missing=p.worker(flow.browser.session_cookie(),poll.clone()).expect("actual missing credential response");
    rejected(missing["status"].as_u64().expect("worker status") as u16,"missing-BYOB-credential");no_authority_or_effect_delta(&before,&snapshot(p).await);
    std::fs::write(&path,p.fixture.inputs.get("PLATFORM_BOT_TOKEN").expect("platform input").as_bytes()).expect("disposable platform substitution input");
    let before=snapshot(p).await;let substituted=p.worker(flow.browser.session_cookie(),poll.clone()).expect("actual platform substitution response");
    rejected(substituted["status"].as_u64().expect("worker status") as u16,"platform-token-not-BYOB");no_authority_or_effect_delta(&before,&snapshot(p).await);drop(restore);
    live_activation_fixture::diagnostic_phase("sec_provider_outcome");
    let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("external provider clock").as_secs();
    let event=|update:u64| {ok(&p.fixture.request(&serde_json::json!({"url":format!("{}/__fixture/membership",p.mock_ready.bot_api_url),"method":"POST","headers":{"content-type":"application/json"},"body":{"bot_id":byob.bot,"membership":{"update_id":update,"date":now,"user_id":10055,"status":"member"}}})).expect("actual external provider event input"));};
    mock_mode(p,&byob.bot,"definite_failure",None);event(73011);
    let definite_before=actual_send_count(&p.mock_ready.bot_api_url);
    let definite=ok(&p.worker(flow.browser.session_cookie(),poll.clone()).expect("actual definite provider policy pipeline"));
    assert!(definite["status"]=="POLICY_EVALUATED"&&definite["disposition"]=="MATCH","actual definite causal evaluation did not match");
    let definite_id=field(&definite,"operation_id");field(&definite,"inbox_event_id");field(&definite,"evaluation_id");field(&definite,"causal_commit_id");field(&definite,"plan_id");
    assert_eq!(actual_send_count(&p.mock_ready.bot_api_url),definite_before+1,"definite policy did not make exactly one actual adapter request");
    let mut db=p.fixture.connect().await.expect("actual effect observer connection");definite_rejection(&observe_effect(&mut db,&definite_id,actual_send_count(&p.mock_ready.bot_api_url)).await);
    mock_mode(p,&byob.bot,"ambiguous",None);event(73012);
    let ambiguous_before=actual_send_count(&p.mock_ready.bot_api_url);
    let ambiguous=ok(&p.worker(flow.browser.session_cookie(),poll.clone()).expect("actual ambiguous provider policy pipeline"));
    assert!(ambiguous["status"]=="POLICY_EVALUATED"&&ambiguous["disposition"]=="MATCH","actual ambiguous causal evaluation did not match");let ambiguous_id=field(&ambiguous,"operation_id");
    assert_eq!(actual_send_count(&p.mock_ready.bot_api_url),ambiguous_before+1,"ambiguous policy did not make exactly one actual adapter request");
    let first=observe_effect(&mut db,&ambiguous_id,actual_send_count(&p.mock_ready.bot_api_url)).await;
    let replay=ok(&p.worker(flow.browser.session_cookie(),poll).expect("actual repeated provider poll"));
    assert!(replay["status"]=="EVALUATION_REPLAY"&&replay["evaluation_id"]==ambiguous["evaluation_id"]&&replay["consumer_applied_count"]==0,"provider replay created new compute/consumer work");
    let later=p.worker(flow.browser.session_cookie(),serde_json::json!({"op":"run_effect","operation_id":ambiguous_id})).expect("actual subsequent worker tick");
    assert!(later["status"]==200||later["status"]==409,"unexpected UNKNOWN worker guard status");
    let second=observe_effect(&mut db,&ambiguous_id,actual_send_count(&p.mock_ready.bot_api_url)).await;ambiguous_without_resend(&first,&second);
}

fn reviewer_input_files(p:&PreparedPilot)->(Value,std::path::PathBuf,Value) {
    let config:Value=serde_json::from_slice(&std::fs::read(p.fixture.work.join("pilot.json")).expect("actual pilot input read")).expect("actual pilot input JSON");
    let secrets=std::path::PathBuf::from(field(&config,"secrets_root"));assert!(secrets.starts_with(&p.fixture.work),"reviewer input escaped own fixture");
    let registry:Value=serde_json::from_slice(&std::fs::read(secrets.join("bootstrap_trusted_reviewers/1")).expect("actual reviewer registry read")).expect("actual reviewer registry JSON");
    (config,secrets,registry)
}
async fn install_reviewer(p:&PreparedPilot)->reviewer::PreinstalledReviewer {
    let(config,secrets,registry)=reviewer_input_files(p);
    let user:u64=std::fs::read_to_string(secrets.join("bootstrap_reviewer_telegram_user_id/1")).expect("reviewer selector read").trim().parse().expect("actual reviewer selector type");
    let entries=registry["reviewers"].as_array().expect("actual reviewer entries missing");assert_eq!(entries.len(),1,"finite fixture requires one disclosed reviewer");
    let input=reviewer::ReviewerInput {gateway_url:&p.origin,origin:&p.origin,ca_file:&p.ca_path,telegram_user_id:user,
        reviewer_id:entries[0]["reviewer_id"].as_str().expect("actual reviewer registry selector"),factor_id:&p.reviewer_factor_id,
        policy_path:&secrets.join("bootstrap_policy/1"),policy_sha256:config["bootstrap_telegram_policy_sha256"].as_str().expect("actual policy digest"),
        registry_path:&secrets.join("bootstrap_trusted_reviewers/1"),registry_sha256:config["trusted_reviewer_registry_sha256"].as_str().expect("actual reviewer registry digest")};
    reviewer::provision_initial_reviewer(&p.fixture,&input).await.expect("legitimate initial reviewer setup failed")
}
fn safe_output_checks(p:&PreparedPilot,r:&reviewer::PreinstalledReviewer,flow:&OwnerFlow) {
    let mut canaries=vec![p.owner_credential.as_bytes().to_vec(),r.credential().as_bytes().to_vec(),p.byob_token.as_bytes().to_vec()];
    for key in ["PLATFORM_BOT_TOKEN","WEBHOOK_SECRET","PG_PASSWORD","DB_DSN"] {canaries.push(p.fixture.inputs.get(key).expect("private canary input").as_bytes().to_vec());}
    for secret in flow.browser.cookies.values() {if secret.len()>=16 {canaries.push(secret.as_bytes().to_vec());}}
    canaries.push(r.cookie().as_bytes().to_vec());
    let runtime=loopback_http("GET",&p.core_http_url,"/v2/runtime",Some(&p.origin),&[],b"");assert_eq!(runtime.status,200,"actual safe runtime metadata read failed");no_canaries(&runtime.body,&canaries);
    let invalid=core_http(&p.core_http_url,"/v2/identity/bootstrap/first-owner",Some(&p.origin),&[],br#"{"request_id":"canary-check","pre_session_context_ref":"invalid","command":{"op":"activate","project_id":"invalid","enrollment_id":"invalid","proof_id":"invalid","approval_id":"invalid"}}"#);
    rejected(invalid.status,"safe-denial-output");no_canaries(&invalid.body,&canaries);
    // Only this bounded method/path/status summary may enter safe output. Raw
    // private request/response, JWT, cookie and provider bytes are never logged.
    let safe=serde_json::to_vec(&serde_json::json!({"method":"POST","path":"/v2/identity/bootstrap/first-owner","status":invalid.status,"mutation_requests":actual_send_count(&p.mock_ready.bot_api_url)})).expect("safe summary serialization");no_canaries(&safe,&canaries);
}
struct ExecutedSecurity {work:std::path::PathBuf,source:String,tree:String,families:std::collections::BTreeSet<&'static str>}
fn assert_source_pin(p:&PreparedPilot) {
    let output=std::process::Command::new("git").arg("-c").arg(format!("safe.directory={}",p.fixture.inputs.path("REPO_ROOT").expect("repo input").display())).arg("-C").arg(p.fixture.inputs.path("REPO_ROOT").expect("repo input")).args(["rev-parse","HEAD","HEAD^{tree}"]).output().expect("source pin read failed");
    assert!(output.status.success(),"source pin command failed");let pins=String::from_utf8(output.stdout).expect("source pin encoding");let mut lines=pins.lines();
    assert!(lines.next()==Some(p.fixture.inputs.get("SOURCE_COMMIT").expect("source input"))&&lines.next()==Some(p.fixture.inputs.get("SOURCE_TREE").expect("tree input")),"security executable source pin mismatch");
}
async fn execute_security()->ExecutedSecurity {
    live_activation_fixture::diagnostic_phase("sec_prepare");
    let mut p=live_activation_fixture::prepare("security").await.expect("actual installed/admitted release pilot preparation failed");assert_source_pin(&p);
    live_activation_fixture::diagnostic_phase("sec_reviewer");
    let r=install_reviewer(&p).await;
    let mut families=std::collections::BTreeSet::new();
    bounded_ingress_checks(&p.fixture,&p.core_http_url,&p.origin,&p.mock_ready.bot_api_url,"/v2/telegram/webhook/platform").await;
    families.insert("webhook");families.insert("webapp_replay");
    live_activation_fixture::diagnostic_phase("sec_request_boundary");
    bounded_context_checks(&p.fixture,&p.core_http_url,&p.origin,&p.bootstrap_audience,&p.mock_ready.bot_api_url).await;families.insert("request_boundary");
    live_activation_fixture::diagnostic_phase("sec_oidc_trust");
    bounded_oidc_checks(&p.fixture,&p.core_http_url,&p.origin,&p.bootstrap_audience,&p.mock_ready.bot_api_url,&p.mock_config).await;current_trust_check(&p).await;families.insert("oidc_trust");
    live_activation_fixture::diagnostic_phase("sec_factor_review");
    let mut flow=native_owner_and_review_checks(&p,&r).await;families.insert("factor_review");
    live_activation_fixture::diagnostic_phase("sec_byob_scope");
    let byob=native_byob_checks(&p,&mut flow,&r).await;
    byob_credential_and_outcome_checks(&p,&flow,&byob).await;families.insert("byob_scope");families.insert("provider_outcome");
    live_activation_fixture::diagnostic_phase("sec_secret_outputs");
    safe_output_checks(&p,&r,&flow);families.insert("secret_outputs");
    let executed=ExecutedSecurity {work:p.fixture.inputs.path("WORK_DIR").expect("private parent work input"),source:p.fixture.inputs.get("SOURCE_COMMIT").expect("source pin").into(),tree:p.fixture.inputs.get("SOURCE_TREE").expect("tree pin").into(),families};
    drop(flow);drop(r);
    // Failure unwinding retains the original phase; this marks only explicit
    // cleanup after every scenario assertion succeeded.
    live_activation_fixture::diagnostic_phase("sec_cleanup");
    p.cleanup().await.expect("security fixture explicit cleanup failed");
    executed
}
fn publish_executed_security(executed:ExecutedSecurity) {
    use std::{io::Write,os::unix::fs::OpenOptionsExt};
    let required=std::collections::BTreeSet::from(["webhook","webapp_replay","oidc_trust","request_boundary","factor_review","byob_scope","provider_outcome","secret_outputs"]);
    assert!(executed.families==required,"security family incomplete after cleanup");
    let bytes=serde_json::to_vec(&serde_json::json!({"schema":"LIVE_ACT_SECURITY_RESULT_V1","source_commit":executed.source,"source_tree":executed.tree,"status":"PASS","tests_executed":1,"families":executed.families,"release_core":true,"core_mode":"pilot","session_adapter":false,"cleanup_ok":true,"no_secret_leak":true})).expect("executed security result encoding");
    let mut out=std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(executed.work.join("security-result.json")).expect("private executed security result must be fresh");
    out.write_all(&bytes).expect("private executed security result write");out.sync_all().expect("private executed security result sync");
}
/// Exactly one finite connected test. No skip/ignore/configuration PASS. Actual
/// errors/panics drop S4's owned DB/children/work; no result is written on failure.
#[tokio::test(flavor="current_thread")]
async fn release_pilot_fail_closed_security() {
    let executed=tokio::task::LocalSet::new().run_until(async {tokio::task::spawn_local(execute_security()).await}).await.expect("actual security assertion failed; private result NOT_WRITTEN");
    publish_executed_security(executed);
}
