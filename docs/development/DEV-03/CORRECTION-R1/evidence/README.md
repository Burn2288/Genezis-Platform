# DEV-03-CORRECTION-R1 — S5 real baseline and literal-path controls

Status **BASELINE_CONFIRMED_FINAL_CHECKER_READY_WAITING_CHIEF_X_PRIME**. Assignment source `4b8c13de3044baa147929369494bab153ffd1a10`, tree `6836fdec721842f567e01ec880bf8f7da0e40451`. Only new correction fixtures/evidence are edited. Historical D2, DEV-03/auditor evidence, product files and main are unchanged. Personally executed; no extra AI agents/sessions/reviewers.

## Immediate factual result for chief/S3

On exact old X3 `f1f447e984f7f9d8448360ae78949beefdcf1798`, tree `c0af642f3ae7962820d6e789afdff40ec1d5685a`, **both exact signed audit snapshots are ACCEPTED by integrity and combined verification**. Four true results are observed, not inferred statically. Both should be rejected under BUILD_RUN_CONFIG §2 and chief's literal-component decision. Baseline checker `8b38bbca2225bd36be4db9ae57df2ee4a5bbbeee`. Initial baseline delivery for S3 `32388a90ec211c3bc54553f877c314f72fbc5849`.

All report values were reproduced exactly:

| Case | Added-file SHA256 | Canonical manifest SHA256 | Complete authorization SHA256 |
|---|---|---|---|
| AUDIT_R1_ENV |e778af59e93cb85fa3d27d864f5b2d3f91887d04f3c37a597df41b0905c7836f|4fefde6baea3cb42541b53aed540ed4a43c1676c0fe574a09b4ad7ff73b0801c|cd0fd22f8742a5479af8bf9f55e2d925387ab8de71b74228ce8e57d7daae7200|
| AUDIT_R1_NODE_MODULES |d31db96f1462867581bfb94d45337e8b17421909300211e2a725fee53f2f3ccb|71d72a95625c6181a2ad2fae9a9be21d279bea7787f22029cd7f9e6a408c950b|deaaeb2287dc4f876277ba3ced35566b31e16686b732cd308b9cda6ae731c430|

Exact binary/input hashes, source manifest, commands/exits and raw results are in baseline/RESULT.json and14logs. All2487old source files remained unchanged. Seven commands returned0: Rust/Cargo versions, Linux/glibc, runtime-only release locked build, external rustc harness compile and execution. This is not full final X-prime qualification. Both Python-produced signatures were also genuinely verified; seed is the already public synthetic DEV03 label, never production trust.

```sh
PYTHONDONTWRITEBYTECODE=1 python docs/development/DEV-03/CORRECTION-R1/evidence/run_baseline.py \
 --repo /workspace/s5 --checker-sha 8b38bbca2225bd36be4db9ae57df2ee4a5bbbeee \
 --output NEW_BASELINE_DIRECTORY \
 --cargo-home /workspace/dev01-s5-tools/cargo --rustup-home /workspace/dev01-s5-tools/rustup
```

The reconstructed audit documents/expected false decisions stay byte-identical through final qualification. Original audit materials were not changed. Initial generator setup rejected a nonempty output directory; generation was rerun into a new scratch before source pinning. No defective input was silently substituted during Rust execution.

## Scoped future controls, no content detector

controls/cases.jsonl contains33further genuinely signed snapshots:20negative/13positive. Negatives cover all four exact case-sensitive Linux components `.env`, `node_modules`, `fixtures`, `credentials` at multiple depths, including actual assets. Assets digest is recomputed when applicable. Separate snapshot-only and manifest-only inputs require the shared early semantic gate, not merely a later missing/extra payload error. The prepared diagnostic expectation is fixed `ExcludedPath`; combined refusal stays `InvalidIntegrity`. Harness does not expose paths through product diagnostics.

Positive controls include `.env.example`, `node_modules-guide.js`, `fixtures-guide.txt`, `credentials-policy.md`, case variants, Unicode-distinct names and generic `.dump/.sql/.json` names. All13were actually accepted by both verifiers in a supplementary baseline using the exact already-pinned old-X3 executable; see baseline-near-names/RESULT.json and raw stdout/stderr. Final repeats them with the correction. No substring/glob/casefold/Unicode normalization is authorized.

D2 does not define a universal filename/extension for DB dumps or credential contents. This narrow lexical gate **does not prove absence of all sensitive content**. A `.sql`, `.json` or `.dump` extension alone is not grounds for rejection. Future build provenance/content selection is a separate boundary; no OS scanner, provisioning, startup, SQL execution, artifact CLI implementation or DEV-04 is added.

## Final source pinning and allowlist

run_checks.py is final-only and requires exact chief X-prime/tree/checker SHA plus --qualification-authorized. It runs unchanged DEV03 checker from that source in a new archive/target, Rust/Cargo1.85.0. Every original130Rust test name must actually pass;66old snapshot variants,151DEV02vectors,12DEV01probes and86audit probes remain checked. The parent's already-implemented106UTC replay is preserved, not removed or silently inherited. CLI includes unsupported artifact verify=64. New harness invokes actual integrity and combined APIs over exact original2audit documents plus33signed controls, requiring35/35decisions and fixed negative diagnostics.

```sh
PYTHONDONTWRITEBYTECODE=1 python RUNNER_EXTRACTED_FROM_X_PRIME \
 --repo /workspace/s5 --source-sha EXACT_X_PRIME --source-tree EXACT_TREE \
 --checker-sha EXACT_X_PRIME --output NEW_SCRATCH_DIRECTORY \
 --cargo-home /workspace/dev01-s5-tools/cargo --rustup-home /workspace/dev01-s5-tools/rustup \
 --qualification-authorized
```

artifact_paths.json enumerates49new final outputs (RESULT+48raw logs). Existing source/checker/test/fixtures and historical baseline files cannot change after X-prime. Preserve raw bytes/exits/hashes and binary digest; verify path/mode/type/blob/bytes equality from X-prime to delivery and exact remote commit/tree outside the artifact, avoiding self-SHA. No universal bitwise reproducibility or independent PASS claim.

Current S5 task: baseline/preparation complete; final X-prime NOT_RUN, so OWN_SCOPE_COMPLETE not assigned yet. Remaining dependency: S3 semantic gate and chief exact integrated source. Independent DEV03 audit stays CHANGES_REQUIRED pending auditor; independent replay in that original audit was BLOCKED and is not relabelled by this engineering execution.
