# DEV-24 Stream 2 (`s2`) Notes — `B23-04` Part 1 (`BootstrapAdmission` Handler & Bridge)

## Exclusive Files Delivered (8 files)
1. `crates/runtime/src/identity/store.rs`
2. `crates/runtime/src/identity/audience.rs`
3. `crates/runtime/src/command_dispatch/policy.rs`
4. `crates/runtime/src/command_dispatch/execution.rs`
5. `crates/runtime/src/command_dispatch/dispatcher.rs`
6. `crates/runtime/src/command_dispatch/identity_session.rs`
7. `crates/runtime/src/core_ops/bootstrap_bridge.rs`
8. `docs/development/DEV-24/stream-2/NOTES.md`

## Seam & Release-Build Compatibility Summary
- **`IdentityUnitOfWork::begin_core_ops_functional`** (`identity/store.rs`): compiled under `#[cfg(target_os = "linux")]` (release-build safe), delegating to `UnitOfWork::begin_core_ops_functional` (`s1`) + `SET LOCAL TIME ZONE 'UTC'`, while preserving `begin_isolated` and `pub mod isolated` intact.
- **`identity::audience::functional_fixture`** (`identity/audience.rs`): compiled under `#[cfg(target_os = "linux")]` and re-exported through `pub mod isolated { pub use super::functional_fixture::*; }` under `dev07-isolated-harness`. Added `FixtureAuthority::core_ops_bootstrap_participant(slot: u8)` for slots `10..=29` (`provider_subject` `"90011".."90030"`, collision-free with `dev13_participant(0..=3)`). Preserved `require_production_subject_source() -> Err(AudienceError::SourceUnavailable)` and `fixture_now()` using `std::time::SystemTime::now()`.
- **Bootstrap Command Dispatch Seam** (`command_dispatch/{policy,execution,dispatcher,identity_session}.rs`): lifted `#[cfg(target_os = "linux")]` strictly on the bootstrap admission chain (`PolicySpec::bootstrap_session`, `PolicySource::bootstrap`, `HandlerEntry::IdentityBootstrap`, `identity_bootstrap_registration()`, `ExecutionPorts::IdentityBootstrap`, `BootstrapPorts`, `execute_bootstrap` using `IdentityUnitOfWork::begin_core_ops_functional`, `SessionResponse`, `dispatch_bootstrap_with_dispatcher`, and `Dispatcher::dispatch_identity_bootstrap`). All other DEV-10..22 `isolated` modules remain intact under `dev07-isolated-harness`.
- **`CoreBootstrapService`** (`core_ops/bootstrap_bridge.rs`):
  - Constructs a real `Dispatcher` from `RegistryCandidate::build(vec![identity_bootstrap_registration()?])` once on startup.
  - Opens real TLS `verify-full` `PostgresConnection`s using `SecretResolver::open(&secrets_dir, 1)` + `file:///database?version=1` + `PrimaryTarget` + `TlsPolicy::verify_full`, and executes real `dev10.fixture.bootstrap.consume.v1` through `dispatch_bootstrap_with_dispatcher`.
  - Verifies persisted `dev10_identity.session` invariants (`state='BOOTSTRAP'`, `purpose='BOOTSTRAP_RESTRICTED'`, `scope_kind='GLOBAL_OWNER'`, `authority_class='BOOTSTRAP'`, `tenant_id IS NULL`) before returning `BootstrapAdmitOutcome` (never exposing raw cookies, MAC keys, or DSNs).
  - Exercises real fail-closed negative admission probes (`tampered_signature`, `wrong_audience`, `wrong_reviewer`, `wrong_final_signature`, `op_realm`, `revoked_source`, `tenant_application_wrong_purpose`, `consumed_replay`) and includes unit tests covering validation, slot bounds, negative probes, and `Debug` redaction.
- **Constraints honored:** zero edits to `postgres/unit_of_work.rs`, `core_ops/mod.rs`, `Cargo.lock`, `vendor/`, or `docs/d2/v2/`; zero `chrono::Utc::now()`/`Local::now()`; LF-only, 0 tabs.
