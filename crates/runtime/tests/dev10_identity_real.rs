//! S5 owned finite SAME Registry consumer. Partial cases; no complete DEV10 claim.
#![cfg(all(
    target_os = "linux",
    feature = "dev07-isolated-harness",
    debug_assertions,
    dev10_real_qualification
))]
use genezis_runtime::{
    command_dispatch::{
        dispatcher::{DispatchErrorCode, DispatchRequest, DispatchStage},
        registry::{CommandId, CommandKey, ContractManifest, ContractVersion},
    },
    identity::{
        audience::isolated::{FixtureAuthority, FixtureChange, FixtureProbe, FixtureProfile},
        isolated::SessionHarness,
    },
    postgres::{
        ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy,
        unit_of_work::CommitStatus,
    },
    secret_resolver::{SecretRef, SecretResolver},
};
use serde_json::{Value, json};
use std::{path::Path, time::Duration};
fn fixed<T, E>(v: Result<T, E>, label: &str) -> T {
    v.unwrap_or_else(|_| panic!("{label}"))
}
async fn connect() -> PostgresConnection {
    connect_at(false).await
}
async fn connect_at(proxy: bool) -> PostgresConnection {
    let mut resolver = fixed(
        SecretResolver::open(Path::new("/run/dev10-secrets"), fixed("1".parse(), "epoch")),
        "resolver",
    );
    let secret = fixed(
        resolver.resolve(
            &fixed(
                SecretRef::parse(if proxy {
                    "file:///database_proxy?version=1"
                } else {
                    "file:///database?version=1"
                }),
                "ref",
            ),
            &fixed("1".parse(), "epoch"),
        ),
        "credential",
    );
    let target = fixed(
        PrimaryTarget::new("dev10-s4-db", if proxy { 6543 } else { 5432 }, "postgres"),
        "target",
    );
    let tls = fixed(
        TlsPolicy::verify_full(&fixed(std::fs::read("/ca.crt"), "CA")),
        "trust",
    );
    fixed(
        PostgresConnection::connect(fixed(
            ConnectionParameters::from_resolved(&secret, &target, &tls),
            "parameters",
        ))
        .await,
        "connection",
    )
}
fn cookie_ok(v: &str, name: &str) -> bool {
    v.starts_with(name)
        && v.contains("; Secure")
        && v.contains("; HttpOnly")
        && v.contains("; SameSite=Strict")
        && v.contains("; Path=/")
}
#[test]
#[ignore = "requires explicit S5 isolated case driver and real TLS PostgreSQL; never skip to success"]
fn dev10_identity_real() {
    let uid = runtime_uid();
    assert!(uid == 10001, "isolated runtime UID");
    let case = fixed(std::env::var("DEV10_CASE"), "explicit case missing");
    if case.starts_with("subject-") || case == "production-subject-unavailable" {
        subject_gate(&case);
        println!("DEV10_S5_PROVIDER_GATE_OBSERVED");
        return;
    }
    if matches!(
        case.as_str(),
        "identity-exact-reuse" | "bootstrap-binding-conflict"
    ) {
        let rt = fixed(
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build(),
            "runtime",
        );
        rt.block_on(identity_binding_case(&case));
        println!("DEV10_S5_IDENTITY_BINDING_OBSERVED");
        return;
    }
    if case.starts_with("refresh-") {
        let rt = fixed(
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build(),
            "runtime",
        );
        rt.block_on(refresh_lifecycle(&case));
        println!("DEV10_S5_REFRESH_CASE_OBSERVED");
        return;
    }
    if case.starts_with("revoke-") {
        let rt = fixed(
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build(),
            "runtime",
        );
        rt.block_on(revoke_lifecycle(&case));
        println!("DEV10_S5_LIFECYCLE_CASE_OBSERVED");
        return;
    }
    let (bootstrap, wire, child, version, expected) = match case.as_str() {
        "bootstrap-establish" => (
            true,
            br#"{"request_id":"s5-native","idempotency_key":"s5-once"}"#.to_vec(),
            "dev10.fixture.bootstrap.consume.v1",
            "1",
            None,
        ),
        "application-establish" => (
            false,
            br#"{"request_id":"s5-native","idempotency_key":"s5-once"}"#.to_vec(),
            "dev10.fixture.session.establish.v1",
            "1",
            None,
        ),
        "bootstrap-extra-uid" => (
            true,
            br#"{"request_id":"s5-native","idempotency_key":"s5-once","uid":"forged"}"#.to_vec(),
            "dev10.fixture.bootstrap.consume.v1",
            "1",
            Some(DispatchErrorCode::InvalidRequest),
        ),
        "application-extra-audience" => (
            false,
            br#"{"request_id":"s5-native","idempotency_key":"s5-once","audience":"forged"}"#
                .to_vec(),
            "dev10.fixture.session.establish.v1",
            "1",
            Some(DispatchErrorCode::InvalidRequest),
        ),
        "application-duplicate-key" => (
            false,
            br#"{"request_id":"s5-native","request_id":"duplicate","idempotency_key":"s5-once"}"#
                .to_vec(),
            "dev10.fixture.session.establish.v1",
            "1",
            Some(DispatchErrorCode::InvalidRequest),
        ),
        "application-version-mismatch" => (
            false,
            br#"{"request_id":"s5-native","idempotency_key":"s5-once"}"#.to_vec(),
            "dev10.fixture.session.establish.v1",
            "2",
            Some(DispatchErrorCode::NotFound),
        ),
        "application-bootstrap-selector" => (
            false,
            br#"{"request_id":"s5-native","idempotency_key":"s5-once"}"#.to_vec(),
            "dev10.fixture.bootstrap.consume.v1",
            "1",
            Some(DispatchErrorCode::Forbidden),
        ),
        "bootstrap-application-selector" => (
            true,
            br#"{"request_id":"s5-native","idempotency_key":"s5-once"}"#.to_vec(),
            "dev10.fixture.session.establish.v1",
            "1",
            Some(DispatchErrorCode::Forbidden),
        ),
        "application-revoked-source" => (
            false,
            br#"{"request_id":"s5-native","idempotency_key":"s5-once"}"#.to_vec(),
            "dev10.fixture.session.establish.v1",
            "1",
            Some(DispatchErrorCode::TemporarilyUnavailable),
        ),
        _ => panic!("unknown finite S5 case"),
    };
    let rt = fixed(
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build(),
        "runtime",
    );
    rt.block_on(async {
  let authority=fixed(FixtureAuthority::new(if bootstrap {FixtureProfile::IndependentBootstrapA}else{FixtureProfile::ApplicationTenantA}),"sealed producer");
  let subject=fixed(authority.verify_case(FixtureProbe::Valid),"verified subject");
  let ingress=fixed(authority.ingress(),"sealed ingress");
  let request=DispatchRequest::new(CommandKey::new(ContractManifest::V2,fixed(CommandId::parse_selector(child.to_owned()),"child"),fixed(ContractVersion::parse_selector(version),"version")),wire);
  let resolver=fixed(SecretResolver::open(Path::new("/run/dev10-secrets"),fixed("1".parse(),"epoch")),"resolver");
  let harness=fixed(SessionHarness::new(),"Registry");
  let deadline=tokio::time::Instant::now()+Duration::from_secs(20);
  let result=if bootstrap {
   let bound=fixed(authority.bind_bootstrap(fixed(authority.reserve_bootstrap(subject),"reservation")),"bound final");
   harness.dispatch_bootstrap(request,bound,ingress,connect().await,connect().await,resolver,deadline).await
  }else{
   if case=="application-revoked-source" {fixed(authority.transition(FixtureChange::Revoke),"actual source revoke");}
   harness.dispatch_application(request,subject,ingress,connect().await,connect().await,resolver,deadline).await
  };
  let facts=if let Some(code)=expected {
   let error=match result {Ok(_)=>panic!("negative unexpectedly delivered response"),Err(e)=>e};
   assert!(error.code()==code,"unexpected closed error classification");
   assert!(error.trace().handler_calls()==0,"denial entered handler");
   assert!(error.commit_knowledge()==CommitStatus::NotAttempted,"denial attempted commit");
   json!({"case":case,"runtime_uid":runtime_uid(),"outcome":"DENIED","code":format!("{:?}",error.code()),"handler_calls":error.trace().handler_calls(),"commit":"NotAttempted","delivery_count":0,"stages":error.trace().stages().map(|s|format!("{s:?}")).collect::<Vec<_>>()})
  }else{
   let response=fixed(result,"positive Registry dispatch");let public=response.response();
   assert!(public.commit_knowledge()==CommitStatus::Confirmed,"commit not confirmed");
   assert!(public.trace().handler_calls()==1,"handler count");
   assert!(public.trace().stages().any(|s|s==DispatchStage::OutputChecked),"output gate");
   let private_wire:Value=fixed(serde_json::from_slice(public.wire()),"closed response JSON");
   assert!(private_wire["request_id"]=="s5-native" && private_wire["result"]["version"]==1,"private result shape");
   let stages=public.trace().stages().map(|s|format!("{s:?}")).collect::<Vec<_>>();
   // This private bind-mount is excluded from all public artifact paths.
   fixed(std::fs::write("/private/response.json",fixed(serde_json::to_vec(&private_wire),"private codec")),"private response transfer");
   let mut count=0;response.deliver(|a,r|{assert!(cookie_ok(a,"__Host-dev10-access=")&&cookie_ok(r,"__Host-dev10-refresh="),"cookie prerequisites");count+=1;});
   assert!(count==1,"delivery count");
   json!({"case":case,"runtime_uid":runtime_uid(),"outcome":"CONFIRMED","code":Value::Null,"handler_calls":1,"commit":"Confirmed","delivery_count":count,"cookie_attributes_checked":true,"stages":stages})
  };
  fixed(std::fs::write("/private/driver-facts.json",fixed(serde_json::to_vec(&facts),"fact codec")),"fact transfer");
 });
    println!("DEV10_S5_FINITE_REGISTRY_CASE_OBSERVED");
}

fn runtime_uid() -> u32 {
    let status = fixed(std::fs::read_to_string("/proc/self/status"), "process UID");
    let value = status
        .lines()
        .find(|line| line.starts_with("Uid:"))
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or_else(|| panic!("process UID field"));
    fixed(value.parse(), "numeric UID")
}
fn save_private(name: &str, value: &Value) {
    fixed(
        std::fs::write(
            format!("/private/{name}.json"),
            fixed(serde_json::to_vec(value), "private codec"),
        ),
        "private output",
    );
}
fn checkpoint(name: &str, wire: &Value) {
    save_private(&format!("{name}-wire"), wire);
    fixed(
        std::fs::write("/private/phase.tmp", name.as_bytes()),
        "phase",
    );
    fixed(
        std::fs::rename("/private/phase.tmp", "/private/phase"),
        "phase publish",
    );
    let until = std::time::Instant::now() + Duration::from_secs(60);
    loop {
        if std::fs::read_to_string("/private/ack").is_ok_and(|v| v == name) {
            break;
        }
        assert!(
            std::time::Instant::now() < until,
            "private observer acknowledgement timeout"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}
fn request(child: &str, version: &str, wire: Vec<u8>) -> DispatchRequest {
    DispatchRequest::new(
        CommandKey::new(
            ContractManifest::V2,
            fixed(CommandId::parse_selector(child.to_owned()), "child"),
            fixed(ContractVersion::parse_selector(version), "version"),
        ),
        wire,
    )
}
fn resolver() -> SecretResolver {
    fixed(
        SecretResolver::open(Path::new("/run/dev10-secrets"), fixed("1".parse(), "epoch")),
        "resolver",
    )
}
fn response_facts(
    response: &genezis_runtime::command_dispatch::dispatcher::DispatchResponse,
) -> Value {
    json!({"outcome":"CONFIRMED","code":Value::Null,"commit":format!("{:?}",response.commit_knowledge()),"handler_calls":response.trace().handler_calls(),"stages":response.trace().stages().map(|s|format!("{s:?}")).collect::<Vec<_>>()})
}
fn forged_frame(value: &str) -> String {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    let mut bytes = fixed(URL_SAFE_NO_PAD.decode(value), "private frame codec");
    let needle = b"\"secret\":\"";
    let at = bytes
        .windows(needle.len())
        .position(|v| v == needle)
        .unwrap_or_else(|| panic!("private frame shape"))
        + needle.len();
    bytes[at] = if bytes[at] == b'A' { b'B' } else { b'A' };
    URL_SAFE_NO_PAD.encode(bytes)
}
async fn revoke_lifecycle(case: &str) {
    let expected = match case {
        "revoke-confirmed" | "revoke-already-revoked" => None,
        "revoke-lost-ack" => Some(DispatchErrorCode::TemporarilyUnavailable),
        "revoke-schema-extra" => Some(DispatchErrorCode::InvalidRequest),
        "revoke-audit-failure" => Some(DispatchErrorCode::AuditUnavailable),
        "revoke-terminal-row-fence" | "revoke-identity-epoch-fence" | "revoke-commit-rejected" => {
            Some(DispatchErrorCode::TemporarilyUnavailable)
        }
        "revoke-version-mismatch" => Some(DispatchErrorCode::NotFound),
        "revoke-wrong-purpose"
        | "revoke-forged-secret"
        | "revoke-wrong-cookie-name"
        | "revoke-foreign-selector"
        | "revoke-expired-access"
        | "revoke-source-revoked" => Some(DispatchErrorCode::TemporarilyUnavailable),
        _ => panic!("unknown finite lifecycle case"),
    };
    let authority = fixed(
        FixtureAuthority::new(FixtureProfile::ApplicationTenantA),
        "sealed source",
    );
    let harness = fixed(SessionHarness::new(), "Registry");
    let setup = fixed(
        harness
            .dispatch_application(
                request(
                    "dev10.fixture.session.establish.v1",
                    "1",
                    br#"{"request_id":"s5-native","idempotency_key":"s5-once"}"#.to_vec(),
                ),
                fixed(authority.verify_case(FixtureProbe::Valid), "subject"),
                fixed(authority.ingress(), "ingress"),
                connect().await,
                connect().await,
                resolver(),
                tokio::time::Instant::now() + Duration::from_secs(20),
            )
            .await,
        "lifecycle establish",
    );
    let setup_wire: Value = fixed(
        serde_json::from_slice(setup.response().wire()),
        "setup wire",
    );
    let mut setup_facts = response_facts(setup.response());
    setup_facts["case"] = json!("application-establish");
    setup_facts["runtime_uid"] = json!(runtime_uid());
    setup_facts["delivery_count"] = json!(1);
    setup_facts["cookie_attributes_checked"] = json!(true);
    let mut access = String::new();
    let mut refresh = String::new();
    let mut delivered = 0;
    setup.deliver(|a, r| {
        assert!(
            cookie_ok(a, "__Host-dev10-access=") && cookie_ok(r, "__Host-dev10-refresh="),
            "cookie prerequisites"
        );
        access = a
            .split(';')
            .next()
            .and_then(|v| v.split_once('='))
            .unwrap_or_else(|| panic!("access shape"))
            .1
            .to_owned();
        refresh = r
            .split(';')
            .next()
            .and_then(|v| v.split_once('='))
            .unwrap_or_else(|| panic!("refresh shape"))
            .1
            .to_owned();
        delivered += 1;
    });
    assert!(delivered == 1, "setup delivery");
    checkpoint("setup", &setup_wire);
    let cookie = match case {
        "revoke-wrong-purpose" => refresh,
        "revoke-forged-secret" => forged_frame(&access),
        _ => access.clone(),
    };
    let child = if case == "revoke-foreign-selector" {
        "dev10.fixture.session.establish.v1"
    } else {
        "dev10.fixture.session.revoke.v1"
    };
    let version = if case == "revoke-version-mismatch" {
        "2"
    } else {
        "1"
    };
    let wire = if case == "revoke-schema-extra" {
        br#"{"request_id":"s5-revoke","idempotency_key":"s5-revoke","scope":"forged"}"#.to_vec()
    } else {
        br#"{"request_id":"s5-revoke","idempotency_key":"s5-revoke"}"#.to_vec()
    };
    let name = if case == "revoke-wrong-cookie-name" {
        "__Host-dev10-refresh"
    } else {
        "__Host-dev10-access"
    };
    let subject = fixed(
        authority.verify_case(FixtureProbe::Valid),
        "current subject",
    );
    let ingress = fixed(authority.ingress(), "current ingress");
    if case == "revoke-source-revoked" {
        fixed(
            authority.transition(FixtureChange::Revoke),
            "actual issuer revoke",
        );
    }
    let result = harness
        .dispatch_revoke(
            request(child, version, wire),
            subject,
            ingress,
            name,
            &cookie,
            connect_at(case == "revoke-lost-ack").await,
            resolver(),
            tokio::time::Instant::now() + Duration::from_secs(20),
        )
        .await;
    let mut result_facts;
    if let Some(code) = expected {
        let error = match result {
            Ok(_) => panic!("negative lifecycle admitted"),
            Err(e) => e,
        };
        save_private(
            "failed-observation",
            &json!({"code":format!("{:?}",error.code()),"handler_calls":error.trace().handler_calls(),"commit":format!("{:?}",error.commit_knowledge())}),
        );
        assert!(error.code() == code, "lifecycle classification");
        let entered = matches!(
            case,
            "revoke-audit-failure"
                | "revoke-terminal-row-fence"
                | "revoke-identity-epoch-fence"
                | "revoke-commit-rejected"
                | "revoke-lost-ack"
        );
        let expected_commit = if case == "revoke-lost-ack" {
            CommitStatus::NotConfirmed
        } else if case == "revoke-commit-rejected" {
            CommitStatus::Rejected
        } else {
            CommitStatus::NotAttempted
        };
        assert!(
            error.trace().handler_calls() == u64::from(entered)
                && error.commit_knowledge() == expected_commit,
            "denied lifecycle execution/commit"
        );
        result_facts = json!({"outcome":"DENIED","code":format!("{:?}",error.code()),"commit":format!("{:?}",error.commit_knowledge()),"handler_calls":error.trace().handler_calls(),"stages":error.trace().stages().map(|s|format!("{s:?}")).collect::<Vec<_>>()});
        save_private("response", &Value::Null);
    } else {
        let response = fixed(result, "lifecycle revoke");
        assert!(
            response.commit_knowledge() == CommitStatus::Confirmed
                && response.trace().handler_calls() == 1,
            "revoke commit/admit"
        );
        result_facts = response_facts(&response);
        let wire: Value = fixed(serde_json::from_slice(response.wire()), "revoke wire");
        save_private("response", &wire);
        if case == "revoke-already-revoked" {
            checkpoint("revoked", &wire);
            let again = harness
                .dispatch_revoke(
                    request(
                        "dev10.fixture.session.revoke.v1",
                        "1",
                        br#"{"request_id":"s5-again","idempotency_key":"s5-again"}"#.to_vec(),
                    ),
                    fixed(authority.verify_case(FixtureProbe::Valid), "subject"),
                    fixed(authority.ingress(), "ingress"),
                    "__Host-dev10-access",
                    &access,
                    connect().await,
                    resolver(),
                    tokio::time::Instant::now() + Duration::from_secs(20),
                )
                .await;
            let error = match again {
                Ok(_) => panic!("revoked credential admitted"),
                Err(e) => e,
            };
            assert!(
                error.trace().handler_calls() == 0
                    && error.commit_knowledge() == CommitStatus::NotAttempted,
                "revoked handler/commit"
            );
            result_facts["again"] = json!({"code":format!("{:?}",error.code()),"handler_calls":error.trace().handler_calls(),"commit":"NotAttempted"});
        }
    }
    result_facts["delivery_count"] = json!(0);
    save_private(
        "driver-facts",
        &json!({"case":case,"runtime_uid":runtime_uid(),"setup":setup_facts,"operation":result_facts}),
    );
}

async fn refresh_call(
    h: &SessionHarness,
    a: &FixtureAuthority,
    key: &str,
    name: &str,
    cookie: &str,
    extra: bool,
) -> Result<
    genezis_runtime::identity::isolated::RefreshResponse,
    genezis_runtime::command_dispatch::dispatcher::DispatchError,
> {
    let mut wire = json!({"request_id":"s5-refresh","idempotency_key":key});
    if extra {
        wire["audience"] = json!("forged");
    }
    h.dispatch_refresh(
        request(
            "dev10.fixture.session.refresh.v1",
            "1",
            fixed(serde_json::to_vec(&wire), "closed request"),
        ),
        fixed(a.verify_case(FixtureProbe::Valid), "subject"),
        fixed(a.ingress(), "ingress"),
        name,
        cookie,
        connect_at(
            name == "__Host-dev10-refresh"
                && std::env::var("DEV10_CASE").is_ok_and(|v| v == "refresh-lost-ack"),
        )
        .await,
        connect().await,
        resolver(),
        tokio::time::Instant::now() + Duration::from_secs(20),
    )
    .await
}
fn consume_refresh(
    response: genezis_runtime::identity::isolated::RefreshResponse,
    expected: &str,
) -> (Value, Value, String, String) {
    let wire: Value = fixed(
        serde_json::from_slice(response.response().wire()),
        "refresh wire",
    );
    assert!(wire["result"]["outcome"] == expected, "refresh outcome");
    let mut facts = response_facts(response.response());
    let mut access = String::new();
    let mut refresh = String::new();
    let mut count = 0;
    let delivered = response.deliver(|a, r| {
        assert!(
            cookie_ok(a, "__Host-dev10-access=") && cookie_ok(r, "__Host-dev10-refresh="),
            "refresh cookie prerequisites"
        );
        access = a
            .split(';')
            .next()
            .and_then(|v| v.split_once('='))
            .unwrap_or_else(|| panic!("access shape"))
            .1
            .to_owned();
        refresh = r
            .split(';')
            .next()
            .and_then(|v| v.split_once('='))
            .unwrap_or_else(|| panic!("refresh shape"))
            .1
            .to_owned();
        count += 1;
    });
    assert!(
        delivered == (expected == "ROTATED") && count == usize::from(expected == "ROTATED"),
        "refresh private delivery disposition"
    );
    facts["delivery_count"] = json!(count);
    facts["delivery_return"] = json!(delivered);
    facts["cookie_attributes_checked"] = json!(expected == "ROTATED");
    (facts, wire, access, refresh)
}
fn denied_facts<T>(
    result: Result<T, genezis_runtime::command_dispatch::dispatcher::DispatchError>,
    code: DispatchErrorCode,
    calls: u64,
    commit: CommitStatus,
) -> Value {
    let error = match result {
        Ok(_) => panic!("negative lifecycle admitted"),
        Err(e) => e,
    };
    save_private(
        "failed-observation",
        &json!({"code":format!("{:?}",error.code()),"handler_calls":error.trace().handler_calls(),"commit":format!("{:?}",error.commit_knowledge())}),
    );
    assert!(
        error.code() == code
            && error.trace().handler_calls() == calls
            && error.commit_knowledge() == commit,
        "actual lifecycle refusal/commit"
    );
    json!({"outcome":"DENIED","code":format!("{:?}",error.code()),"handler_calls":error.trace().handler_calls(),"commit":format!("{:?}",error.commit_knowledge()),"delivery_count":0,"stages":error.trace().stages().map(|s|format!("{s:?}")).collect::<Vec<_>>()})
}
async fn refresh_lifecycle(case: &str) {
    let initial_error = match case {
        "refresh-access-purpose"
        | "refresh-forged-current"
        | "refresh-wrong-cookie-name"
        | "refresh-bootstrap-denied" => Some((
            DispatchErrorCode::TemporarilyUnavailable,
            0,
            CommitStatus::NotAttempted,
        )),
        "refresh-schema-extra" => Some((
            DispatchErrorCode::InvalidRequest,
            0,
            CommitStatus::NotAttempted,
        )),
        "refresh-lost-ack" => Some((
            DispatchErrorCode::TemporarilyUnavailable,
            1,
            CommitStatus::NotConfirmed,
        )),
        "refresh-audit-failure" => Some((
            DispatchErrorCode::AuditUnavailable,
            1,
            CommitStatus::NotAttempted,
        )),
        "refresh-commit-rejected" => Some((
            DispatchErrorCode::TemporarilyUnavailable,
            1,
            CommitStatus::Rejected,
        )),
        "refresh-terminal-row-fence" => Some((
            DispatchErrorCode::TemporarilyUnavailable,
            1,
            CommitStatus::NotAttempted,
        )),
        "refresh-rotate"
        | "refresh-replay"
        | "refresh-reuse"
        | "refresh-expired-access-reuse"
        | "refresh-forged-old"
        | "refresh-expired-access-forged-old"
        | "refresh-old-access-denied"
        | "refresh-new-access-audit-rollback" => None,
        _ => panic!("unknown finite refresh case"),
    };
    let bootstrap = case == "refresh-bootstrap-denied";
    let authority = fixed(
        FixtureAuthority::new(if bootstrap {
            FixtureProfile::IndependentBootstrapA
        } else {
            FixtureProfile::ApplicationTenantA
        }),
        "sealed producer",
    );
    let h = fixed(SessionHarness::new(), "Registry");
    let subject = fixed(authority.verify_case(FixtureProbe::Valid), "subject");
    let ingress = fixed(authority.ingress(), "ingress");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    let setup = if bootstrap {
        let bound = fixed(
            authority.bind_bootstrap(fixed(authority.reserve_bootstrap(subject), "reservation")),
            "final proof",
        );
        fixed(
            h.dispatch_bootstrap(
                request(
                    "dev10.fixture.bootstrap.consume.v1",
                    "1",
                    br#"{"request_id":"s5-native","idempotency_key":"s5-once"}"#.to_vec(),
                ),
                bound,
                ingress,
                connect().await,
                connect().await,
                resolver(),
                deadline,
            )
            .await,
            "bootstrap setup",
        )
    } else {
        fixed(
            h.dispatch_application(
                request(
                    "dev10.fixture.session.establish.v1",
                    "1",
                    br#"{"request_id":"s5-native","idempotency_key":"s5-once"}"#.to_vec(),
                ),
                subject,
                ingress,
                connect().await,
                connect().await,
                resolver(),
                deadline,
            )
            .await,
            "Member setup",
        )
    };
    let setup_wire: Value = fixed(
        serde_json::from_slice(setup.response().wire()),
        "setup wire",
    );
    let mut sf = response_facts(setup.response());
    sf["case"] = json!(if bootstrap {
        "bootstrap-establish"
    } else {
        "application-establish"
    });
    sf["runtime_uid"] = json!(runtime_uid());
    sf["delivery_count"] = json!(1);
    sf["cookie_attributes_checked"] = json!(true);
    let mut access = String::new();
    let mut refresh = String::new();
    let mut count = 0;
    setup.deliver(|a, r| {
        assert!(
            cookie_ok(a, "__Host-dev10-access=") && cookie_ok(r, "__Host-dev10-refresh="),
            "setup cookie prerequisites"
        );
        access = a
            .split(';')
            .next()
            .and_then(|v| v.split_once('='))
            .unwrap_or_else(|| panic!("access shape"))
            .1
            .to_owned();
        refresh = r
            .split(';')
            .next()
            .and_then(|v| v.split_once('='))
            .unwrap_or_else(|| panic!("refresh shape"))
            .1
            .to_owned();
        count += 1;
    });
    assert!(count == 1, "setup delivery");
    checkpoint("setup", &setup_wire);
    let input = match case {
        "refresh-access-purpose" => access.clone(),
        "refresh-forged-current" => forged_frame(&refresh),
        _ => refresh.clone(),
    };
    let name = if case == "refresh-wrong-cookie-name" {
        "__Host-dev10-access"
    } else {
        "__Host-dev10-refresh"
    };
    let first = refresh_call(
        &h,
        &authority,
        "s5-refresh",
        name,
        &input,
        case == "refresh-schema-extra",
    )
    .await;
    if let Some((code, calls, commit)) = initial_error {
        let fact = denied_facts(first, code, calls, commit);
        save_private("response", &Value::Null);
        save_private(
            "driver-facts",
            &json!({"case":case,"runtime_uid":runtime_uid(),"setup":sf,"operation":fact}),
        );
        return;
    }
    let (first_facts, first_wire, new_access, _new_refresh) =
        consume_refresh(fixed(first, "current refresh"), "ROTATED");
    if case == "refresh-rotate" {
        save_private("response", &first_wire);
        save_private(
            "driver-facts",
            &json!({"case":case,"runtime_uid":runtime_uid(),"setup":sf,"first":first_facts}),
        );
        return;
    }
    checkpoint("refreshed", &first_wire);
    let (op, wire) = if matches!(
        case,
        "refresh-old-access-denied" | "refresh-new-access-audit-rollback"
    ) {
        let value = if case == "refresh-old-access-denied" {
            &access
        } else {
            &new_access
        };
        let result = h
            .dispatch_revoke(
                request(
                    "dev10.fixture.session.revoke.v1",
                    "1",
                    br#"{"request_id":"s5-after-refresh","idempotency_key":"s5-after-refresh"}"#
                        .to_vec(),
                ),
                fixed(authority.verify_case(FixtureProbe::Valid), "subject"),
                fixed(authority.ingress(), "ingress"),
                "__Host-dev10-access",
                value,
                connect().await,
                resolver(),
                tokio::time::Instant::now() + Duration::from_secs(20),
            )
            .await;
        (
            denied_facts(
                result,
                if case == "refresh-old-access-denied" {
                    DispatchErrorCode::TemporarilyUnavailable
                } else {
                    DispatchErrorCode::AuditUnavailable
                },
                u64::from(case == "refresh-new-access-audit-rollback"),
                CommitStatus::NotAttempted,
            ),
            Value::Null,
        )
    } else {
        let forged = matches!(
            case,
            "refresh-forged-old" | "refresh-expired-access-forged-old"
        );
        let input = if forged {
            forged_frame(&refresh)
        } else {
            refresh
        };
        let key = if case == "refresh-replay" {
            "s5-refresh"
        } else {
            "s5-reuse"
        };
        let result = refresh_call(&h, &authority, key, "__Host-dev10-refresh", &input, false).await;
        if forged {
            (
                denied_facts(
                    result,
                    DispatchErrorCode::TemporarilyUnavailable,
                    0,
                    CommitStatus::NotAttempted,
                ),
                Value::Null,
            )
        } else {
            let (fact, wire, _, _) = consume_refresh(
                fixed(result, "consumed refresh disposition"),
                if case == "refresh-replay" {
                    "REPLAY"
                } else {
                    "REVOKED"
                },
            );
            (fact, wire)
        }
    };
    save_private("response", &wire);
    save_private(
        "driver-facts",
        &json!({"case":case,"runtime_uid":runtime_uid(),"setup":sf,"first":first_facts,"operation":op}),
    );
}

fn subject_gate(case: &str) {
    if case == "production-subject-unavailable" {
        assert!(
            genezis_runtime::identity::audience::require_production_subject_source().is_err(),
            "unavailable production source admitted"
        );
    } else {
        let probe = match case {
            "subject-unverified-signature" => FixtureProbe::TamperedSignature,
            "subject-wrong-audience" => FixtureProbe::WrongAudience,
            "subject-wrong-issuer" => FixtureProbe::WrongIssuer,
            "subject-wrong-nonce" => FixtureProbe::WrongNonce,
            "subject-expired" => FixtureProbe::Expired,
            "subject-op-realm" => FixtureProbe::OpRealm,
            "subject-missing-producer" => FixtureProbe::MissingProducer,
            "subject-wrong-purpose" => FixtureProbe::WrongPurpose,
            _ => panic!("unknown finite provider gate"),
        };
        let authority = fixed(
            FixtureAuthority::new(FixtureProfile::ApplicationTenantA),
            "isolated signed issuer",
        );
        assert!(
            authority.verify_case(probe).is_err(),
            "invalid signed/current source minted a subject"
        );
    }
    save_private(
        "driver-facts",
        &json!({"case":case,"runtime_uid":runtime_uid(),"gate":"ACTUAL_S2_SUBJECT_PRODUCER","rejected":true}),
    );
}
async fn establish_binding(
    h: &SessionHarness,
    a: &FixtureAuthority,
    bootstrap: bool,
    key: &str,
) -> genezis_runtime::identity::isolated::SessionResponse {
    let wire = fixed(
        serde_json::to_vec(&json!({"request_id":"s5-native","idempotency_key":key})),
        "closed request",
    );
    let subject = fixed(a.verify_case(FixtureProbe::Valid), "subject");
    let ingress = fixed(a.ingress(), "ingress");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    if bootstrap {
        let bound = fixed(
            a.bind_bootstrap(fixed(a.reserve_bootstrap(subject), "reservation")),
            "final bound",
        );
        fixed(
            h.dispatch_bootstrap(
                request("dev10.fixture.bootstrap.consume.v1", "1", wire),
                bound,
                ingress,
                connect().await,
                connect().await,
                resolver(),
                deadline,
            )
            .await,
            "bootstrap binding setup",
        )
    } else {
        fixed(
            h.dispatch_application(
                request("dev10.fixture.session.establish.v1", "1", wire),
                subject,
                ingress,
                connect().await,
                connect().await,
                resolver(),
                deadline,
            )
            .await,
            "application binding",
        )
    }
}
fn consume_establish(
    response: genezis_runtime::identity::isolated::SessionResponse,
    bootstrap: bool,
) -> (Value, Value) {
    let wire: Value = fixed(
        serde_json::from_slice(response.response().wire()),
        "establish wire",
    );
    let mut facts = response_facts(response.response());
    facts["case"] = json!(if bootstrap {
        "bootstrap-establish"
    } else {
        "application-establish"
    });
    facts["runtime_uid"] = json!(runtime_uid());
    let mut count = 0;
    response.deliver(|a, r| {
        assert!(
            cookie_ok(a, "__Host-dev10-access=") && cookie_ok(r, "__Host-dev10-refresh="),
            "cookie prerequisites"
        );
        count += 1;
    });
    assert!(count == 1, "private establish delivery");
    facts["delivery_count"] = json!(count);
    facts["cookie_attributes_checked"] = json!(true);
    (facts, wire)
}
async fn identity_binding_case(case: &str) {
    let bootstrap = case == "bootstrap-binding-conflict";
    let profile = if bootstrap {
        FixtureProfile::IndependentBootstrapA
    } else {
        FixtureProfile::ApplicationTenantA
    };
    let authority = fixed(FixtureAuthority::new(profile), "sealed source");
    let h = fixed(SessionHarness::new(), "Registry");
    let (setup_facts, setup_wire) = consume_establish(
        establish_binding(&h, &authority, bootstrap, "s5-once").await,
        bootstrap,
    );
    checkpoint("setup", &setup_wire);
    if !bootstrap {
        let (facts, wire) = consume_establish(
            establish_binding(&h, &authority, false, "s5-second-session").await,
            false,
        );
        save_private("response", &wire);
        save_private(
            "driver-facts",
            &json!({"case":case,"runtime_uid":runtime_uid(),"setup":setup_facts,"operation":facts}),
        );
    } else {
        let other = fixed(FixtureAuthority::new(profile), "independent final source");
        let subject = fixed(other.verify_case(FixtureProbe::Valid), "subject");
        let bound = fixed(
            other.bind_bootstrap(fixed(other.reserve_bootstrap(subject), "other reservation")),
            "other valid final",
        );
        let result = h
            .dispatch_bootstrap(
                request(
                    "dev10.fixture.bootstrap.consume.v1",
                    "1",
                    br#"{"request_id":"s5-native","idempotency_key":"s5-conflict"}"#.to_vec(),
                ),
                bound,
                fixed(other.ingress(), "ingress"),
                connect().await,
                connect().await,
                resolver(),
                tokio::time::Instant::now() + Duration::from_secs(20),
            )
            .await;
        let facts = denied_facts(
            result,
            DispatchErrorCode::TemporarilyUnavailable,
            1,
            CommitStatus::NotAttempted,
        );
        save_private("response", &Value::Null);
        save_private(
            "driver-facts",
            &json!({"case":case,"runtime_uid":runtime_uid(),"setup":setup_facts,"operation":facts}),
        );
    }
}
