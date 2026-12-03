> Historical checkpoint, superseded by [final S4 handoff](HANDOFF.md). Both ownership/registration gates are resolved; source-pinned final results are in RESULT.json.

# S4 composition source — integration gates

Source `c7e32fbb014b5e57683458f262d2e7aff5945091` / tree `0d9ca78db5f3f10f80605c32c1e8dacf6cf21c84`. Implementation source published, NOT yet qualified. Imported unchanged dependencies: S1bf3cd5e/ca35f850/2f138f94, S2 8eb64fe5, S3 d4fc88d7/47cbbe78. S4 metadata source153d21d + getter alignmentdec71e7 precedes it.

## Exact remaining owner operations

1. S1 alone: `crates/runtime/src/postgres/mod.rs` must register `pub mod inspection; pub mod migration; pub mod startup;` now that all three real source files exist. The accepted connection API/root reexports remain unchanged. No S4 edit to this file.
2. Chief: assign `crates/runtime/src/installed_release_verifier/tests.rs` to S4 solely to preserve `verified_identity_is_exact_internal_and_debug_is_redacted` after its private fixture gains retained release and selected_manifest fields, or name its editor. Old literal at line402 cannot construct the expanded closed type. Existing test name/debug/accessor/signature assertions must remain. No production synthetic constructor or dropped test. File remains byte-identical to bootstrap in S4.

S4 continues independent implementation/testing preparation while these operations are pending. Full CI is not started. A targeted composition build is in progress; its logs/exits will be recorded, including any registration/fixture compile failure rather than labelled PASS.

## Implemented composition contract

`config_snapshot::prepare_startup_postgres(bytes, cli_mode, release, secrets, Option<&postgres::startup::ConnectionPolicy>)` calls the accepted synchronous prepare once and then `StartupPreparation::verify_postgres`. SelectedInstalled asserts protected release_root/release.json from same verification before secrets. Secrets retain Field tags and DatabaseRef is borrowed once; no repeated resolver read. ConnectionPolicy wraps S1PrimaryTarget/TlsPolicy and bounded S2 observation selectors; it is not DB authority. Normal serve has no trusted current secret epoch/DB policy producer and uses unavailable ports, never an invented epoch/default/environment or config trust input. It reports fixed NOT_READY and never listeners/DDL/admission. The isolated real harness passes actual mounted SecretPort and explicit synthetic connection policy to this same public read-only continuation.

S2 inspect_database(Runtime) precedes S3inspect_schema(&mutPostgresConnection,&VerifiedInstalledRelease). Empty DB reaches schema0 denial; incompatible or in-progress state is denied. Successful implemented read-only checks record PrerequisitesVerified but S2DescriptorAuthorityUnavailable remains explicit, not converted to admission. Further epochs/privacy/restore/Registry/modules/CAS/audit remain unavailable. Every actual connection is explicitly closed on ordinary paths; timeout cancellation drops owned driver as fallback. One shared30s connect/inspection/close budget, no fresh close timeout. Complete_startup still never succeeds.

Metadata getters include both initially published numbered_sql/checksum/sql_bytes and S3 migration aliases migrations/sha256/sql; they view the SAME full inventory, including applied prefix, never reconstructed trusted history. New unit scenarios in owned lifecycle_tests cover verified prefix with empty plan suffix, exact huge schema bounds, ordered async rejection/no READY. Core parser tests cover strict serve flags. Actual DB/SQL/TLS cases remain S5-owned real PostgreSQL qualification.
