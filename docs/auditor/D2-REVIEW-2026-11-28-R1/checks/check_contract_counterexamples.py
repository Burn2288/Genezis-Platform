"""Document-only counterexample checks; does not execute GENEZIS runtime."""
import json, csv, sys
from pathlib import Path
from jsonschema import Draft202012Validator

root = Path(sys.argv[1]).resolve()
def j(name): return json.loads((root / name).read_text())
fields = list(csv.DictReader((root/'DATA_DICTIONARY.csv').open()))
states = list(csv.DictReader((root/'STATE_TRANSITIONS.csv').open()))
protocols = j('INTERNAL_PROTOCOLS.json')['protocols']
wm = j('schemas/privacy_watermark.entity.schema.json')
ack = j('schemas/privacy_store_ack.entity.schema.json')
proof = j('schemas/step_up_proof.entity.schema.json')
result = {
  'subject_commit':'3564b6bc4273e6098aec05bdac487e7b91ca189b',
  'scope':'DOCUMENTS_ONLY_NO_RUNTIME',
  'ack_scope': {
    'watermark_tenant_null_valid':Draft202012Validator(wm['properties']['tenant_id']).is_valid(None),
    'ack_tenant_null_valid':Draft202012Validator(ack['properties']['tenant_id']).is_valid(None),
    'restore_ack_subsystem_valid':Draft202012Validator(ack['properties']['subsystem']).is_valid('RESTORE'),
    'restore_manifest_subsystem_valid':Draft202012Validator(wm['properties']['required_consumers']['items']['properties']['subsystem']).is_valid('RESTORE'),
    'ack_tenant_assignment': next(w['assignment'] for p in protocols if p['entity']=='privacy_store_ack' for w in p['writes'] if w['field']=='tenant_id')
  },
  'physical_inventory': {
    entity:[r['field'] for r in fields if r['entity']==entity]
    for entity in ['causal_root','rule_evaluation','inbox','resource','community','entry_policy','form_version']
  },
  'initial_spaces': {
    'required_by_resource_update': 'initial_space_ids' in j('schemas/CR-01.resource.update.v1.schema.json')['$defs']['request']['properties']['input']['required'],
    'physical_fields_named_initial_space_ids': [r for r in fields if r['field']=='initial_space_ids'],
    'entry_policy_procedure_callers': next(p['callers'] for p in protocols if p['entity']=='entry_policy')
  },
  'migration': {
    'fresh_result_state':j('schemas/CR-06.migration.plan.v1.schema.json')['$defs']['result']['properties']['result']['properties']['state'],
    'physical_migration_entities': sorted({r['entity'] for r in fields if 'migration' in r['entity']}),
    'migration_state_transitions': [r for r in states if '.migration.' in r['action']],
    'migration_internal_procedures': [p['protocol_id'] for p in protocols if 'migration' in p['entity']],
    'state_document_explicitly_says_PLANNED':'Migration plan/start/pause/resume produce PLANNED/RUNNING/PAUSED/RUNNING' in (root/'10_DELIVERY_STATES.md').read_text()
  },
  'local_proof_binding': {
    'has_bound_mutation_id_property':'bound_mutation_id' in proof['properties'],
    'bound_operation_id_schema':proof['allOf'][0]['then']['properties']['operation_id'],
    'bound_operation_null_valid':Draft202012Validator(proof['allOf'][0]['then']['properties']['operation_id']).is_valid(None),
    'publish_response_has_operation_id':'operation_id' in j('schemas/CR-09.rule.publish.v1.schema.json')['$defs']['result']['properties']['result']['properties']
  }
}
print(json.dumps(result,ensure_ascii=False,indent=2))
