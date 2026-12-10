//! B08-R1 explicitly declared legitimate INITIAL reviewer factor input, test-only.
//! No production API/constructor, reviewer enrollment arm, owner proof or grant.
//! Include directly as `mod reviewer` alongside `mod live_activation_fixture`.
use crate::live_activation_fixture::{FixtureError, Result, TargetFixture};
use serde_json::{Value,json};
use sha2::{Digest,Sha256};
use sqlx::Connection;
use std::{fs,os::unix::fs::MetadataExt,path::Path};

pub struct ReviewerInput<'a> {
    pub gateway_url: &'a str,
    pub origin: &'a str,
    pub ca_file: &'a Path,
    pub telegram_user_id: u64,
    pub reviewer_id: &'a str,
    pub factor_id: &'a str,
    pub policy_path: &'a Path,
    pub policy_sha256: &'a str,
    pub registry_path: &'a Path,
    pub registry_sha256: &'a str,
}
/// Private fixture input/actual login output; deliberately no Debug/Serialize/Clone.
/// Credential/cookies must remain private, never safe artifacts/browser traces.
pub struct PreinstalledReviewer {
    subject_id:String, session_id:String, audience:String, factor_id:String,
    credential:String, cookie:String, csrf:String, aggregate_version:i64,
}
impl PreinstalledReviewer {
    pub fn subject_id(&self)->&str {&self.subject_id}
    pub fn session_id(&self)->&str {&self.session_id}
    pub fn audience(&self)->&str {&self.audience}
    pub fn factor_id(&self)->&str {&self.factor_id}
    pub fn credential(&self)->&str {&self.credential}
    pub fn cookie(&self)->&str {&self.cookie}
    pub fn csrf(&self)->&str {&self.csrf}
    pub fn aggregate_version(&self)->i64 {self.aggregate_version}
}
impl Drop for PreinstalledReviewer {
    fn drop(&mut self) {
        for text in [&mut self.credential,&mut self.cookie,&mut self.csrf] {
            let mut bytes=std::mem::take(text).into_bytes(); bytes.fill(0);
        }
    }
}
fn deny(code:&'static str)->FixtureError {FixtureError(code)}
fn require(condition:bool,code:&'static str)->Result<()> {if condition {Ok(())} else {Err(deny(code))}}
fn text<'a>(v:&'a Value,k:&str)->Result<&'a str> {v.get(k).and_then(Value::as_str).filter(|s|!s.is_empty()).ok_or(deny("REVIEWER_RESPONSE_FIELD_MISSING"))}
fn hex(bytes:&[u8])->String {bytes.iter().map(|b|format!("{b:02x}")).collect()}
fn sha(bytes:&[u8])->String {hex(&Sha256::digest(bytes))}
fn private_json(path:&Path,expected:&str)->Result<Value> {
    let m=fs::symlink_metadata(path).map_err(|_|deny("REVIEWER_INPUT_READ_FAILED"))?;
    require(m.is_file()&&!m.is_symlink()&&m.uid()==10001&&m.mode()&0o7777==0o600&&m.len()<=131072,"REVIEWER_INPUT_CUSTODY_INVALID")?;
    let bytes=fs::read(path).map_err(|_|deny("REVIEWER_INPUT_READ_FAILED"))?;
    require(sha(&bytes)==expected,"REVIEWER_INPUT_DIGEST_MISMATCH")?;
    serde_json::from_slice(&bytes).map_err(|_|deny("REVIEWER_INPUT_JSON_INVALID"))
}
fn cookie_pairs(reply:&Value)->Result<String> {
    let values=reply.pointer("/headers/set-cookie").and_then(Value::as_array).ok_or(deny("REVIEWER_LOGIN_COOKIE_MISSING"))?;
    let mut pairs=Vec::new();
    for value in values {
        let raw=value.as_str().ok_or(deny("REVIEWER_LOGIN_COOKIE_INVALID"))?;
        let pair=raw.split(';').next().ok_or(deny("REVIEWER_LOGIN_COOKIE_INVALID"))?;
        if pair.starts_with("genezis_session=")||pair.starts_with("genezis_csrf=") {pairs.push(pair.to_owned());}
    }
    require(pairs.len()==2,"REVIEWER_LOGIN_COOKIE_MISSING")?;
    Ok(pairs.join("; "))
}
fn fresh(prefix:&str)->Result<String> {
    let mut bytes=[0u8;32];getrandom::getrandom(&mut bytes).map_err(|_|deny("REVIEWER_ENTROPY_FAILED"))?;
    Ok(format!("{prefix}-{}",hex(&bytes)))
}
/// Run ONCE, after genuine installed/admitted Core startup, BEFORE owner/domain
/// workflow. The only initial aggregate change is one native reviewer factor.
/// Login/Session/identity/provider facts come from actual release HTTP/DB reads.
pub async fn provision_initial_reviewer(fixture:&TargetFixture,input:&ReviewerInput<'_>)->Result<PreinstalledReviewer> {
    let owner=fixture.inputs.get("OWNER_TELEGRAM_USER_ID")?.parse::<u64>().map_err(|_|deny("REVIEWER_OWNER_SELECTOR_INVALID"))?;
    require(input.telegram_user_id>0&&input.telegram_user_id!=owner,"REVIEWER_MUST_BE_INDEPENDENT")?;
    let _:genezis_contracts::OpaqueId=input.factor_id.to_owned().try_into().map_err(|_|deny("REVIEWER_FACTOR_ID_INVALID"))?;
    let policy=private_json(input.policy_path,input.policy_sha256)?;
    let registry=private_json(input.registry_path,input.registry_sha256)?;
    require(text(&policy,"origin")?==input.origin,"REVIEWER_POLICY_ORIGIN_MISMATCH")?;
    require(registry.get("version").and_then(Value::as_u64).is_some_and(|v|v>0),"REVIEWER_REGISTRY_VERSION_INVALID")?;
    let signed=fixture.request(&json!({"url":format!("{}/__fixture/webapp",input.gateway_url),"method":"POST","ca_file":input.ca_file,
        "headers":{"content-type":"application/json"},"body":{"user_id":input.telegram_user_id}}))?;
    require(signed["status"]==200,"REVIEWER_SDK_INPUT_FAILED")?;
    let init=text(&signed["body"],"init_data")?;
    let login=fixture.request(&json!({"url":format!("{}/v2/auth/telegram/webapp",input.gateway_url),"method":"POST","ca_file":input.ca_file,
        "headers":{"content-type":"application/json","Origin":input.origin},"body":{"initData":init}}))?;
    require(login["status"]==200,"REVIEWER_REAL_LOGIN_FAILED")?;
    let body=&login["body"];
    let subject=text(body,"subject_id")?.to_owned();
    let session=text(body,"session_id")?.to_owned();
    let csrf=text(body,"csrf_token")?.to_owned();
    require(body["telegram_user_id"].as_u64()==Some(input.telegram_user_id)&&body["role"]=="member"&&body["owner_bootstrap_required"]==false,"REVIEWER_LOGIN_NOT_INDEPENDENT_STANDARD")?;
    let cookie=cookie_pairs(&login)?;
    let read=fixture.request(&json!({"url":format!("{}/v2/contracts/CR-02.session.read.v1",input.gateway_url),"method":"POST","ca_file":input.ca_file,
        "headers":{"content-type":"application/json","Origin":input.origin,"Cookie":cookie,"x-csrf-token":csrf,"X-Contract-Manifest":"2","X-Contract-Version":"1"},
        "body":{"request_id":fresh("reviewer-read")?,"scope":{"kind":"GLOBAL_OWNER"},"input":{}}}))?;
    require(read["status"]==200,"REVIEWER_CURRENT_SESSION_READ_FAILED")?;
    require(read["body"]["result"]["subject_id"]==subject&&read["body"]["result"]["session_id"]==session&&read["body"]["result"]["purpose"]=="STANDARD","REVIEWER_CURRENT_SESSION_MISMATCH")?;
    let mut db=fixture.connect().await?;
    let mut tx=db.begin().await.map_err(|_|deny("REVIEWER_TRANSACTION_FAILED"))?;
    let (audience,identity_epoch,session_epoch,now):(String,String,String,i64)=sqlx::query_as("SELECT s.audience,s.identity_epoch::text,s.session_epoch::text,extract(epoch from clock_timestamp())::bigint FROM dev10_identity.session s JOIN dev10_identity.internal_identity i ON i.id=s.subject_id JOIN dev10_identity.provider_binding p ON p.identity_id=i.id AND p.audience=s.audience WHERE s.id=$1 AND s.subject_id=$2 AND s.state='ACTIVE' AND s.purpose='STANDARD' AND s.expires_at>clock_timestamp() AND s.hard_expires_at>clock_timestamp() AND i.state='ESTABLISHED' AND i.identity_epoch=s.identity_epoch AND i.privacy_epoch=s.identity_epoch AND p.provider='TELEGRAM' AND p.state='VERIFIED' AND p.provider_subject=$3")
        .bind(&session).bind(&subject).bind(input.telegram_user_id.to_string()).fetch_one(&mut *tx).await.map_err(|_|deny("REVIEWER_CURRENT_PROVIDER_SESSION_REQUIRED"))?;
    require(identity_epoch.parse::<u64>().ok().is_some_and(|v|v>0)&&session_epoch.parse::<u64>().ok().is_some_and(|v|v>0),"REVIEWER_CURRENT_EPOCH_INVALID")?;
    // Native review requires equal audience strings; platform and independent
    // bootstrap LINEAGES remain distinct. Never rewrite a Session to fit policy.
    require(audience==text(&policy,"bootstrap_audience")?,"REVIEWER_PLATFORM_BOOTSTRAP_AUDIENCE_MISMATCH")?;
    let entries=registry.get("reviewers").and_then(Value::as_array).ok_or(deny("REVIEWER_REGISTRY_INVALID"))?;
    let selected=entries.iter().filter(|v|v["reviewer_id"]==input.reviewer_id&&v["identity_ref"]==subject).collect::<Vec<_>>();
    require(selected.len()==1,"REVIEWER_CURRENT_REGISTRY_IDENTITY_MISMATCH")?;
    let entry=selected[0];
    require(entry["revoked"]==false&&entry["roles"].as_array().is_some_and(|a|a.iter().any(|v|v=="Approver")),"REVIEWER_REGISTRY_ROLE_DENIED")?;
    let scopes=entry["scopes"].as_array().ok_or(deny("REVIEWER_REGISTRY_SCOPE_DENIED"))?;
    for scope in ["BootstrapControlReviewer".to_owned(),format!("deployment-sha256:{}",sha(text(&policy,"deployment_id")?.as_bytes())),format!("audience-sha256:{}",sha(audience.as_bytes()))] {
        require(scopes.iter().any(|v|v.as_str()==Some(scope.as_str())),"REVIEWER_REGISTRY_SCOPE_DENIED")?;
    }
    let start=chrono::DateTime::parse_from_rfc3339(text(entry,"not_before")?).map_err(|_|deny("REVIEWER_REGISTRY_WINDOW_INVALID"))?.timestamp();
    let end=chrono::DateTime::parse_from_rfc3339(text(entry,"expires_at")?).map_err(|_|deny("REVIEWER_REGISTRY_WINDOW_INVALID"))?.timestamp();
    require(start<=now&&now<end&&text(&policy,"nomination_signing_issuer_id")?!=input.reviewer_id&&text(&policy,"nomination_signing_issuer_id")?!=subject,"REVIEWER_REGISTRY_NOT_CURRENT_INDEPENDENT")?;
    let (version,payload):(i64,String)=sqlx::query_as("SELECT version,payload::text FROM dev11_mfa.state WHERE id='isolated-functional' FOR UPDATE")
        .fetch_one(&mut *tx).await.map_err(|_|deny("REVIEWER_EMPTY_NATIVE_AGGREGATE_REQUIRED"))?;
    require(version>0,"REVIEWER_AGGREGATE_VERSION_INVALID")?;
    let mut state:Value=serde_json::from_str(&payload).map_err(|_|deny("REVIEWER_NATIVE_CODEC_INVALID"))?;
    for path in ["/factors/admissions","/factors/enrollments","/factors/challenges","/factors/proofs","/factors/factors","/step_up/confirmations","/step_up/challenges","/step_up/proofs","/step_up/approvals","/authority/projects","/authority/resources","/authority/memberships","/authority/grants","/project_team/projects","/project_team/members","/project_team/activations","/byob/bindings","/byob/custody_receipts","/effect_outbox/operations","/ux_home/projects"] {
        require(state.pointer(path).and_then(Value::as_object).is_some_and(|m|m.is_empty()),"REVIEWER_INPUT_MUST_PRECEDE_OWNER_WORKFLOW")?;
    }
    let credential=fresh("r1-initial-private-credential")?;
    let mut h=Sha256::new();h.update(b"DEV11_SYNTHETIC_FACTOR_V1\0");h.update((input.factor_id.len() as u64).to_be_bytes());h.update(input.factor_id.as_bytes());h.update(credential.as_bytes());
    let digest:[u8;32]=h.finalize().into();
    state.pointer_mut("/factors/factors").and_then(Value::as_object_mut).ok_or(deny("REVIEWER_NATIVE_FACTOR_CODEC_INVALID"))?.insert(input.factor_id.into(),json!({"id":input.factor_id,"subject":subject,"audience":audience,"status":"ACTIVE","credential_digest":digest}));
    let next=version.checked_add(1).ok_or(deny("REVIEWER_AGGREGATE_VERSION_OVERFLOW"))?;
    let rows=sqlx::query("UPDATE dev11_mfa.state SET payload=$1::jsonb,version=$2 WHERE id='isolated-functional' AND version=$3")
        .bind(serde_json::to_string(&state).map_err(|_|deny("REVIEWER_NATIVE_CODEC_INVALID"))?).bind(next).bind(version).execute(&mut *tx).await.map_err(|_|deny("REVIEWER_INITIAL_INPUT_WRITE_FAILED"))?.rows_affected();
    require(rows==1,"REVIEWER_INITIAL_INPUT_CAS_FAILED")?;
    tx.commit().await.map_err(|_|deny("REVIEWER_INITIAL_INPUT_COMMIT_FAILED"))?;
    Ok(PreinstalledReviewer {subject_id:subject,session_id:session,audience,factor_id:input.factor_id.into(),credential,cookie,csrf,aggregate_version:next})
}
