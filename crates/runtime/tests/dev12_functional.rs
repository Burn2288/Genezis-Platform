//! S5 DEV12 scaffold reusing accepted DEV11 TLS/Session/peer/UOW helpers.
//! NOT RUN. Actual initialize/status/act + strong factor preparation are wired;
//! protected management remains fail-closed until the actual S2/S4 path exists.
#![allow(dead_code)] // Early scaffold only; no test execution claim.
#![cfg(all(
    target_os = "linux",
    feature = "dev07-isolated-harness",
    debug_assertions
))]

use genezis_runtime::{
    authority::{
        isolated::{AuthorityHarness, COMMAND},
        model::{Action, Scope},
    },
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
    println!("DEV12_CRITERION_{number:02}=PASS");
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
        mfa_request("dev12-functional", operation),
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
#[ignore = "requires complete composed DEV12 callable facade and isolated PG runner"]
fn dev12_functional() {
    let worker = checked(
        std::thread::Builder::new()
            .name("dev12-functional-worker".into())
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                let rt = checked(
                    tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build(),
                    "test runtime",
                );
                rt.block_on(Box::pin(authority_scenario()));
            }),
        "functional worker",
    );
    checked(worker.join(), "functional scenario failed");
}
const PROJECT_A: &str = "dev10.fixture.tenant.a";
const PROJECT_B: &str = "dev12.fixture.project.b";
const RESOURCE_A: &str = "dev12.fixture.resource.a";
const RESOURCE_B: &str = "dev12.fixture.resource.b";
fn project(id: &str) -> Scope {
    Scope::Project {
        project_id: id.into(),
    }
}
fn resource(project: &str, id: &str) -> Scope {
    Scope::Resource {
        project_id: project.into(),
        resource_id: id.into(),
    }
}
fn authority_request(command: Value) -> DispatchRequest {
    let argument = checked(
        serde_json::to_string(&json!({"op":"authority","command":command})),
        "authority command encoding",
    );
    request(
        COMMAND,
        "1",
        checked(
            serde_json::to_vec(&json!({"request_id":"dev12-functional","argument":argument})),
            "authority request",
        ),
    )
}
async fn authority_call(
    h: &AuthorityHarness,
    a: &FixtureAuthority,
    session: &ClientSession,
    command: Value,
    peer: Option<(&FixtureAuthority, &ClientSession)>,
) -> Result<DispatchResponse, DispatchError> {
    let peer = peer.map(|(authority, session)| PeerSession {
        subject: checked(
            authority.verify_case(FixtureProbe::Valid),
            "authority peer source",
        ),
        ingress: checked(authority.ingress(), "authority peer ingress"),
        cookie_name: "__Host-dev10-access".into(),
        cookie_value: session.access.clone(),
    });
    h.dispatch_with_peer(
        authority_request(command),
        checked(
            a.verify_case(FixtureProbe::Valid),
            "authority current source",
        ),
        checked(a.ingress(), "authority current ingress"),
        "__Host-dev10-access",
        &session.access,
        connect().await,
        resolver(),
        peer,
        tokio::time::Instant::now() + Duration::from_secs(20),
    )
    .await
}
async fn authority_success(
    h: &AuthorityHarness,
    a: &FixtureAuthority,
    session: &ClientSession,
    command: Value,
) -> Value {
    let response = checked(
        authority_call(h, a, session, command, None).await,
        "authority operation denied",
    );
    let wire = confirmed(&response);
    let mut result = wire["result"].clone();
    assert!(
        result["version"].as_u64().is_some_and(|v| v > 0),
        "durable aggregate version"
    );
    field_text(&result, "receipt_id");
    result["detail"] = checked(
        serde_json::from_str(&field_text(&result, "detail")),
        "authority detail",
    );
    result
}
async fn authority_status(
    h: &AuthorityHarness,
    owner_source: &FixtureAuthority,
    owner: &ClientSession,
) -> Value {
    authority_success(
        h,
        owner_source,
        owner,
        json!({"kind":"status","project_id":PROJECT_A}),
    )
    .await
}
fn authority_version(result: &Value) -> u64 {
    result["detail"]["state_version"]
        .as_u64()
        .expect("authority state version")
}
fn act(action: Action, scope: Scope) -> Value {
    json!({"kind":"act","action":action,"scope":scope})
}
async fn denied_authority_unchanged(
    h: &AuthorityHarness,
    owner_source: &FixtureAuthority,
    owner: &ClientSession,
    actor_source: &FixtureAuthority,
    actor: &ClientSession,
    command: Value,
) {
    let before = authority_status(h, owner_source, owner).await;
    denied(
        authority_call(h, actor_source, actor, command, None).await,
        DispatchErrorCode::Forbidden,
    );
    let after = authority_status(h, owner_source, owner).await;
    assert!(
        before["detail"] == after["detail"],
        "denial leaves actual authority state/grants unchanged"
    );
}
async fn first_factor(
    mfa: &MfaHarness,
    source: &FixtureAuthority,
    session: &ClientSession,
    reviewer_source: &FixtureAuthority,
    reviewer: &ClientSession,
    credential: &str,
) -> String {
    success(mfa, source, session, json!({"op":"nominate"}), None).await;
    success(
        mfa,
        reviewer_source,
        reviewer,
        json!({"op":"approve_first"}),
        None,
    )
    .await;
    let start = success(mfa, source, session, json!({"op":"begin_first"}), None).await;
    enrollment(mfa, source, session, &start, credential).await
}
async fn authority_scenario() {
    let sources: Vec<_> = (0..4)
        .map(|slot| {
            checked(
                FixtureAuthority::dev11_participant(slot),
                "finite participant",
            )
        })
        .collect();
    let sessions = checked(SessionHarness::new(), "existing Session Registry");
    let fixtures = FixtureSet::new(
        establish_fixture(&sessions, &sources[0], false, "dev12-owner").await,
        establish_fixture(&sessions, &sources[1], false, "dev12-admin").await,
        establish_fixture(&sessions, &sources[2], false, "dev12-moderator").await,
        establish_fixture(&sessions, &sources[3], false, "dev12-member").await,
    );
    let roster = roster_from_actual_sessions(&fixtures).await;
    let authority = checked(AuthorityHarness::new(roster.clone()), "authority Registry");
    let mfa = checked(MfaHarness::new(roster), "existing MFA Registry");
    let (owner_source, owner) = (&sources[0], &fixtures.target);
    let (admin_source, admin) = (&sources[1], &fixtures.reviewer_one);
    let (moderator_source, moderator) = (&sources[2], &fixtures.reviewer_two);
    let (member_source, member) = (&sources[3], &fixtures.invited);
    let initialized = authority_success(
        &authority,
        owner_source,
        owner,
        json!({"kind":"initialize"}),
    )
    .await;
    assert!(
        initialized["detail"]["status"] == "SYNTHETIC_FIXTURES_INITIALIZED",
        "explicit fixture state stored"
    );
    let state = authority_status(&authority, owner_source, owner).await;
    assert!(
        state["detail"]["role"] == "OWNER",
        "current stored owner membership"
    );
    let roles: std::collections::BTreeSet<_> = state["detail"]["memberships"]
        .as_array()
        .expect("stored memberships")
        .iter()
        .map(|m| field_text(m, "role"))
        .collect();
    assert!(
        roles
            == ["OWNER", "ADMIN", "MODERATOR", "MEMBER"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
        "four persisted role labels, not caller authority"
    );
    let admin_read = authority_success(
        &authority,
        admin_source,
        admin,
        act(Action::TeamRead, project(PROJECT_A)),
    )
    .await;
    assert!(
        admin_read["detail"]["status"] == "AUTHORIZED" && admin_read["detail"]["role"] == "ADMIN",
        "admin current granted action"
    );
    let moderated = authority_success(
        &authority,
        moderator_source,
        moderator,
        act(Action::ModerationRestrict, resource(PROJECT_A, RESOURCE_A)),
    )
    .await;
    assert!(
        moderated["detail"]["role"] == "MODERATOR"
            && authority_version(&moderated) == authority_version(&state) + 1,
        "moderator actual resource/state version mutation"
    );
    let persisted = authority_status(&authority, owner_source, owner).await;
    assert!(
        authority_version(&persisted) == authority_version(&moderated),
        "moderator mutation visible on new connection"
    );
    denied_authority_unchanged(
        &authority,
        owner_source,
        owner,
        member_source,
        member,
        act(Action::TeamRead, project(PROJECT_A)),
    )
    .await;
    denied_authority_unchanged(
        &authority,
        owner_source,
        owner,
        admin_source,
        admin,
        act(Action::ProjectRead, project(PROJECT_B)),
    )
    .await;
    denied_authority_unchanged(
        &authority,
        owner_source,
        owner,
        moderator_source,
        moderator,
        act(Action::ModerationRestrict, resource(PROJECT_B, RESOURCE_B)),
    )
    .await;
    // Missing action remains denied even with an otherwise valid Admin role.
    denied_authority_unchanged(
        &authority,
        owner_source,
        owner,
        admin_source,
        admin,
        act(Action::AccessManage, project(PROJECT_A)),
    )
    .await;
    // Prepare genuine strong factors for the protected management flow. These
    // do not grant any authority and do not consume a made-up confirmation bool.
    let owner_credential = "dev12-synthetic-owner-possession";
    let admin_credential = "dev12-synthetic-reviewer-possession";
    let _owner_factor = first_factor(
        &mfa,
        owner_source,
        owner,
        admin_source,
        admin,
        owner_credential,
    )
    .await;
    let _reviewer_factor = first_factor(
        &mfa,
        admin_source,
        admin,
        moderator_source,
        moderator,
        admin_credential,
    )
    .await;
    let unchanged = authority_status(&authority, owner_source, owner).await;
    assert!(
        unchanged["detail"] == persisted["detail"],
        "MFA enrollment cannot change authority grants"
    );
    // S2 grant apply + S4 exact-intent prepare/prove/approve/commit are pending.
    // No PASS markers or overall success until actual protected mutation,
    // limited delegation, self-escalation denial, revoke-next-action and durable
    // grant readback/minimum regression are wired through that real integration.
    panic!("DEV12 protected management facade not wired: NOT_RUN");
}
