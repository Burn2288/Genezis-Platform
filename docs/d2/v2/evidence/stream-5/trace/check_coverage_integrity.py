#!/usr/bin/env python3
"""Documentary coverage integrity, deliberately not semantic or runtime closure."""
import csv,json,sys,subprocess,io
from pathlib import Path
root=Path(sys.argv[1] if len(sys.argv)>1 else 'docs/d2/v2')
baseline=Path(sys.argv[2] if len(sys.argv)>2 else 'docs/d2/v1')
def read(p):
 with p.open() as f:return list(csv.DictReader(f))
t=read(root/'REQUIREMENTS_TRACEABILITY.csv');f=read(root/'FIELD_ACCEPTANCE_MATRIX.csv');c=read(root/'evidence/stream-5/FEATURE_COVERAGE.csv')
bt=read(baseline/'REQUIREMENTS_TRACEABILITY.csv');bf=read(baseline/'FIELD_ACCEPTANCE_MATRIX.csv');scope={x['feature_id'] for x in read(baseline/'FEATURE_CATALOG.csv') if x['scope_class']=='ACCEPTED'}
d={(x['entity'],x['field']) for x in read(baseline/'DATA_DICTIONARY.csv')}
current_commit=sys.argv[3] if len(sys.argv)>3 else None
if current_commit:
 cd=list(csv.DictReader(io.StringIO(subprocess.check_output(['git','show',current_commit+':docs/d2/v2/DATA_DICTIONARY.csv'],text=True))))
else:cd=read(root/'DATA_DICTIONARY.csv') if (root/'DATA_DICTIONARY.csv').exists() else []
current_keys={(x['entity'],x['field']) for x in cd}
current_matrix_keys={(x['entity'],x['field']) for x in f if x['verification_state']!='HISTORICAL_FIELD_ID_NO_CURRENT_DICTIONARY_ROW'}
vector_path=root/'examples/FIELD_VECTORS.json'
vectors={x['id']:x for x in json.load(vector_path.open())} if vector_path.exists() else {}
checks={
 'exact_current_dictionary_coverage':bool(cd) and current_keys==current_matrix_keys,
 'new_field_ids_unique_and_above_630':len([x['field_acceptance_id'] for x in f if int(x['field_acceptance_id'].split('-')[1])>630])==len({x['field_acceptance_id'] for x in f if int(x['field_acceptance_id'].split('-')[1])>630}),
 'unique_trace_ids':len(t)==len({x['requirement_id'] for x in t}),
 'preserved_baseline_trace_ids':{x['requirement_id'] for x in bt}<={x['requirement_id'] for x in t},
 'accepted_features_exact_scope':{x['feature_id'] for x in c}==scope and len(c)==len(scope),
 'accepted_trace_rows_exact':{x['feature_id'] for x in t if x['feature_id']}==scope,
 'preserved_field_ids':{x['field_acceptance_id'] for x in bf}<={x['field_acceptance_id'] for x in f} and len(f)==len({x['field_acceptance_id'] for x in f}),
 'all_preserved_rows_classified':all(x['preserved_row_disposition'] and x['verification_state']!='DRAFT_V2_DEPENDENCY' for x in t),
 'all_accepted_baseline_routes_named':all(x['source_input'] and x['source_authority'] and x['v1_storage_evidence'] and x['exact_dependency'] for x in c),
 'current_schema_case_counts_match_actual_vectors':all((x['field_acceptance_id'] in vectors and int(x['executed_schema_cases'])==len(vectors[x['field_acceptance_id']]['tests']) and vectors[x['field_acceptance_id']]['entity']==x['entity'] and vectors[x['field_acceptance_id']]['field']==x['field'] and vectors[x['field_acceptance_id']]['canonicalSchemaCommit']==x.get('current_source_commit')) or (x['verification_state']=='HISTORICAL_FIELD_ID_NO_CURRENT_DICTIONARY_ROW' and x['executed_schema_cases']=='0') for x in f),
 'baseline_dictionary_mismatches_explicit':all(x['verification_state'] in ['EXACT_BASELINE_DICTIONARY_MISMATCH','HISTORICAL_FIELD_ID_NO_CURRENT_DICTIONARY_ROW'] for x in f if int(x['field_acceptance_id'].split('-')[1])<=630 and (x['entity'],x['field']) not in d),
}
result={'scope':'DOCUMENTARY_INTEGRITY_NOT_SEMANTIC_CLOSURE','checks':checks,'passed':all(checks.values()),'counts':{'trace':len(t),'accepted':len(c),'field_ids':len(f),'current_dictionary_fields':len(cd),'historical_ids_without_current_field':len(f)-len(current_matrix_keys)},'current_dictionary_commit':current_commit,'baseline_mismatches':[x['field_acceptance_id'] for x in f if int(x['field_acceptance_id'].split('-')[1])<=630 and (x['entity'],x['field']) not in d],'runtime':'NOT_RUN','schema_execution':'NOT_RUN_BY_THIS_CHECKER; casecounts/identity/sourcepins checked against actual vectorrecords only'}
print(json.dumps(result,indent=2));sys.exit(0 if result['passed'] else 1)
