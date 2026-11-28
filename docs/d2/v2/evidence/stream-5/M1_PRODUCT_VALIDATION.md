# M1 bounded product fixture validation

Source: integrated Git `fdaed342252a3ea2b382304b9e1ba84c1c9fbb54`, immutable composed root `/tmp/s5-m1-fdaed34`, per-file pins in its `SOURCE_MANIFEST.json`. Historical fixture provenance remains commit `37f3f1235c09f7c519581235a39dbb3a9c419678`; historical CURRENT reports are not overwritten.

This cut validates document instances and exact source completeness/pointers. It does not execute product handlers, SQL, cryptography or procedures, and does not establish semantic acceptance. The 57 positive property projections supplement full-record checks and remain strict full-context gaps. Named-negative diagnostics remain explicit rather than changing published expectations. `M1_PRODUCT_CONFORMANCE.json` is the authoritative observed instance result; metadata schema/ref checks are separate counters.

Reproduce from repository root:

```sh
python docs/d2/v2/evidence/stream-5/checks/generate_field_controls.py --help
python docs/d2/v2/evidence/stream-5/checks/check_document_conformance.py --m1 --root /tmp/s5-m1-fdaed34 --source-sha fdaed342252a3ea2b382304b9e1ba84c1c9fbb54 --source-manifest /tmp/s5-m1-fdaed34/SOURCE_MANIFEST.json --field-fixtures docs/d2/v2/examples/M1_FIELD_VECTORS.json --internal-fixtures docs/d2/v2/examples/M1_INTERNAL_PROTOCOL_VECTORS.json --operational-report docs/d2/v2/evidence/stream-5/M1_CONTROL_PLANE_RESULT.json --verify-source --strict --output docs/d2/v2/evidence/stream-5/M1_PRODUCT_CONFORMANCE.json
python docs/d2/v2/evidence/stream-5/checks/check_m1_completeness_guardrails.py
```

The strict checker exits nonzero for incomplete instance scope, rejected positives, unproven named negatives, missing current fixtures/mappings or provenance mismatch. The guardrails mutate temporary documents only and require strict detection of omitted field, internal fixture/binding, transition fixture and result mapping. Aliases remain explicit no-second-mutation rows.

`FIELD_VECTORS.json` and `M1_FIELD_VECTORS.json` are byte-identical current1259-field inputs. `M1_FIELD_VALIDATION.json` records every stable field ID and its executed scope. Published full entity/state/public/internal/event source fixtures are used without adjusting source expectations. Operational/custody instances are independently reported by the mandatory `M1_CONTROL_PLANE_RESULT.json`; loading its schemas is not counted as instance execution.
