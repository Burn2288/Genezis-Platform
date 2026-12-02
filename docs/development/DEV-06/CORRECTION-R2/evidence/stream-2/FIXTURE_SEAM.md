# S2 → Chief/S5: real A2-01 acceptance seam

Code-only source `2facd5ed86164630202428ba7ce0b3a2252d6867`, tree `51eb2fe179e6290b3abdc81fa100e7e6228d143b`, parent exact historical X6′ `c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c`. Sole new code path: `crates/runtime/tests/dev06_r2_release_binding.rs` (S2's exclusive editor). No product source changed. S1/S4 own the actual correction; this test deliberately fails mismatch acceptance on the unfixed baseline if executed with real fixtures.

## Binary and invocation

One new Linux-only explicitly ignored entry:

`dev06_r2_a201_real_installed_release_deployment_binding`

S5 builds the actual `dev06_r2_release_binding` integration-test executable from the integrated source using Cargo's compiler-artifact JSON (as for the existing runtime binary), then invokes it separately for each fresh isolated fixture:

```text
/actual-test-binary --ignored --exact dev06_r2_a201_real_installed_release_deployment_binding --test-threads=1 --nocapture
```

Use the existing explicit host ABI loader/copies when necessary. No new environment/config/context/root/time/UID production override is introduced. There are no synthetic ReleasePort or SecretPort branches in this external test. Original `dev06_config_runtime.rs` and qualification programs remain S5-owned; this seam proposes fixture/invocation changes, does not edit them.

## Required fixed paths

- `/inputs/r2-release-binding.json` — test-only fixture expectation, closed JSON below.
- `/inputs/config.json` — independently schema/semantically valid full config for every case.
- `/inputs/authorization.json` — actual signed ReleaseAuthorization or specifically invalid/expired synthetic variant.
- `/etc/genezis/release-trust/registry.json` — actual independently provisioned protected registry.
- `/etc/genezis/release-verifier/context.json` — existing fixed production context. Provision it through accepted custody setup; neither Rust test nor product accepts a context override.
- The release root comes solely from that context. Each config contains its independently selected secrets_root. Provision real UID10001/0600 secrets for all dependencies, including recovery refs; product mounts remain read-only.

Retain the existing isolated custody model and actual owner/mode enforcement. The Rust test changes no UID, root or clock and never opens secrets_root or a secret file directly. It only reads its sidecar/config and calls the real verifier/startup APIs. Independent provisioning and actual syscall evidence belong to S5's isolated driver, not a successful synthetic port. Signing material is fresh synthetic data; keep current protected-context window and current signing authority except where the signed authorization itself is deliberately invalid/expired.

Sidecar example (public synthetic fixture inputs, never a production schema):

```json
{
  "case": "matched",
  "protected_deployment_id": "r2-installed-A",
  "config_deployment_id": "r2-installed-A",
  "forbidden_markers": ["DEV06_S5_PRIVATE_STARTUP_SYNTHETIC"]
}
```

The producer must know protected deployment identity from its own actual provisioning and signed material; sidecar data alone is not proof of installed custody. Unknown sidecar properties/cases and inconsistent expected ID relations reject. All IDs must be valid OpaqueId. No sidecar values are printed. The forbidden markers are fixture inputs, not resolved-secret outputs; use actual known synthetic body markers and guard both streams before persistence/hash.

## Nine additional fixture executions

| case selector | Protected signed deployment / config | Authorization | Expected startup | Requirements |
| --- | --- | --- | --- | --- |
| matched | A / A | Current valid | Prepared; downstream unavailable; no READY/activation | T01 |
| mismatch | A / B, exact distinct | Current valid | ReleaseInvalid, no secret access | T02/T03 |
| invalid_matched | A / A | Invalid signature on otherwise valid record | ReleaseInvalid, no secret access | T04 |
| invalid_mismatch | A / B | Invalid signature | ReleaseInvalid, no secret access | T04 regardless of matching ID |
| expired_matched | A / A | Cryptographically valid expired authorization; context/key otherwise current | ReleaseInvalid, no secret access | T04 |
| expired_mismatch | A / B | Expired authorization | ReleaseInvalid, no secret access | T04 regardless of matching ID |
| exact_whitespace | Same A with literal leading/trailing whitespace in both | Current valid | Prepared; exact original text retained; no READY | T05 exact OpaqueId positive |
| trim_mismatch | Protected A has leading/trailing whitespace; config is exactly A.trim(), distinct valid ID | Current valid | ReleaseInvalid, no secret access | T05 no trimming |
| unicode_mismatch | Protected A contains U+00E9; config replaces it with U+0065 U+0301, exact distinct but canonically equivalent | Current valid | ReleaseInvalid, no secret access | T05 no normalization |

Use, for example, protected ` r2-installed-A ` versus config `r2-installed-A` for trim_mismatch, and `r2-installed-é` versus `r2-installed-e\u0301` for Unicode. Both ReleaseAuthorization and its permitted issuer scope must be legitimately regenerated/signed for the selected protected ID. Do not edit only an untrusted ID or recompute hashes to pretend a valid release.

Every case first parses the full config successfully and verifies its actual loaded ID. It calls the preserved standalone installed-verifier wrapper as a real control: valid-release cases must pass that control; invalid/expired cases must fail it. It then invokes production startup with a fresh mounted SecretPort(epoch1). A positive preparation must resolve all real dependencies and still refuse READY/authority activation. Every negative must return exactly ReleaseInvalid / fixed RELEASE_INVALID diagnostics. Diagnostics are tested against both IDs and fixture markers; prepared snapshot Debug must remain exactly redacted.

The two actual verifier calls are test controls, not a second implementation or alternate trust source. Fresh signed data/window must be valid throughout valid-case execution; there is no product time override, retry-until-pass or sleep workaround.

## T03 syscall evidence is mandatory, separate from Rust success

Run the actual executable under the existing strace file/process/network categories without read/write data buffers. Across the **entire process**, verify:

- Actual fixed context/release verification is reached for all nine valid-config fixtures.
- Prepared controls open their configured secrets_root and actual secret files.
- mismatch, trim_mismatch, unicode_mismatch and all four invalid/expired cases perform **no open/openat/openat2 of secrets_root, any root component selected by SecretResolver, or its child files**. Establish the configured absolute root and all expected files from fixture provisioning, not from a guessed generic substring. No Rust helper pre-reads those paths.
- No candidate/SQL execution, unexpected exec/network or product writes. Setup/provisioning are separate and do not count as product access.

Positive controls must make the negative no-open observation non-vacuous. The Rust test alone proves stage/error outcomes; it does not claim syscall non-access by itself. Keep raw guarded traces, actual exit codes, fixed-case booleans and exact input/binary/source identities. Runtime output contains only a fixed case selector and booleans. Do not publish deployment IDs, raw protected context or resolved secrets in runtime diagnostics.

## T06 and qualification integration

The existing standalone 89 CLI +9 audit +31 extra cases must run unchanged in the new full qualification, with the old expected results. The unit-wrapper control in these nine cases does not substitute for T06. Preserve all prior254 ordinary names/multiplicities,209 accepted names,3 isolated entries,5 original startup cases and35 A–N rows. Add this test binary/ignored entry and the nine new case executions; S3's A2-02 entries and S1/S4 additions also count. Calculate final denominators from actual integrated inventory rather than assuming old totals or replacing old fixtures.

Existing five startup fixtures must remain semantically positive/negative as assigned. Their legitimate positive setup now needs a signed/protected deployment identity matching its independently valid config. Any fixture correction is S5-owned and must not mask these explicit new mismatch cases.

New actual successful CI outputs, exact source and fixture hashes, T01–T06 matrix (T03 trace/T06 legacy proofs) and A2-02 matrix must be bound before D6″/M″ are formed. S2 will adapt the control workflow/collector only after Chief fixes that source/inventory and the exact allowed deltas from c190/D6′. Historical objects/evidence and S5 privacy helper remain preserved. S2 does not launch full CI or grant audit/merge approval.
