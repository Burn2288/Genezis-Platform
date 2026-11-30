# DEV-05 installed release context — Stream2 component

Authority: chief-approved DEV-05 seam, CHIEF_ENGINEER_UNDER_OWNER_DELEGATION.
Baseline40edefad9af396fe3069ccf20a531149f1bbb1f1/tree
9e329b69d7c1ddffd0ae328e0fb0e7633a3ba2bc. Work performed personally in the existing
Stream2 chat, without subagents/additional AI sessions or reviewer agents.

## Exact consumer API

`genezis_contracts::installed_release_context::{InstalledReleaseContext, ProvisionedMigration}`.
Both implement serde Deserialize and Clone, with redacted Debug and no Serialize.
All fields are public data, not evidence of provenance or an authority bearer.

InstalledReleaseContext fields:
- String: release_root, registry_path, registry_sha256, deployment_id, release_id,
  channel, source_commit, source_tree, authoritative_utc, authoritative_until_utc.
- u64: release_root_dev, release_root_ino, registry_version, from_schema.
- Vec<ProvisionedMigration>: migrations.

ProvisionedMigration fields: path:String, transactional:bool.
S3 can use `serde_json::from_slice::<InstalledReleaseContext>(bytes)` and map any
failure to its own fixed safe error. Private wire structs deny unknown fields;
missing/duplicate decoded fields and wrong JSON types fail. Conversion wraps
serde diagnostics in fixed messages so unknown keys, values and paths do not
appear in the returned error. Both Debug outputs redact all content.

## Static constraints and deliberate runtime boundary

Identifiers use the existing OpaqueId1..128 Unicode scalar rule, preserving exact
bytes/no normalization. Commits/tree are lowercase40hex; registry digest is
lowercase64hex. registry_version is positive u64, from_schema allows0 through
2^53-1 for the existing signed migration context. Device/inode are exact u64;
the OS adapter must compare them to actual fstat values. No defaults or float/
string coercion are introduced for these provisioned integer fields.

Provisioning paths are absolute normalized Linux strings (root `/` is lexical
input, not a granted release root). Migration paths are relative normalized
Linux strings. Empty components, dot/dotdot, backslash and control characters
are rejected; no case/Unicode normalization, filesystem resolution or reads.
Duplicate migration path declarations fail. transactional:false is typed data;
actual numbered-SQL policy remains in the existing snapshot/integrity gate.

Both UTC strings require Z and reuse the existing exact RFC3339 calendar/known
leap policy, preserving all fractional text. Only that calendar helper's
visibility changed to pub(crate); its implementation and previous public
manifest behavior are untouched. Chronology/freshness/current-time evidence is
NOT validated by Deserialize: a well-formed past/reversed window is data, not
fresh authority. No clock/network/time provisioning is performed here.

Required S3/S4 work, not established by these types: fixed `/etc` context path,
UID0/0600/immutable directory custody/no symlink, independently provisioned root
FD+dev/ino, current readonly mounted external registry and exact path/digest/
version, registry/root disjointness, authoritative UTC freshness/ordering,
current verifier trust and all existing signature/content gates. No production
override, fake privilege, successful real CLI or privileged positive environment
is claimed by this component.

## Checks and preservation

Rust/cargo1.85.0, real unchanged baseline root manifests/lock:
- cargo test --locked -p genezis-contracts --test installed_release_context:
  exit0,8 targeted tests.
- cargo fmt -p genezis-contracts -- --check: exit0.
- cargo test --locked -p genezis-contracts: exit0,40/40 (32 preserved+8 new).
- cargo build --release --locked -p genezis-contracts: exit0.

Initial test authoring compiled with E0502 due to borrowing a synthetic Value
mutably and immutably in one push expression; the test clones before mutably
borrowing now. Expectations were unchanged; the successful commands above are
subsequent actual runs. No production parser change was made to hide a failure.

No new dependency or lock edit. OpaqueId/PositiveInteger and previous tests are
byte-unchanged. D2, prior evidence, main and runtime/CLI are not edited. Test/code
source hashes are recorded separately from report-only delivery paths in
DEV_05_CONTEXT_CHECKS.json. S2 local component is ready; full integrated
qualification is WAITING_X5 as requested. No independent PASS or overall READY,
achieved_level NONE. Real installed custody/CLI execution belongs to the other
assigned streams and must not be replaced by these synthetic type tests.
