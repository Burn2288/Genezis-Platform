#!/usr/bin/env python3
"""Documentary coverage integrity, deliberately not semantic or runtime closure."""
import csv,json,sys
from pathlib import Path
root=Path(sys.argv[1] if len(sys.argv)>1 else 'docs/d2/v2')
baseline=Path(sys.argv[2] if len(sys.argv)>2 else 'docs/d2/v1')
def read(p):
 with p.open() as f:return list(csv.DictReader(f))
t=read(root/'REQUIREMENTS_TRACEABILITY.csv');f=read(root/'FIELD_ACCEPTANCE_MATRIX.csv');c=read(root/'evidence/stream-5/FEATURE_COVERAGE.csv')
bt=read(baseline/'REQUIREMENTS_TRACEABILITY.csv');bf=read(baseline/'FIELD_ACCEPTANCE_MATRIX.csv');scope={x['feature_id'] for x in read(baseline/'FEATURE_CATALOG.csv') if x['scope_class']=='ACCEPTED'}
d={(x['entity'],x['field']) for x in read(baseline/'DATA_DICTIONARY.csv')}
checks={
 'unique_trace_ids':len(t)==len({x['requirement_id'] for x in t}),
 'preserved_baseline_trace_ids':{x['requirement_id'] for x in bt}<={x['requirement_id'] for x in t},
 'accepted_features_exact_scope':{x['feature_id'] for x in c}==scope and len(c)==len(scope),
 'accepted_trace_rows_exact':{x['feature_id'] for x in t if x['feature_id']}==scope,
 'preserved_field_ids':{x['field_acceptance_id'] for x in bf}=={x['field_acceptance_id'] for x in f} and len(f)==len(bf),
 'all_preserved_rows_classified':all(x['preserved_row_disposition'] and x['verification_state']!='DRAFT_V2_DEPENDENCY' for x in t),
 'all_accepted_baseline_routes_named':all(x['source_input'] and x['source_authority'] and x['v1_storage_evidence'] and x['exact_dependency'] for x in c),
 'no_inherited_execution_as_current':all(x['executed_schema_cases']=='0' and x.get('baseline_executed_schema_cases') for x in f),
 'baseline_dictionary_mismatches_explicit':all(x['verification_state']=='EXACT_BASELINE_DICTIONARY_MISMATCH' for x in f if (x['entity'],x['field']) not in d),
}
result={'scope':'DOCUMENTARY_INTEGRITY_NOT_SEMANTIC_CLOSURE','checks':checks,'passed':all(checks.values()),'counts':{'trace':len(t),'accepted':len(c),'field_ids':len(f)},'baseline_mismatches':[x['field_acceptance_id'] for x in f if (x['entity'],x['field']) not in d],'runtime':'NOT_RUN','schema_execution':'NOT_RUN_BY_THIS_CHECKER'}
print(json.dumps(result,indent=2));sys.exit(0 if result['passed'] else 1)
