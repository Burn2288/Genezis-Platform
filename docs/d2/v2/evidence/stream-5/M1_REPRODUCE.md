# Reproduce bounded M1 document checks

Run from the S5 repository checkout. Requires Python jsonschema/referencing and local Git source commit `fdaed342252a3ea2b382304b9e1ba84c1c9fbb54`. No product code, database, provider, HTTP server or deployment is invoked.

Create a new source directory from exact published Git blobs (the output must be new/empty):

```bash
python docs/d2/v2/evidence/stream-5/checks/compose_document_sources.py \
  --source ROOT=fdaed342252a3ea2b382304b9e1ba84c1c9fbb54 \
  --output /tmp/s5-m1-reproduction
```

The composer verifies all609 raw Git blobs. The published `M1_SOURCE_MANIFEST.json` has the same path/hash set; its metadata format differs from the composer's manifest, so compare raw file hashes rather than claiming their manifest bytes identical. Use either exact manifest to verify source paths; publication reports retain the actual manifest hash they used. One pinned source is explicitly labelled a single Git document tree; later mixed-source overlays must retain individual source pins.

Ops/custody full-instance scope:

```bash
PYTHONDONTWRITEBYTECODE=1 python docs/d2/v2/evidence/stream-5/checks/check_m1_control_plane_instances.py \
  --strict --root /tmp/s5-m1-reproduction \
  --source-sha fdaed342252a3ea2b382304b9e1ba84c1c9fbb54 \
  --source-manifest docs/d2/v2/evidence/stream-5/M1_SOURCE_MANIFEST.json \
  --fixtures /tmp/s5-m1-control-instances.json \
  --scope-report /tmp/s5-m1-control-scope.json \
  --output /tmp/s5-m1-control-result.json
```

Expected finite result:50 schema targets,840 instance checks,0 mismatches/gaps; generated fixture bytes reproduce the published SHA256 `8e02245df0534c599a60111ec663f524df98dc0fe44851782be625a315b5dcd5`. Absolute report output paths may differ; source bytes and fixture values must match. Out-of-scope schemas and zero unmapped custody schemas are listed in the scope report. This does not validate SQL, crypto, temporal authority or procedures.

Product/main and source-vector commands follow; frozen author manifests record exact payload hashes and historical-disposition reproduction. A strict nonzero result with retained source failures/gaps is the expected documentary finding, not permission to change expected values. Instance validation and schema metadata checks remain separate.

Current product instance and completeness gate (expected strict exit1 while documented gaps remain):

```bash
PYTHONDONTWRITEBYTECODE=1 python docs/d2/v2/evidence/stream-5/checks/check_document_conformance.py \
  --m1 --strict --verify-source --root /tmp/s5-m1-reproduction \
  --source-sha fdaed342252a3ea2b382304b9e1ba84c1c9fbb54 \
  --source-manifest docs/d2/v2/evidence/stream-5/M1_SOURCE_MANIFEST.json \
  --field-fixtures docs/d2/v2/examples/M1_FIELD_VECTORS.json \
  --internal-fixtures docs/d2/v2/examples/M1_INTERNAL_PROTOCOL_VECTORS.json \
  --operational-report docs/d2/v2/evidence/stream-5/M1_CONTROL_PLANE_RESULT.json \
  --output /tmp/s5-m1-product-conformance.json
```

Use the same arguments with `check_source_vectors.py` instead of `check_document_conformance.py`, omitting `--verify-source` (that wrapper always forwards verification), to reproduce exact published R1 vector checks plus the mandatory base scope. Its own11 mismatches remain separate from base strict gaps. The wrapper forwards `--m1`, `--strict`, current fixture paths and operational report, records their hashes and returns nonzero for relevant base failures/gaps. A failed harness attempt is not source validation; its separate attempt record is retained.

Regenerate product field/internal fixtures into temporary paths, keeping explicit source expectations unchanged:

```bash
PYTHONDONTWRITEBYTECODE=1 python docs/d2/v2/evidence/stream-5/checks/generate_field_controls.py \
  --strict --root /tmp/s5-m1-reproduction \
  --source-sha fdaed342252a3ea2b382304b9e1ba84c1c9fbb54 \
  --matrix docs/d2/v2/FIELD_ACCEPTANCE_MATRIX.csv \
  --output /tmp/s5-m1-field-vectors.json \
  --internal-output /tmp/s5-m1-internal-vectors.json \
  --report /tmp/s5-m1-product-generation.json
```

Generator strict exit1 is expected for57 supplementary property-positive/full-context gaps. Each of1259 fields has a full valid baseline; supplementary property controls are not complete-record positives. `examples/FIELD_VECTORS.json` and the explicit M1 fixture contain the same current bytes; the old fixture is recoverable at37f3f123.

The field binding checker is `python docs/d2/v2/evidence/stream-5/trace/check_m1_field_bindings.py /tmp/s5-m1-reproduction`; it writes the owned bounded binding report, not SQL execution evidence. Identity and constraint checks use audited `docs/d2/v1` baseline. Historical disposition reproduction is documented with its exact command in `M1_HISTORICAL_DISPOSITION_REVIEW.md`. Run author-reported omission guardrails separately; these temporary document mutations are harness checks, never product tests.
