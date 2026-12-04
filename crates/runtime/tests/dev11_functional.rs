//! S5 preparation for ONE DEV11 composed functional test, not an execution result.
//! No test body is registered until S4's actual finite facade is available.
//! Synthetic authorities are supplied by the existing isolated producer, never
//! constructed from request actor IDs/booleans. No raw SQL/domain writer here.
#![cfg(all(
    target_os = "linux",
    feature = "dev07-isolated-harness",
    debug_assertions
))]
#![allow(dead_code)] // Preparation helpers; removed when the single body is wired.

use genezis_runtime::{
    command_dispatch::{
        dispatcher::{
            CommitKnowledge, DispatchError, DispatchErrorCode, DispatchRequest, DispatchResponse,
            DispatchStage,
        },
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
        Err(error) => assert!(error.code() == expected, "exact refusal category"),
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
