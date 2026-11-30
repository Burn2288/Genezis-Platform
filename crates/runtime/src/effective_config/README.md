# DEV-06 effective configuration source seam

Owner S2. Normative inputs: frozen D2 deployment-config schema and BUILD_RUN_CONFIG sections 3, 4 and 9; ordinary process modes remain ingress/worker/all. OP authentication is a separate host, not a fourth product config enum.

`load_effective(reader: impl Read, cli_mode: Option<ProcessMode>) -> Result<EffectiveConfig, EffectiveConfigError>` delegates to the existing `config::from_reader` and then `EffectiveConfig::from_static(Arc<StaticConfig>, cli_mode)`. S1 owns the sole loader and module exports. S1 accessor source is `3a8ba336e30b54b536ee19ee6a22aebf56960e89`: `StaticConfig::{value, positive_integer, field_provenance}` plus existing typed getters.

The immutable source Arc is shared. `EffectiveConfig` exposes typed process mode/environment/log level/profile/IDs/versions, paths, scalar settings, optional fields and dependency references. No secret is resolved. Pilot-shaped test data proves only static shape, never launch readiness. Debug prints a fixed redaction. There is no Serialize, config mutation, environment override, hidden listener, DB/CAS/audit implementation or readiness success.

For S4:

- `version()` / `config_version() -> &PositiveInteger`; S2 adds exact `Ord`/`PartialOrd` to the existing compact primitive so `candidate.version() > current.version()` works without u64/f64/exponent expansion.
- `Field::ALL`, `Field::{as_str, from_name, classification}`, `FieldClass::{Hot, Static, Fixed, Cas}` cover all 52 schema fields. The four HOT fields and FIXED/CAS distinctions are the exact D2 section 9 table.
- `changed_fields(&candidate) -> Vec<Field>` returns known fields sorted by name, comparing complete materialised values and exact versions. Omitted defaults versus explicitly equal defaults and equivalent mathematical integer spellings do not create changes. This is classification data, not permission to change configuration.
- `dependency_refs() -> &[DependencyRef]`, `DependencyRef::{field, reference}` and typed named dependency getters. Missing optional refs are absent. Every configured reference, including OP, recovery and optional campaign inputs, remains visible to startup planning.
- `secrets_root() -> &Path`; `listener_plan()` exposes ordinary ingress only for Ingress/All, worker flag only for Worker/All, and fixed loopback health. Separate OP listener is not implicitly activated.
- `provenance(Field)` returns File/Default/CliAssertion. A matching CLI mode is an assertion, never an override; `file_provenance(Field::ProcessMode)` still reports File.

S3 dependency contract: module/type `secret_resolver::SecretRef` is cross-platform; filesystem backend alone is Linux-specific. Ordinary refs use `SecretRef::parse(&str)`. Frozen recovery-profile/policy schemas allow protected relative key segments, maximum 256-byte URI and a canonical decimal version of at most 16 digits. Source therefore expects a separate `SecretRef::parse_recovery(&str)` with the same Result/error type; the normal parser must retain its stricter single-key grammar. Neither path nor version may be decoded or normalized. This extra parser was not present in the first published S3 source `147cb41e0bc300f579e610f5f3f8daf486eb9941`; integration must supply the actual S3 implementation before effective-config component compilation/qualification.

Component source tests are in tests.rs and independently author their synthetic config; they cover schema completeness/classification, all defaults/provenance, mode/listener assertions, pilot/optional pairs, dependency completeness/nested recovery, exact huge versions/change detection, loader boundary forwarding and redaction. They must run against real published S1/S3 source and later against exact integrated X; no mock SecretRef/loader counts as qualification. Full regression belongs to S5.
