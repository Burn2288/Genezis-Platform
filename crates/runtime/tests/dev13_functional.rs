//! DEV13 S5 early scaffold. NO preseeded project/team and NO execution claim.
//! Accepted real TLS/Session/receipt/cookie helpers only. S4 must provide the
//! callable restricted-nomination -> STAGED -> factor/proof/approval activation
//! with persisted genuine TENANT Session before this single body can be run.
#![cfg(all(
    target_os = "linux",
    feature = "dev07-isolated-harness",
    debug_assertions
))]
#![allow(dead_code)] // Early scaffold; removed/reduced after actual API wiring.
use genezis_runtime::{
    command_dispatch::{
        dispatcher::{
            CommitKnowledge, DispatchError, DispatchErrorCode, DispatchRequest, DispatchResponse,
            DispatchStage,
        },
        registry::{CommandId, CommandKey, ContractManifest, ContractVersion},
    },
    identity::{
        audience::{
            BoundBootstrapSubject,
            isolated::{FixtureAuthority, FixtureProbe},
        },
        isolated::{SessionHarness, SessionResponse},
    },
    postgres::{ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy},
    secret_resolver::{SecretRef, SecretResolver},
};
use serde_json::{Value, json};
use std::{path::Path, sync::Arc, time::Duration};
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
    println!("DEV13_CRITERION_{number:02}=PASS");
}

// Deliberately no Debug/Serialize on private credentials or fixture collection.
struct ClientSession {
    subject_id: String,
    session_id: String,
    receipt_id: String,
    version: u64,
    access: String,
    refresh: String,
}
struct RestrictedFixture {
    authority: FixtureAuthority,
    nomination: Arc<BoundBootstrapSubject>,
    session: ClientSession,
}
struct RestrictedFixtures {
    participants: [RestrictedFixture; 4],
}
impl RestrictedFixtures {
    fn new(participants: [RestrictedFixture; 4]) -> Self {
        for (index, left) in participants.iter().enumerate() {
            for right in &participants[index + 1..] {
                assert!(
                    left.session.subject_id != right.session.subject_id
                        && left.session.session_id != right.session.session_id
                        && left.session.access != right.session.access,
                    "four distinct genuine bootstrap identities/Sessions"
                );
                assert!(
                    !Arc::ptr_eq(&left.nomination, &right.nomination),
                    "distinct genuine nomination seals"
                );
            }
        }
        Self { participants }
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
fn consume_restricted_session(response: SessionResponse) -> ClientSession {
    let wire = confirmed(response.response());
    // Existing bootstrap output scope is the actually reserved InternalIdentity,
    // not the future project. Project ID must come from real create/status later.
    let subject_id = field_text(&wire, "scope_id");
    let session_id = field_text(&wire["result"], "session_id");
    let receipt_id = field_text(&wire["result"], "receipt_id");
    let version = wire["result"]["version"]
        .as_u64()
        .expect("actual Session version");
    assert!(version > 0, "positive actual Session version");
    let (mut access, mut refresh, mut deliveries) = (String::new(), String::new(), 0);
    response.deliver(|a, r| {
        access = private_cookie(a, "__Host-dev10-access=");
        refresh = private_cookie(r, "__Host-dev10-refresh=");
        deliveries += 1;
    });
    assert!(
        deliveries == 1,
        "receipt-gated private bootstrap credential delivery"
    );
    ClientSession {
        subject_id,
        session_id,
        receipt_id,
        version,
        access,
        refresh,
    }
}
async fn establish_restricted_fixture(harness: &SessionHarness, slot: u8) -> RestrictedFixture {
    let authority = checked(
        FixtureAuthority::dev13_participant(slot),
        "finite same-audience participant",
    );
    let subject = checked(
        authority.verify_case(FixtureProbe::Valid),
        "signed current bootstrap source",
    );
    let nomination = Arc::new(checked(
        authority.bind_bootstrap(checked(
            authority.reserve_bootstrap(subject),
            "real independent reservation",
        )),
        "real final bound nomination",
    ));
    let wire = checked(
        serde_json::to_vec(
            &json!({"request_id":"dev13-fixture","idempotency_key":format!("dev13-bootstrap-{slot}")}),
        ),
        "bootstrap request encoding",
    );
    let response = checked(
        harness
            .dispatch_bootstrap_shared(
                request("dev10.fixture.bootstrap.consume.v1", "1", wire),
                Arc::clone(&nomination),
                checked(authority.ingress(), "current bootstrap ingress"),
                connect().await,
                connect().await,
                resolver(),
                tokio::time::Instant::now() + Duration::from_secs(20),
            )
            .await,
        "real shared bootstrap Session",
    );
    let session = consume_restricted_session(response);
    // Keep THIS Arc after real once-only bootstrap issuance for S4's gateway;
    // never reconstruct a BoundBootstrapSubject from returned IDs or HTTP JSON.
    RestrictedFixture {
        authority,
        nomination,
        session,
    }
}
async fn restricted_fixtures() -> RestrictedFixtures {
    let harness = checked(SessionHarness::new(), "existing bootstrap Registry");
    RestrictedFixtures::new([
        establish_restricted_fixture(&harness, 0).await,
        establish_restricted_fixture(&harness, 1).await,
        establish_restricted_fixture(&harness, 2).await,
        establish_restricted_fixture(&harness, 3).await,
    ])
}

#[test]
#[ignore = "requires stable complete DEV13 callable composition, real TLS PG and explicit S5 runner"]
fn dev13_functional() {
    let worker = checked(
        std::thread::Builder::new()
            .name("dev13-functional-worker".into())
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                let rt = checked(
                    tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build(),
                    "test runtime",
                );
                rt.block_on(Box::pin(project_team_scenario()));
            }),
        "functional worker",
    );
    checked(worker.join(), "functional scenario failed");
}
async fn project_team_scenario() {
    // Required actual assertions once S1/S4 publish callable APIs:
    // EMPTY stored project/team -> nominated BOOTSTRAP_RESTRICTED Session;
    // create STAGED without owner authority -> independent first-factor review;
    // enroll alone leaves STAGED/no membership -> FIRST_OWNER exact fresh proof
    // and independent approval -> ACTIVE + persisted owner grant/membership;
    // usable genuine TENANT Session, same internal identity/factor audience;
    // owner invites addressed Admin/Moderator -> zero-factor enroll only;
    // guarded acceptance consumes invite and creates saved memberships/grants;
    // saved team read -> protected individual grant/change -> employee action;
    // excessive delegation/cross-project denial -> exclusion/revoke -> DENIED;
    // new-connection durability and minimal current Session/MFA/authority/UOW.
    // Never call DEV12 initialize/prepared project/team fixture as a substitute.
    // No PASS marker or successful return on this incomplete/records-only seam.
    panic!("DEV13 actual project/team activation facade not wired: NOT_RUN");
}
