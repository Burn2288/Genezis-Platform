//! S5 preparation for ONE DEV11 composed functional test, not an execution result.
//! Single actual scenario; browser assertion is completed before runner execution.
//! Synthetic authorities are supplied by the existing isolated producer, never
//! constructed from request actor IDs/booleans. No raw SQL/domain writer here.
#![cfg(all(
    target_os = "linux",
    feature = "dev07-isolated-harness",
    debug_assertions
))]

use genezis_runtime::{
    command_dispatch::{
        dispatcher::{
            CommitKnowledge, DispatchError, DispatchErrorCode, DispatchRequest, DispatchResponse,
            DispatchStage,
        },
        mfa::{MfaHarness, PeerSession, SyntheticRoster},
        registry::{CommandId, CommandKey, ContractManifest, ContractVersion},
    },
    identity::{
        audience::isolated::{FixtureAuthority, FixtureProbe},
        isolated::SessionHarness,
    },
    postgres::{ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy},
    secret_resolver::{SecretRef, SecretResolver},
};
use serde_json::{Value, json};
use std::{path::Path, time::Duration};

// Fixed panic labels keep errors/credentials/provider subjects out of test logs.
fn checked<T, E>(result: Result<T, E>, label: &'static str) -> T {
    result.unwrap_or_else(|_| panic!("{label}"))
}
fn resolver() -> SecretResolver {
    checked(
        SecretResolver::open(
            Path::new("/run/dev10-secrets"),
            checked("1".parse(), "resolver epoch"),
        ),
        "resolver",
    )
}
async fn connect() -> PostgresConnection {
    let mut secrets = resolver();
    let credential = checked(
        secrets.resolve(
            &checked(
                SecretRef::parse("file:///database?version=1"),
                "database reference",
            ),
            &checked("1".parse(), "database epoch"),
        ),
        "database credential",
    );
    let target = checked(
        PrimaryTarget::new("dev10-s4-db", 5432, "postgres"),
        "database target",
    );
    let tls = checked(
        TlsPolicy::verify_full(&checked(std::fs::read("/ca.crt"), "test CA")),
        "database TLS",
    );
    checked(
        PostgresConnection::connect(checked(
            ConnectionParameters::from_resolved(&credential, &target, &tls),
            "database parameters",
        ))
        .await,
        "database connection",
    )
}
fn request(child: &str, version: &str, wire: Vec<u8>) -> DispatchRequest {
    DispatchRequest::new(
        CommandKey::new(
            ContractManifest::V2,
            checked(
                CommandId::parse_selector(child.to_owned()),
                "command selector",
            ),
            checked(ContractVersion::parse_selector(version), "command version"),
        ),
        wire,
    )
}
fn mfa_request(request_id: &str, operation: Value) -> DispatchRequest {
    // The operation is JSON encoded INSIDE the closed string argument, matching
    // S4's existing registration; no top-level actor/trusted/capability field.
    let argument = checked(serde_json::to_string(&operation), "operation encoding");
    request(
        "dev11.fixture.mfa.execute.v1",
        "1",
        checked(
            serde_json::to_vec(&json!({"request_id":request_id,"argument":argument})),
            "MFA request encoding",
        ),
    )
}
fn confirmed(response: &DispatchResponse) -> Value {
    assert!(
        response.commit_knowledge() == CommitKnowledge::Confirmed,
        "actual UOW confirmed"
    );
    assert!(
        response.trace().handler_calls() == 1,
        "same Dispatcher one handler"
    );
    assert!(
        response.trace().stages().collect::<Vec<_>>()
            == vec![
                DispatchStage::Received,
                DispatchStage::Bounded,
                DispatchStage::Selected,
                DispatchStage::Validated,
                DispatchStage::Admitted,
                DispatchStage::ExecutionEntered,
                DispatchStage::OutputChecked,
                DispatchStage::Released
            ],
        "same Registry/Dispatcher output path"
    );
    checked(serde_json::from_slice(response.wire()), "response encoding")
}
fn denied<T>(result: Result<T, DispatchError>, expected: DispatchErrorCode) {
    match result {
        Ok(_) => panic!("missing required authority was accepted"),
        Err(error) => assert!(
            error.code() == expected,
            "exact refusal category: expected {expected:?}, actual {:?}",
            error.code()
        ),
    }
}
fn old_session_denied(result: Result<DispatchResponse, DispatchError>) {
    match result {
        Ok(_) => panic!("revoked old Session accepted"),
        Err(error) => {
            // Existing PreparedDispatch::refuse_policy deliberately conceals
            // authentication detail under TemporarilyUnavailable, before handler.
            assert!(
                error.code() == DispatchErrorCode::TemporarilyUnavailable,
                "old Session refusal category"
            );
            assert!(
                error.trace().handler_calls() == 0
                    && error.commit_knowledge() == CommitKnowledge::NotAttempted,
                "old Session cannot reach mutation handler"
            );
        }
    }
}
fn field_text(value: &Value, field: &str) -> String {
    let text = value
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("missing response field"));
    assert!(!text.is_empty(), "nonempty response field");
    text.to_owned()
}
fn assert_counter_transition(before: &Value, after: &Value, delta: u64) {
    let before = before
        .get("counter")
        .and_then(Value::as_u64)
        .expect("before counter");
    let after = after
        .get("counter")
        .and_then(Value::as_u64)
        .expect("after counter");
    assert!(
        before.checked_add(delta) == Some(after),
        "actual protected mutation count"
    );
}
fn criterion(number: u8) {
    assert!((2..=10).contains(&number), "criterion range");
    // Called ONLY after the corresponding actual scenario/state assertions.
    println!("DEV11_CRITERION_{number:02}=PASS");
}

// Deliberately no Debug/Serialize on private credentials or fixture collection.
struct ClientSession {
    session_id: String,
    access: String,
    refresh: String,
}
struct FixtureSet {
    target: ClientSession,
    reviewer_one: ClientSession,
    reviewer_two: ClientSession,
    invited: ClientSession,
}
impl FixtureSet {
    fn new(
        target: ClientSession,
        reviewer_one: ClientSession,
        reviewer_two: ClientSession,
        invited: ClientSession,
    ) -> Self {
        let sessions = [&target, &reviewer_one, &reviewer_two, &invited];
        for (index, left) in sessions.iter().enumerate() {
            for right in &sessions[index + 1..] {
                assert!(
                    left.session_id != right.session_id && left.access != right.access,
                    "distinct actual Sessions"
                );
            }
        }
        // S4's participant producer and roster additionally bind four DISTINCT
        // established Identity records; session IDs alone do not prove that.
        Self {
            target,
            reviewer_one,
            reviewer_two,
            invited,
        }
    }
}
fn private_cookie(header: &str, name: &str) -> String {
    assert!(
        header.starts_with(name)
            && header.contains("; Secure")
            && header.contains("; HttpOnly")
            && header.contains("; SameSite=Strict")
            && header.contains("; Path=/"),
        "existing Session cookie protections"
    );
    header
        .split(';')
        .next()
        .and_then(|part| part.split_once('='))
        .map(|(_, value)| value.to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| panic!("private cookie shape"))
}
async fn establish_fixture(
    harness: &SessionHarness,
    authority: &FixtureAuthority,
    bootstrap: bool,
    key: &str,
) -> ClientSession {
    let wire = checked(
        serde_json::to_vec(&json!({"request_id":"dev11-fixture","idempotency_key":key})),
        "fixture request",
    );
    let subject = checked(
        authority.verify_case(FixtureProbe::Valid),
        "independent verified source",
    );
    let ingress = checked(authority.ingress(), "current ingress");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    let response = if bootstrap {
        let bound = checked(
            authority.bind_bootstrap(checked(
                authority.reserve_bootstrap(subject),
                "bootstrap reservation",
            )),
            "bound bootstrap",
        );
        checked(
            harness
                .dispatch_bootstrap(
                    request("dev10.fixture.bootstrap.consume.v1", "1", wire),
                    bound,
                    ingress,
                    connect().await,
                    connect().await,
                    resolver(),
                    deadline,
                )
                .await,
            "real bootstrap Session",
        )
    } else {
        checked(
            harness
                .dispatch_application(
                    request("dev10.fixture.session.establish.v1", "1", wire),
                    subject,
                    ingress,
                    connect().await,
                    connect().await,
                    resolver(),
                    deadline,
                )
                .await,
            "real application Session",
        )
    };
    let wire = confirmed(response.response());
    let session_id = field_text(&wire["result"], "session_id");
    let (mut access, mut refresh, mut deliveries) = (String::new(), String::new(), 0);
    response.deliver(|a, r| {
        access = private_cookie(a, "__Host-dev10-access=");
        refresh = private_cookie(r, "__Host-dev10-refresh=");
        deliveries += 1;
    });
    assert!(deliveries == 1, "receipt-gated private credential delivery");
    ClientSession {
        session_id,
        access,
        refresh,
    }
}

async fn roster_from_actual_sessions(fixtures: &FixtureSet) -> SyntheticRoster {
    // One private, read-only runner rendezvous. These selectors never become
    // client-supplied role claims; the server fixture installs the actual IDs.
    let sessions = [
        &fixtures.target.session_id,
        &fixtures.reviewer_one.session_id,
        &fixtures.reviewer_two.session_id,
        &fixtures.invited.session_id,
    ];
    let temporary = Path::new("/private/sessions.tmp");
    checked(
        std::fs::write(
            temporary,
            checked(serde_json::to_vec(&sessions), "fixture selectors"),
        ),
        "private selectors",
    );
    checked(
        std::fs::rename(temporary, "/private/sessions.json"),
        "fixture checkpoint",
    );
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    while !Path::new("/private/roster.json").exists() {
        assert!(
            std::time::Instant::now() < deadline,
            "actual roster checkpoint timed out"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let roster: SyntheticRoster = checked(
        serde_json::from_slice(&checked(
            std::fs::read("/private/roster.json"),
            "actual roster read",
        )),
        "actual roster shape",
    );
    let ids = [
        &roster.target,
        &roster.reviewer_one,
        &roster.reviewer_two,
        &roster.invited,
    ];
    for (index, id) in ids.iter().enumerate() {
        assert!(
            !id.is_empty() && !ids[..index].contains(id),
            "four distinct established identities"
        );
    }
    roster
}
async fn call(
    h: &MfaHarness,
    a: &FixtureAuthority,
    session: &ClientSession,
    operation: Value,
    peer: Option<(&FixtureAuthority, &ClientSession)>,
) -> Result<DispatchResponse, DispatchError> {
    let peer = peer.map(|(authority, session)| PeerSession {
        subject: checked(authority.verify_case(FixtureProbe::Valid), "peer source"),
        ingress: checked(authority.ingress(), "peer ingress"),
        cookie_name: "__Host-dev10-access".into(),
        cookie_value: session.access.clone(),
    });
    h.dispatch_with_peer(
        mfa_request("dev11-functional", operation),
        checked(a.verify_case(FixtureProbe::Valid), "actor source"),
        checked(a.ingress(), "actor ingress"),
        "__Host-dev10-access",
        &session.access,
        connect().await,
        resolver(),
        peer,
        tokio::time::Instant::now() + Duration::from_secs(20),
    )
    .await
}
async fn success(
    h: &MfaHarness,
    a: &FixtureAuthority,
    session: &ClientSession,
    op: Value,
    peer: Option<(&FixtureAuthority, &ClientSession)>,
) -> Value {
    let response = checked(
        call(h, a, session, op, peer).await,
        "MFA scenario operation denied",
    );
    let wire = confirmed(&response);
    let mut result = wire["result"].clone();
    assert!(
        result["version"].as_u64().is_some_and(|v| v > 0),
        "durable aggregate version"
    );
    assert!(
        !field_text(&result, "receipt_id").is_empty(),
        "actual UOW audit receipt"
    );
    result["detail"] = checked(
        serde_json::from_str(&field_text(&result, "detail")),
        "detail encoding",
    );
    result
}
async fn status(h: &MfaHarness, a: &FixtureAuthority, session: &ClientSession) -> Value {
    success(h, a, session, json!({"op":"status"}), None).await
}
async fn enrollment(
    h: &MfaHarness,
    a: &FixtureAuthority,
    session: &ClientSession,
    start: &Value,
    credential: &str,
) -> String {
    let result=success(h,a,session,json!({"op":"complete","enrollment":field_text(&start["detail"],"enrollment"),"challenge":field_text(&start["detail"],"challenge"),"credential":credential}),None).await;
    assert!(
        result["detail"]["privileges_granted"] == false,
        "factor enrollment never grants privilege"
    );
    field_text(&result["detail"], "factor")
}
async fn refusal_unchanged(
    h: &MfaHarness,
    a: &FixtureAuthority,
    session: &ClientSession,
    operation: Value,
) {
    let before = status(h, a, session).await;
    denied(
        call(h, a, session, operation, None).await,
        DispatchErrorCode::Forbidden,
    );
    let after = status(h, a, session).await;
    assert_counter_transition(&before, &after, 0);
    assert!(
        before["detail"]["active_factors"] == after["detail"]["active_factors"],
        "denial leaves factors unchanged"
    );
}
#[test]
#[ignore = "one explicit S5 runner with isolated TLS PostgreSQL; never skip to success"]
fn dev11_functional() {
    // Debug futures for the composed existing Session/Dispatcher/UOW route are
    // larger than libtest's default thread stack. This changes test storage only.
    let worker = checked(
        std::thread::Builder::new()
            .name("dev11-functional-worker".into())
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                let rt = checked(
                    tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build(),
                    "test runtime",
                );
                rt.block_on(Box::pin(functional_scenarios()));
            }),
        "functional worker",
    );
    checked(worker.join(), "functional scenario failed");
}

async fn functional_scenarios() {
    let authorities: Vec<_> = (0..4)
        .map(|slot| {
            checked(
                FixtureAuthority::dev11_participant(slot),
                "finite participant",
            )
        })
        .collect();
    let sessions = checked(SessionHarness::new(), "existing Session Registry");
    let fixtures = FixtureSet::new(
        establish_fixture(&sessions, &authorities[0], false, "dev11-target").await,
        establish_fixture(&sessions, &authorities[1], false, "dev11-reviewer-one").await,
        establish_fixture(&sessions, &authorities[2], false, "dev11-reviewer-two").await,
        establish_fixture(&sessions, &authorities[3], false, "dev11-invited").await,
    );
    let h = checked(
        MfaHarness::new(roster_from_actual_sessions(&fixtures).await),
        "MFA Registry",
    );
    let (a, t) = (&authorities[0], &fixtures.target);
    let (one, r1) = (&authorities[1], &fixtures.reviewer_one);
    let (two, r2) = (&authorities[2], &fixtures.reviewer_two);
    let (inv, guest) = (&authorities[3], &fixtures.invited);
    let credential = "dev11-synthetic-possession-target";
    let reviewer_credential = "dev11-synthetic-possession-reviewer";
    refusal_unchanged(&h, a, t, json!({"op":"begin_first"})).await;
    success(&h, a, t, json!({"op":"nominate"}), None).await;
    refusal_unchanged(&h, a, t, json!({"op":"approve_first"})).await;
    success(&h, one, r1, json!({"op":"approve_first"}), None).await;
    let start = success(&h, a, t, json!({"op":"begin_first"}), None).await;
    let first = enrollment(&h, a, t, &start, credential).await;
    let start = success(
        &h,
        a,
        t,
        json!({"op":"begin_additional","factor":first,"credential":credential}),
        None,
    )
    .await;
    let additional = enrollment(&h, a, t, &start, "dev11-synthetic-additional").await;
    assert!(
        first != additional && status(&h, a, t).await["detail"]["active_factors"] == 2,
        "first and additional factors persisted"
    );
    criterion(2);
    // Reviewer has its own independently approved, actually possessed factor.
    success(&h, one, r1, json!({"op":"nominate"}), None).await;
    success(&h, two, r2, json!({"op":"approve_first"}), None).await;
    let start = success(&h, one, r1, json!({"op":"begin_first"}), None).await;
    let reviewer_factor = enrollment(&h, one, r1, &start, reviewer_credential).await;
    success(&h, one, r1, json!({"op":"invite"}), None).await;
    let start = success(&h, inv, guest, json!({"op":"begin_invited"}), None).await;
    enrollment(&h, inv, guest, &start, "dev11-synthetic-invited").await;
    let invited = status(&h, inv, guest).await;
    assert!(
        invited["detail"]["active_factors"] == 1
            && invited["detail"]["privileges_granted"] == false,
        "invited factor without role grant"
    );
    criterion(3);
    let action = success(&h, a, t, json!({"op":"prepare_action"}), Some((one, r1))).await;
    refusal_unchanged(
        &h,
        a,
        t,
        json!({"op":"mutate","proof":null,"approval":null}),
    )
    .await;
    let proof=success(&h,a,t,json!({"op":"complete_step","challenge":field_text(&action["detail"],"challenge"),"factor":first,"credential":credential}),None).await;
    let proof = field_text(&proof["detail"], "proof");
    let approval = field_text(&action["detail"], "approval");
    refusal_unchanged(
        &h,
        a,
        t,
        json!({"op":"mutate","proof":proof,"approval":null}),
    )
    .await;
    refusal_unchanged(
        &h,
        a,
        t,
        json!({"op":"mutate","proof":proof,"approval":approval}),
    )
    .await;
    let approved=success(&h,one,r1,json!({"op":"approve_action","approval":approval,"factor":reviewer_factor,"credential":reviewer_credential}),None).await;
    assert!(
        approved["detail"]["status"] == "APPROVED",
        "independent approval persisted"
    );
    criterion(5);
    let before = status(&h, a, t).await;
    let changed = success(
        &h,
        a,
        t,
        json!({"op":"mutate","proof":proof,"approval":approval}),
        None,
    )
    .await;
    assert_counter_transition(&before, &changed, 1);
    assert!(
        changed["detail"]["status"] == "MUTATED" && changed["detail"]["proof_consumed"] == true,
        "real mutation plus consumption"
    );
    let persisted = status(&h, a, t).await;
    assert_counter_transition(&before, &persisted, 1);
    criterion(4);
    refusal_unchanged(
        &h,
        a,
        t,
        json!({"op":"mutate","proof":proof,"approval":approval}),
    )
    .await;
    criterion(6);
    criterion(9);
    let other_old = establish_fixture(&sessions, a, false, "dev11-second-old-target").await;
    success(&h, a, t, json!({"op":"start_recovery"}), None).await;
    let pending = success(&h, one, r1, json!({"op":"review_recovery"}), None).await;
    assert!(
        pending["detail"]["status"] == "ONE_REVIEW_PENDING_SECOND",
        "two distinct recovery reviews required"
    );
    refusal_unchanged(&h, one, r1, json!({"op":"review_recovery"})).await;
    let revoked = success(&h, two, r2, json!({"op":"review_recovery"}), None).await;
    assert!(
        revoked["detail"]["status"] == "OLD_AUTHORITY_REVOKED"
            && revoked["detail"]["revoked_sessions"]
                .as_u64()
                .is_some_and(|v| v >= 2),
        "old actual Sessions revoked"
    );
    old_session_denied(call(&h, a, t, json!({"op":"status"}), None).await);
    old_session_denied(call(&h, a, &other_old, json!({"op":"status"}), None).await);
    let replacement_session =
        establish_fixture(&sessions, a, false, "dev11-replacement-session").await;
    assert!(
        replacement_session.session_id != t.session_id,
        "new actual Session"
    );
    assert!(
        status(&h, a, &replacement_session).await["detail"]["active_factors"] == 0,
        "old factors revoked before replacement"
    );
    let start = success(
        &h,
        a,
        &replacement_session,
        json!({"op":"begin_replacement"}),
        None,
    )
    .await;
    let replacement = enrollment(
        &h,
        a,
        &replacement_session,
        &start,
        "dev11-synthetic-replacement",
    )
    .await;
    assert!(
        replacement != first
            && status(&h, a, &replacement_session).await["detail"]["active_factors"] == 1,
        "one real replacement factor"
    );
    refusal_unchanged(
        &h,
        a,
        &replacement_session,
        json!({"op":"begin_additional","factor":first,"credential":credential}),
    )
    .await;
    refusal_unchanged(
        &h,
        a,
        &replacement_session,
        json!({"op":"begin_replacement"}),
    )
    .await;
    criterion(7);
    // Minimum touched regression: genuine provider/Session establishment and
    // authentication above, exact Registry lookup denial, same Dispatcher/UOW
    // confirmed/audit receipts on every actual success, counter unchanged on denial.
    let wrong_version = request(
        "dev11.fixture.mfa.execute.v1",
        "2",
        checked(
            serde_json::to_vec(
                &json!({"request_id":"dev11-regression","argument":"{\"op\":\"status\"}"}),
            ),
            "version probe",
        ),
    );
    denied(
        h.dispatch(
            wrong_version,
            checked(a.verify_case(FixtureProbe::Valid), "regression source"),
            checked(a.ingress(), "regression ingress"),
            "__Host-dev10-access",
            &replacement_session.access,
            connect().await,
            resolver(),
            tokio::time::Instant::now() + Duration::from_secs(20),
        )
        .await,
        DispatchErrorCode::NotFound,
    );
    criterion(10);
    browser_route_scenario().await;
    criterion(8);
}

fn browser_http(method: &str, path: &str, body: Option<Value>) -> (String, String) {
    use std::io::{Read, Write};
    let mut stream = checked(
        std::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, 8111)),
        "browser loopback connection",
    );
    checked(
        stream.set_read_timeout(Some(Duration::from_secs(30))),
        "browser timeout",
    );
    let body = body.map(|v| v.to_string()).unwrap_or_default();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:8111\r\nOrigin: http://127.0.0.1:8111\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    checked(stream.write_all(request.as_bytes()), "browser HTTP request");
    let mut wire = String::new();
    checked(stream.read_to_string(&mut wire), "browser HTTP response");
    let (headers, body) = wire.split_once("\r\n\r\n").expect("browser HTTP framing");
    assert!(
        headers.starts_with("HTTP/1.1 200 OK"),
        "browser HTTP success"
    );
    (headers.to_owned(), body.to_owned())
}
async fn browser_route_scenario() {
    // The real S4 server owns its genuine provider/Session credentials. It runs
    // on a separate thread because its deliberately small HTTP loop is blocking.
    // It lives only until this one test process exits; runner removes container.
    let (ready, receive) = std::sync::mpsc::channel();
    checked(
        std::thread::Builder::new()
            .name("dev11-browser-worker".into())
            .stack_size(64 * 1024 * 1024)
            .spawn(move || {
                let rt = checked(
                    tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build(),
                    "browser runtime",
                );
                rt.block_on(async move {
                    let app = checked(
                        genezis_runtime::mfa::browser::BrowserApp::from_environment().await,
                        "actual browser app",
                    );
                    checked(ready.send(()), "browser readiness");
                    checked(app.serve(8111).await, "actual browser server");
                });
            }),
        "browser worker",
    );
    checked(
        receive.recv_timeout(Duration::from_secs(30)),
        "browser application readiness",
    );
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        if std::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, 8111)).is_ok() {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "browser listener readiness"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let (headers, html) = browser_http("GET", "/", None);
    assert!(
        headers.contains("Cache-Control: no-store")
            && html.contains("SYNTHETIC / NO REAL DATA")
            && html.contains("Run functional journey"),
        "actual isolated browser client served"
    );
    for tag in [
        "nominate",
        "approve_first",
        "begin_additional",
        "begin_invited",
        "prepare_action",
        "complete_step",
        "approve_action",
        "mutate",
        "start_recovery",
        "review_recovery",
        "begin_replacement",
    ] {
        assert!(
            html.contains(tag),
            "guided client exposes required real server route"
        );
    }
    let (_, before) = browser_http("POST", "/api/0", Some(json!({"op":"status"})));
    let before: Value = checked(serde_json::from_str(&before), "browser current state");
    assert!(
        before["result"]["detail"]["active_factors"] == 1,
        "browser sees actual replacement factor"
    );
    let (_, refused) = browser_http(
        "POST",
        "/api/0",
        Some(json!({"op":"mutate","proof":null,"approval":null})),
    );
    let refused: Value = checked(serde_json::from_str(&refused), "browser denial");
    assert!(
        refused["status"] == "DENIED" && refused["commit_knowledge"] == "NotAttempted",
        "browser missing proof and approval denied"
    );
    let (_, after) = browser_http("POST", "/api/0", Some(json!({"op":"status"})));
    let after: Value = checked(serde_json::from_str(&after), "browser state after denial");
    assert_counter_transition(&before["result"], &after["result"], 0);
}
