> Historical checkpoint, superseded by [final S4 handoff](HANDOFF.md). Both ownership/registration gates are resolved; source-pinned final results are in RESULT.json.

# Published S4 metadata seam — source153d21d

Source `153d21d4d71ca77bb3b59c71b783291d79f7cd36` / tree `c246ca137cc3b677c0a2303199211c1350cf7fad`. Production runtime locked offline release build exit0 on Rust1.85.0. No full qualification or unit PASS claimed at this intermediate source.

Exact implemented crate-private chain:

- VerifiedInstalledRelease::deployment_id() -> &str (unchanged), release() -> &VerifiedRelease, selected_manifest_path() -> &Path.
- VerifiedRelease::integrity() -> &VerifiedIntegrity.
- VerifiedIntegrity::schema_min()/schema_max() -> &ManifestInteger; migration_plan() -> &MigrationPlan; phase0_bytes() -> &[u8]; numbered_sql() -> &[VerifiedSql]. Existing public release_id/phase0_checksum/migration_target/migration_plan_sha256/manifest hash accessors remain.
- VerifiedSql::sequence() -> u64, path() -> &str, checksum() -> &str, transactional() -> bool, sql_bytes() -> &[u8]. Rows are sorted numerically and include every actual accepted numbered file, including sequence <= from_schema. Missing historical prefix files are NOT invented.
- ReleaseManifest::schema_min()/schema_max() -> &ManifestInteger retain already parsed exact integers; ManifestInteger::compare_u64(u64) -> Ordering is exact. Fields/constructors remain private where newly introduced.

No new source read, verifier or canonical-plan recomputation: retain existing parsed integers, already validated owned SQL bytes, original plan and original VerifiedIntegrity. Original authorization composition and final installed key/time/pin checks stay unchanged. No metadata Debug/Serialize reveals SQL or context. Metadata gives release provenance, not migration write authority.

## Ownership gap requiring Chief's exact reassignment

`crates/runtime/src/installed_release_verifier/tests.rs` contains historical `verified_identity_is_exact_internal_and_debug_is_redacted`, constructing VerifiedInstalledRelease with only deployment_id. The new retained metadata fields require a meaningful fixture update while preserving that test name/assertions. Request assignment of this one test file to S4 solely for that mapping, or name its editor. No content edit has been made to it. Until mapped, normal runtime unit compilation is BLOCKED at this intermediate source; production release compilation succeeds. Do not remove the test or claim its old result for changed inputs. S4 continues startup implementation in parallel with this coordination gate, without spawning agents.
