//! Additive real dispatcher integration; absent explicit cfg contributes no old names.
#![cfg(all(
    target_os = "linux",
    feature = "dev07-isolated-harness",
    debug_assertions,
    dev09_real_qualification
))]
use genezis_runtime::{
    command_dispatch::{
        dispatcher::{
            DispatchError, DispatchRequest, DispatchResponse,
            isolated::{
                FixtureHarness, FixturePolicyScenario, FixturePolicySource, FixtureSet,
                refusal_stage,
            },
        },
        registry::{CommandId, CommandKey, ContractManifest, ContractVersion},
    },
    postgres::{
        ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy,
        unit_of_work::isolated::FixtureFault,
    },
    secret_resolver::{SecretRef, SecretResolver},
};
use serde_json::{Value, json};
use std::{path::Path, time::Duration};
async fn connect(port: u16) -> PostgresConnection {
    let mut resolver = SecretResolver::open(Path::new("/run/dev08/secrets"), "1".parse().unwrap())
        .expect("fixed secret root");
    let secret = resolver
        .resolve(
            &SecretRef::parse(if port == 6543 {
                "file:///database_proxy?version=1"
            } else {
                "file:///database?version=1"
            })
            .unwrap(),
            &"1".parse().unwrap(),
        )
        .expect("resolved fixed credential");
    let target = PrimaryTarget::new("dev07-s1-db", port, "synthetic").unwrap();
    let tls = TlsPolicy::verify_full(&std::fs::read("/inputs/ca.pem").unwrap()).unwrap();
    PostgresConnection::connect(
        ConnectionParameters::from_resolved(&secret, &target, &tls).unwrap(),
    )
    .await
    .expect("accepted verify-full connection")
}

fn key(child: &str, version: &str) -> CommandKey {
    CommandKey::new(
        ContractManifest::V2,
        CommandId::parse_selector(child.to_owned()).expect("fixed selector"),
        ContractVersion::parse_selector(version).expect("exact logical version"),
    )
}
fn scenario(name: &str) -> FixturePolicyScenario {
    match name {
        "GrantedTenantA" => FixturePolicyScenario::GrantedTenantA,
        "GrantedOwnerA" => FixturePolicyScenario::GrantedOwnerA,
        "Denied" => FixturePolicyScenario::Denied,
        "Revoked" => FixturePolicyScenario::Revoked,
        "Expired" => FixturePolicyScenario::Expired,
        "MissingSource" => FixturePolicyScenario::MissingSource,
        "ForeignScope" => FixturePolicyScenario::ForeignScope,
        "ProductAttemptingOp" => FixturePolicyScenario::ProductAttemptingOp,
        "OpAttemptingProduct" => FixturePolicyScenario::OpAttemptingProduct,
        _ => panic!("unknown finite fixture scenario"),
    }
}
fn observe(result: Result<DispatchResponse, DispatchError>) -> Value {
    match result {
        Ok(v) => {
            json!({"outcome":"Success","commit_status":format!("{:?}",v.commit_knowledge()),"trace":v.trace().stages().map(|s|format!("{s:?}")).collect::<Vec<_>>(),"wire":serde_json::from_slice::<Value>(v.wire()).expect("actual checked JSON")})
        }
        Err(e) => {
            json!({"outcome":"Error","code":format!("{:?}",e.code()),"commit_status":format!("{:?}",e.commit_knowledge()),"trace":e.trace().stages().map(|s|format!("{s:?}")).collect::<Vec<_>>(),"refusal":format!("{:?}",refusal_stage(&e)),"debug":format!("{e:?}")})
        }
    }
}
async fn dispatch(
    h: &FixtureHarness,
    source: &FixturePolicySource,
    child: &str,
    version: &str,
    wire: Vec<u8>,
    proxy: bool,
) -> Value {
    let request = DispatchRequest::new(key(child, version), wire);
    let result = if child.starts_with("dev08.fixture.") {
        h.dispatch_mutation(
            request,
            source,
            connect(if proxy { 6543 } else { 5432 }).await,
            FixtureFault::None,
            tokio::time::Instant::now() + Duration::from_secs(15),
        )
        .await
    } else {
        h.dispatch_read(request, source).await
    };
    observe(result)
}
#[test]
#[ignore = "requires explicit DEV09 source-bound synthetic dispatcher and isolated PG"]
fn dev09_dispatch_real() {
    let spec: Value = serde_json::from_slice(
        &std::fs::read("/inputs/dev09-request.json").expect("private synthetic case"),
    )
    .expect("fixed JSON");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
  let h=FixtureHarness::new(FixtureSet::All).expect("actual compiled registrations");
  let source=FixturePolicySource::new(scenario(spec["scenario"].as_str().unwrap()));
  let mode=spec["mode"].as_str().unwrap();let child=spec["child"].as_str().unwrap();let version=spec["version"].as_str().unwrap();
  let mut observations=Vec::new();
  match mode {
   "registry-valid"=>observations.push(json!({"outcome":"RegistryValid","registered_count":h.registered_count()})),
   "dispatch"|"replay"|"payload-conflict"|"stale-cas"=>{
    let raw=spec["wire"].as_str().unwrap().as_bytes().to_vec();
    let first=dispatch(&h,&source,child,version,raw.clone(),spec["proxy"]==true).await;
    observations.push(first.clone());
    if mode!="dispatch" {
     let mut wire:Value=serde_json::from_slice(&raw).unwrap();
     let next_child=if mode=="stale-cas" {
      let record=first["wire"]["result"]["record_id"].as_str().expect("actual committed record");
      wire["input"]["target"]=json!(record);wire["input"]["value"]=json!(42);wire["idempotency_key"]=json!("dev09-stale-key");wire["expected_version"]=json!(2);"dev08.fixture.update.v1"
     }else{if mode=="payload-conflict"{wire["input"]["value"]=json!(42);}child};
     observations.push(dispatch(&h,&source,next_child,version,serde_json::to_vec(&wire).unwrap(),false).await);
    }
   },
   // These require the actual closed owner facade; never synthesize success.
   _=>panic!("finite owner boundary probe not published yet: {mode}"),
  }
  println!("DEV09_OBSERVATIONS {}",json!({"case_id":spec["case_id"],"requested_child":child,"requested_version":version,"observations":observations}));
 });
}
