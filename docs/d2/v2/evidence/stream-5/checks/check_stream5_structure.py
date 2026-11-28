"""Document inventory invariants only; this is not semantic or product acceptance."""
import argparse
import csv
import hashlib
import json
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--root', type=Path, required=True, help='Complete docs/d2/v2 path')
parser.add_argument('--baseline', type=Path, required=True, help='Audited docs/d2/v1 path')
parser.add_argument('--output', type=Path, required=True)
args = parser.parse_args()
failures = []
counts = {}

def rows(path):
    with path.open(encoding='utf-8-sig', newline='') as stream:
        return list(csv.DictReader(stream))

def check(name, predicate):
    if not predicate:
        failures.append(name)

features = rows(args.baseline / 'FEATURE_CATALOG.csv')
accepted = {r['feature_id'] for r in features if r['scope_class'] == 'ACCEPTED' and r['normative_status'] == 'ACCEPTED'}
check('accepted_product_denominator_105', len(accepted) == 105)
levels = rows(args.root / 'IMPLEMENTATION_LEVEL_MATRIX.csv')
counts['levels'] = len(levels)
check('level_rows_420_unique', len(levels) == len({r['level_row_id'] for r in levels}) == 420)
check('level_feature_set_preserved', {r['feature_id'] for r in levels} == {r['feature_id'] for r in features})
check('all_implementation_none', all(r['achieved_level'] == 'NONE' for r in levels))
for feature in features:
    check('exact_three_levels:' + feature['feature_id'], {r['target_level'] for r in levels if r['feature_id'] == feature['feature_id']} == {'FUNCTIONAL_TEST', 'STANDARD', 'HIGH_PRODUCTION'})
coverage = rows(args.root / 'evidence/stream-5/FEATURE_COVERAGE.csv')
counts['accepted_feature_coverage'] = len(coverage)
check('exact_105_coverage', len(coverage) == len({r['feature_id'] for r in coverage}) == 105 and {r['feature_id'] for r in coverage} == accepted)
for filename, key in [('REQUIREMENTS_TRACEABILITY.csv', 'requirement_id'), ('FIELD_ACCEPTANCE_MATRIX.csv', 'field_acceptance_id')]:
    old = rows(args.baseline / filename)
    new = rows(args.root / filename)
    check('preserved_unique_ids:' + filename, {r[key] for r in old} <= {r[key] for r in new} and len(new) == len({r[key] for r in new}))
    if filename == 'FIELD_ACCEPTANCE_MATRIX.csv':
        current_by_id = {row[key]: row for row in new}
        identity_columns = ('entity', 'field', 'schema_pointer')
        identity_changes = [row[key] for row in old
                            if row[key] not in current_by_id or any(
                                row.get(column) != current_by_id[row[key]].get(column)
                                for column in identity_columns)]
        check('baseline_field_literal_identity_and_original_pointer_preserved', not identity_changes)
        counts['baseline_field_identity_rows_checked'] = len(old)
        counts['baseline_field_identity_changes'] = identity_changes
        if all('baseline_actual_constraints' in row for row in new):
            constraint_changes = [row[key] for row in old
                                  if row[key] in current_by_id and row.get('actual_constraints') !=
                                  current_by_id[row[key]].get('baseline_actual_constraints')]
            check('baseline_field_original_constraint_text_preserved', not constraint_changes)
            counts['baseline_field_constraint_text_changes'] = constraint_changes
    counts[filename] = len(new)
    counts[filename + ':verification_states'] = {}
    for row in new:
        state = row.get('verification_state', 'UNCLASSIFIED')
        states = counts[filename + ':verification_states']
        states[state] = states.get(state, 0) + 1
for filename, expected in [('CLOSURE_30_SEED.csv', 30), ('GATES_24_SEED.csv', 24), ('PROGRESS_12_AREAS_PROPOSAL.csv', 12)]:
    data = rows(args.root / 'evidence/stream-5' / filename)
    counts[filename] = len(data)
    check('exact_count:' + filename, len(data) == expected)
    if filename.startswith('PROGRESS'):
        check('weights_sum_100', sum(float(r['weight']) for r in data) == 100)
paths = sorted(p for p in args.root.rglob('*') if p.is_file() and '__pycache__' not in p.parts)
json_count = 0
for path in paths:
    if path.suffix == '.json':
        try:
            json.loads(path.read_text(encoding='utf-8-sig'))
            json_count += 1
        except Exception as error:
            failures.append('json_parse:' + str(path.relative_to(args.root)) + ':' + str(error))
counts['json_parsed'] = json_count
result = {'scope':'STREAM5_DOCUMENT_STRUCTURE_ONLY','runtime':'NOT_RUN','implementation':'NONE','independent_acceptance':'NOT_CLAIMED','counts':counts,'failures':failures,'limits':['No source/writer/storage/read semantic inference from row counts','Baseline accepted IDs are pinned by the caller checkout; current neighbor contract hashes require separate conformance run'],'payload_inventory':[{'path':str(p.relative_to(args.root)),'bytes':p.stat().st_size,'sha256':hashlib.sha256(p.read_bytes()).hexdigest()} for p in paths if p.resolve() != args.output.resolve()]}
args.output.parent.mkdir(parents=True, exist_ok=True)
args.output.write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
print(json.dumps({'counts':counts,'structure_failures':failures},ensure_ascii=False))
raise SystemExit(bool(failures))
