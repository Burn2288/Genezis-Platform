# DEV08-INT-01 — strict historical discovery restored

Chief correctly identified that retaining the original11 isolated names as a subset was insufficient: the old feature discovery requires exact equality. The earlier discovery-e58e7891 record remains an actual historical result with one additional S2 name; it is not relabeled as passing that stricter invariant.

Corrected source: `342263252c08c80cb5493f313b2d2056972a01b4`, tree `537ed2af9f9136b31aaebc428877f995a1f7f355`. Only cas.rs test cfg changed: the existing feature+debug+Linux predicate now additionally requires `dev08_real_qualification`. No runtime SQL/main code, old test/runner/pin or assertion changed. No Cargo/vendor/module/authority change.

BYTE_PROOF.json establishes that reversing the exact cfg predicate addition reproduces the WHOLE e58e7891 cas.rs file byte-for-byte, and that the entire real probe function suffix (body/assertions/closing module) has the same SHA256. Runtime and numerical code outside that attribute is therefore also identical. Historical real PostgreSQL evidence remains attributed to f2a2fd56/e58e7891 only. No PG execution is claimed for34226325.

## Actual cheap discovery

Evidence: `../evidence/stream-2/DEV08-INT-01/DISCOVERY_RECORD.json` and unfiltered full stdout/stderr for four exit0 commands:

```text
cargo test --workspace --locked -- --list
cargo test --workspace --locked -- --ignored --list
cargo test --workspace --features dev07-isolated-harness --locked -- --list
cargo test --workspace --features dev07-isolated-harness --locked -- --ignored --list
```

Both modes retain the exact original ordinary Counter290 (current ordinary total307, including legitimate new unit tests). Feature ignored Counter equals the original11 exactly, with no added name. The combined default/feature Counter also equals11 exactly. Default ignored remains9 because the original two native integration names were already feature-gated. New S2 direct-SQL probe is absent from both ordinary workspace discovery modes. Raw discovery was not filtered and the old checker was not edited.

## Explicit separate targeted build

Only the new targeted/native build intentionally enables the extra predicate. For the direct-SQL diagnostic probe, after provisioning a fresh disposable `genezis_dev08_s2_disposable` database using the exact S5 schema, the explicit command is:

```sh
GENEZIS_DEV08_S2_PORT=<disposable-loopback-port> \
RUSTFLAGS="--cfg dev08_real_qualification" \
cargo test -p genezis-runtime --lib --features dev07-isolated-harness --locked \
  postgres::cas::tests::real_postgres_fixed_cas_concurrency_and_bigint_exhaustion \
  -- --exact --ignored
```

The current S2 run_targeted.py appends that explicit cfg for its future separate CAS invocation; it was NOT rerun for this correction. The historical executed helper is preserved in4e4a1436; historical EXECUTION.json script hashes/source roles are unchanged. S5's new separately built native target uses the same cfg but must exercise actual UoW/claim/CAS/audit/replay/facade and bigint/rollback semantics, not substitute this direct-SQL diagnostic test.

No expensive/full/PG replay was run. No new isolated name is added to historical discovery. S2 remains90%, final native acceptance10 pending S5. Last confirmed global floor10%; no peer progress inferred. Await S5 native feedback, not another permission gate. Five existing streams only; no main/frozen D2/merge/deployment/DEV09, production authority unavailable, achieved_level NONE.
