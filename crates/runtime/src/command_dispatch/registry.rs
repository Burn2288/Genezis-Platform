//! Registry implementation in preparation: private, dependency-independent index
//! and snapshot algorithms. Domain descriptors/policy/handler seams are not yet
//! wired; these helpers confer no registration or execution authority.
use std::{
    collections::BTreeMap,
    sync::{Arc, RwLock},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum IndexError {
    DuplicateKey,
    GenerationConflict,
    Unavailable,
}

/// Construct completely off-slot. Even an identical duplicate rejects the whole
/// candidate, rather than silently replacing the first descriptor's binding.
struct IndexCandidate<K, V> {
    entries: BTreeMap<K, V>,
}
impl<K: Ord, V> IndexCandidate<K, V> {
    fn build(entries: impl IntoIterator<Item = (K, V)>) -> Result<Self, IndexError> {
        let mut candidate = BTreeMap::new();
        for (key, value) in entries {
            match candidate.entry(key) {
                std::collections::btree_map::Entry::Vacant(slot) => {
                    slot.insert(value);
                }
                std::collections::btree_map::Entry::Occupied(_) => {
                    return Err(IndexError::DuplicateKey);
                }
            }
        }
        Ok(Self { entries: candidate })
    }
}

/// G is the owner's exact ordered generation type, not a machine-integer cap.
/// No session, actor, grant, proof or current revocation snapshot is stored here.
struct IndexSnapshot<K, V, G> {
    generation: G,
    entries: BTreeMap<K, V>,
}
impl<K: Ord, V, G> IndexSnapshot<K, V, G> {
    fn get(&self, key: &K) -> Option<&V> {
        self.entries.get(key)
    }
    fn ordered_entries(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.iter()
    }
}

/// Internal algorithm only. Future approved composition must validate trusted
/// descriptor/schema/handler/port bindings BEFORE forming this candidate and
/// gate production publication separately. This is not a public activate API.
struct SnapshotSlot<K, V, G> {
    current: RwLock<Arc<IndexSnapshot<K, V, G>>>,
}
impl<K: Ord, V, G: Ord> SnapshotSlot<K, V, G> {
    fn new(candidate: IndexCandidate<K, V>, generation: G) -> Self {
        Self {
            current: RwLock::new(Arc::new(IndexSnapshot {
                generation,
                entries: candidate.entries,
            })),
        }
    }
    fn snapshot(&self) -> Result<Arc<IndexSnapshot<K, V, G>>, IndexError> {
        self.current
            .read()
            .map(|value| Arc::clone(&value))
            .map_err(|_| IndexError::Unavailable)
    }
    fn publish(
        &self,
        expected: &G,
        next: G,
        candidate: IndexCandidate<K, V>,
    ) -> Result<(), IndexError> {
        let mut current = self.current.write().map_err(|_| IndexError::Unavailable)?;
        if &current.generation != expected || next <= current.generation {
            return Err(IndexError::GenerationConflict);
        }
        let complete = Arc::new(IndexSnapshot {
            generation: next,
            entries: candidate.entries,
        });
        *current = complete;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    type Key = (u8, &'static str, u128);
    fn entry(id: &'static str) -> (Key, &'static str) {
        ((2, id, 1), id)
    }
    fn candidate(ids: &[&'static str]) -> IndexCandidate<Key, &'static str> {
        IndexCandidate::build(ids.iter().map(|id| entry(id))).unwrap()
    }
    #[test]
    fn complete_key_never_normalizes_or_uses_nearest_version() {
        let slot = SnapshotSlot::new(
            IndexCandidate::build([
                ((2, "child", 1), "first"),
                ((2, "child", 3), "third"),
                ((1, "child", 1), "other-manifest"),
                ((2, "Child", 1), "case-distinct"),
                ((2, "child", u128::MAX), "large-exact-test-key"),
            ])
            .unwrap(),
            1u32,
        );
        let selected = slot.snapshot().unwrap();
        assert_eq!(selected.get(&(2, "child", 1)), Some(&"first"));
        assert_eq!(selected.get(&(1, "child", 1)), Some(&"other-manifest"));
        assert_eq!(selected.get(&(2, "Child", 1)), Some(&"case-distinct"));
        assert_eq!(selected.get(&(2, "child", 2)), None);
        assert_eq!(
            selected.get(&(2, "child", u128::MAX)),
            Some(&"large-exact-test-key")
        );
        assert_eq!(selected.get(&(2, "unknown", 1)), None);
    }
    #[test]
    fn any_duplicate_rejects_candidate_without_changing_live_snapshot() {
        let slot = SnapshotSlot::new(candidate(&["original"]), 1u32);
        let before = slot.snapshot().unwrap();
        for values in [["same", "same"], ["same", "different-policy"]] {
            let result = IndexCandidate::build([
                ((2, "duplicate", 1), values[0]),
                ((2, "duplicate", 1), values[1]),
            ]);
            assert_eq!(result.err(), Some(IndexError::DuplicateKey));
            assert!(Arc::ptr_eq(&before, &slot.snapshot().unwrap()));
            assert_eq!(
                slot.snapshot().unwrap().get(&(2, "original", 1)),
                Some(&"original")
            );
        }
    }
    #[test]
    fn stale_or_nonadvancing_activation_keeps_exact_old_snapshot() {
        let slot = SnapshotSlot::new(candidate(&["old"]), 10u32);
        let before = slot.snapshot().unwrap();
        for (expected, next) in [(9, 11), (10, 10), (10, 9)] {
            assert_eq!(
                slot.publish(&expected, next, candidate(&["new"])),
                Err(IndexError::GenerationConflict)
            );
            assert!(Arc::ptr_eq(&before, &slot.snapshot().unwrap()));
        }
    }
    #[test]
    fn old_selection_survives_atomic_whole_generation_replacement() {
        let slot = SnapshotSlot::new(candidate(&["old"]), 1u32);
        let draining = slot.snapshot().unwrap();
        slot.publish(&1, 2, candidate(&["new-a", "new-b"])).unwrap();
        let current = slot.snapshot().unwrap();
        assert_eq!(draining.generation, 1);
        assert_eq!(draining.get(&(2, "old", 1)), Some(&"old"));
        assert_eq!(draining.get(&(2, "new-a", 1)), None);
        assert_eq!(current.generation, 2);
        assert_eq!(current.entries.len(), 2);
        assert_eq!(current.get(&(2, "old", 1)), None);
    }
    #[test]
    fn candidate_input_order_does_not_change_canonical_iteration() {
        let left = SnapshotSlot::new(candidate(&["z", "a", "m"]), 1u32);
        let right = SnapshotSlot::new(candidate(&["a", "m", "z"]), 1u32);
        assert_eq!(
            left.snapshot()
                .unwrap()
                .ordered_entries()
                .collect::<Vec<_>>(),
            right
                .snapshot()
                .unwrap()
                .ordered_entries()
                .collect::<Vec<_>>()
        );
    }
    #[test]
    fn concurrent_publish_from_one_expected_generation_has_one_winner() {
        let slot = Arc::new(SnapshotSlot::new(candidate(&["old"]), 1u32));
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let workers: Vec<_> = ["left", "right"]
            .into_iter()
            .map(|id| {
                let slot = Arc::clone(&slot);
                let barrier = Arc::clone(&barrier);
                std::thread::spawn(move || {
                    let ready = candidate(&[id]);
                    barrier.wait();
                    slot.publish(&1, 2, ready)
                })
            })
            .collect();
        let results: Vec<_> = workers.into_iter().map(|w| w.join().unwrap()).collect();
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter(|r| **r == Err(IndexError::GenerationConflict))
                .count(),
            1
        );
        let current = slot.snapshot().unwrap();
        assert_eq!(current.generation, 2);
        assert_eq!(current.entries.len(), 1);
        assert_eq!(current.get(&(2, "old", 1)), None);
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
        self.execution
            .validate_registration()
            .map_err(|_| RegistryError::InvalidDescriptor)?;
        if !metadata_id(self.module_owner)
            || self.module_owner != "MOD-06"
            || self.execution.kind() != self.kind
            || self.policy.lane() != self.lane
            || self.policy.realm() != PolicyRealm::Product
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
