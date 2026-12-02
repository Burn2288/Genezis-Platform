# DEV-02 S5 — independent synthetic vector and verification gates

Status: **INPUTS_PREPARED_WAITING_IMPLEMENTATION_AND_CHIEF_X2**. Assignment baseline `e9c410e2e59bb1272b1ad9c34f4601832aba1a1b`, tree `7eca6be588dde316503c471dd390278133bfb132`. Only `crates/runtime/tests/dev02_release_authorization.rs` and `docs/development/DEV-02/{fixtures,evidence}/**` are edited by S5. Production implementation/manifest belongs to S4/S3; no edits to D2, DEV-01/R1, main or chief branch. Personally executed, no additional AI agents/sessions/reviewers.

## Independent vector actually verified

`fixtures/authorization.json` contains a real Ed25519 signature over `fixtures/canonical_payload.json`, canonicalized by **Python rfc8785 0.1.4**, signed by Python cryptography, and independently verified with **OpenSSL pkeyutl**, exit0. This producer does not call Rust serde_json_canonicalizer or ed25519-dalek. Exact producer/tool versions, commands, public key, signature and SHA256 are in `fixtures/provenance.json` and `PREPARATION.json`.

Canonical payload SHA256: `0406097769c5dbf827922327bd68c9c626352038e17ee28260be797b9d6659e5`.

The public synthetic seed is reproducibly derived from a label in generate_vectors.py. It is deliberately public and must never be provisioned/trusted for a deployment. No actual release approval, installed registry provenance, secret possession or launch readiness is claimed. All context values are synthetic caller inputs. Manifest/plan/phase0 hashes bind these detached expected values; this task does not verify files, SQL, artifact contents or release switch. Both primary JSON shapes were checked against frozen D2 as a supplementary check; this is not a substitute for Rust execution.

Recreate in a new directory (never overwrite an accepted fixture):

```sh
PYTHONPATH=/workspace/dev02-s5-tools/python PYTHONDONTWRITEBYTECODE=1 \
 python docs/development/DEV-02/evidence/generate_vectors.py --output NEW_DIRECTORY
```

Preparation used `rfc8785==0.1.4` installed outside Git, existing Python cryptography, and OpenSSL3.5.7. Public-vector file hashes and generator hash were checked. A new regeneration does not automatically replace the pinned bytes. No extra Rust dev dependency is needed: the integration test uses existing serde_json and the agreed public runtime seam only. The generator's Python dependencies are preparation tools, not product dependencies.

## Rust assertions prepared, not yet executed

17integration test functions iterate151pinned vectors. Each of the10ExpectedRelease fields has an independently changed expected-context denial while document/signature stay valid. Other groups cover:

- actual independently signed positive; wire order/whitespace/Unicode escape invariance;
- all19required authorization fields, closed shape, duplicate decoded keys/malformed JSON;
- canonical unsigned signed-number tokens and exact2^53-1 boundary; decimals/exponents rejected for signed fields;
- registry raw PositiveInteger versions including7.0/70e-1 and enormous exponents, minimum revision, required fields/types/unknown keys, independently duplicate issuer_id, independently duplicate key_id, duplicate pair/scopes,64/65scopes and1024/1025issuers;
- current key interval/revocation/algorithm, role and exact lowercase SHA256(UTF8) scopes, no Unicode normalization;
- real wrong-key signature, stale signed-field tampering, canonical base64url tail bits, padded/bad length/alphabet, noncanonical Ed25519 scalar and weak identity forgery;
- explicit missing registry/context/uncertain clock, future/expired/zero/reversed lifetime, exact7days and7days+subnanosecond, subnanosecond issue/expiry/key intervals;
- no unapproved64KiB document/registry cap and fixed error diagnostics without input echo.

Groups are named in test_requirements.json. The fixed integration target only calls `TrustedIssuerRegistry::from_trusted_json` and `verify`, using `ExpectedRelease` and KnownUtc/Uncertain from the approved seam. Public success construction/serialization and root provenance are not inferred from a fixture: S4's opaque type/provisioning boundary remain subject to source review.

Targeted composition verification is now recorded in targeted-cbc966d/RESULT.json. Production source cbc966d894ec88c13644e47c3f0ca9f8bb6e655b plus only owned S5 overlays compiled with Rust1.85.0. Full targeted test:14passed/3failed, exit101. A follow-up diagnostic computed both constructor outcomes before one assertion: duplicate issuer_id and duplicate key_id are independently accepted; S4 currently checks only the pair. Chief/S4 receive exact source digest and proposed diff, not a competing product edit. Independent normative uniqueness is now explicitly covered by two distinct fixtures. The raw logs and source pins preserve both attempts. Full X2 qualification remains NOT_RUN pending S4 fix and chief exact X2.

## Final clean runner and additive allowlist

`run_checks.py` is final-only and requires exact source commit/tree/checker SHA plus `--qualification-authorized`. It must be extracted unchanged from chief X2. New raw Git archive and initially absent target are mandatory. It checks Rust/Cargo1.85.0, edition2024, exactly3members, Linux/glibc/OpenSSL, fixture hashes and independent OpenSSL signature. It then runs release locked workspace build, real help/version and four64CLI refusals, all workspace tests, every named DEV02 test and all28frozen legacy Rust test names. Finally it compiles the unchanged R1 external harness against actual release rlib and executes all12unchanged auditor cases. No old PASS is inherited.

Template, only after chief's X2:

```sh
PYTHONDONTWRITEBYTECODE=1 python RUNNER_EXTRACTED_FROM_X2 \
 --repo /workspace/s5 --source-sha EXACT_X2 --source-tree EXACT_TREE \
 --checker-sha EXACT_X2 --mode final --output NEW_SCRATCH_DIRECTORY \
 --cargo-home /workspace/dev01-s5-tools/cargo \
 --rustup-home /workspace/dev01-s5-tools/rustup --qualification-authorized
```

artifact_paths.json lists exactly35new final paths: RESULT.json and34raw command logs. After X2 publish only these additive files; runner/tests/fixtures/requirements/old evidence must not change. Preserve exact argv/exits, environment controls, binary and harness digests, actual executed tests and input immutability. Verify each X2 path/mode/blob unchanged to delivery and report remote delivery SHA/tree externally to avoid self-SHA. No artifact verify CLI implementation, startup, provisioning/file resolution, database/network/provider I/O or release switch belongs to this package. No bitwise build reproducibility guarantee, overall READY or independent PASS.
