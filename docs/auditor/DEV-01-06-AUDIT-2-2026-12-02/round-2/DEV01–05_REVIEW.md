# Independent Audit 2, round 2

Author `GENEZIS_Platform_Independent_Auditor_2`, the same dedicated Codex audit-only chat. Subject `5652009cef9e0d66d74512387ded8331736a42de`, tree `046137e134def3af7785b6a9f917f03c0bd7012a`. The round 1 appointment and session-level independence declaration still apply. The Chief Engineer is the designated publisher on `integration/dev-01-06-audit-execution`.

This addendum resolves the five withheld package dispositions from round 1. Independent work comprised reading the candidate source, comparing later scope paths with the accepted sources, checking the behavior against the cited clauses, and reading the associated existing evidence. The source/delivery bindings and CI integrity results are reused from round 1. No further build, CI qualification or native product probe was run.

| Scope | Independent verdict on frozen candidate |
|---|---|
| DEV-01 | PASS within package scope |
| DEV-02 | PASS within package scope |
| DEV-03 | PASS within package scope |
| DEV-04 | PASS within package scope |
| DEV-05 | PASS within package scope |
| DEV-06 | CORRECTIONS_REQUIRED |
| Composition | CORRECTIONS_REQUIRED |

## DEV-01

**BUILD_RUN_CONFIG §§1–2 and §8, architecture §1.1, DEV-01 prompt items Б–В.** Workspace remains exactly Core, contracts and runtime, edition 2024 and toolchain 1.85.0. The dependency changes add release canonicalization, signing, time and Linux FD support through exact workspace pins. Reviewed the added lock entries and checked the recorded locked Linux build and compiler identity against the pin. This is evidence for the selected build graph and target.

**Common schema OpaqueId, BUILD_RUN_CONFIG §4, DEV-01 prompt Г–Д and R1.** The deserialization path counts 1–128 Unicode scalars and preserves the exact string. The config parser preserves original number tokens while validating full JSON and rejecting duplicate decoded keys. Schema validation matches known fields, rejects missing/invalid required inputs and applies documented defaults before semantic checks. The three unbounded versions stay in the exact decimal abstraction. Decimal/exponent equivalents normalize identically; ordering compares length and virtual suffix, without exponent expansion. The checked loader has no environment override. Provenance differentiates file/default and DEV-06 presents the CLI mode as a matching assertion.

**BUILD_RUN_CONFIG §§3–5 and DEV-01 prompt Е.** Raw origin checks precede URL normalization, then the OP/public separation compares normalized origins. The effective listener plan suppresses product ingress for worker mode and preserves health placement. Help/version and unsupported-command handling remain reachable. DEV-05 adds the exact artifact subcommand, with authorization/trust paths validated and private argument values excluded from diagnostic output. Actual listener binding and serve remain outside the limited package. Existing evidence used includes the legacy locked build, loader tests and CLI cases.

## DEV-02

**RELEASE_TRUST, Trusted release approval, and authorization/issuer registry schemas.** The verifier requires separately supplied expected context, registry and certain UTC. Object guards and typed closed structs reject invalid shapes and duplicate or undeclared fields. Canonical decimal tokens are checked before converting to the RFC 8785 value. Canonical unpadded base64url is enforced by decode and re-encode. The selected issuer/key must be non-weak, current, non-revoked and admitted by the signer/deployment/channel scopes. The unbounded registry revision meets the bounded signed floor exactly. Every expected context field is checked, and only the signature is removed before strict Ed25519 verification.

**RELEASE_TRUST lifetime and R1 UTC clauses.** Exact fractions are compared after trimming redundant trailing zeros. The elapsed-second basis counts known positive leap seconds and rejects unsupported leap labels. Authorization intervals are half-open, and the lifetime is capped at seven elapsed days. The added final admission reuses the already-proven authorization and key bounds, including the exclusive expiry. Registry freshness remains a required property of the installed caller. Existing CI includes 151 vectors, audit86 and UTC106, plus the paired expiry tests.

## DEV-03

**BUILD_RUN_CONFIG §§2 and 6, RELEASE_TRUST Exact digest and plan, release manifest schema.** The parser distinguishes a closed manifest and exact mathematical integers from representable JCS numbers. It checks both the binary64 integer and the JCS decimal spelling against the original value. Payload verification requires a single normalized map with unique paths, no file-prefix collisions, literal exclusions and files only. Required payloads are covered by hashes and exact byte counts. Detached vendor lock and phase0 are covered by their own digest fields. Asset hashing uses web-relative paths in byte order, NUL, lowercase digest and LF. Backend/frontend build locks are signed metadata in this verifier; original build provenance belongs to the build stage.

**RELEASE_TRUST plan and selection binding.** The plan uses separately supplied from_schema, manifest target within schema bounds, and a contiguous sorted set of numbered transactional steps. Phase0 is outside the numbered plan. The zero-step case requires already-current schema. `verify_release` compares the manifest's release/source identity to independently selected values and derives the signed digest/target context only from that snapshot. The final time seam retains the same verified authority. Existing CI includes 66 variants and 35 R1 path controls.

## DEV-04

**DEV-04 README, R1 directory controls and RELEASE_TRUST snapshot constraints.** The caller provides a root FD and declares its provenance. Traversal uses Linux openat2 with BENEATH, NO_SYMLINKS, NO_MAGICLINKS, NO_XDEV and O_PATH selection. Type and label exclusions run before data opens. Reopen uses validated procfs and only the number of the pinned FD. Metadata, identity, path reselection, byte count and final pins are checked. Enumeration excludes exact forbidden components at any depth, including empty directories. Special files do not enter the content path. Positive output owns bytes and contains no live FDs. The result is a checked snapshot with explicit non-atomic and post-read on-disk limits. Existing Linux CI includes 49 DEV-04 R1 controls and the mutation, read-failure and forbidden-identity tests.

## DEV-05

**DEV-05 criteria N01–N18 and R1 items 01–04.** The CLI reaches actual installed Linux verification with fixed 0/64/78 outcome classes. The protected context is fixed and its ancestors are checked. The selected release FD must match provisioned device/inode. Registry custody requires a separate root-owned regular file with exact mode 0600, read-only mount, exact path, digest and unbounded revision. The DEV-04 bridge rejects in-tree aliases of the pinned trust objects before reading them. Context and migration representations are object-only and closed. Authorization reads have a checked size derived from the selected FD and no arbitrary protocol byte cap. Initial time admission, revalidated custody, final provisioning window, wall/monotonic agreement and final expiry of both authorization and key are all required. The installed verifier sources its deployment and selection from its own protected context. The caller binding found missing in DEV-06 is outside the standalone artifact CLI contract.

Existing evidence includes Linux initial/upgrade/no-op, protected context and registry inputs, path and exit controls, exact R1 cases and the guarded effect observations. The suite's 89 CLI cases, 9 audit probes and 31 extra controls were executed by their original operators.

## Overall disposition

DEV-01–05 PASS applies to their limited package obligations on exact M′. The round 1 negative DEV-06 and composition dispositions remain in force. A2-01 and A2-02 are open. No positive joint applicability, merge readiness, production readiness or whole-product implementation level is awarded. Closure stays **55%**.

[Later changed-file dispositions](CHANGED_FILES.md) · [DEV-06 finding addendum](DEV06_FINDINGS_ADDENDUM.md)
