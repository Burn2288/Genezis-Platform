//! DEV13 single connected functional journey, wired to actual S4 gateway.
//! No preseeded project/team, GUI action or execution claim from source alone.
#![cfg(all(
    target_os = "linux",
    feature = "dev07-isolated-harness",
    debug_assertions
))]
#![allow(dead_code)] // Reused accepted negative/regression helpers.
use genezis_runtime::{
    authority::model::{Action, Scope},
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
    project_team::isolated::{COMMAND, PeerSession, ProjectTeamHarness, ProjectTeamResponse},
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
#[derive(Clone)]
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
struct Reply {
    detail: Value,
    scope: String,
    receipt: String,
    version: u64,
    rotated: bool,
}
struct Factor {
    slot: usize,
    id: String,
    credential: &'static str,
}
fn project_scope(id: &str) -> Scope {
    Scope::Project {
        project_id: id.into(),
    }
}
fn operation(command: Value) -> DispatchRequest {
    let argument = checked(
        serde_json::to_string(&json!({"op":"project_team","command":command})),
        "workflow argument",
    );
    request(
        COMMAND,
        "1",
        checked(
            serde_json::to_vec(&json!({"request_id":"dev13-functional","argument":argument})),
            "workflow request",
        ),
    )
}
async fn workflow_call(
    h: &ProjectTeamHarness,
    f: &RestrictedFixtures,
    slot: usize,
    command: Value,
    peer: Option<usize>,
    old_cookie: Option<&str>,
) -> Result<ProjectTeamResponse, DispatchError> {
    let actor = &f.participants[slot];
    let peer = peer.map(|slot| {
        let p = &f.participants[slot];
        PeerSession {
            subject: checked(
                p.authority.verify_case(FixtureProbe::Valid),
                "current peer source",
            ),
            ingress: checked(p.authority.ingress(), "current peer ingress"),
            cookie_name: "__Host-dev10-access".into(),
            cookie_value: p.session.access.clone(),
        }
    });
    h.dispatch(
        operation(command),
        checked(
            actor.authority.verify_case(FixtureProbe::Valid),
            "current actor source",
        ),
        checked(actor.authority.ingress(), "current actor ingress"),
        "__Host-dev10-access",
        old_cookie.unwrap_or(&actor.session.access),
        connect().await,
        connect().await,
        resolver(),
        peer,
        tokio::time::Instant::now() + Duration::from_secs(20),
    )
    .await
}
fn cookie_binding(cookie: &str) -> (String, u64) {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    let raw = checked(URL_SAFE_NO_PAD.decode(cookie), "private credential frame");
    let v: Value = checked(serde_json::from_slice(&raw), "private credential encoding");
    (
        field_text(&v, "session_id"),
        v["credential_generation"]
            .as_u64()
            .expect("actual credential generation"),
    )
}
async fn success(
    h: &ProjectTeamHarness,
    f: &mut RestrictedFixtures,
    slot: usize,
    command: Value,
    peer: Option<usize>,
) -> Reply {
    let kind = command["kind"].as_str().unwrap_or("unknown").to_owned();
    let response = match workflow_call(h, f, slot, command, peer, None).await {
        Ok(v) => v,
        Err(e) => panic!("DEV13 {kind} slot{slot} refused {:?}", e.code()),
    };
    let wire = confirmed(response.response());
    let result = &wire["result"];
    let detail = checked(
        serde_json::from_str(&field_text(result, "detail")),
        "workflow detail",
    );
    let receipt = field_text(result, "receipt_id");
    let version = result["version"].as_u64().expect("aggregate version");
    assert!(version > 0, "actual persisted version");
    let scope = field_text(&wire, "scope_id");
    let (mut access, mut refresh, mut deliveries) = (String::new(), String::new(), 0);
    let rotated = response.deliver(|a, r| {
        access = private_cookie(a, "__Host-dev10-access=");
        refresh = private_cookie(r, "__Host-dev10-refresh=");
        deliveries += 1;
    });
    if rotated {
        assert!(deliveries == 1, "one receipt-gated rotation delivery");
        let session = &mut f.participants[slot].session;
        let before = cookie_binding(&session.access);
        let after = cookie_binding(&access);
        assert!(
            after.0 == session.session_id && before.0 == after.0 && after.1 > before.1,
            "real same-ID rotated credential generation"
        );
        assert!(
            access != session.access && refresh != session.refresh,
            "both credentials rotated"
        );
        session.access = access;
        session.refresh = refresh;
    } else {
        assert!(deliveries == 0, "ordinary response emits no credentials");
    }
    Reply {
        detail,
        scope,
        receipt,
        version,
        rotated,
    }
}
async fn status(h: &ProjectTeamHarness, f: &mut RestrictedFixtures, slot: usize) -> Reply {
    success(h, f, slot, json!({"kind":"status"}), None).await
}
async fn denied_workflow(
    h: &ProjectTeamHarness,
    f: &RestrictedFixtures,
    slot: usize,
    command: Value,
    peer: Option<usize>,
) {
    denied(
        workflow_call(h, f, slot, command, peer, None).await,
        DispatchErrorCode::Forbidden,
    );
}
async fn old_cookie_denied(
    h: &ProjectTeamHarness,
    f: &RestrictedFixtures,
    slot: usize,
    cookie: &str,
) {
    match workflow_call(h, f, slot, json!({"kind":"status"}), None, Some(cookie)).await {
        Ok(_) => panic!("old restricted credential accepted after promotion"),
        Err(e) => assert!(
            e.code() == DispatchErrorCode::TemporarilyUnavailable
                && e.commit_knowledge() == CommitKnowledge::NotAttempted
                && e.trace().handler_calls() == 0,
            "old credential cannot reach handler"
        ),
    }
}
fn assert_restricted(r: &Reply, factor_count: u64) {
    assert!(
        r.detail["session_purpose"] == "BOOTSTRAP_RESTRICTED"
            && r.detail["tenant_id"].is_null()
            && r.detail["factor_count"] == factor_count,
        "genuine restricted state and factor count"
    );
}
fn project_status<'a>(r: &'a Reply, id: &str) -> &'a Value {
    r.detail["projects"]
        .as_array()
        .expect("stored projects")
        .iter()
        .find(|p| p["project_id"].as_str() == Some(id))
        .expect("project persisted")
}
async fn assert_tenant(
    h: &ProjectTeamHarness,
    f: &mut RestrictedFixtures,
    slot: usize,
    project: &str,
) {
    // Same ORIGINAL signed provider+ingress authenticates the persisted rotated
    // Session. This proves identity/audience continuity, not an actor rewrite.
    let r = status(h, f, slot).await;
    assert!(
        r.detail["session_purpose"] == "STANDARD"
            && r.detail["tenant_id"] == project
            && r.scope == project,
        "actual authenticated TENANT Session"
    );
    assert!(
        project_status(&r, project)["status"] == "ACTIVE",
        "actual active project readback"
    );
}
async fn complete_factor(
    h: &ProjectTeamHarness,
    f: &mut RestrictedFixtures,
    slot: usize,
    start: &Reply,
    credential: &'static str,
) -> Factor {
    let r=success(h,f,slot,json!({"kind":"complete_factor","enrollment":field_text(&start.detail,"enrollment"),"challenge":field_text(&start.detail,"challenge"),"credential":credential}),None).await;
    assert!(
        !r.rotated && r.detail["tenant_authority"] == false,
        "enrollment alone cannot promote Session or grant tenant rights"
    );
    Factor {
        slot,
        id: field_text(&r.detail, "factor"),
        credential,
    }
}
async fn manage(
    h: &ProjectTeamHarness,
    f: &mut RestrictedFixtures,
    actor: &Factor,
    reviewer: &Factor,
    mutation: Value,
) -> Reply {
    let prepared = success(
        h,
        f,
        actor.slot,
        json!({"kind":"prepare","mutation":mutation}),
        Some(reviewer.slot),
    )
    .await;
    let approval = field_text(&prepared.detail, "approval");
    let proof=success(h,f,actor.slot,json!({"kind":"prove","challenge":field_text(&prepared.detail,"challenge"),"factor":actor.id,"credential":actor.credential}),None).await;
    let proof = field_text(&proof.detail, "proof");
    let approved=success(h,f,reviewer.slot,json!({"kind":"approve","approval":approval,"factor":reviewer.id,"credential":reviewer.credential}),None).await;
    assert!(
        approved.detail["status"] == "APPROVED",
        "genuine independent factor-backed approval"
    );
    success(
        h,
        f,
        actor.slot,
        json!({"kind":"mutate","mutation":mutation,"proof":proof,"approval":approval}),
        Some(reviewer.slot),
    )
    .await
}
fn team_mutation(mutation: Value) -> Value {
    json!({"domain":"team","mutation":mutation})
}
fn individual(mutation: Value) -> Value {
    json!({"domain":"individual","mutation":mutation})
}
fn grant_proposal(
    subject: &str,
    parent: &str,
    parent_version: u64,
    project: &str,
    actions: &[Action],
) -> Value {
    json!({"subject_id":subject,"parent_grant_id":parent,"expected_parent_version":parent_version,"scope":project_scope(project),"actions":actions,"delegable":false,"expires_at":null})
}
async fn team(h: &ProjectTeamHarness, f: &mut RestrictedFixtures, project: &str) -> Reply {
    success(h, f, 0, json!({"kind":"team","project_id":project}), None).await
}
fn member<'a>(r: &'a Reply, subject: &str) -> &'a Value {
    r.detail["members"]
        .as_array()
        .expect("saved team")
        .iter()
        .find(|m| m["subject_id"].as_str() == Some(subject))
        .expect("actual saved member")
}
async fn invite_and_accept(
    h: &ProjectTeamHarness,
    f: &mut RestrictedFixtures,
    project: &str,
    root: &str,
    recipient: usize,
    role: &str,
    actions: &[Action],
    owner: &Factor,
    control: &Factor,
    credential: &'static str,
) -> (Factor, String) {
    let before = status(h, f, recipient).await;
    assert_restricted(&before, 0);
    let subject = f.participants[recipient].session.subject_id.clone();
    let expires = checked(
        i64::try_from(
            checked(
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH),
                "fixture UTC",
            )
            .as_secs(),
        ),
        "fixture UTC range",
    ) + 180;
    let invitation = json!({"recipient_subject_id":subject,"project_id":project,"role":role,"scope":project_scope(project),"actions":actions,"delegable":false,"parent_grant_id":root,"expected_parent_version":1,"expires_at":expires,"recipient_audience":"dev10.fixture.bootstrap-a"});
    let issued = manage(
        h,
        f,
        owner,
        control,
        team_mutation(json!({"kind":"invite","invitation":invitation})),
    )
    .await;
    assert!(!issued.rotated, "invitation issue cannot promote recipient");
    let id = field_text(&issued.detail["change"], "invitation_id");
    let version = issued.detail["change"]["invitation_version"]
        .as_u64()
        .expect("invitation version");
    denied_workflow(
        h,
        f,
        recipient,
        json!({"kind":"team","project_id":project}),
        None,
    )
    .await;
    let start = success(
        h,
        f,
        recipient,
        json!({"kind":"begin_invited","invitation_id":id,"expected_version":version}),
        None,
    )
    .await;
    let factor = complete_factor(h, f, recipient, &start, credential).await;
    let enrolled = status(h, f, recipient).await;
    assert_restricted(&enrolled, 1);
    denied_workflow(
        h,
        f,
        recipient,
        json!({"kind":"act","action":Action::ProjectRead,"scope":project_scope(project)}),
        None,
    )
    .await;
    let prior = f.participants[recipient].session.clone();
    let accepted = manage(
        h,
        f,
        &factor,
        owner,
        team_mutation(json!({"kind":"accept","invitation_id":id,"expected_version":version})),
    )
    .await;
    assert!(
        accepted.rotated
            && accepted.detail["change"]["membership_id"]
                .as_str()
                .is_some(),
        "accept atomically creates membership and rotates real Session"
    );
    old_cookie_denied(h, f, recipient, &prior.access).await;
    assert!(
        f.participants[recipient].session.session_id == prior.session_id
            && f.participants[recipient].session.subject_id == prior.subject_id,
        "same original identity/Session retained"
    );
    assert_tenant(h, f, recipient, project).await;
    let saved = status(h, f, recipient).await;
    assert!(
        saved.detail["invitations"]
            .as_array()
            .expect("saved invitation")
            .iter()
            .any(|i| i["invitation_id"] == id
                && i["status"] == "ACCEPTED"
                && i["version"] == version + 1),
        "accepted invitation consumed and persisted"
    );
    (factor, field_text(&accepted.detail["change"], "grant_id"))
}
async fn project_team_scenario() {
    let mut fixtures = restricted_fixtures().await;
    let h = checked(
        ProjectTeamHarness::new(
            fixtures
                .participants
                .iter()
                .map(|p| Arc::clone(&p.nomination))
                .collect(),
        ),
        "actual project-team Registry",
    );
    let roster = h.roster();
    assert!(
        roster.target == fixtures.participants[0].session.subject_id
            && roster.reviewer_one == fixtures.participants[1].session.subject_id
            && roster.reviewer_two == fixtures.participants[2].session.subject_id
            && roster.invited == fixtures.participants[3].session.subject_id,
        "gateway roster from retained actual seals"
    );
    let empty = status(&h, &mut fixtures, 0).await;
    assert_restricted(&empty, 0);
    assert!(
        empty.detail["projects"]
            .as_array()
            .expect("empty projects")
            .is_empty()
            && empty.detail["invitations"]
                .as_array()
                .expect("empty invitations")
                .is_empty(),
        "workflow starts EMPTY, no prepared project/team"
    );
    let control_credential = "dev13-synthetic-control-possession";
    let control = success(
        &h,
        &mut fixtures,
        3,
        json!({"kind":"control_enroll","credential":control_credential}),
        Some(1),
    )
    .await;
    assert!(
        control.detail["tenant_authority"] == false && !control.rotated,
        "control factor grants no tenant authority"
    );
    let control = Factor {
        slot: 3,
        id: field_text(&control.detail, "factor"),
        credential: control_credential,
    };
    let staged = success(
        &h,
        &mut fixtures,
        0,
        json!({"kind":"create","name":"Synthetic first project"}),
        None,
    )
    .await;
    assert!(
        staged.detail["state"] == "STAGED"
            && staged.detail["tenant_authority"] == false
            && !staged.rotated,
        "create is STAGED only"
    );
    let project = field_text(&staged.detail, "project_id");
    let staged_status = status(&h, &mut fixtures, 0).await;
    assert_restricted(&staged_status, 0);
    assert!(
        project_status(&staged_status, &project)["status"] == "STAGED",
        "STAGED actually stored"
    );
    denied_workflow(
        &h,
        &fixtures,
        0,
        json!({"kind":"team","project_id":project}),
        None,
    )
    .await;
    let reviewed = success(
        &h,
        &mut fixtures,
        3,
        json!({"kind":"review_first","project_id":project}),
        Some(0),
    )
    .await;
    assert!(
        reviewed.detail["status"] == "FIRST_FACTOR_REVIEWED",
        "independent first-factor review"
    );
    let start = success(
        &h,
        &mut fixtures,
        0,
        json!({"kind":"begin_first","project_id":project}),
        None,
    )
    .await;
    let enrollment = field_text(&start.detail, "enrollment");
    let owner = complete_factor(
        &h,
        &mut fixtures,
        0,
        &start,
        "dev13-synthetic-owner-possession",
    )
    .await;
    let after_factor = status(&h, &mut fixtures, 0).await;
    assert_restricted(&after_factor, 1);
    assert!(
        project_status(&after_factor, &project)["status"] == "STAGED",
        "factor registration alone never activates project"
    );
    denied_workflow(
        &h,
        &fixtures,
        0,
        json!({"kind":"act","action":Action::ProjectRead,"scope":project_scope(&project)}),
        None,
    )
    .await;
    let preparation = success(
        &h,
        &mut fixtures,
        0,
        json!({"kind":"prepare_owner","project_id":project,"enrollment":enrollment}),
        Some(3),
    )
    .await;
    let approval = field_text(&preparation.detail, "approval");
    let proof=success(&h,&mut fixtures,0,json!({"kind":"prove_owner","project_id":project,"enrollment":enrollment,"challenge":field_text(&preparation.detail,"challenge"),"factor":owner.id,"credential":owner.credential}),None).await;
    let proof = field_text(&proof.detail, "proof");
    success(&h,&mut fixtures,3,json!({"kind":"approve","approval":approval,"factor":control.id,"credential":control.credential}),None).await;
    denied_workflow(&h,&fixtures,0,json!({"kind":"activate_owner","project_id":project,"enrollment":enrollment,"proof":null,"approval":approval}),Some(3)).await;
    let old_owner = fixtures.participants[0].session.clone();
    let active=success(&h,&mut fixtures,0,json!({"kind":"activate_owner","project_id":project,"enrollment":enrollment,"proof":proof,"approval":approval}),Some(3)).await;
    assert!(
        active.rotated
            && active.detail["status"] == "ACTIVE"
            && active.detail["session_transition"] == "ROTATED_SAME_ID",
        "real FIRST_OWNER promotion after commit"
    );
    let root = field_text(&active.detail, "root_grant_id");
    let owner_member = field_text(&active.detail, "membership_id");
    old_cookie_denied(&h, &fixtures, 0, &old_owner.access).await;
    assert_tenant(&h, &mut fixtures, 0, &project).await;
    let initial_team = team(&h, &mut fixtures, &project).await;
    assert!(
        initial_team.detail["members"]
            .as_array()
            .expect("owner team")
            .len()
            == 1
            && member(&initial_team, &old_owner.subject_id)["id"] == owner_member,
        "activation created sole owner, no prepared team"
    );
    criterion(2);
    let (admin, _admin_base_grant) = invite_and_accept(
        &h,
        &mut fixtures,
        &project,
        &root,
        1,
        "ADMIN",
        &[
            Action::ProjectRead,
            Action::TeamRead,
            Action::CapabilityDelegate,
        ],
        &owner,
        &control,
        "dev13-synthetic-admin-possession",
    )
    .await;
    let (moderator, mod_grant) = invite_and_accept(
        &h,
        &mut fixtures,
        &project,
        &root,
        2,
        "MODERATOR",
        &[Action::ProjectRead, Action::TeamRead],
        &owner,
        &control,
        "dev13-synthetic-mod-possession",
    )
    .await;
    criterion(3);
    criterion(4);
    let saved_team = team(&h, &mut fixtures, &project).await;
    let admin_subject = fixtures.participants[1].session.subject_id.clone();
    let mod_subject = fixtures.participants[2].session.subject_id.clone();
    assert!(
        saved_team.detail["members"]
            .as_array()
            .expect("team records")
            .len()
            == 3
            && member(&saved_team, &admin_subject)["role"] == "ADMIN"
            && member(&saved_team, &mod_subject)["role"] == "MODERATOR",
        "three real saved team members"
    );
    let admin_member = field_text(member(&saved_team, &admin_subject), "id");
    let admin_version = member(&saved_team, &admin_subject)["version"]
        .as_u64()
        .expect("member version");
    criterion(5);
    denied_workflow(
        &h,
        &fixtures,
        1,
        json!({"kind":"act","action":Action::AccessManage,"scope":project_scope(&project)}),
        None,
    )
    .await;
    let proposal = grant_proposal(&admin_subject, &root, 1, &project, &[Action::AccessManage]);
    let granted = manage(
        &h,
        &mut fixtures,
        &owner,
        &control,
        individual(json!({"kind":"issue","proposal":proposal})),
    )
    .await;
    let grant = field_text(&granted.detail["change"], "grant_id");
    assert!(
        granted.detail["change"]["grant_version"] == 1,
        "individual grant version1 persisted"
    );
    let changed=manage(&h,&mut fixtures,&owner,&control,individual(json!({"kind":"change","grant_id":grant,"expected_version":1,"proposal":grant_proposal(&admin_subject,&root,1,&project,&[Action::AccessManage,Action::ModerationRestrict])}))).await;
    assert!(
        changed.detail["change"]["grant_version"] == 2,
        "individual change version2"
    );
    criterion(6);
    let allowed = success(
        &h,
        &mut fixtures,
        1,
        json!({"kind":"act","action":Action::AccessManage,"scope":project_scope(&project)}),
        None,
    )
    .await;
    assert!(
        allowed.detail["status"] == "AUTHORIZED",
        "employee uses actually granted permission"
    );
    criterion(7);
    let invalid = individual(
        json!({"kind":"issue","proposal":grant_proposal(&mod_subject,&mod_grant,1,&project,&[Action::CapabilityDelegate])}),
    );
    denied_workflow(
        &h,
        &fixtures,
        moderator.slot,
        json!({"kind":"prepare","mutation":invalid}),
        Some(0),
    )
    .await;
    denied_workflow(&h,&fixtures,1,json!({"kind":"act","action":Action::TeamRead,"scope":project_scope("dev13.foreign.project")}),None).await;
    criterion(8);
    let revoked = manage(
        &h,
        &mut fixtures,
        &owner,
        &control,
        individual(json!({"kind":"revoke","grant_id":grant,"expected_version":2})),
    )
    .await;
    assert!(
        revoked.detail["change"]["grant_version"] == 3,
        "revoke version persisted"
    );
    denied_workflow(
        &h,
        &fixtures,
        1,
        json!({"kind":"act","action":Action::AccessManage,"scope":project_scope(&project)}),
        None,
    )
    .await;
    let excluded = manage(
        &h,
        &mut fixtures,
        &owner,
        &control,
        team_mutation(
            json!({"kind":"exclude","membership_id":admin_member,"expected_version":admin_version}),
        ),
    )
    .await;
    assert!(
        excluded.detail["change"]["membership_version"].as_u64() == Some(admin_version + 1),
        "actual exclusion member version advanced"
    );
    denied_workflow(
        &h,
        &fixtures,
        1,
        json!({"kind":"act","action":Action::TeamRead,"scope":project_scope(&project)}),
        None,
    )
    .await;
    criterion(9);
    let final_team = team(&h, &mut fixtures, &project).await;
    let records = final_team.detail["members"]
        .as_array()
        .expect("final saved team");
    assert!(
        records.len() == 2
            && !records.iter().any(|m| m["subject_id"] == admin_subject)
            && member(&final_team, &mod_subject)["status"] == "ACTIVE",
        "exclusion visible on fresh read; moderator retained"
    );
    denied_workflow(
        &h,
        &fixtures,
        3,
        json!({"kind":"act","action":Action::ProjectRead,"scope":project_scope(&project)}),
        None,
    )
    .await;
    let preserved = status(&h, &mut fixtures, 0).await;
    assert!(
        project_status(&preserved, &project)["status"] == "ACTIVE",
        "project remains durably active"
    );
    // Minimal touched regression is actual signed bootstrap/current Session,
    // factor/proof/independent approval, cookie rotation/old-cookie deny and same
    // eight-stage Registry/Dispatcher/UOW/audit receipt checks on every success.
    criterion(10);
}
