//! Minimal isolated client over real bootstrap/Session and project-team routes.
use super::isolated::{COMMAND, ProjectTeamHarness};
use crate::{
    command_dispatch::{
        dispatcher::DispatchRequest,
        mfa::PeerSession,
        registry::{CommandId, CommandKey, ContractManifest, ContractVersion},
    },
    identity::{
        audience::{
            BoundBootstrapSubject,
            isolated::{FixtureAuthority, FixtureProbe},
        },
        isolated::SessionHarness,
    },
    postgres::{ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy},
    secret_resolver::{SecretRef, SecretResolver},
};
use serde_json::{Value, json};
use std::{path::PathBuf, sync::Arc};
type Result<T> = std::result::Result<T, &'static str>;
struct Account {
    authority: FixtureAuthority,
    source: Arc<BoundBootstrapSubject>,
    access: String,
}
pub struct DemoApp {
    root: PathBuf,
    ca: Vec<u8>,
    host: String,
    port: u16,
    db: String,
    accounts: Vec<Account>,
    harness: Option<ProjectTeamHarness>,
}
impl DemoApp {
    fn resolver(&self) -> Result<SecretResolver> {
        SecretResolver::open(&self.root, "1".parse().map_err(|_| "CONFIG")?).map_err(|_| "CUSTODY")
    }
    async fn connect(&self) -> Result<PostgresConnection> {
        let mut resolver = self.resolver()?;
        let secret = resolver
            .resolve(
                &SecretRef::parse("file:///database?version=1").map_err(|_| "CONFIG")?,
                &"1".parse().map_err(|_| "CONFIG")?,
            )
            .map_err(|_| "CUSTODY")?;
        let target = PrimaryTarget::new(&self.host, self.port, &self.db).map_err(|_| "CONFIG")?;
        let tls = TlsPolicy::verify_full(&self.ca).map_err(|_| "TLS")?;
        PostgresConnection::connect(
            ConnectionParameters::from_resolved(&secret, &target, &tls).map_err(|_| "CONFIG")?,
        )
        .await
        .map_err(|_| "DB")
    }
    pub async fn from_environment() -> Result<Self> {
        let root = PathBuf::from(
            std::env::var("DEV13_SECRET_ROOT").unwrap_or("/run/dev10-secrets".into()),
        );
        let ca = std::fs::read(std::env::var("DEV13_CA_FILE").unwrap_or("/ca.crt".into()))
            .map_err(|_| "CA")?;
        let host = std::env::var("DEV13_DB_HOST").unwrap_or("dev10-s4-db".into());
        let port = std::env::var("DEV13_DB_PORT")
            .unwrap_or("5432".into())
            .parse()
            .map_err(|_| "PORT")?;
        let db = std::env::var("DEV13_DB_NAME").unwrap_or("postgres".into());
        let mut app = Self {
            root,
            ca,
            host,
            port,
            db,
            accounts: vec![],
            harness: None,
        };
        for slot in 0..4 {
            let authority = FixtureAuthority::dev13_participant(slot).map_err(|_| "PROVIDER")?;
            let subject = authority
                .verify_case(FixtureProbe::Valid)
                .map_err(|_| "PROVIDER")?;
            let source = Arc::new(
                authority
                    .bind_bootstrap(
                        authority
                            .reserve_bootstrap(subject)
                            .map_err(|_| "NOMINATION")?,
                    )
                    .map_err(|_| "NOMINATION")?,
            );
            let id = crate::mfa::service::fresh("dev13-bootstrap").map_err(|_| "ENTROPY")?;
            let request = request(
                "dev10.fixture.bootstrap.consume.v1",
                json!({"request_id":id,"idempotency_key":id}),
            )?;
            let response = SessionHarness::new()
                .map_err(|_| "REGISTRY")?
                .dispatch_bootstrap_shared(
                    request,
                    Arc::clone(&source),
                    authority.ingress().map_err(|_| "PROVIDER")?,
                    app.connect().await?,
                    app.connect().await?,
                    app.resolver()?,
                    deadline(),
                )
                .await
                .map_err(|_| "BOOTSTRAP_SESSION")?;
            let mut access = String::new();
            response.deliver(|a, _| access = access_value(a));
            if access.is_empty() {
                return Err("PRIVATE_DELIVERY");
            }
            app.accounts.push(Account {
                authority,
                source,
                access,
            });
        }
        app.harness = Some(
            ProjectTeamHarness::new(app.accounts.iter().map(|a| Arc::clone(&a.source)).collect())
                .map_err(|_| "REGISTRY")?,
        );
        Ok(app)
    }
    pub fn identities(&self) -> crate::command_dispatch::mfa::SyntheticRoster {
        self.harness.as_ref().expect("constructed harness").roster()
    }
    /// Returns the private access cookie for `slot` strictly for local functional HTTP
    /// worker admission probes (never logged or serialized into response DTOs).
    pub fn local_http_access_cookie(&self, slot: usize) -> Option<String> {
        self.accounts.get(slot).map(|a| a.access.clone())
    }
    /// Returns the reserved bootstrap subject identifier for `slot` without exposing
    /// any private session cookie material.
    pub fn bootstrap_subject_id(&self, slot: usize) -> Option<String> {
        self.accounts
            .get(slot)
            .map(|a| a.source.reserved_identity_id().to_owned())
    }
    pub async fn call(&mut self, slot: usize, command: Value) -> Result<Value> {
        let default_peer = match command["kind"].as_str() {
            Some("control_enroll") => Some(1),
            Some("review_first") => Some(0),
            Some("prepare_owner" | "activate_owner") => Some(3),
            Some("prepare" | "mutate") => Some(
                if command["mutation"]["domain"] == "team"
                    && command["mutation"]["mutation"]["kind"] == "accept"
                    || slot == 1
                {
                    0
                } else {
                    3
                },
            ),
            _ => None,
        };
        self.call_with_peer(slot,command,default_peer).await
    }
    /// Actual MAC-authenticated peer selection for the second project candidate.
    pub async fn call_with_peer(&mut self,slot:usize,command:Value,peer_slot:Option<usize>)->Result<Value>{
        let account=self.accounts.get(slot).ok_or("SLOT")?;
        let peer = if let Some(slot) = peer_slot {
            let p = &self.accounts[slot];
            Some(PeerSession {
                subject: p
                    .authority
                    .verify_case(FixtureProbe::Valid)
                    .map_err(|_| "PROVIDER")?,
                ingress: p.authority.ingress().map_err(|_| "PROVIDER")?,
                cookie_name: "__Host-dev10-access".into(),
                cookie_value: p.access.clone(),
            })
        } else {
            None
        };
        let id = crate::mfa::service::fresh("dev13-request").map_err(|_| "ENTROPY")?;
        let request = request(
            COMMAND,
            json!({"request_id":id,"argument":json!({"op":"project_team","command":command}).to_string()}),
        )?;
        let response = self
            .harness
            .as_ref()
            .ok_or("HARNESS")?
            .dispatch(
                request,
                account
                    .authority
                    .verify_case(FixtureProbe::Valid)
                    .map_err(|_| "PROVIDER")?,
                account.authority.ingress().map_err(|_| "PROVIDER")?,
                "__Host-dev10-access",
                &account.access,
                self.connect().await?,
                self.connect().await?,
                self.resolver()?,
                peer,
                deadline(),
            )
            .await;
        match response {
            Ok(response) => {
                let mut value: Value =
                    serde_json::from_slice(response.response().wire()).map_err(|_| "OUTPUT")?;
                let detail =
                    serde_json::from_str(value["result"]["detail"].as_str().ok_or("OUTPUT")?)
                        .map_err(|_| "OUTPUT")?;
                value["result"]["detail"] = detail;
                let mut access = None;
                let rotated = response.deliver(|a, _| {
                    access = Some(access_value(a));
                });
                if rotated {
                    self.accounts[slot].access =
                        access.filter(|a| !a.is_empty()).ok_or("PRIVATE_DELIVERY")?;
                }
                value["private_cookie_rotated"] = json!(rotated);
                Ok(value)
            }
            Err(error) => {
                use crate::postgres::unit_of_work::CommitStatus;
                let knowledge = error.commit_knowledge();
                let status = match knowledge {
                    CommitStatus::NotAttempted | CommitStatus::Rejected => "DENIED",
                    _ => "COMMIT_OUTCOME_UNAVAILABLE",
                };
                Ok(json!({"status":status,"commit_knowledge":format!("{knowledge:?}")}))
            }
        }
    }
    pub(crate) fn byob_harness(&self,root:&std::path::Path)->Result<crate::byob::isolated::ByobHarness>{
        crate::byob::isolated::ByobHarness::fixture(self.accounts.iter().map(|a|Arc::clone(&a.source)).collect(),root).map_err(|_|"BYOB_REGISTRY")
    }
    pub(crate) async fn byob_call(&self,harness:&crate::byob::isolated::ByobHarness,slot:usize,command:Value,peer_slot:Option<usize>,token:Option<crate::byob::custody::SyntheticToken>)->Result<Value>{
        let account=self.accounts.get(slot).ok_or("SLOT")?;
        let peer=if let Some(i)=peer_slot{let p=self.accounts.get(i).ok_or("SLOT")?;Some(PeerSession{subject:p.authority.verify_case(FixtureProbe::Valid).map_err(|_|"PROVIDER")?,ingress:p.authority.ingress().map_err(|_|"PROVIDER")?,cookie_name:"__Host-dev10-access".into(),cookie_value:p.access.clone()})}else{None};
        let child=if token.is_some(){crate::byob::isolated::INTAKE_COMMAND}else{crate::byob::isolated::COMMAND};
        let id=crate::mfa::service::fresh("dev14-request").map_err(|_|"ENTROPY")?;
        let req=request(child,json!({"request_id":id,"argument":json!({"op":"byob","command":command}).to_string()}))?;
        let subject=account.authority.verify_case(FixtureProbe::Valid).map_err(|_|"PROVIDER")?;
        let ingress=account.authority.ingress().map_err(|_|"PROVIDER")?;
        let response=if let Some(token)=token{harness.dispatch_intake(req,subject,ingress,"__Host-dev10-access",&account.access,self.connect().await?,self.resolver()?,peer,token,deadline()).await}else{harness.dispatch(req,subject,ingress,"__Host-dev10-access",&account.access,self.connect().await?,self.resolver()?,peer,deadline()).await};
        match response{Ok(response)=>{let mut v:Value=serde_json::from_slice(response.wire()).map_err(|_|"OUTPUT")?;v["result"]["detail"]=serde_json::from_str(v["result"]["detail"].as_str().ok_or("OUTPUT")?).map_err(|_|"OUTPUT")?;Ok(v)},Err(error)=>{use crate::postgres::unit_of_work::CommitStatus;let knowledge=error.commit_knowledge();Ok(json!({"status":match knowledge{CommitStatus::NotAttempted|CommitStatus::Rejected=>"DENIED",_=>"COMMIT_OUTCOME_UNAVAILABLE"},"commit_knowledge":format!("{knowledge:?}")}))}}
    }

    pub(crate) async fn event_call(&self,harness:&crate::event_inbox::isolated::EventInboxHarness,slot:usize,command:Value)->Result<Value>{
        let account=self.accounts.get(slot).ok_or("SLOT")?;
        let id=crate::mfa::service::fresh("dev16-request").map_err(|_|"ENTROPY")?;
        let req=request(crate::event_inbox::isolated::COMMAND,json!({"request_id":id,"argument":json!({"op":"event_inbox","command":command}).to_string()}))?;
        let subject=account.authority.verify_case(FixtureProbe::Valid).map_err(|_|"PROVIDER")?;
        let ingress=account.authority.ingress().map_err(|_|"PROVIDER")?;
        let response=harness.dispatch(req,subject,ingress,"__Host-dev10-access",&account.access,self.connect().await?,self.resolver()?,deadline()).await;
        match response{Ok(response)=>{let mut v:Value=serde_json::from_slice(response.wire()).map_err(|_|"OUTPUT")?;v["result"]["detail"]=serde_json::from_str(v["result"]["detail"].as_str().ok_or("OUTPUT")?).map_err(|_|"OUTPUT")?;Ok(v)},Err(error)=>{use crate::postgres::unit_of_work::CommitStatus;let knowledge=error.commit_knowledge();Ok(json!({"status":match knowledge{CommitStatus::NotAttempted|CommitStatus::Rejected=>"DENIED",_=>"COMMIT_OUTCOME_UNAVAILABLE"},"commit_knowledge":format!("{knowledge:?}")}))}}
    }

    pub(crate) async fn rules_call(&self,harness:&crate::rules::isolated::RulesHarness,slot:usize,command:Value)->Result<Value>{
        let account=self.accounts.get(slot).ok_or("SLOT")?;
        let id=crate::mfa::service::fresh("dev18-request").map_err(|_|"ENTROPY")?;
        let req=request(crate::rules::isolated::COMMAND,json!({"request_id":id,"argument":json!({"op":"rules","command":command}).to_string()}))?;
        let subject=account.authority.verify_case(FixtureProbe::Valid).map_err(|_|"PROVIDER")?;
        let ingress=account.authority.ingress().map_err(|_|"PROVIDER")?;
        let response=harness.dispatch(req,subject,ingress,"__Host-dev10-access",&account.access,self.connect().await?,self.resolver()?,deadline()).await;
        match response{Ok(response)=>{let mut v:Value=serde_json::from_slice(response.wire()).map_err(|_|"OUTPUT")?;v["result"]["detail"]=serde_json::from_str(v["result"]["detail"].as_str().ok_or("OUTPUT")?).map_err(|_|"OUTPUT")?;Ok(v)},Err(error)=>{use crate::postgres::unit_of_work::CommitStatus;let knowledge=error.commit_knowledge();Ok(json!({"status":match knowledge{CommitStatus::NotAttempted|CommitStatus::Rejected=>"DENIED",_=>"COMMIT_OUTCOME_UNAVAILABLE"},"commit_knowledge":format!("{knowledge:?}")}))}}
    }

    pub(crate) async fn automation_call(&self,harness:&crate::rule_automation::isolated::AutomationHarness,slot:usize,command:Value)->Result<Value>{
        let account=self.accounts.get(slot).ok_or("SLOT")?;
        let id=crate::mfa::service::fresh("dev19-request").map_err(|_|"ENTROPY")?;
        let req=request(crate::rule_automation::isolated::COMMAND,json!({"request_id":id,"argument":json!({"op":"automation","command":command}).to_string()}))?;
        let subject=account.authority.verify_case(FixtureProbe::Valid).map_err(|_|"PROVIDER")?;
        let ingress=account.authority.ingress().map_err(|_|"PROVIDER")?;
        let response=harness.dispatch(req,subject,ingress,"__Host-dev10-access",&account.access,self.connect().await?,self.resolver()?,deadline()).await;
        match response{Ok(response)=>{let mut v:Value=serde_json::from_slice(response.wire()).map_err(|_|"OUTPUT")?;v["result"]["detail"]=serde_json::from_str(v["result"]["detail"].as_str().ok_or("OUTPUT")?).map_err(|_|"OUTPUT")?;Ok(v)},Err(error)=>{use crate::postgres::unit_of_work::CommitStatus;let knowledge=error.commit_knowledge();Ok(json!({"status":match knowledge{CommitStatus::NotAttempted|CommitStatus::Rejected=>"DENIED",_=>"COMMIT_OUTCOME_UNAVAILABLE"},"commit_knowledge":format!("{knowledge:?}")}))}}
    }

    pub(crate) async fn support_call(&self,harness:&crate::support_tickets::isolated::SupportHarness,slot:usize,command:Value)->Result<Value>{
        let account=self.accounts.get(slot).ok_or("SLOT")?;
        let id=crate::mfa::service::fresh("dev20-request").map_err(|_|"ENTROPY")?;
        let req=request(crate::support_tickets::isolated::COMMAND,json!({"request_id":id,"argument":json!({"op":"support","command":command}).to_string()}))?;
        let subject=account.authority.verify_case(FixtureProbe::Valid).map_err(|_|"PROVIDER")?;
        let ingress=account.authority.ingress().map_err(|_|"PROVIDER")?;
        let response=harness.dispatch(req,subject,ingress,"__Host-dev10-access",&account.access,self.connect().await?,self.resolver()?,deadline()).await;
        match response{Ok(response)=>{let mut v:Value=serde_json::from_slice(response.wire()).map_err(|_|"OUTPUT")?;v["result"]["detail"]=serde_json::from_str(v["result"]["detail"].as_str().ok_or("OUTPUT")?).map_err(|_|"OUTPUT")?;Ok(v)},Err(error)=>{use crate::postgres::unit_of_work::CommitStatus;let knowledge=error.commit_knowledge();Ok(json!({"status":match knowledge{CommitStatus::NotAttempted|CommitStatus::Rejected=>"DENIED",_=>"COMMIT_OUTCOME_UNAVAILABLE"},"commit_knowledge":format!("{knowledge:?}")}))}}
    }

    pub(crate) async fn privacy_call(&self,harness:&crate::privacy::isolated::PrivacyHarness,slot:usize,command:Value)->Result<Value>{
        let account=self.accounts.get(slot).ok_or("SLOT")?;
        let id=crate::mfa::service::fresh("dev22-request").map_err(|_|"ENTROPY")?;
        let req=request(crate::privacy::isolated::COMMAND,json!({"request_id":id,"argument":json!({"op":"privacy","command":command}).to_string()}))?;
        let subject=account.authority.verify_case(FixtureProbe::Valid).map_err(|_|"PROVIDER")?;
        let ingress=account.authority.ingress().map_err(|_|"PROVIDER")?;
        let response=harness.dispatch(req,subject,ingress,"__Host-dev10-access",&account.access,self.connect().await?,self.resolver()?,deadline()).await;
        match response{Ok(response)=>{let mut v:Value=serde_json::from_slice(response.wire()).map_err(|_|"OUTPUT")?;v["result"]["detail"]=serde_json::from_str(v["result"]["detail"].as_str().ok_or("OUTPUT")?).map_err(|_|"OUTPUT")?;Ok(v)},Err(error)=>{use crate::postgres::unit_of_work::CommitStatus;let knowledge=error.commit_knowledge();Ok(json!({"status":match knowledge{CommitStatus::NotAttempted|CommitStatus::Rejected=>"DENIED",_=>"COMMIT_OUTCOME_UNAVAILABLE"},"dispatch_error":format!("{:?}",error.code()),"commit_knowledge":format!("{knowledge:?}"),"handler_calls":error.trace().handler_calls(),"execution_entered":error.trace().execution_entered()}))}}
    }

    pub(crate) async fn effect_call(&self,harness:&crate::effect_outbox::isolated::EffectOutboxHarness,slot:usize,command:Value,input_receipt:Option<crate::effect_outbox::executor::ExecutionReceipt>)->Result<(Value,Option<crate::effect_outbox::executor::CommittedExecution>)>{
        let account=self.accounts.get(slot).ok_or("SLOT")?;
        let id=crate::mfa::service::fresh("dev17-request").map_err(|_|"ENTROPY")?;
        let req=request(crate::effect_outbox::isolated::COMMAND,json!({"request_id":id,"argument":json!({"op":"effect_outbox","command":command}).to_string()}))?;
        let subject=account.authority.verify_case(FixtureProbe::Valid).map_err(|_|"PROVIDER")?;
        let ingress=account.authority.ingress().map_err(|_|"PROVIDER")?;
        let response=if let Some(receipt)=input_receipt{harness.dispatch_complete(req,subject,ingress,"__Host-dev10-access",&account.access,self.connect().await?,self.resolver()?,receipt,deadline()).await}else{harness.dispatch(req,subject,ingress,"__Host-dev10-access",&account.access,self.connect().await?,self.resolver()?,deadline()).await};
        match response{Ok(response)=>{let(response,work)=response.into_parts();let mut v:Value=serde_json::from_slice(response.wire()).map_err(|_|"OUTPUT")?;v["result"]["detail"]=serde_json::from_str(v["result"]["detail"].as_str().ok_or("OUTPUT")?).map_err(|_|"OUTPUT")?;Ok((v,work))},Err(error)=>{use crate::postgres::unit_of_work::CommitStatus;let knowledge=error.commit_knowledge();Ok((json!({"status":match knowledge{CommitStatus::NotAttempted|CommitStatus::Rejected=>"DENIED",_=>"COMMIT_OUTCOME_UNAVAILABLE"},"commit_knowledge":format!("{knowledge:?}")}),None))}}
    }

}
fn access_value(header: &str) -> String {
    header
        .split(';')
        .next()
        .and_then(|v| v.split_once('='))
        .map(|(_, v)| v.to_owned())
        .unwrap_or_default()
}
fn deadline() -> tokio::time::Instant {
    tokio::time::Instant::now() + std::time::Duration::from_secs(20)
}
fn request(command: &str, body: Value) -> Result<DispatchRequest> {
    Ok(DispatchRequest::new(
        CommandKey::new(
            ContractManifest::V2,
            CommandId::parse_selector(command.into()).map_err(|_| "COMMAND")?,
            ContractVersion::parse_selector("1").map_err(|_| "COMMAND")?,
        ),
        serde_json::to_vec(&body).map_err(|_| "JSON")?,
    ))
}
