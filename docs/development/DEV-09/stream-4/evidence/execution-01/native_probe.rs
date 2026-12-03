use genezis_runtime::{postgres::{ConnectionParameters,PostgresConnection,PrimaryTarget,TlsPolicy,unit_of_work::{CommitStatus,isolated::FixtureFault}},secret_resolver::{SecretResolver,SecretRef},command_dispatch::{dispatcher::{DispatchRequest,isolated::{FixtureHarness,FixtureSet,FixturePolicySource,FixturePolicyScenario}},registry::{CommandKey,CommandId,ContractManifest,ContractVersion}}};
use std::{path::Path,time::Duration};
fn request(child:&str,wire:serde_json::Value)->DispatchRequest{DispatchRequest::new(CommandKey::new(ContractManifest::V2,CommandId::parse_selector(child.to_owned()).unwrap(),ContractVersion::parse_selector("1").unwrap()),serde_json::to_vec(&wire).unwrap())}
async fn connect()->PostgresConnection {
 let mut r=SecretResolver::open(Path::new("/run/dev08-secrets"),"1".parse().unwrap()).unwrap();let value=r.resolve(&SecretRef::parse("file:///database?version=1").unwrap(),&"1".parse().unwrap()).unwrap();
 let target=PrimaryTarget::new("dev09-s4-db",5432,"postgres").unwrap();let tls=TlsPolicy::verify_full(&std::fs::read("/ca.crt").unwrap()).unwrap();PostgresConnection::connect(ConnectionParameters::from_resolved(&value,&target,&tls).unwrap()).await.unwrap()
}
#[tokio::main(flavor="current_thread")]
async fn main(){
 let mode=std::env::args().nth(1).unwrap();let harness=FixtureHarness::new(FixtureSet::All).unwrap();assert_eq!(harness.registered_count(),4);let source=FixturePolicySource::new(FixturePolicyScenario::GrantedTenantA);
 if mode=="read-extension"{
  let wire=serde_json::json!({"request_id":"r","scope_id":"fixture-tenant-a","input":{"text":"я🙂"}});
  let echo=harness.dispatch_read(request("dev09.fixture.echo.v1",wire.clone()),&source).await.unwrap();let extension=harness.dispatch_read(request("dev09.fixture.extension.v1",wire),&source).await.unwrap();
  let echo:serde_json::Value=serde_json::from_slice(echo.wire()).unwrap();let extension:serde_json::Value=serde_json::from_slice(extension.wire()).unwrap();assert_eq!(echo["result"],serde_json::json!({"echo":"я🙂"}));assert_eq!(extension["result"],serde_json::json!({"length":2}));println!("READ_EXTENSION_SAME_DISPATCHER_DISTINCT_CALLBACK");return;
 }
 let key=if mode=="replay"{"success"}else{mode.as_str()};let wire=serde_json::json!({"request_id":"r","scope_id":"fixture-tenant-a","idempotency_key":format!("dev09-s4-{key}"),"expected_version":1,"input":{"value":7}});
 let fault=match mode.as_str(){"rollback"=>FixtureFault::RollbackAfterMutation,"drop-obligation"=>FixtureFault::DropObligationBeforeCommit,_=>FixtureFault::None};
 let result=harness.dispatch_mutation(request("dev08.fixture.create.v1",wire),&source,connect().await,fault,tokio::time::Instant::now()+Duration::from_secs(30)).await;
 match(mode.as_str(),result){
  ("success"|"replay",Ok(v))=>{assert_eq!(v.commit_knowledge(),CommitStatus::Confirmed);let value:serde_json::Value=serde_json::from_slice(v.wire()).unwrap();assert_eq!(value["result"]["replay"],mode=="replay");assert_eq!(value["result"]["version"],1);println!("ORIGINAL_RECEIPT:{}:{}",value["result"]["receipt_id"],value["result"]["record_id"]);},
  ("commit-rejected",Err(e))=>{assert_eq!(e.commit_knowledge(),CommitStatus::Rejected);println!("DEFERRED_COMMIT_REJECTED_NO_SUCCESS");},
  ("rollback"|"drop-obligation"|"audit-failure",Err(e))=>{assert_eq!(e.commit_knowledge(),CommitStatus::NotAttempted);println!("MUTATION_FAILED_CLOSED:{:?}",e.code());},
  (_,Err(e))=>panic!("fixed dispatch error: {e:?}"),_=>panic!("unexpected dispatch outcome"),
 }
}
