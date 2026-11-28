#!/usr/bin/env python3
"""Reproduce the reviewed same-entity literal counterexamples on pinned 7ac bytes."""
import json,subprocess
from jsonschema import Draft202012Validator
pin='7acb11f7b73805eaa06f368495461db70f12c4cb'
def load(n):return json.loads(subprocess.check_output(['git','show',pin+':docs/d2/v2/'+n],text=True))
P={p['entity']:p for p in load('INTERNAL_PROTOCOLS.json')['protocols']};cases=[]
for entity,bad,good in [('factor_enrollment',['ISSUED'],'PENDING'),('consumer_application',['PENDING','APPLYING'],'CLAIMED'),('evaluation_plan',['COMMITTED'],'READY'),('migration_progress',['WAITING_EXTERNAL'],'ADMITTED'),('bootstrap_nomination',['NOMINATED','PROJECT_STAGED'],'ISSUED')]:
 p=P[entity];w=next(w for w in p['writes']if w['field']=='state');schema=load(w['schema_pointer'].split('#')[0])['properties']['state'];v=Draft202012Validator(schema)
 assert all(value in w['assignment']for value in bad),'Pinned source assignment changed; do not adapt expectations without review'
 cases.append({'protocol_id':p['protocol_id'],'entity':entity,'actual_assignment':w['assignment'],'schema_pointer':w['schema_pointer'],'invalid_literal_states':[value for value in bad if not v.is_valid(value)],'positive_domain_control':{'value':good,'valid':v.is_valid(good)}})
print(json.dumps({'source_commit':pin,'scope':'SAME_STORED_ENTITY_STATE_SOURCE_VS_EXACT_SCHEMA;notpublicprojectioncomparison','cases':cases,'invalid_literal_states':sum(len(c['invalid_literal_states'])for c in cases),'positive_controls':sum(c['positive_domain_control']['valid']for c in cases),'verdict':'CHANGES_REQUIRED','runtime':'NOT_RUN'},indent=2))
