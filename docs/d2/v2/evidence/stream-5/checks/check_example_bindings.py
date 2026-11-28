"""Read-only checks of explicit schema bindings; never executes product semantics."""
import argparse
import hashlib
import json
import runpy
import sys
from pathlib import Path

p = argparse.ArgumentParser(description=__doc__)
p.add_argument('--root', type=Path, required=True)
p.add_argument('--examples', type=Path, required=True)
p.add_argument('--source-sha', required=True)
p.add_argument('--source-manifest', type=Path)
p.add_argument('--field-fixtures', type=Path)
p.add_argument('--internal-fixtures', type=Path)
p.add_argument('--output', type=Path, required=True)
p.add_argument('--strict', action='store_true')
a = p.parse_args()
# Reuse the exact reviewed schema resolver and Gregorian FormatChecker.
base_output = a.output.with_suffix('.conformance.json')
sys.argv = ['check_document_conformance.py', '--root', str(a.root), '--source-sha', a.source_sha,
            '--verify-source', '--output', str(base_output)]

if a.source_manifest:sys.argv.extend(['--source-manifest',str(a.source_manifest)])
if a.field_fixtures:sys.argv.extend(['--field-fixtures',str(a.field_fixtures)])
if a.internal_fixtures:sys.argv.extend(['--internal-fixtures',str(a.internal_fixtures)])
try:
    env = runpy.run_path(str(Path(__file__).with_name('check_document_conformance.py')))
except SystemExit as e:
    raise RuntimeError('Base checker must return its diagnostic environment') from e
checks = []
gaps = []
files = []
delegated_files = []

def visit(node, location):
    if isinstance(node, dict):
        if isinstance(node.get('schema'), dict):
            try:
                env['Draft202012Validator'].check_schema(node['schema'])
                checks.append({'pointer': location+'/schema', 'schema': 'JSON_SCHEMA_2020_12_META', 'valid': True, 'diagnostics': []})
            except Exception as error:
                checks.append({'pointer':location+'/schema','schema':'JSON_SCHEMA_2020_12_META','valid':False,'diagnostics':[str(error)]})
            gaps.append({'pointer': location, 'kind': 'EMBEDDED_EVENT_CATALOG_WITHOUT_CONCRETE_ENVELOPE', 'event_id': node.get('event_id')})
        if 'schemaNegative' in node:
            gaps.append({'pointer':location+'/schemaNegative','kind':'MUTATION_PROSE_WITHOUT_CONCRETE_INSTANCE'})
        known={'requestSchema','request_schema','result_schema','error_schema','canonicalSchemas','schema','schemaNegative',
               'expected_schema_valid','schema_min','schema_max','schemaExpected','schema_failures','schema_version','schema_revision','schema_authority','schema_boundary','$schema'}
        for key in node:
            if 'schema' in key.lower() and key not in known:
                gaps.append({'pointer':location+'/'+key,'kind':'UNCLASSIFIED_SCHEMA_BINDING_OR_METADATA'})
        pairs = [('requestSchema', 'request'), ('request_schema', 'request'),
                 ('result_schema', 'expected_response'), ('error_schema', 'expected_error')]
        for schema_key, value_key in pairs:
            if schema_key in node:
                if not isinstance(node[schema_key], str):
                    gaps.append({'pointer': location, 'kind': 'SCHEMA_BINDING_UNRESOLVED', 'schema_key': schema_key, 'value': node[schema_key]})
                    continue
                if value_key not in node:
                    gaps.append({'pointer': location, 'kind': 'BOUND_VALUE_MISSING', 'schema_key': schema_key})
                    continue
                before = len(env['failures'])
                env['check_value'](location + '/' + value_key, node[schema_key], node[value_key])
                checks.append({'pointer': location + '/' + value_key, 'schema': node[schema_key],
                               'valid': len(env['failures']) == before,
                               'diagnostics': env['failures'][before:]})
        if isinstance(node.get('schema'),str) and 'value'in node and 'expected_schema_valid'in node:
            before=len(env['failures']);env['check_value'](location+'/value',node['schema'],node['value'],node['expected_schema_valid'])
            checks.append({'pointer':location+'/value','schema':node['schema'],'valid':len(env['failures'])==before,'diagnostics':env['failures'][before:]})
        if 'canonicalSchemas' in node:
            for part, value_key in [('request', 'request'), ('result', 'expectedResult')]:
                if part in node['canonicalSchemas'] and value_key in node:
                    before = len(env['failures'])
                    env['check_value'](location+'/'+value_key,node['canonicalSchemas'][part],node[value_key])
                    checks.append({'pointer':location+'/'+value_key,'schema':node['canonicalSchemas'][part],
                                   'valid':len(env['failures'])==before,'diagnostics':env['failures'][before:]})
        for key,value in node.items():
            visit(value,location+'/'+key.replace('~','~0').replace('/','~1'))
    elif isinstance(node,list):
        for i,value in enumerate(node):visit(value,location+'/'+str(i))

for path in sorted(a.examples.glob('*.json')):
    data=path.read_bytes()
    files.append({'path':str(path),'sha256':hashlib.sha256(data).hexdigest(),'bytes':len(data)})
    document=json.loads(data)
    dedicated={'CONTROL_PLANE_CONTROLS.json':'CONTROL_PLANE_SCHEMA_VALIDATION full operational/custody record/state/port/field controls',
               'FIELD_VECTORS.json':'CURRENT_CONFORMANCE field cases; exact full-entity versus field projection scope',
               'INTERNAL_PROTOCOL_TYPED_VECTORS.json':'CURRENT_CONFORMANCE complete internal set',
               'CURRENT_X_BRANCH_GRAPH.json':'CURRENT_X_GRAPH_VALIDATION and independent CURRENT_X_CONTINUITY_REVIEW',
               'EVENT_CONTROLS.json':'EVENT_SCHEMA_VALIDATION full envelopes and transition joins',
               'OPERATIONAL_RECORD_CONTROLS.json':'OPERATIONAL_SCHEMA_VALIDATION full records, fields and codec constants',
               'BASELINE_FULL_POSTSTATE_CONTROLS.json':'V1_AUDIT_REPRODUCTION historical source3564 controls'}
    historical=isinstance(document,dict) and document.get('source_subject')=='3564b6bc4273e6098aec05bdac487e7b91ca189b' and str(document.get('correction_status','')).startswith('BASELINE_KNOWN_DEFECT_CONTROL')
    if path.name in dedicated or historical:
        delegated_files.append({'file':path.name,'checker_or_evidence':dedicated.get(path.name,'EXAMPLE_BINDING_COVERAGE historical source3564; do not validate old envelopes against current manifest2'),'sha256':hashlib.sha256(data).hexdigest()})
        continue
    visit(document,path.name+'#')
base = json.loads(base_output.read_text())
report={'base_conformance':{'counts':base['counts'],'failure_count':len(base['failures']),'gap_count':len(base['gaps']), 'source_mismatch_count':sum(x['kind']=='SOURCE_BYTES_MISMATCH' for x in base['failures']), 'report_sha256':hashlib.sha256(base_output.read_bytes()).hexdigest(), 'checker_sha256':base['checker_sha256'], 'source_verification':base['source_verification']}, 'status':'DOCUMENT_SHAPES_ONLY_NOT_RUNTIME_OR_CHAIN_SEMANTICS','source_sha':a.source_sha,
        'checker_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        'source_verification':env.get('result',{}).get('source_verification','See sibling conformance report'),
        'files':files,'delegated_files':delegated_files,'checks':checks,'gaps':gaps,
        'counts':{'total_checks':len(checks),'bound_values':sum(c['schema']!='JSON_SCHEMA_2020_12_META' for c in checks),'embedded_meta_schemas':sum(c['schema']=='JSON_SCHEMA_2020_12_META' for c in checks),'rejected_values':sum(not c['valid'] for c in checks),'binding_gaps':len(gaps)},
        'limitations':['Prestate fragments and transaction/readmodel prose have no bound full entity schema.',
                       'Shape validity does not prove identifier continuity, authority, time validity, allowed transition, crash/replay or outcome.',
                       'Schema-negative mutation prose without a concrete mutated JSON value is not executed.',
                       'Historical copied X fixtures retain source defects until explicitly rebound and reviewed.']}
a.output.write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n')
print(json.dumps(report['counts']))

raise SystemExit(1 if report['counts']['rejected_values'] or report['base_conformance']['source_mismatch_count'] or report['base_conformance']['failure_count'] or (a.strict and (gaps or report['base_conformance']['gap_count'])) else 0)
