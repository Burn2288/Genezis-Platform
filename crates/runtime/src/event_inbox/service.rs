//! Receive and read through existing owner policy and locked aggregate UOW.
use super::{model::SyntheticUpdate,ingress,facts,consumers};
use crate::{command_dispatch::event_inbox::Adapters,identity::store::IdentityUnitOfWork,byob::{binding,rotation::ActiveCredentialExpectation},mfa::{store::LockedMfa,shared::{VerifiedActor,MfaError,MfaResult}}};
use serde::Deserialize;use serde_json::{Value,json};
#[derive(Deserialize)]
#[serde(tag="op",rename_all="snake_case",deny_unknown_fields)]
pub(crate) enum Request{EventInbox{command:Operation}}
#[derive(Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub(crate) enum Operation{
 Receive{expected:ActiveCredentialExpectation,update:SyntheticUpdate},
 Read{event_id:String},List{project_id:String},Facts{event_id:String},
}
fn d<T,E>(v:Result<T,E>)->MfaResult<T>{v.map_err(|_|MfaError::Denied)}
#[allow(clippy::too_many_arguments)]
pub(crate) async fn apply(u:&mut IdentityUnitOfWork,a:&VerifiedActor,ad:&Adapters,locked:&mut LockedMfa,request:Request)->MfaResult<Value>{
 let c=u.db_utc().await.map_err(|_|MfaError::StorageUnavailable)?;a.ensure_current(c.value())?;
 if !a.matches_uow(u)||!locked.matches_uow(u){return Err(MfaError::Denied)}
 let s=&mut locked.state;let Request::EventInbox{command}=request;
 match command{
  Operation::Receive{expected,update}=>{
   let encoded=d(serde_json::to_vec(&update))?;let update=ingress::parse_update(&encoded)?;
   let context=ad.ingress.resolve(&s.byob,&s.authority,&ad.custody,a,u,expected,update.provider_chat_id(),&c)?;
   Ok(json!({"receive":ingress::receive(&mut s.event_inbox,&context,update,u,&c)?}))
  },
  Operation::Read{event_id}|Operation::Facts{event_id}=>{
   let row=s.event_inbox.records.get(&event_id).ok_or(MfaError::Denied)?;
   d(binding::authorize_owner(&s.authority,a,u,&row.coordinates.project_id,c.value()))?;
   Ok(json!({"event":row,"progress":d(consumers::read_progress(&s.event_inbox.consumers,&row.event_id,&row.normalized_digest))?,"facts":facts::read(&s.event_inbox.facts,&event_id)}))
  },
  Operation::List{project_id}=>{
   d(binding::authorize_owner(&s.authority,a,u,&project_id,c.value()))?;
   let rows:Vec<_>=s.event_inbox.records.values().filter(|r|r.coordinates.project_id==project_id).collect();
   Ok(json!({"events":rows,"facts":facts::list(&s.event_inbox.facts,&project_id)}))
  }
 }
}
