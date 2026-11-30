# DEV05-R1 S5 baseline and final qualification

Assignment base `359490c38dfd94a67f8f45248ed28da8dc2049e9`, tree
`4ab5b86f3a5bdf00e83f161e6c01eefd1657c0bd`. Old X5
`a790e34b7f94ac4a960c3fb37c931472193f4d54`, tree
`a44a738248167364afa7fe1e4b6c7f402549540a`.

S5 owns only new CORRECTION-R1 fixtures/evidence and the explicitly assigned
reproduction update in the old DEV05 evidence README. Production code and owner
unit tests remain S2/S3/S4. No subagents, extra AI sessions, reviewer, auditor
workflow/session or DEV06 are launched. Executing archived `probes.py` as a local
synthetic test is part of the assigned replay, not an auditor launch.

## Frozen audit and addressed changes

The saved nine-probe script and observations are byte-identical copies from
`docs/auditor/DEV-05-AUDIT-2026-11-30/evidence`. Baseline on exact old X5 requires
the exact six mismatch IDs: auth65537,auth131072,registry_over,root_array,
migration_array,key_crosses_expiry. Three remaining audit controls must match.
Final on chief's exact X-prime requires all nine normative outcomes, not merely
a successful script or green process exit. Audit/helper scripts preserve actual
and expected exits separately, and the outer runner enforces the semantic gate.

`normative_test_changes.json` explicitly identifies the addressed expectation
changes. All198 previous Rust names remain required for baseline. Final requires196
unchanged names plus the two exact Chief-approved replacements in the ledger;
each required name must appear in both reported tests and raw successful lines. AUTH's arbitrary64KiB cap
must disappear, exact registry positive integers must include decimal/exponent
and above-u64 forms, object/duplicate checks must stay strict, and selected key
authority must be current at final admission. Safe readers, metadata/identity,
allocation/IO/type safety, redaction, dev/ino bounds and signed version bounds
remain required. The old89 CLI scenarios are unchanged; whitespace-only
`auth_large` remains78 independently of its length. Only the two names in `rust_test_name_replacements` are replaced. All other
196 names, including the historical AUTH-reader and version-comparison names,
remain mandatory. The final report records execution evidence for both mappings.

## Additional external controls

31 controls use copies of the saved synthetic auditor harness; original source,
legacy harness and auditor evidence are never edited:

- Valid4KiB and1MiB padded signatures, a genuinely signed70000digit zero fraction
  in issued_at, large invalid signature and whitespace-only invalid document.
- Exact equal registry/context tokens17,17.0,170e-1,u64 decimal,above-u64 decimal
  and exponent forms, and huge compact1e1000000. Exact mismatch, string,fraction,
  zero,negative and signed-minimum failures remain negative. Raw numeric tokens
  are written directly, without Python float rounding or huge integer expansion.
- Object control; root/nested decoded duplicate keys, unknown and missing fields.
  Literal duplicate JSON bytes are preserved, not reparsed through a Value map.
- A key remaining current through a12s delay, already expired key, key expiring
  at the provisioned UTC boundary, and fractional expiry crossed during delay.

All delay is external `strace inject=openat2:delay_enter=12s:when=24` in the
copied auditor harness only. There is no production time hook or clock override.
Before/after clocks and DELAYED trace must demonstrate expiry crossing. The
provision-boundary external case arrives at/after that boundary; exact equality
and subnanosecond/leap arithmetic also require S3/S4 deterministic unit coverage.
It is not claimed that external scheduling lands at one exact CPU instant.

`augment_material.py` independently signs only an additional long-fraction fixture
field, using the original public synthetic S5 seed. Existing material fields,
payloads, registry and signatures remain unchanged. Auditor nine use original
fresh material; additional controls use the separately hashed augmented material.

## Execution and publication

Python3.12 with physical venv `--copies`, all four unchanged signing pins,
Rust/Cargo1.85.0, Docker's real UID0/read-only custody, procfs/openat2 and strace
remain prerequisites. No environment weakening or production override is allowed.

```text
PYTHONDONTWRITEBYTECODE=1 python RUNNER --repo REPO --source-sha OLD_X5 --source-tree OLD_TREE --checker-sha S5_PROGRAM_COMMIT --mode baseline --output NEW_SCRATCH --cargo-home CARGO_HOME --rustup-home RUSTUP_HOME --signing-python PHYSICAL_PYTHON312
```

Baseline makes a fresh old-X5 archive/target, locked release build and all198
tests, then runs the frozen nine and31 additional controls on that actual binary.
Additional baseline results are observations of old defects, not a normative PASS.

Final must wait for chief's exact X-prime. Use `--mode final
--qualification-authorized`, with source/checker both exact X-prime containing
this entire program. It invokes the unchanged source-contained DEV05 runner for
the full old198/89/66/35/151/12/86/106/49 program, then the nine and31 controls.
All actual CLI traces retain no additional exec/network/canary requirements.
Current registry and signature/time authority are not replaced by a harness pass.

Allowlist:412 baseline outputs,1255 final outputs. Final includes the871 legacy
outputs beneath `regression/`, all actual streams/traces/mounts/provisioning,
generated materials/provenance and copied synthetic harness bytes. Report records
commands, expected/actual exits, source manifest and all output hashes. Preserve
raw bytes, including terminal CR. Verify source bytes/mode/type against Git before
publication; distinguish source and delivery SHA; never embed self-delivery SHA.
Versioned program and baseline/final evidence are separate commits.

DEV01…04 audit_1 PASS are retained. DEV05 audit_1 CHANGES_REQUIRED; independent
PASS is never assigned by S5. Frozen D2/main and prior evidence remain unchanged.
