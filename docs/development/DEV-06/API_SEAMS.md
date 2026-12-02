# DEV-06 — зафиксированные компонентные интерфейсы

Рабочая интеграция 9991a97 включает S1 b938341, S2 bbc571a, S3 57871cd и S4 d27fffa. Экспорты всех модулей зарегистрированы. Прежняя несовместимость recovery-ссылок устранена.

- effective_config::load_effective(reader, Option<ProcessMode>) -> EffectiveConfig.
- EffectiveConfig::dependency_refs() -> &[DependencyRef].
- DependencyRef::reference() -> &DependencyReference.
- DependencyReference::Secret(SecretRef) и ::Recovery(RecoveryRef).
- RecoveryRef::parse(&str), SecretRef::parse(&str), version() -> &PositiveInteger.
- SecretResolver::open(&Path, PositiveInteger), new(BorrowedFd, PositiveInteger).
- SecretResolver::resolve(&SecretRef, &PositiveInteger), resolve_recovery(&RecoveryRef, &PositiveInteger), revoke(&PositiveInteger, PositiveInteger).
- SecretValue::expose(consumer) выполняет контролируемое заимствование. Диагностика скрывает значения.
- Сравнение версий использует PositiveInteger::Ord. Классификация едина в EffectiveConfig.
- TTL проверен private unit coverage и должен быть подтверждён внешним интеграционным сценарием с ожиданием при необходимости.
- Производственные authority ports недоступны. Успешная атомарная публикация и сохранение snapshot покрываются cfg(test) S4. Внешняя интеграция использует реальный установленный verifier и файлы UID10001.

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
