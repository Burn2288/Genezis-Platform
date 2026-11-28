# Reproduce S5 document evidence

This package is an intermediate corrective documentary draft. It does not contain product implementation. Its scripts parse JSON/CSV/Markdown and validate finite document fixtures; they import no product modules and do not connect to Telegram, a database, a deployed application or purchased infrastructure. Runtime/live NOT_RUN; achieved implementation NONE. A successful inventory check is not semantic closure or independent acceptance.

## Sources and boundaries

Audited subject: `3564b6bc4273e6098aec05bdac487e7b91ca189b`. Audit: `ea3167e7b4751532341fb3df81c72e1861ae2130`. Exact supplied v1 documents remain unchanged. S1 source and parameter decisions: `4b3737beefd3cfac161c052d4533f71c1ce6b110` (full SHA is recorded in the payload source review); chief foundations `94f91d93dea8766845c2ff9eeab0e44c09b78508` and current integration choices `64422c014ebc291bb445e051cad0ca6448f5fa6d`. S2 early semantic draft `dee1220380afb679e1a7683d047afe846a3f9b5e`; S3 early interface `a1213d13d6110090381242c4b8e7f57738fe8b47`. Canonical S3/S4 corrective payloads were not yet available at this review cut. Source SHAs identify actual reviewed artifacts, not a claim that their later descendants were reviewed.

- `V1_AUDIT_REPRODUCTION.json`: original audit counterexamples and snapshot reproduced against the exact subject. Original auditor scripts were read before execution. Success means the historical defects reproduce.
- `checks/check_document_conformance.py`: schema meta-validation/refs, public/internal/event fixture shapes, Gregorian FormatChecker, transition entity/status/result joins and typed writer/storage joins. Failures and completeness gaps are distinct. An unchanged baseline is expected to expose known defects; do not edit expected outcomes to obtain success.
- `checks/check_stream5_structure.py`: preservation of 140 feature IDs/420 level rows, 105 accepted product IDs, legacy requirement/FIELD IDs, seeds and parse integrity. It cannot prove semantic coverage.
- `trace/check_coverage_integrity.py`: exact row/ID/classification integrity of the semantic trace inventory. Baseline source routes and corrected v2 verification are separately labeled.
- `WALKTHROUGH_X_CASES.md` and `examples/`: concrete baseline controls plus corrective assertions; their recorded NOT_RUN describes product behavior, even when JSON fixture parsing is executed.

## Commands

Use Python3 with `jsonschema` and `referencing` available. From the repository root, structural checks for the present Stream5 draft are:

```sh
python docs/d2/v2/evidence/stream-5/checks/check_stream5_structure.py --root docs/d2/v2 --baseline docs/d2/v1 --output /tmp/s5-structure.json
python docs/d2/v2/evidence/stream-5/trace/check_coverage_integrity.py docs/d2/v2 docs/d2/v1
python docs/d2/v2/evidence/stream-5/checks/check_document_conformance.py --help
python docs/d2/v2/evidence/stream-5/trace/check_route_references.py docs/d2/v2 docs/d2/v1
```

For a complete candidate, use `--strict --verify-source`, provide the actual `docs/d2/v2` root that contains the canonical S1–S4 catalogs/schemas/protocols/transitions, and its pinned source SHA to the conformance checker. Current Stream5 files alone are intentionally not a complete source package. For baseline reproduction, use an unmodified checkout/archive of subject3564 and its `docs/d2/v1` root. Record the source/checker/payload hashes from the run. A source label supplied by the caller must never be used to conceal worktree changes.

Never run product build/start/migrate commands as part of this documentary correction. The clean-room walkthrough inspects their future contract only. Final combined execution results, corrected source refs, peer reviews and closure ledgers must be refreshed on one integrated candidate before READY_FOR_D2_REAUDIT can be proposed by the chief engineer. Independent PASS is reserved for the auditor.
