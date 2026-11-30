# DEV-06 S4 snapshot and startup composition

This directory alone is S4-owned. EffectiveConfig comes from S2's actual `load_effective`, `static_config`, `changed_fields` and exact version accessors, backed by the accepted S1 loader. No parallel JSON parser, environment overrides, defaults or semantic validator is introduced. CLI process mode is a typed assertion, never an override. The compatibility field_class wrapper delegates to S2 Field::from_name/classification with an explicit enum conversion. There is no second classification table; tests compare the S2 field set against the frozen schema.

`prepare_startup(bytes, cli_mode, release, secrets)` parses and validates first, verifies the independently selected installed release second, then resolves required secret inputs. `ReleasePort::Installed` delegates to the existing installed verifier with external authorization/trust paths. Missing release verification fails closed; synthetic successful implementations exist only in cfg(test). On unsupported platforms it remains unavailable.

`SecretPort::mounted(epoch)` opens S3 SecretResolver at the actual effective secrets_root after release verification. It retains that resolver per selected root for its cache and never accepts an unrelated caller-opened resolver. Ordinary references use S3 SecretRef; only the two normative recovery fields use distinct RecoveryRef and resolve_recovery. Optional absent refs remain absent. The epoch must be supplied by trusted external authority, not inferred from secret bytes or local counters; no current authority is claimed by this preparation. `revoke` delegates to the same S3 resolver and updates its selected epoch only on success. Secret values remain private in the prepared snapshot, without Debug/serialization or a public raw-value accessor; retaining an old Arc grants no permission to use revoked credentials.

`ConfigSnapshot` holds immutable Arc<EffectiveConfig> and owned resolved values. `StartupPreparation` exposes the staged snapshot and eight explicitly unavailable remaining ports (storage/TLS, schema/migration, epochs/privacy/restore, registry/descriptors, modules, listeners, authoritative CAS, mandatory audit). `complete_startup` always denies at that boundary. There is deliberately no READY success type and no SQL, network, listener, CLI or process startup.

`SnapshotManager` starts empty. Both initial publication and reload require AuthorityPorts. Production `AuthorityPorts::unavailable()` always rejects: no durable CAS or audit is faked. Reload first requires a strictly greater exact PositiveInteger version and checks all changed effective fields. Four HOT fields may stage a complete new snapshot; STATIC changes require restart, FIXED changes reject. Version ordering delegates directly to the contracts PositiveInteger Ord; S4 keeps no separate numeric algorithm, u64/f64 conversion or exponent expansion. Defaults are already materialized, so an explicit default is not a setting change. This counter is not caller authority.

A single RwLock-protected Arc swap follows successful local expected-Arc comparison and the CAS/audit port result. Old readers retain their entire immutable old snapshot; unavailable authority, rejected config, stale expected snapshot and lock poisoning leave the prior complete snapshot untouched. Only cfg(test) can synthesize authority success to check local publication; those tests do not attest production ConfigRevision/audit effects. A real authoritative integration remains a later explicitly implemented adapter.

Latest component composition uses integrated source 323d17b2d6b68285e1c7088ce4e051caa2b02320 plus S2 97fd88c8659b57725473a532888276897468a424 (actual PositiveInteger Ord and effective field types), overlaid with this S4 directory. The temporary check composition adds only the module export `pub mod config_snapshot;`; S1 owns the production lib.rs registration. No substitute parser, numeric algorithm or secret resolver is installed. Full qualification remains gated on exact integrated X from Chief. Source and evidence are separate.

## Public lifecycle seam for S5

All paths below are under `genezis_runtime::config_snapshot`:

```rust,ignore
prepare_startup(
    bytes: &[u8], cli_mode: Option<&str>,
    release: &ReleasePort<'_>, secrets: &mut SecretPort,
) -> Result<StartupPreparation, SnapshotError>;

ReleasePort::Installed { authorization: &Path, release_trust: &Path };
ReleasePort::Unavailable;
SecretPort::mounted(epoch: PositiveInteger) -> SecretPort;
SecretPort::unavailable() -> SecretPort;
// Linux only; delegates revocation to the retained actual S3 resolver:
SecretPort::revoke(&mut self, expected: &PositiveInteger, next: PositiveInteger)
    -> Result<(), SnapshotError>;

StartupPreparation::snapshot(&self) -> &Arc<ConfigSnapshot>;
StartupPreparation::remaining_ports(&self) -> [(Dependency, PortState); 8];
StartupPreparation::complete_startup(&self) -> Result<(), SnapshotError>; // unavailable
ConfigSnapshot::config(&self) -> &EffectiveConfig;

SnapshotManager::new() -> SnapshotManager;
SnapshotManager::load(&self) -> Result<Arc<ConfigSnapshot>, SnapshotError>;
SnapshotManager::activate_initial(&self, prepared: StartupPreparation, authority: &AuthorityPorts)
    -> Result<(), SnapshotError>;
SnapshotManager::reload(&self, prepared: StartupPreparation, authority: &AuthorityPorts)
    -> Result<(), SnapshotError>;
AuthorityPorts::unavailable() -> AuthorityPorts;

classify_changes(previous: &EffectiveConfig, candidate: &EffectiveConfig)
    -> Result<HotChanges, SnapshotError>;
HotChanges::fields(&self) -> &[&'static str];
field_class(name: &str) -> Option<FieldClass>;
```

Production initial activation/reload with the only production AuthorityPorts always returns AuthorityUnavailable, preserving the prior snapshot (or empty initial state). Successful synthetic release/authority/secret ports are cfg(test)-only unit-test mechanisms, absent from the external integration API. For real prepare success use actual installed release custody and mounted synthetic secret files; this still never makes complete_startup succeed. Diagnostics contain fixed codes only, and the prepared snapshot Debug is redacted.
