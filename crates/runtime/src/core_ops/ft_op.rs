//! Offline, independently signed initial OP trust. No session or grant issuance.
use super::*;
use crate::core_ops::install::{SignedInstallationPermit, permit_signing_bytes, verify_installation_permit};
use serde_json::{Value, json};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::io::Read;

const SINGLE_AUDIENCE: &str = "genezis.ft.initial-op.single-owner-v1";
fn single_owner() -> Result<bool, String> {
    match std::env::var("GENEZIS_FT_INITIAL_MODE") {
        Err(std::env::VarError::NotPresent) => Ok(false),
        Ok(mode) if mode == "single-owner-v1" => { profile()?; Ok(true) },
        _ => Err(denied()),
    }
}
const AUDIENCE: &str = "genezis.ft.initial-op.operator-v1";
fn denied() -> String { "FT_OP_TRUST_INVALID".into() }
fn profile() -> Result<(), String> {
    if std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1") { return Err(denied()); }
    Ok(())
}
fn field<'a>(pins: &'a Value, key: &str) -> Result<&'a str, String> {
    pins.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or_else(denied)
}
fn public(pins: &Value, key: &str) -> Result<VerifyingKey, String> {
    let raw = STANDARD.decode(field(pins,key)?).map_err(|_| denied())?;
    let bytes: [u8;32] = raw.try_into().map_err(|_| denied())?;
    let k = VerifyingKey::from_bytes(&bytes).map_err(|_| denied())?;
    if k.is_weak() { return Err(denied()); }
    Ok(k)
}
fn validate(pins: &Value, digest: &str) -> Result<(), String> {
    if digest.len()!=64 || !digest.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) { return Err(denied()); }
    let obj=pins.as_object().ok_or_else(denied)?;
    if single_owner()? {
        if obj.len()!=3 || field(pins,"mode")? != "single-owner-v1"
            || public(pins,"issuer")?.to_bytes() == public(pins,"cold")?.to_bytes() {
            return Err(denied());
        }
        return Ok(());
    }
    if obj.len()!=6 { return Err(denied()); }
    let mut keys=BTreeSet::new();
    for role in ["issuer","requester","authorizer","cold"] {
        if !keys.insert(public(pins,role)?.to_bytes()) { return Err(denied()); }
    }
    let r=field(pins,"requester_id")?;
    let a=field(pins,"authorizer_id")?;
    op_store::validate_id(r).map_err(|_| denied())?;
    op_store::validate_id(a).map_err(|_| denied())?;
    if r==a { return Err(denied()); }
    Ok(())
}
/// Shared offline payload: role, audience, permit challenge and all public pins.
pub fn signing_bytes(permit: &SignedInstallationPermit, pins: &Value, digest: &str, role: &str) -> Result<Vec<u8>,String> {
    validate(pins,digest)?;
    let single=single_owner()?;
    if (single && role != "issuer") || !["issuer","requester","authorizer"].contains(&role) { return Err(denied()); }
    let permit_bytes=permit_signing_bytes(permit).map_err(|_| denied())?;
    let mut body=json!({"audience":if single { SINGLE_AUDIENCE } else { AUDIENCE },"role":role,"challenge":permit.permit_id,
        "permit":STANDARD.encode(permit_bytes),"pins":pins,"config_sha256":digest});
    if single { body["mode"]=json!("single-owner-v1"); }
    let mut out=if single { b"GENEZIS_FT_SINGLE_OWNER_V1\0".to_vec() } else { b"GENEZIS_FT_INITIAL_OP_V1\0".to_vec() };
    out.extend(serde_json_canonicalizer::to_vec(&body).map_err(|_| denied())?);
    Ok(out)
}
fn directory(dir: &Path) -> Result<u32,String> {
    if !dir.is_absolute() || dir.components().any(|c| matches!(c,Component::ParentDir)) { return Err(denied()); }
    // Reject symlinks in every ancestor, including the custody directory.
    let mut path=std::path::PathBuf::new();
    for c in dir.components() {
        path.push(c);
        let m=fs::symlink_metadata(&path).map_err(|_| denied())?;
        if !m.is_dir() || m.file_type().is_symlink() || (m.mode() & 0o022 != 0 && !(m.uid()==0 && m.mode() & 0o1000 != 0)) { return Err(denied()); }
    }
    let m=fs::symlink_metadata(dir).map_err(|_| denied())?;
    if m.mode() & 0o777 != 0o700 { return Err(denied()); }
    Ok(m.uid())
}
fn read(dir: &Path, name: &str) -> Result<Vec<u8>,String> {
    let uid=directory(dir)?;
    let mut f=OpenOptions::new().read(true).custom_flags(0x20000 | 0x800).open(dir.join(name)).map_err(|_| denied())?;
    let m=f.metadata().map_err(|_| denied())?;
    if !m.is_file() || m.uid()!=uid || m.mode() & 0o777 != 0o600 || m.nlink()!=1 || m.len()>1_048_576 { return Err(denied()); }
    let mut bytes=Vec::new();
    (&mut f).take(1_048_577).read_to_end(&mut bytes).map_err(|_| denied())?;
    if bytes.len()>1_048_576 { return Err(denied()); }
    Ok(bytes)
}
fn inputs(dir: &Path,digest: &str,now: i64) -> Result<(SignedInstallationPermit,Value),String> {
    profile()?;
    let permit: SignedInstallationPermit=serde_json::from_slice(&read(dir,"permit.json")?).map_err(|_| denied())?;
    let pins: Value=serde_json::from_slice(&read(dir,"pins.json")?).map_err(|_| denied())?;
    validate(&pins,digest)?;
    if now < 0 || permit.schema_version != 3 || permit.config_version != 1 { return Err(denied()); }
    verify_installation_permit(&permit,now).map_err(|_| denied())?;
    let pk=STANDARD.decode(&permit.public_key_b64).map_err(|_| denied())?;
    if pk.as_slice()!=public(&pins,"issuer")?.as_bytes() { return Err(denied()); }
    let roles: &[&str] = if single_owner()? {
        // A single-owner bundle must not claim independent approval evidence.
        for name in ["requester.sig", "authorizer.sig"] {
            match fs::symlink_metadata(dir.join(name)) {
                Err(e) if e.kind()==std::io::ErrorKind::NotFound => {},
                _ => return Err(denied()),
            }
        }
        &["issuer"]
    } else { &["issuer","requester","authorizer"] };
    for &role in roles {
        let raw=read(dir,&format!("{role}.sig"))?;
        let text=std::str::from_utf8(&raw).map_err(|_| denied())?;
        let sig=STANDARD.decode(text.trim_end_matches('\n')).map_err(|_| denied())?;
        let signature=Signature::from_slice(&sig).map_err(|_| denied())?;
        public(&pins,role)?.verify_strict(&signing_bytes(&permit,&pins,digest,role)?,&signature).map_err(|_| denied())?;
    }
    Ok((permit,pins))
}
fn initial_state(permit: &SignedInstallationPermit,pins: &Value) -> Result<OpCaseState,String> {
    let mut state=OpCaseState::default();
    let head=OpTrustHead { version:1,auth_generation:1,issuer_id:"ft-initial-issuer".into(),issuer_epoch:1,
        provider_key_id:format!("ft-{}",hex_key(public(pins,"issuer")?.as_bytes())),deployment_id:permit.deployment_id.clone() };
    state.trust_head=Some(head.clone());
    // Initial installation only: no fabricated roles, principals, sessions or grants.
    if single_owner()? { return Ok(state); }
    for (role,kind) in [("requester",OpRole::Requester),("authorizer",OpRole::Authorizer)] {
        let id=field(pins,&format!("{role}_id"))?.to_owned();
        let entry=OpRosterEntry { roster_id:id.clone(),issuer_id:head.issuer_id.clone(),provider_subject:id.clone(),
            allowed_fingerprints:vec![hex_key(public(pins,role)?.as_bytes())],identity_epoch:1,role_epoch:1,role:kind,
            allowed_actions:vec![OpJitAction::ConfigRead,OpJitAction::ConfigApply,OpJitAction::ConfigActivate,OpJitAction::ConfigMigrate,OpJitAction::ReleaseSwitch],
            tenant_scopes:vec![],resource_scopes:vec![],enabled:true };
        state.roster.insert(id,entry);
    }
    Ok(state)
}
fn hex_key(bytes: &[u8]) -> String { bytes.iter().map(|b|format!("{b:02x}")).collect() }
/// One-shot import. create_new prevents replay and never overwrites existing authority.
pub fn prepare(dir: &Path,digest: &str,now: i64) -> Result<(),String> {
    let (permit,pins)=inputs(dir,digest,now)?;
    let store=OpAuthorityStoreFile { schema:OP_STORE_SCHEMA.into(),deployment_id:permit.deployment_id.clone(),
        server_mac_key_hex:op_store::fresh_secret_hex().map_err(|_| denied())?,op_case:initial_state(&permit,&pins)? };
    let bytes=serde_json::to_vec_pretty(&store).map_err(|_| denied())?;
    let mut f=OpenOptions::new().write(true).create_new(true).mode(0o600).open(dir.join("op-authority.json")).map_err(|_| "FT_OP_ALREADY_EXISTS".to_string())?;
    f.write_all(&bytes).and_then(|_| f.sync_all()).map_err(|_| denied())?;
    verify(dir,digest,now)
}
/// Re-read pins/signatures immediately before consumption. No authority mutation.
pub fn verify(dir: &Path,digest: &str,now: i64) -> Result<(),String> {
    let (permit,pins)=inputs(dir,digest,now)?;
    let store: OpAuthorityStoreFile=serde_json::from_slice(&read(dir,"op-authority.json")?).map_err(|_| denied())?;
    let expected=initial_state(&permit,&pins)?;
    if store.schema!=OP_STORE_SCHEMA || store.deployment_id!=permit.deployment_id || decode_hex_32(&store.server_mac_key_hex).is_err()
        || serde_json::to_value(&store.op_case).map_err(|_| denied())? != serde_json::to_value(expected).map_err(|_| denied())? { return Err(denied()); }
    Ok(())
}
