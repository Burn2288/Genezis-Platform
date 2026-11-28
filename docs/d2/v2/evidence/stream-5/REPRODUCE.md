# Reproduce S5 documentary review

Runtime/live NOT_RUN; implementation NONE; independent acceptance NOT_CLAIMED. The Python tools parse documents and validate finite fixtures. They never run product build, migration, serve, evaluator, SQL or Telegram code. Structural/reference success is not semantic feature closure.

## Exact sources

Historical subject: `3564b6bc4273e6098aec05bdac487e7b91ca189b`; audit: `ea3167e7b4751532341fb3df81c72e1861ae2130`. `V1_AUDIT_REPRODUCTION.json` and `BASELINE_POSTSTATE_DIAGNOSTICS.json` retain exact historical deficiencies. Their source pins must not be relabeled as corrected v2 results.

Current reviewed peer sources include S1 `a349558716bc67861007fba6dc10d7a5d59278ce`, S2 `3197e7e1d98434662c45bdcda668488532ffdd03`, S3 `07595d0ec7151a2a3a88334879e193da2c9c6ed4`, S4 `65ccb76a928738f31558a12181cdd0e767d96e43`. Individual reports record their own actual source cut; an older a59/4a3 finding is historical unless a current recheck explicitly retains it. Chief decisions64422c0 and `dcf8551281056b6699fb26d283b49965d095c039` control enrollment and durable compute semantics.

## Compose a pinned documentation package

Prefer the final chief-integrated Git SHA when available. Before integration, `checks/compose_document_sources.py` composes ordinary Git documentation blobs without running them. Source refs are resolved to full commit SHAs. Different bytes at the same path require an explicit `--override`; identical copies retain all provenance. A conflicting composition fails before writing output. Existing nonempty output is never overwritten. Each output byte is checked against its selected Git blob and inventoried in SOURCE_MANIFEST.json.

Example for the current S3/S4 source cut:

```sh
python docs/d2/v2/evidence/stream-5/checks/compose_document_sources.py --source S3=07595d0ec7151a2a3a88334879e193da2c9c6ed4 --source S4=65ccb76a928738f31558a12181cdd0e767d96e43 --override schemas/rules.schema.json=S4 --output /tmp/s5-source-review
```

For the full package also supply `--source S1=<exact SHA> --source S2=<exact SHA> --source S5=<published handoff SHA>`. Use the actual final S5 commit from the handoff, rather than assuming the predecessor commit contains uncommitted fixtures. Explicitly select the latest authoritative RuleSpec owner if S3 contains an earlier imported copy. An overlay is a per-file source set, never one falsely asserted Git commit/tree. The utility exports v2 package bytes only; external historical links remain references to their pinned repository sources.

`COMPOSE_DOCUMENT_REVIEW.json` records a positive366file composition, exact output hashes and the negative conflict case. It proves documentary byte handling only.

## Validation commands

Use Python3 with `jsonschema` and `referencing`. From the repository root:

```sh
python docs/d2/v2/evidence/stream-5/checks/check_stream5_structure.py --root docs/d2/v2 --baseline docs/d2/v1 --output /tmp/s5-structure.json
python docs/d2/v2/evidence/stream-5/trace/check_coverage_integrity.py docs/d2/v2 docs/d2/v1
python docs/d2/v2/evidence/stream-5/trace/check_route_references.py docs/d2/v2 docs/d2/v1
python docs/d2/v2/evidence/stream-5/checks/check_document_conformance.py --help
```

The trace tools report their explicit baseline/current source pins and limitations; resolved pointers do not prove source authority. Historical FIELD263/264 are distinct from current event-budget fields and must not be counted as current schema failures or silently renamed to intent budgets.

For the composed canonical source root, use the conformance checker with `--strict --verify-source --source-manifest /tmp/s5-source-review/SOURCE_MANIFEST.json`, `--root /tmp/s5-source-review` and an output under `/tmp`. Supply `--field-fixtures` and `--internal-fixtures` for the actual separately generated S5 controls. Those fixture bytes are test inputs, not canonical source blobs. Companion checker help records supported arguments for source-vector, privacy, build-document and X-graph checks. A single integrated checkout instead uses its actual `--source-sha` with `--verify-source`.

The checker validates schema metadata/refs, public/internal/event shapes, Gregorian date controls, all declared transitions, full post-state instances and typed writer/storage joins. `--strict` exits nonzero for unresolved gaps as well as failures. Schema equality establishes type compatibility only. Positive fixtures do not execute authorization, quota accounting, CAS, crash/replay, restore or external effects. Semantic expectations remain documentary assertions until separately authorized product implementation and tests.

`CURRENT_X_BRANCH_GRAPH.json` is reviewed as distinct concrete branches with returned-ID/version/clock/epoch continuity and explicit missing-contract nodes. Historical known-defect controls are quarantined as provenance. Positive protected paths additionally require exact fresh intent-bound proof/approval/JIT records and selectors; schema-valid omission of optional security fields is not a successful business flow.

Final source hashes, actual failures/gaps, peer reviews, current findings, all assigned process statuses and closure ledgers must be reconciled on the single integrated candidate before the chief may propose READY_FOR_D2_REAUDIT. No checker here awards the independent auditor's PASS or permits development.
