use genezis_runtime::{postgres::{ConnectionParameters,PostgresConnection,PrimaryTarget,TlsPolicy,
 unit_of_work::{isolated::{execute_fixture,probe_cross_completion,FixtureTransactionRequest,FixtureTransactionResult,FixtureScope,FixtureActor,FixtureFault},TransactionErrorKind}},secret_resolver::{SecretResolver,SecretRef}};
use std::{path::Path,time::Duration};
async fn connect()->PostgresConnection {
 let mut r=SecretResolver::open(Path::new("/run/dev08-secrets"),"1".parse().unwrap()).unwrap();
 let value=r.resolve(&SecretRef::parse("file:///database?version=1").unwrap(),&"1".parse().unwrap()).unwrap();
 let target=PrimaryTarget::new("dev08-s4-db",5432,"postgres").unwrap();
 let tls=TlsPolicy::verify_full(&std::fs::read("/ca.crt").unwrap()).unwrap();
 PostgresConnection::connect(ConnectionParameters::from_resolved(&value,&target,&tls).unwrap()).await.unwrap()
}
#[tokio::main(flavor="current_thread")]
async fn main(){
 let mode=std::env::args().nth(1).unwrap();
 let mut request=FixtureTransactionRequest::create(FixtureScope::TenantA,FixtureActor::ActorA,format!("s4-native-{mode}"),7).unwrap();
 if mode=="rollback" {request=request.with_fault(FixtureFault::RollbackAfterMutation);}
 let deadline=tokio::time::Instant::now()+Duration::from_secs(30);
 let result=if mode=="foreign" {probe_cross_completion(connect().await,connect().await,request,deadline).await}
 else {execute_fixture(connect().await,request,deadline).await};
 match(mode.as_str(),result){
  ("success",Ok(FixtureTransactionResult::Committed(v)))=>{assert_eq!(v.aggregate_version(),1);assert!(!v.receipt_id().is_empty());assert!(!v.is_replay());println!("COMMITTED_SAFE_RESULT_VERSION1");},
  ("rollback",Ok(FixtureTransactionResult::RolledBack))=>println!("ROLLBACK_ACKNOWLEDGED"),
  ("foreign",Err(e))=>{assert_eq!(e.kind(),TransactionErrorKind::ScopeMismatch);println!("FOREIGN_COMPLETION_DENIED");},
  ("audit-failure",Err(e))=>{println!("AUDIT_FAILED_CLOSED:{:?}",e.kind());assert_ne!(e.commit_status(),genezis_runtime::postgres::unit_of_work::CommitStatus::Confirmed);},
  (_,Err(e))=>panic!("fixed transaction failure: {e}"),
  _=>panic!("unexpected fixed probe outcome"),
 }
}
