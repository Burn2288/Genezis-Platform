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
                BindingProbe, FixtureHarness, FixturePolicyChange, FixturePolicyScenario,
                FixturePolicySource, FixtureSet, RegistryProbe, lookup_error, probe_binding,
                probe_registry, refusal_stage, selected_metadata,
            },
        },
        registry::{CommandId, CommandKey, ContractManifest, ContractVersion},
    },
    postgres::{ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy},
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
fn metadata(trace: &genezis_runtime::command_dispatch::dispatcher::DispatchTrace) -> Value {
    selected_metadata(trace).map_or(Value::Null,|m|json!({"child":m.command_id,"version":m.contract_version,"manifest":format!("{:?}",m.manifest),"generation":m.generation,"fingerprint":m.fingerprint,"request_schema":m.request_schema,"request_sha256":m.request_sha256.iter().map(|b|format!("{b:02x}")).collect::<String>(),"result_schema":m.result_schema,"result_sha256":m.result_sha256.iter().map(|b|format!("{b:02x}")).collect::<String>(),"error_schema":m.error_schema,"error_sha256":m.error_sha256.iter().map(|b|format!("{b:02x}")).collect::<String>(),"handler_id":m.handler_id,"owner":m.module_owner,"kind":format!("{:?}",m.kind),"lane":format!("{:?}",m.lane)}))
}
fn observe(result: Result<DispatchResponse, DispatchError>) -> Value {
    match result {
        Ok(v) => {
            json!({"outcome":"Success","commit_status":format!("{:?}",v.commit_knowledge()),"trace":v.trace().stages().map(|s|format!("{s:?}")).collect::<Vec<_>>(),"wire":serde_json::from_slice::<Value>(v.wire()).expect("actual checked JSON"),"handler_calls":v.trace().handler_calls(),"selected":metadata(v.trace())})
        }
        Err(e) => {
            json!({"outcome":"Error","code":format!("{:?}",e.code()),"commit_status":format!("{:?}",e.commit_knowledge()),"trace":e.trace().stages().map(|s|format!("{s:?}")).collect::<Vec<_>>(),"refusal":format!("{:?}",refusal_stage(&e)),"debug":format!("{e:?}"),"handler_calls":e.trace().handler_calls(),"selected":metadata(e.trace()),"lookup_error":lookup_error(&e).map(|k|format!("{k:?}"))})
        }
    }
}
fn registry_probe(case: RegistryProbe) -> Value {
    let p = probe_registry(case).expect("actual finite Registry probe");
    json!({"error":p.error.map(|e|format!("{e:?}")),"before":{"fingerprint":p.before_fingerprint,"generation":p.before_generation,"count":p.before_count},"after":{"fingerprint":p.after_fingerprint,"generation":p.after_generation,"count":p.after_count},"held_generation":p.held_generation,"held_count":p.held_count})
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
        let source=std::sync::Arc::new(FixturePolicySource::new(scenario(spec["scenario"].as_str().unwrap())));
        let mode=spec["mode"].as_str().unwrap();let child=spec["child"].as_str().unwrap();let version=spec["version"].as_str().unwrap();
        let raw=spec["wire"].as_str().unwrap().as_bytes().to_vec();
        let revoke_worker=if mode=="confirmed-revoke" {
            let retained=std::sync::Arc::clone(&source);
            Some(std::thread::spawn(move||{
                let until=std::time::Instant::now()+Duration::from_secs(25);
                while !Path::new("/tools/control/revoke").exists(){assert!(std::time::Instant::now()<until);std::thread::sleep(Duration::from_millis(10));}
                retained.transition(FixturePolicyChange::Revoke).expect("finite revoke only");
                std::fs::write("/evidence/revoked.ready",b"REVOKED\n").unwrap();
            }))
        }else{None};
        let mut observations=Vec::new();
        match mode {
            "registry-valid"=>observations.push(json!({"outcome":"RegistryValid","registered_count":h.registered_count(),"fingerprint":h.fingerprint(),"generation":h.generation()})),
            "duplicate"=>observations.push(json!({"outcome":"RegistryConflict","probe":registry_probe(RegistryProbe::DuplicateCandidate)})),
            "atomic-generation"=>observations.push(json!({"outcome":"GenerationChecked","stale":registry_probe(RegistryProbe::StaleActivation),"activation":registry_probe(RegistryProbe::ActivateExtension)})),
            "reserved-lanes"=>observations.push(json!({"outcome":"ReservedLanesDenied","probes":[registry_probe(RegistryProbe::ReservedProduct),registry_probe(RegistryProbe::ReservedPrivate),registry_probe(RegistryProbe::ReservedSecret)]})),
            "input-mismatch"|"descriptor-mismatch"=>{
                let p=probe_binding(if mode=="input-mismatch"{BindingProbe::DifferentInput}else{BindingProbe::DifferentDescriptor}).expect("sealed finite binding probe");
                observations.push(json!({"outcome":"PolicyBoundaryChecked","error":format!("{:?}",p.error),"handler_calls":p.handler_calls}));
            },
            "post-admit-revoke"|"old-snapshot-revoke"=>{
                let error=h.dispatch_read_after_admission_change(DispatchRequest::new(key(child,version),raw),&source,FixturePolicyChange::Revoke).await.expect_err("current revoke denies");
                let actual=observe(Err(error));let actual_calls=actual["handler_calls"].clone();
                observations.push(json!({"outcome":"PolicyBoundaryChecked","dispatch":actual,"handler_calls":actual_calls}));
            },
            "extension-composition"=>{
                let before=FixtureHarness::new(FixtureSet::EchoOnly).unwrap();let after=FixtureHarness::new(FixtureSet::EchoAndExtension).unwrap();
                let old_echo=dispatch(&before,&source,"dev09.fixture.echo.v1",version,raw.clone(),false).await;
                let missing=dispatch(&before,&source,"dev09.fixture.extension.v1",version,raw.clone(),false).await;
                let new_echo=dispatch(&after,&source,"dev09.fixture.echo.v1",version,raw.clone(),false).await;
                let extension=dispatch(&after,&source,"dev09.fixture.extension.v1",version,raw,false).await;
                observations.push(json!({"outcome":"ExtensionChecked","before_fingerprint":before.fingerprint(),"after_fingerprint":after.fingerprint(),"before_count":before.registered_count(),"after_count":after.registered_count(),"old_echo":old_echo,"missing":missing,"new_echo":new_echo,"extension":extension}));
            },
            "error-redaction"=>{
                let request=DispatchRequest::new(key(child,version),br#"{"request_id":"DEV09_PRIVATE_CANARY","scope_id":"fixture-tenant-a","input":{"text":null}}"#.to_vec());
                let error=h.dispatch_read(request,&source).await.unwrap_err();let display=format!("{error} {error:?}");assert!(!display.contains("DEV09_PRIVATE_CANARY"));
                observations.push(json!({"outcome":"RedactionChecked","dispatch":observe(Err(error)),"display":display}));
            },
            "dispatch"|"confirmed-revoke"|"replay"|"ack-replay"|"payload-conflict"|"stale-cas"|"update-success"=>{
                let initial_child=if mode=="update-success"{"dev08.fixture.create.v1"}else{child};
                let first=dispatch(&h,&source,initial_child,version,raw.clone(),spec["proxy"]==true).await;
                observations.push(first.clone());
                if mode!="dispatch"&&mode!="confirmed-revoke" {
                    if spec["pause_before_group"]==2 {
                        std::fs::write(format!("/evidence/{}-phase-2.ready",spec["case_id"].as_str().unwrap()),b"READY\n").unwrap();
                        let until=std::time::Instant::now()+Duration::from_secs(20);
                        while !Path::new("/tools/control/release-2").exists(){assert!(std::time::Instant::now()<until);std::thread::sleep(Duration::from_millis(20));}
                    }
                    let mut wire:Value=serde_json::from_slice(&raw).unwrap();
                    let next_child=if mode=="stale-cas"||mode=="update-success" {
                        let record=first["wire"]["result"]["record_id"].as_str().expect("actual committed record");
                        wire["input"]["target"]=json!(record);wire["input"]["value"]=json!(42);wire["idempotency_key"]=json!(if mode=="stale-cas"{"dev09-stale-key"}else{"dev09-update-key"});wire["expected_version"]=json!(if mode=="stale-cas"{2}else{1});"dev08.fixture.update.v1"
                    }else{if mode=="payload-conflict"{wire["input"]["value"]=json!(42);}child};
                    observations.push(dispatch(&h,&source,next_child,version,serde_json::to_vec(&wire).unwrap(),false).await);
                }
            },
            _=>panic!("unknown finite scenario"),
        }
        if let Some(worker)=revoke_worker{worker.join().expect("actual source transition worker");}
        println!("DEV09_OBSERVATIONS {}",json!({"case_id":spec["case_id"],"requested_child":child,"requested_version":version,"observations":observations}));
    });
}
