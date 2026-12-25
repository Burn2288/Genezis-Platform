//! Immutable versioned command metadata. Registry selection is never authority.
use std::{
    collections::BTreeMap,
    sync::{Arc, RwLock},
};

struct IndexCandidate<K, V> {
    entries: BTreeMap<K, V>,
}
impl<K: Ord, V> IndexCandidate<K, V> {
    fn build(entries: impl IntoIterator<Item = (K, V)>) -> Result<Self, RegistryError> {
        let mut candidate = BTreeMap::new();
        for (key, value) in entries {
            match candidate.entry(key) {
                std::collections::btree_map::Entry::Vacant(slot) => {
                    slot.insert(value);
                }
                std::collections::btree_map::Entry::Occupied(_) => {
                    return Err(RegistryError::RegistryConflict);
                }
            }
        }
        Ok(Self { entries: candidate })
    }
}
use super::{
    execution::{ExecutionContract, SchemaBindings, SchemaRole},
    policy::{PolicyRealm, PolicySpec},
};
use genezis_contracts::{OpaqueId, PositiveInteger};
use sha2::{Digest, Sha256};
use std::{cmp::Ordering, fmt};

#[derive(Clone, Eq, PartialEq)]
pub struct CommandId(OpaqueId);
impl CommandId {
    pub fn parse_selector(value: String) -> Result<Self, RegistryError> {
        OpaqueId::try_from(value)
            .map(Self)
            .map_err(|_| RegistryError::InvalidSelector)
    }
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}
impl Ord for CommandId {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_str().cmp(other.as_str())
    }
}
impl PartialOrd for CommandId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct ContractVersion(PositiveInteger);
impl ContractVersion {
    pub fn parse_selector(value: &str) -> Result<Self, RegistryError> {
        value
            .parse()
            .map(Self)
            .map_err(|_| RegistryError::InvalidSelector)
    }
    pub fn value(&self) -> &PositiveInteger {
        &self.0
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ContractManifest {
    V2,
}
impl ContractManifest {
    pub fn parse_selector(value: &str) -> Result<Self, RegistryError> {
        if value == "2" {
            Ok(Self::V2)
        } else {
            Err(RegistryError::UnsupportedManifest)
        }
    }
}
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct CommandKey {
    manifest: ContractManifest,
    child: CommandId,
    version: ContractVersion,
}
impl CommandKey {
    pub fn new(manifest: ContractManifest, child: CommandId, version: ContractVersion) -> Self {
        Self {
            manifest,
            child,
            version,
        }
    }
    pub fn manifest(&self) -> ContractManifest {
        self.manifest
    }
    pub fn command_id(&self) -> &CommandId {
        &self.child
    }
    pub fn contract_version(&self) -> &ContractVersion {
        &self.version
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DispatchLane {
    Normal,
    SecretIntake,
    OpAuth,
    OpCase,
    OpCaseRead,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExecutionKind {
    Read,
    ProtectedMutation,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RegistryError {
    InvalidSelector,
    UnsupportedManifest,
    UnknownCommand,
    UnsupportedCommandVersion,
    RegistryConflict,
    InvalidDescriptor,
    InvalidSchemaBinding,
    UnsupportedSchema,
    InvalidPortBinding,
    ReservedLaneMismatch,
    AuthorityUnavailable,
    StorageUnavailable,
    GenerationConflict,
}
impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "REGISTRY_UNAVAILABLE:{self:?}")
    }
}
impl std::error::Error for RegistryError {}
pub fn require_registry_publication_authority() -> Result<(), RegistryError> {
    Err(RegistryError::AuthorityUnavailable)
}

/// Static compiled metadata only; this struct is never deserialized from a request.
pub struct CommandDescriptor {
    key: CommandKey,
    module_owner: &'static str,
    lane: DispatchLane,
    kind: ExecutionKind,
    policy: PolicySpec,
    execution: ExecutionContract,
}
impl CommandDescriptor {
    pub(crate) fn new(
        key: CommandKey,
        module_owner: &'static str,
        lane: DispatchLane,
        kind: ExecutionKind,
        policy: PolicySpec,
        execution: ExecutionContract,
    ) -> Result<Self, RegistryError> {
        let descriptor = Self {
            key,
            module_owner,
            lane,
            kind,
            policy,
            execution,
        };
        descriptor.validate()?;
        Ok(descriptor)
    }
    pub fn key(&self) -> &CommandKey {
        &self.key
    }
    pub fn module_owner(&self) -> &str {
        self.module_owner
    }
    pub fn lane(&self) -> DispatchLane {
        self.lane
    }
    pub fn kind(&self) -> ExecutionKind {
        self.kind
    }
    pub(crate) fn policy(&self) -> &PolicySpec {
        &self.policy
    }
    pub(crate) fn execution(&self) -> &ExecutionContract {
        &self.execution
    }
    pub(crate) fn schemas(&self) -> &SchemaBindings {
        self.execution.schemas()
    }
    fn validate(&self) -> Result<(), RegistryError> {
        validate_identity(&self.key, self.lane, self.kind)?;
        let bootstrap = false;
        #[cfg(target_os = "linux")]
        let bootstrap = self.key.child.as_str() == "dev10.fixture.bootstrap.consume.v1";
        self.execution
            .validate_registration()
            .map_err(|_| RegistryError::InvalidDescriptor)?;
        let private_intake=cfg!(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))&&self.key.child.as_str()=="dev14.fixture.byob.intake.v1";
        let op_auth=cfg!(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))&&self.key.child.as_str()=="dev21.fixture.op.auth.v1";
        let op_case=cfg!(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))&&matches!(self.key.child.as_str(),"dev21.fixture.op.case.v1"|"dev21.fixture.op.case.read.v1");
        let expected_realm = if bootstrap {
            PolicyRealm::Bootstrap
        } else if private_intake {
            PolicyRealm::SecretIntake
        } else if op_auth {
            PolicyRealm::OpAuth
        } else if op_case {
            PolicyRealm::OpCase
        } else {
            PolicyRealm::Product
        };
        if !metadata_id(self.module_owner)
            || self.execution.module_owner() != self.module_owner
            || self.execution.kind() != self.kind
            || self.policy.lane() != self.lane
            || self.policy.realm() != expected_realm
            || !metadata_id(self.execution.handler().id())
            || !metadata_id(self.policy.selector_resolver())
            || !metadata_id(self.policy.capability())
            || !metadata_id(self.policy.assurance_policy())
        {
            return Err(RegistryError::InvalidDescriptor);
        }
        let policy_ports = validate_ports(self.policy.port_ids())?;
        if policy_ports != validate_ports(self.execution.handler().port_ids())? {
            return Err(RegistryError::InvalidPortBinding);
        }
        let required_policy = match self.kind {
            ExecutionKind::Read => PolicySpec::fixture_read(),
            ExecutionKind::ProtectedMutation => PolicySpec::fixture_mutation(),
        };
        #[cfg(target_os = "linux")]
        let required_policy = if bootstrap {
            PolicySpec::bootstrap_session()
        } else {
            required_policy
        };
        #[cfg(all(
            feature = "dev07-isolated-harness",
            debug_assertions,
            target_os = "linux"
        ))]
        let required_policy = if self.key.child.as_str() == "dev10.fixture.session.establish.v1" {
            PolicySpec::application_session()
        } else {
            required_policy
        };
        #[cfg(all(
            feature = "dev07-isolated-harness",
            debug_assertions,
            target_os = "linux"
        ))]
        let required_policy = if self.key.child.as_str() == "dev10.fixture.session.revoke.v1" {
            PolicySpec::revoke_session()
        } else {
            required_policy
        };
        #[cfg(all(
            feature = "dev07-isolated-harness",
            debug_assertions,
            target_os = "linux"
        ))]
        let required_policy = if self.key.child.as_str() == "dev10.fixture.session.refresh.v1" {
            PolicySpec::refresh_session()
        } else {
            required_policy
        };
        #[cfg(all(feature="dev07-isolated-harness", debug_assertions, target_os="linux"))]
        let required_policy=if self.key.child.as_str()=="dev11.fixture.mfa.execute.v1" { PolicySpec::mfa() } else {required_policy};
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        let required_policy=if self.key.child.as_str()=="dev12.fixture.authority.execute.v1" {PolicySpec::authority()}else{required_policy};
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        let required_policy=if self.key.child.as_str()=="dev13.fixture.project-team.execute.v1" {PolicySpec::project_team()}else{required_policy};
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        let required_policy=match self.key.child.as_str(){"dev14.fixture.byob.execute.v1"=>PolicySpec::byob(),"dev14.fixture.byob.intake.v1"=>PolicySpec::byob_intake(),_=>required_policy};
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        let required_policy=if self.key.child.as_str()=="dev16.fixture.events.execute.v1"{PolicySpec::event_inbox()}else{required_policy};
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        let required_policy=if self.key.child.as_str()=="dev17.fixture.effects.execute.v1"{PolicySpec::effect_outbox()}else{required_policy};
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        let required_policy=if self.key.child.as_str()=="dev18.fixture.rules.execute.v1"{PolicySpec::rules()}else{required_policy};
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        let required_policy=if self.key.child.as_str()=="dev19.fixture.automation.execute.v1"{PolicySpec::automation()}else{required_policy};
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        let required_policy=if self.key.child.as_str()=="dev20.fixture.support.execute.v1"{PolicySpec::support()}else{required_policy};
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        let required_policy=match self.key.child.as_str(){"dev21.fixture.op.auth.v1"=>PolicySpec::op_auth(),"dev21.fixture.op.case.v1"=>PolicySpec::op_case(),"dev21.fixture.op.case.read.v1"=>PolicySpec::op_case_read(),_=>required_policy};
        #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
        let required_policy=if self.key.child.as_str()=="dev22.fixture.privacy.execute.v1"{PolicySpec::privacy()}else{required_policy};
        if self.policy != required_policy {
            return Err(RegistryError::InvalidDescriptor);
        }
        let schemas = self.schemas();
        for (schema, role) in [
            (schemas.request(), SchemaRole::Request),
            (schemas.result(), SchemaRole::Result),
            (schemas.error(), SchemaRole::Error),
        ] {
            if schema.role() != role
                || schema.child() != self.key.child.as_str()
                || schema.version() != self.key.version.value()
                || !local_reference(schema.reference())
                || schema.validator_id() != "dev09.closed-schema.v1"
                || <[u8; 32]>::from(Sha256::digest(schema.source().as_bytes())) != schema.digest()
            {
                return Err(RegistryError::InvalidSchemaBinding);
            }
        }
        Ok(())
    }
    fn hash_into(&self, hash: &mut Sha256) {
        for bytes in [
            b"manifest2".as_slice(),
            self.key.child.as_str().as_bytes(),
            self.key.version.value().to_string().as_bytes(),
            self.module_owner.as_bytes(),
            lane_name(self.lane).as_bytes(),
            kind_name(self.kind).as_bytes(),
            self.execution.handler().id().as_bytes(),
        ] {
            frame(hash, bytes);
        }
        frame(hash, &self.policy.fingerprint_material());
        frame(hash, &self.execution.fingerprint_material());
        let mut ports = self.execution.handler().port_ids().to_vec();
        ports.sort_unstable();
        for port in ports {
            frame(hash, port.as_bytes());
        }
        for (schema, role) in [
            (self.schemas().request(), b"request".as_slice()),
            (self.schemas().result(), b"result".as_slice()),
            (self.schemas().error(), b"error".as_slice()),
        ] {
            frame(hash, role);
            frame(hash, schema.reference().as_bytes());
            frame(hash, schema.validator_id().as_bytes());
            frame(hash, &schema.digest());
        }
    }
}
fn metadata_id(value: &str) -> bool {
    (1..=128).contains(&value.chars().count()) && !value.chars().any(char::is_control)
}
fn local_reference(value: &str) -> bool {
    let Some(root) = value.strip_suffix('#') else {
        return false;
    };
    metadata_id(value)
        && !root.is_empty()
        && !root.contains([':', '\\', '%', '#'])
        && root
            .split('/')
            .all(|segment| !matches!(segment, "" | "." | ".."))
}
fn validate_ports<'a>(
    ports: &'a [&str],
) -> Result<std::collections::BTreeSet<&'a str>, RegistryError> {
    if ports.is_empty() || ports.len() > 30 || ports.iter().any(|p| !metadata_id(p)) {
        return Err(RegistryError::InvalidPortBinding);
    }
    let set: std::collections::BTreeSet<_> = ports.iter().copied().collect();
    if set.len() != ports.len() {
        return Err(RegistryError::InvalidPortBinding);
    }
    Ok(set)
}
fn validate_identity(
    key: &CommandKey,
    lane: DispatchLane,
    kind: ExecutionKind,
) -> Result<(), RegistryError> {
    let id = key.child.as_str();
    #[cfg(target_os = "linux")]
    if id == "dev10.fixture.bootstrap.consume.v1" {
        return if lane == DispatchLane::Normal
            && kind == ExecutionKind::ProtectedMutation
            && key.version.value() == &"1".parse::<PositiveInteger>().expect("constant")
        {
            Ok(())
        } else {
            Err(RegistryError::InvalidDescriptor)
        };
    }
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    ))]
    if matches!(
        id,
        "dev10.fixture.session.establish.v1"
            | "dev10.fixture.session.revoke.v1"
            | "dev10.fixture.session.refresh.v1"
            | "dev11.fixture.mfa.execute.v1"
            | "dev12.fixture.authority.execute.v1"
            | "dev13.fixture.project-team.execute.v1"
            | "dev14.fixture.byob.execute.v1"
            | "dev16.fixture.events.execute.v1"
            | "dev17.fixture.effects.execute.v1"
            | "dev18.fixture.rules.execute.v1"
            | "dev19.fixture.automation.execute.v1"
            | "dev20.fixture.support.execute.v1"
            | "dev22.fixture.privacy.execute.v1"
    ) {
        return if lane == DispatchLane::Normal
            && kind == ExecutionKind::ProtectedMutation
            && key.version.value() == &"1".parse::<PositiveInteger>().expect("constant")
        {
            Ok(())
        } else {
            Err(RegistryError::InvalidDescriptor)
        };
    }
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    if id=="dev14.fixture.byob.intake.v1"{
        return if lane==DispatchLane::SecretIntake&&kind==ExecutionKind::ProtectedMutation&&key.version.value()==&"1".parse::<PositiveInteger>().expect("constant"){Ok(())}else{Err(RegistryError::InvalidDescriptor)};
    }
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    if id=="dev21.fixture.op.auth.v1"{
        return if lane==DispatchLane::OpAuth&&kind==ExecutionKind::ProtectedMutation&&key.version.value()==&"1".parse::<PositiveInteger>().expect("constant"){Ok(())}else{Err(RegistryError::InvalidDescriptor)};
    }
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    if id=="dev21.fixture.op.case.v1"{
        return if lane==DispatchLane::OpCase&&kind==ExecutionKind::ProtectedMutation&&key.version.value()==&"1".parse::<PositiveInteger>().expect("constant"){Ok(())}else{Err(RegistryError::InvalidDescriptor)};
    }
    #[cfg(all(feature="dev07-isolated-harness",debug_assertions,target_os="linux"))]
    if id=="dev21.fixture.op.case.read.v1"{
        return if lane==DispatchLane::OpCaseRead&&kind==ExecutionKind::ProtectedMutation&&key.version.value()==&"1".parse::<PositiveInteger>().expect("constant"){Ok(())}else{Err(RegistryError::InvalidDescriptor)};
    }
    if lane != DispatchLane::Normal {
        return Err(RegistryError::ReservedLaneMismatch);
    }
    let bridge = matches!(id, "dev08.fixture.create.v1" | "dev08.fixture.update.v1");
    if !bridge && (!id.starts_with("dev09.fixture.") || id == "dev09.fixture.") {
        return Err(RegistryError::ReservedLaneMismatch);
    }
    if bridge {
        if kind != ExecutionKind::ProtectedMutation
            || key.version.value() != &"1".parse::<PositiveInteger>().expect("fixed positive")
        {
            return Err(RegistryError::InvalidDescriptor);
        }
    } else if kind != ExecutionKind::Read {
        return Err(RegistryError::InvalidDescriptor);
    }
    Ok(())
}
fn frame(hash: &mut Sha256, bytes: &[u8]) {
    hash.update((bytes.len() as u64).to_be_bytes());
    hash.update(bytes);
}
fn lane_name(value: DispatchLane) -> &'static str {
    match value {
        DispatchLane::Normal => "NORMAL",
        DispatchLane::SecretIntake => "SECRET_INTAKE",
        DispatchLane::OpAuth => "OP_AUTH",
        DispatchLane::OpCase => "OP_CASE",
        DispatchLane::OpCaseRead => "OP_CASE_READ",
    }
}
fn kind_name(value: ExecutionKind) -> &'static str {
    match value {
        ExecutionKind::Read => "READ",
        ExecutionKind::ProtectedMutation => "PROTECTED_MUTATION",
    }
}

pub(crate) struct TrustedModuleRegistration {
    descriptor: CommandDescriptor,
}
impl TrustedModuleRegistration {
    pub(crate) fn new(descriptor: CommandDescriptor) -> Result<Self, RegistryError> {
        descriptor.validate()?;
        Ok(Self { descriptor })
    }
}
pub(crate) struct RegistryCandidate {
    entries: BTreeMap<CommandKey, CommandDescriptor>,
    fingerprint: RegistryFingerprint,
}
impl RegistryCandidate {
    pub(crate) fn build(modules: Vec<TrustedModuleRegistration>) -> Result<Self, RegistryError> {
        let mut entries = Vec::with_capacity(modules.len());
        for module in modules {
            module.descriptor.validate()?;
            entries.push((module.descriptor.key.clone(), module.descriptor));
        }
        let entries = IndexCandidate::build(entries)
            .map_err(|_| RegistryError::RegistryConflict)?
            .entries;
        let mut hash = Sha256::new();
        frame(&mut hash, b"genezis.registry.semantic.v1");
        for descriptor in entries.values() {
            descriptor.hash_into(&mut hash);
        }
        Ok(Self {
            entries,
            fingerprint: RegistryFingerprint(hash.finalize().into()),
        })
    }
    pub(crate) fn into_snapshot(self, generation: PositiveInteger) -> RegistrySnapshot {
        RegistrySnapshot {
            generation,
            entries: self.entries,
            fingerprint: self.fingerprint,
        }
    }
}
#[derive(Clone, Eq, PartialEq)]
pub struct RegistryFingerprint([u8; 32]);
impl RegistryFingerprint {
    pub fn as_hex(&self) -> String {
        self.0.iter().map(|b| format!("{b:02x}")).collect()
    }
}
pub struct RegistrySnapshot {
    generation: PositiveInteger,
    entries: BTreeMap<CommandKey, CommandDescriptor>,
    fingerprint: RegistryFingerprint,
}
impl RegistrySnapshot {
    pub fn lookup(self: &Arc<Self>, key: &CommandKey) -> Result<SelectedCommand, RegistryError> {
        if self.entries.contains_key(key) {
            return Ok(SelectedCommand {
                snapshot: Arc::clone(self),
                key: key.clone(),
            });
        }
        if self
            .entries
            .keys()
            .any(|known| known.manifest == key.manifest && known.child == key.child)
        {
            Err(RegistryError::UnsupportedCommandVersion)
        } else {
            Err(RegistryError::UnknownCommand)
        }
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn fingerprint(&self) -> &RegistryFingerprint {
        &self.fingerprint
    }
    pub fn generation(&self) -> &PositiveInteger {
        &self.generation
    }
}
#[derive(Clone)]
pub struct SelectedCommand {
    snapshot: Arc<RegistrySnapshot>,
    key: CommandKey,
}
impl SelectedCommand {
    pub fn descriptor(&self) -> &CommandDescriptor {
        self.snapshot
            .entries
            .get(&self.key)
            .expect("private immutable selected key")
    }
    pub fn same_registration(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.snapshot, &other.snapshot) && self.key == other.key
    }
    pub fn generation(&self) -> &PositiveInteger {
        self.snapshot.generation()
    }
    pub fn fingerprint(&self) -> &RegistryFingerprint {
        self.snapshot.fingerprint()
    }
}
pub(crate) struct RegistrySlot {
    current: RwLock<Arc<RegistrySnapshot>>,
}
impl RegistrySlot {
    pub(crate) fn new(snapshot: RegistrySnapshot) -> Self {
        Self {
            current: RwLock::new(Arc::new(snapshot)),
        }
    }
    pub(crate) fn snapshot(&self) -> Result<Arc<RegistrySnapshot>, RegistryError> {
        self.current
            .read()
            .map(|v| Arc::clone(&v))
            .map_err(|_| RegistryError::StorageUnavailable)
    }
    pub(crate) fn activate(
        &self,
        expected: &PositiveInteger,
        next: PositiveInteger,
        candidate: RegistryCandidate,
    ) -> Result<(), RegistryError> {
        let mut current = self
            .current
            .write()
            .map_err(|_| RegistryError::StorageUnavailable)?;
        if current.generation() != expected || &next <= current.generation() {
            return Err(RegistryError::GenerationConflict);
        }
        *current = Arc::new(candidate.into_snapshot(next));
        Ok(())
    }
}
macro_rules! redacted { ($($t:ty),*) => { $(impl fmt::Debug for $t { fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result { f.write_str(concat!(stringify!($t),"([redacted])")) } })* }; }
redacted!(
    CommandId,
    ContractVersion,
    CommandKey,
    CommandDescriptor,
    RegistryCandidate,
    RegistrySnapshot,
    RegistryFingerprint,
    SelectedCommand,
    TrustedModuleRegistration,
    RegistrySlot
);

#[cfg(test)]
mod domain_tests {
    use super::*;
    fn key(child: &str, version: &str) -> CommandKey {
        CommandKey::new(
            ContractManifest::V2,
            CommandId::parse_selector(child.into()).unwrap(),
            ContractVersion::parse_selector(version).unwrap(),
        )
    }
    fn registration(child: &'static str, version: &str) -> TrustedModuleRegistration {
        let contract =
            super::super::execution::synthetic_contract(child, version.parse().unwrap()).unwrap();
        let kind = contract.kind();
        let policy = match kind {
            ExecutionKind::Read => PolicySpec::fixture_read(),
            ExecutionKind::ProtectedMutation => PolicySpec::fixture_mutation(),
        };
        TrustedModuleRegistration::new(
            CommandDescriptor::new(
                key(child, version),
                "MOD-06",
                DispatchLane::Normal,
                kind,
                policy,
                contract,
            )
            .unwrap(),
        )
        .unwrap()
    }
    fn snapshot(ids: &[&'static str]) -> RegistrySnapshot {
        RegistryCandidate::build(ids.iter().map(|id| registration(id, "1")).collect())
            .unwrap()
            .into_snapshot("1".parse().unwrap())
    }
    // F-28.01–03 / A-58, A-63. Local snapshots only: exercise the compiled
    // registration factory and functional dispatcher without an HTTP listener.
    #[tokio::test]
    async fn ft28_registration_dispatch_and_extension() {
        use crate::command_dispatch::{
            dispatcher::{DispatchRequest, Dispatcher, DispatchStage},
            execution::fixture_registrations,
        };
        let compiled = |extended| fixture_registrations(extended, false).unwrap();
        let first = RegistryCandidate::build(compiled(false)).unwrap();
        let slot = RegistrySlot::new(first.into_snapshot("1".parse().unwrap()));
        let old = slot.snapshot().unwrap();
        assert_eq!(old.len(), 1);
        let mut duplicate = compiled(true);
        duplicate.extend(compiled(false));
        assert!(matches!(RegistryCandidate::build(duplicate), Err(RegistryError::RegistryConflict)));
        assert!(Arc::ptr_eq(&old, &slot.snapshot().unwrap()));

        let extension = "dev09.fixture.extension.v1";
        let request = |child: &str, version: &str, scope: &str| DispatchRequest::new(
            key(child, version),
            serde_json::to_vec(&serde_json::json!({
                "request_id":"ft28", "scope_id":scope, "input":{"text":"Я!"}
            })).unwrap(),
        );
        let base = Dispatcher::from_snapshot(old.clone());
        let echo = base.dispatch_core_ops_functional(
            request("dev09.fixture.echo.v1", "1", "fixture-tenant-a")
        ).await.unwrap();
        assert_eq!(echo.trace().handler_calls(), 1);
        assert_eq!(serde_json::from_slice::<serde_json::Value>(echo.wire()).unwrap()["result"]["echo"], "Я!");

        slot.activate(&"1".parse().unwrap(), "2".parse().unwrap(),
            RegistryCandidate::build(compiled(true)).unwrap()).unwrap();
        let next = slot.snapshot().unwrap();
        assert_eq!(next.len(), 2);
        assert_ne!(old.fingerprint().as_hex(), next.fingerprint().as_hex());
        let active = Dispatcher::from_snapshot(next);
        for (dispatcher, version, scope) in [
            (&base, "1", "fixture-tenant-a"),
            (&active, "2", "fixture-tenant-a"),
            (&active, "1", "fixture-tenant-b"),
        ] {
            let refusal = dispatcher.dispatch_core_ops_functional(
                request(extension, version, scope)
            ).await.unwrap_err();
            assert_eq!(refusal.trace().handler_calls(), 0);
        }
        let public = active.dispatch(request(extension, "1", "fixture-tenant-a")).await.unwrap_err();
        assert_eq!(public.trace().handler_calls(), 0);
        let result = active.dispatch_core_ops_functional(
            request(extension, "1", "fixture-tenant-a")
        ).await.unwrap();
        assert_eq!(result.trace().handler_calls(), 1);
        assert_eq!(result.trace().stages().last(), Some(DispatchStage::Released));
        assert!(result.trace().stages().eq(echo.trace().stages()));
        let body: serde_json::Value = serde_json::from_slice(result.wire()).unwrap();
        assert_eq!(body["result"], serde_json::json!({"length":2}));
    }

    #[test]
    fn selector_versions_are_exact_unbounded_and_id_is_not_normalized() {
        assert_eq!(
            ContractVersion::parse_selector("1.0e0").unwrap(),
            ContractVersion::parse_selector("1").unwrap()
        );
        assert!(ContractVersion::parse_selector("1e100000").is_ok());
        assert!(ContractVersion::parse_selector("0").is_err());
        assert_eq!(
            CommandId::parse_selector(" Child ".into())
                .unwrap()
                .as_str(),
            " Child "
        );
        assert!(CommandId::parse_selector("я".repeat(128)).is_ok());
        assert!(CommandId::parse_selector("я".repeat(129)).is_err());
        assert_eq!(
            ContractManifest::parse_selector("1"),
            Err(RegistryError::UnsupportedManifest)
        );
    }
    #[test]
    fn domain_lookup_distinguishes_unknown_and_unsupported_without_fallback() {
        let registry = Arc::new(
            RegistryCandidate::build(vec![
                registration("dev09.fixture.echo.v1", "1"),
                registration("dev09.fixture.echo.v1", "3"),
            ])
            .unwrap()
            .into_snapshot("1".parse().unwrap()),
        );
        assert!(
            registry
                .lookup(&key("dev09.fixture.echo.v1", "1.0"))
                .is_ok()
        );
        assert!(registry.lookup(&key("dev09.fixture.echo.v1", "3")).is_ok());
        assert_eq!(
            registry
                .lookup(&key("dev09.fixture.echo.v1", "2"))
                .unwrap_err(),
            RegistryError::UnsupportedCommandVersion
        );
        assert_eq!(
            registry
                .lookup(&key("dev09.fixture.echo.v1", "1e100000"))
                .unwrap_err(),
            RegistryError::UnsupportedCommandVersion
        );
        assert_eq!(
            registry
                .lookup(&key("Dev09.fixture.echo.v1", "1"))
                .unwrap_err(),
            RegistryError::UnknownCommand
        );
    }
    #[test]
    fn domain_duplicate_rejection_does_not_replace_current_snapshot() {
        let slot = RegistrySlot::new(snapshot(&["dev09.fixture.echo.v1"]));
        let old = slot.snapshot().unwrap();
        let duplicate = RegistryCandidate::build(vec![
            registration("dev09.fixture.extension.v1", "1"),
            registration("dev09.fixture.extension.v1", "1"),
        ]);
        assert_eq!(duplicate.unwrap_err(), RegistryError::RegistryConflict);
        assert!(Arc::ptr_eq(&old, &slot.snapshot().unwrap()));
        assert_eq!(old.len(), 1);
    }
    #[test]
    fn reserved_ids_lanes_and_mutation_aliases_cannot_become_normal() {
        for id in [
            "CR-17.registry.dispatch.v1",
            "CR-02.op.session.read.v1",
            "CR-01.custody.intake.v1",
            "bootstrap.session.establish",
            "dev09.fixture.",
        ] {
            assert_eq!(
                validate_identity(&key(id, "1"), DispatchLane::Normal, ExecutionKind::Read),
                Err(RegistryError::ReservedLaneMismatch)
            );
        }
        for lane in [
            DispatchLane::SecretIntake,
            DispatchLane::OpAuth,
            DispatchLane::OpCase,
            DispatchLane::OpCaseRead,
        ] {
            assert_eq!(
                validate_identity(
                    &key("dev09.fixture.echo.v1", "1"),
                    lane,
                    ExecutionKind::Read
                ),
                Err(RegistryError::ReservedLaneMismatch)
            );
        }
        assert_eq!(
            validate_identity(
                &key("dev09.fixture.create.v1", "1"),
                DispatchLane::Normal,
                ExecutionKind::ProtectedMutation
            ),
            Err(RegistryError::InvalidDescriptor)
        );
        assert_eq!(
            validate_identity(
                &key("dev08.fixture.create.v1", "2"),
                DispatchLane::Normal,
                ExecutionKind::ProtectedMutation
            ),
            Err(RegistryError::InvalidDescriptor)
        );
        assert_eq!(
            validate_identity(
                &key("dev08.fixture.update.v1", "1"),
                DispatchLane::Normal,
                ExecutionKind::Read
            ),
            Err(RegistryError::InvalidDescriptor)
        );
    }
    #[test]
    fn actual_contract_owner_key_kind_and_port_mismatches_reject() {
        let c = || {
            super::super::execution::synthetic_contract(
                "dev09.fixture.echo.v1",
                "1".parse().unwrap(),
            )
            .unwrap()
        };
        assert_eq!(
            CommandDescriptor::new(
                key("dev09.fixture.echo.v1", "1"),
                "MOD-01",
                DispatchLane::Normal,
                ExecutionKind::Read,
                PolicySpec::fixture_read(),
                c()
            )
            .unwrap_err(),
            RegistryError::InvalidDescriptor
        );
        assert_eq!(
            CommandDescriptor::new(
                key("dev09.fixture.extension.v1", "1"),
                "MOD-06",
                DispatchLane::Normal,
                ExecutionKind::Read,
                PolicySpec::fixture_read(),
                c()
            )
            .unwrap_err(),
            RegistryError::InvalidSchemaBinding
        );
        let other_ports = PolicySpec::new(
            PolicyRealm::Product,
            DispatchLane::Normal,
            "resolver",
            "capability",
            "assurance",
            &["other.port"],
        )
        .unwrap();
        assert_eq!(
            CommandDescriptor::new(
                key("dev09.fixture.echo.v1", "1"),
                "MOD-06",
                DispatchLane::Normal,
                ExecutionKind::Read,
                other_ports,
                c()
            )
            .unwrap_err(),
            RegistryError::InvalidPortBinding
        );
    }
    #[test]
    fn remote_and_traversal_schema_references_are_rejected() {
        for reference in [
            "https://example/schema#",
            "../schema#",
            "/absolute#",
            "x/%2e%2e/schema#",
            "schema#/$defs/request",
        ] {
            assert!(!local_reference(reference));
        }
        assert!(local_reference("dev09.fixture.echo.request#"));
        let c = super::super::execution::synthetic_contract(
            "dev09.fixture.echo.v1",
            "1".parse().unwrap(),
        )
        .unwrap();
        let request = super::super::execution::BoundSchema::compiled(
            "dev09.fixture.echo.v1",
            "1".parse().unwrap(),
            SchemaRole::Request,
            "https://example/schema#",
            c.schemas().request().source(),
        )
        .unwrap();
        let schemas = SchemaBindings::new(
            request,
            c.schemas().result().clone(),
            c.schemas().error().clone(),
        )
        .unwrap();
        let bad = ExecutionContract::new(schemas, c.handler().clone()).unwrap();
        assert_eq!(
            CommandDescriptor::new(
                key("dev09.fixture.echo.v1", "1"),
                "MOD-06",
                DispatchLane::Normal,
                ExecutionKind::Read,
                PolicySpec::fixture_read(),
                bad
            )
            .unwrap_err(),
            RegistryError::InvalidSchemaBinding
        );
    }
    #[test]
    fn fingerprint_orders_entries_and_covers_schema_and_handler_bindings() {
        let a = snapshot(&["dev09.fixture.echo.v1", "dev09.fixture.extension.v1"]);
        let b = snapshot(&["dev09.fixture.extension.v1", "dev09.fixture.echo.v1"]);
        assert_eq!(a.fingerprint(), b.fingerprint());
        assert_ne!(
            a.fingerprint(),
            snapshot(&["dev09.fixture.echo.v1"]).fingerprint()
        );
        let mut changed = registration("dev09.fixture.echo.v1", "1");
        let c = &changed.descriptor.execution;
        let request = super::super::execution::BoundSchema::compiled(
            "dev09.fixture.echo.v1",
            "1".parse().unwrap(),
            SchemaRole::Request,
            "alternate.request#",
            c.schemas().request().source(),
        )
        .unwrap();
        changed.descriptor.execution = ExecutionContract::new(
            SchemaBindings::new(
                request,
                c.schemas().result().clone(),
                c.schemas().error().clone(),
            )
            .unwrap(),
            c.handler().clone(),
        )
        .unwrap();
        let changed = RegistryCandidate::build(vec![changed])
            .unwrap()
            .into_snapshot("1".parse().unwrap());
        assert_ne!(
            changed.fingerprint(),
            snapshot(&["dev09.fixture.echo.v1"]).fingerprint()
        );
    }
    #[test]
    fn held_selection_identity_is_generation_instance_not_equal_fingerprint() {
        let slot = RegistrySlot::new(snapshot(&["dev09.fixture.echo.v1"]));
        let held = slot
            .snapshot()
            .unwrap()
            .lookup(&key("dev09.fixture.echo.v1", "1"))
            .unwrap();
        assert!(held.same_registration(&held.clone()));
        let candidate =
            RegistryCandidate::build(vec![registration("dev09.fixture.echo.v1", "1")]).unwrap();
        slot.activate(&"1".parse().unwrap(), "2".parse().unwrap(), candidate)
            .unwrap();
        let next = slot
            .snapshot()
            .unwrap()
            .lookup(&key("dev09.fixture.echo.v1", "1"))
            .unwrap();
        assert_eq!(held.fingerprint(), next.fingerprint());
        assert!(!held.same_registration(&next));
        assert_eq!(held.generation(), &"1".parse::<PositiveInteger>().unwrap());
        assert_eq!(next.generation(), &"2".parse::<PositiveInteger>().unwrap());
    }
    #[test]
    fn domain_stale_activation_is_atomic_and_authority_is_always_unavailable() {
        let slot = RegistrySlot::new(snapshot(&["dev09.fixture.echo.v1"]));
        let old = slot.snapshot().unwrap();
        let candidate =
            RegistryCandidate::build(vec![registration("dev09.fixture.extension.v1", "1")])
                .unwrap();
        assert_eq!(
            slot.activate(&"2".parse().unwrap(), "3".parse().unwrap(), candidate),
            Err(RegistryError::GenerationConflict)
        );
        assert!(Arc::ptr_eq(&old, &slot.snapshot().unwrap()));
        assert_eq!(
            require_registry_publication_authority(),
            Err(RegistryError::AuthorityUnavailable)
        );
        assert!(!format!("{:?}", key("private-selector", "1")).contains("private-selector"));
    }
}

#[cfg(test)]
mod activation_race_tests {
    use super::*;
    fn candidate(child: &'static str) -> RegistryCandidate {
        let contract =
            super::super::execution::synthetic_contract(child, "1".parse().unwrap()).unwrap();
        let descriptor = CommandDescriptor::new(
            CommandKey::new(
                ContractManifest::V2,
                CommandId::parse_selector(child.into()).unwrap(),
                ContractVersion::parse_selector("1").unwrap(),
            ),
            "MOD-06",
            DispatchLane::Normal,
            ExecutionKind::Read,
            PolicySpec::fixture_read(),
            contract,
        )
        .unwrap();
        RegistryCandidate::build(vec![TrustedModuleRegistration::new(descriptor).unwrap()]).unwrap()
    }
    #[test]
    fn actual_registry_slot_concurrent_expected_generation_has_one_winner() {
        let slot = Arc::new(RegistrySlot::new(
            candidate("dev09.fixture.echo.v1").into_snapshot("1".parse().unwrap()),
        ));
        let held = slot.snapshot().unwrap();
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let workers: Vec<_> = ["dev09.fixture.echo.v1", "dev09.fixture.extension.v1"]
            .into_iter()
            .map(|child| {
                let slot = Arc::clone(&slot);
                let barrier = Arc::clone(&barrier);
                let next = candidate(child);
                std::thread::spawn(move || {
                    barrier.wait();
                    slot.activate(&"1".parse().unwrap(), "2".parse().unwrap(), next)
                })
            })
            .collect();
        let results: Vec<_> = workers.into_iter().map(|t| t.join().unwrap()).collect();
        assert_eq!(results.iter().filter(|v| v.is_ok()).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter(|v| **v == Err(RegistryError::GenerationConflict))
                .count(),
            1
        );
        assert_eq!(held.generation(), &"1".parse::<PositiveInteger>().unwrap());
        assert_eq!(
            slot.snapshot().unwrap().generation(),
            &"2".parse::<PositiveInteger>().unwrap()
        );
        assert_eq!(slot.snapshot().unwrap().len(), 1);
    }
}

#[cfg(test)]
mod semantic_binding_tests {
    use super::super::execution::{
        self, ExecutionError, HandlerBinding, ScopedReadView, ValidatedInput,
    };
    use super::*;
    fn metadata_only_handler(
        _: &ValidatedInput,
        _: &ScopedReadView<'_>,
    ) -> Result<Vec<u8>, ExecutionError> {
        panic!("Registry registration must not invoke handler code")
    }
    fn key() -> CommandKey {
        CommandKey::new(
            ContractManifest::V2,
            CommandId::parse_selector("dev09.fixture.echo.v1".into()).unwrap(),
            ContractVersion::parse_selector("1").unwrap(),
        )
    }
    fn fingerprint(handler_id: &'static str) -> RegistryFingerprint {
        let original =
            execution::synthetic_contract("dev09.fixture.echo.v1", "1".parse().unwrap()).unwrap();
        let contract = ExecutionContract::new(
            original.schemas().clone(),
            HandlerBinding::read(handler_id, metadata_only_handler).unwrap(),
        )
        .unwrap();
        let descriptor = CommandDescriptor::new(
            key(),
            "MOD-06",
            DispatchLane::Normal,
            ExecutionKind::Read,
            PolicySpec::fixture_read(),
            contract,
        )
        .unwrap();
        RegistryCandidate::build(vec![TrustedModuleRegistration::new(descriptor).unwrap()])
            .unwrap()
            .into_snapshot("1".parse().unwrap())
            .fingerprint()
            .clone()
    }
    #[test]
    fn stable_handler_identity_changes_fingerprint_without_executing_callback() {
        assert_eq!(
            fingerprint("compiled.handler.a"),
            fingerprint("compiled.handler.a")
        );
        assert_ne!(
            fingerprint("compiled.handler.a"),
            fingerprint("compiled.handler.b")
        );
    }
    #[test]
    fn matching_port_set_does_not_hide_wrong_policy_requirements() {
        let contract =
            execution::synthetic_contract("dev09.fixture.echo.v1", "1".parse().unwrap()).unwrap();
        let policy = PolicySpec::new(
            PolicyRealm::Product,
            DispatchLane::Normal,
            "wrong.resolver",
            "wrong.capability",
            "wrong.assurance",
            &["dev09.fixture.read.v1"],
        )
        .unwrap();
        assert_eq!(
            CommandDescriptor::new(
                key(),
                "MOD-06",
                DispatchLane::Normal,
                ExecutionKind::Read,
                policy,
                contract
            )
            .unwrap_err(),
            RegistryError::InvalidDescriptor
        );
    }
}
