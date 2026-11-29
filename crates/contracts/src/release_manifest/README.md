# DEV-03 manifest / plan seam — Stream2

OWN_SCOPE_COMPLETE in the approved contracts scope. Baseline
71c2a6cd592db5027d84ff147ec9cb209fd3b11c/tree
275ec8e08e88280ab613f9c4545d37aaadb252e1. Authority:
CHIEF_ENGINEER_UNDER_OWNER_DELEGATION and chief's approved DEV-03 seam. Performed
personally in the existing Stream2 chat, without subagents/additional AI sessions.

## API and boundaries

`genezis_contracts::release_manifest` exports ReleaseManifest, ManifestError,
ManifestInteger, ManifestFile, MigrationPlan, MigrationStep and canonical_plan.
ReleaseManifest::parse accepts UTF-8 JSON bytes, validates the closed root and
file-entry schema, schema range/target ordering and all metadata fields. It
preserves the full canonical document, including non-exposed backend/frontend
lock digests, built_at and compatibility fields. Array order is preserved;
object keys follow RFC8785. Exposed fields match the chief-approved seam.

Decoded duplicate keys are rejected, including escaped spellings. Before any
RawValue decoding, a string/escape-aware scan limits structural nesting to three
containers. Node construction only visits root map -> files array -> entry map ->
scalars; unknown keys and containers at scalar positions fail closed without
recursive descent into attacker-selected structures.
RawValue retains number tokens without prior floating-point parsing or serde
private-number marker conversion. Mathematical integers are validated exactly
using PositiveInteger; zero (including negative zero) is handled separately.
Only after schema validation is a number passed through the RFC8785 binary64
boundary. Two independent equalities are required: the original mathematical
integer equals the exact finite binary64 integer (formatted with zero fractional
digits), AND equals the mathematical value of its JCS spelling. Either mismatch
returns InexactNumber; matching JCS spelling alone does not prove binary64 exactness.
There is no blanket u64/JS-safe-integer limit: exact9007199254740992 and1e20 are
accepted, and ManifestInteger::as_u64 returns None when machine conversion is
unavailable. A schema-valid1e400 fails Canonicalization rather than Schema.
`equals_u64` is exact and cannot round. None is never silently zero.

Errors are fixed, without raw values: InvalidJson, DuplicateKey, Schema,
Canonicalization, InexactNumber. No public Deserialize path bypasses parse.
A parsed manifest is data, not an authorization bearer or an artifact-integrity
proof; S3 reparses its selected snapshot and verifies payloads/paths/digests.

Date-time syntax includes RFC3339 offsets and exact fractional text. Chrono
validates the calendar; the original string is retained without fraction or
zone normalization in canonical bytes. Leap-second labels are accepted only
against the finite known inserted-positive-leap thresholds through2016-12-31,
matching accepted DEV-02-R1's NIST/RFC3339 history. Unknown :60 labels reject.
No clock/network/provisioning or time comparison is introduced here.

canonical_plan serializes the exact normative object, version1, bounded signed
from/target, contiguous actual ordered steps and transactional:true, permitting
from=target with an empty list. It never enumerates an untrusted numeric range.
Initial from0 is permitted; target must be positive and <=2^53-1 for the signed
context. It checks path schema/digest shape, not actual snapshot filenames or
SQL semantics. Full path normalization, numeric filename relation, global
sequence uniqueness, payload membership and checksums belong to S3's integrity
verifier. No filesystem adapter, CLI, SQL, provisioning or startup is implemented.

OpaqueId/PositiveInteger source and previous tests are byte-unchanged; lib.rs only
exports the new module. No frozen D2 or prior evidence is edited.

## Dependencies and actual verification

Cargo.toml was published early as72fe62b for S1. Only already pinned workspace
chrono0.4.39, serde_json1.0.139/raw_value and canonicalizer0.3.0 are added as
contracts dependencies; no new third-party package. Stream1/chief retains root
manifest/lock ownership. Existing root Cargo.toml is unchanged.

Verified in detached scratch with exact current contracts source and actual
Cargo.lock copied byte-exact from integrated1c091f67d174c181ae2555d110ee3ca8ba9686eb.
The initial scratch lock-generation step was preparatory; final locked runs used
that real integration lock. No scratch/root lock change is published by S2.
All input hashes and component/lock source distinction are in DEV_03_CHECKS.json.
Rust/cargo1.85.0, edition2024, task-specific previously verified toolchain.

| Command | Actual result |
| --- | --- |
| cargo fmt -p genezis-contracts -- --check | exit0 |
| cargo test --locked -p genezis-contracts | exit0;30 tests (5+7+5 preserved,13 manifest/plan),0 failed |
| cargo build --release --locked -p genezis-contracts | exit0 |

Coverage includes closed/duplicate/root/entry types and fields, raw zero/decimal/
exponent forms, rounding versus inability, non-u64 values, schema ordering,
constants, date offsets/leaps/subnanosecond text, full canonical fields/order,
>64KiB valid manifest input, exact plan bytes/empty current plan/gaps/version/
transaction policy and safe-max plan without numeric-range iteration.
One unused import warning in the early seam was removed before final execution.
These are local component tests, not independent acceptance or full DEV-03 READY.
No open S2 blocker; final S3/S4/S5 composition and clean qualification remain
separate. Achieved level NONE. Stop after publication, no further scope added.


## Addressed DEV-03 correction

Minimum integration/source commit: f9e15b62a7618400acb2ba32379ffabc48e746f9.
The numeric regression rejects both1000000000000000100 and1000000000000000128,
keeps2^53 positive and rejects2^53+1, without a blanket safe-integer cutoff.
Structural regression rejects20,000-level arrays before raw decoding and accepts
brackets/escaped quotes within valid strings. Shared schema field lists prevent
scanner/validator drift. Cargo.toml trailing blank line is removed; no unused
json.rs import/warning remains. A missing borrow in the initial constant-list
refactor caused compile exit101 and was fixed before the successful run.

On the previously identified actual lock1c091f6 scratch composition, Rust1.85.0:
fmt check exit0; targeted release_manifest test exit0 (15/15); release locked
contracts build exit0. Earlier primitive code/tests and dependency/lock bytes are
unchanged. No full regression or runtime verifier is claimed. The initial30-test
run above remains historical for its exact recorded source; targeted corrected
inputs are recorded in DEV_03_TARGETED_CHECKS.json. No open S2 blocker.
