//! S5 owned finite SAME Registry consumer. Partial cases; no complete DEV10 claim.
#![cfg(all(target_os = "linux", feature = "dev07-isolated-harness", debug_assertions, dev10_real_qualification))]
use genezis_runtime::{
    command_dispatch::{dispatcher::{DispatchRequest, DispatchStage, DispatchErrorCode}, registry::{CommandId, CommandKey, ContractManifest, ContractVersion}},
    identity::{audience::isolated::{FixtureAuthority, FixtureProbe, FixtureProfile, FixtureChange}, store::isolated::SessionHarness},
    postgres::{ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy, unit_of_work::CommitStatus},
    secret_resolver::{SecretRef, SecretResolver},
};
use serde_json::{Value,json};
use std::{path::Path,time::Duration};
fn fixed<T,E>(v:Result<T,E>,label:&str)->T {v.unwrap_or_else(|_|panic!("{label}"))}
async fn connect()->PostgresConnection {
    let mut resolver=fixed(SecretResolver::open(Path::new("/run/dev10-secrets"),fixed("1".parse(),"epoch")),"resolver");
    let secret=fixed(resolver.resolve(&fixed(SecretRef::parse("file:///database?version=1"),"ref"),&fixed("1".parse(),"epoch")),"credential");
    let target=fixed(PrimaryTarget::new("dev10-s4-db",5432,"postgres"),"target");
    let tls=fixed(TlsPolicy::verify_full(&fixed(std::fs::read("/ca.crt"),"CA")),"trust");
    fixed(PostgresConnection::connect(fixed(ConnectionParameters::from_resolved(&secret,&target,&tls),"parameters")).await,"connection")
}
fn cookie_ok(v:&str,name:&str)->bool {
    v.starts_with(name) && v.contains("; Secure") && v.contains("; HttpOnly") && v.contains("; SameSite=Strict") && v.contains("; Path=/")
}
#[test]
#[ignore="requires explicit S5 isolated case driver and real TLS PostgreSQL; never skip to success"]
fn dev10_identity_real(){
 let case=fixed(std::env::var("DEV10_CASE"),"explicit case missing");
 let (bootstrap,wire,child,version,expected)=match case.as_str(){
  "bootstrap-establish"=>(true,br#"{"request_id":"s5-native","idempotency_key":"s5-once"}"#.to_vec(),"dev10.fixture.bootstrap.consume.v1","1",None),
  "application-establish"=>(false,br#"{"request_id":"s5-native","idempotency_key":"s5-once"}"#.to_vec(),"dev10.fixture.session.establish.v1","1",None),
  "bootstrap-extra-uid"=>(true,br#"{"request_id":"s5-native","idempotency_key":"s5-once","uid":"forged"}"#.to_vec(),"dev10.fixture.bootstrap.consume.v1","1",Some(DispatchErrorCode::InvalidRequest)),
  "application-extra-audience"=>(false,br#"{"request_id":"s5-native","idempotency_key":"s5-once","audience":"forged"}"#.to_vec(),"dev10.fixture.session.establish.v1","1",Some(DispatchErrorCode::InvalidRequest)),
  "application-duplicate-key"=>(false,br#"{"request_id":"s5-native","request_id":"duplicate","idempotency_key":"s5-once"}"#.to_vec(),"dev10.fixture.session.establish.v1","1",Some(DispatchErrorCode::InvalidRequest)),
  "application-version-mismatch"=>(false,br#"{"request_id":"s5-native","idempotency_key":"s5-once"}"#.to_vec(),"dev10.fixture.session.establish.v1","2",Some(DispatchErrorCode::NotFound)),
  "application-bootstrap-selector"=>(false,br#"{"request_id":"s5-native","idempotency_key":"s5-once"}"#.to_vec(),"dev10.fixture.bootstrap.consume.v1","1",Some(DispatchErrorCode::Forbidden)),
  "bootstrap-application-selector"=>(true,br#"{"request_id":"s5-native","idempotency_key":"s5-once"}"#.to_vec(),"dev10.fixture.session.establish.v1","1",Some(DispatchErrorCode::Forbidden)),
  "application-revoked-source"=>(false,br#"{"request_id":"s5-native","idempotency_key":"s5-once"}"#.to_vec(),"dev10.fixture.session.establish.v1","1",Some(DispatchErrorCode::TemporarilyUnavailable)),
  _=>panic!("unknown finite S5 case"),
 };
 let rt=fixed(tokio::runtime::Builder::new_current_thread().enable_all().build(),"runtime");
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
   json!({"case":case,"outcome":"DENIED","code":format!("{:?}",error.code()),"handler_calls":error.trace().handler_calls(),"commit":"NotAttempted","delivery_count":0,"stages":error.trace().stages().map(|s|format!("{s:?}")).collect::<Vec<_>>()})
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
   json!({"case":case,"outcome":"CONFIRMED","code":Value::Null,"handler_calls":1,"commit":"Confirmed","delivery_count":count,"cookie_attributes_checked":true,"stages":stages})
  };
  fixed(std::fs::write("/private/driver-facts.json",fixed(serde_json::to_vec(&facts),"fact codec")),"fact transfer");
 });
 println!("DEV10_S5_FINITE_REGISTRY_CASE_OBSERVED");
}
