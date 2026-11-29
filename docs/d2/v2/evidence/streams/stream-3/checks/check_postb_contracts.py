"""Post-B documentary checks; no product or external-service execution."""
import contextlib,copy,csv,hashlib,io,json,pathlib,runpy
E=pathlib.Path(__file__).resolve().parent.parent;R=E.parents[2];S=R/'schemas'
with contextlib.redirect_stdout(io.StringIO()):base=runpy.run_path(str(E/'checks/check_stage_b_contracts.py'))
validate=base['validate'];counts={'contract_assignment_rows':0,'all_assignment_rows':0,'restore_shapes':0,'proof_records':0,'s4_port_shapes':0,'exact_imported_defs':0}
source=json.loads((R/'INTERNAL_PROTOCOLS.json').read_text());protocols={p['protocol_id']:p for p in source['protocols']};allrows=[];overrides={x['field_id']:x for x in json.loads((E/'PERSONAL_SOURCE_ASSIGNMENT_OVERRIDES.json').read_text())['overrides']}
for name,expected in [('POSTB_ASSIGNMENTS_DATA.csv',65),('POSTB_ASSIGNMENTS_CONTRACTS.csv',64),('POSTB_ASSIGNMENTS_STATES.csv',64)]:
 rows=list(csv.DictReader((E/name).open()));assert len(rows)==expected
 for row in rows:
  if row['field_id'] in overrides:
   x=overrides[row['field_id']];assert row['current_assignment']==x['historical_assignment'];row['current_assignment']=x['current_assignment']
  field=row['entity_field'].split('.',1)[1];actual=next(w['assignment']for w in protocols[row['protocol_id']]['writes']if w['field']==field);assert row['current_assignment']==actual,(name,row['field_id'],'stale assignment')
 allrows+=rows
 if name=='POSTB_ASSIGNMENTS_CONTRACTS.csv':assert rows[0]['field_id']=='FIELD-050'and rows[-1]['field_id']=='FIELD-175';counts['contract_assignment_rows']=len(rows)
assert len(allrows)==len({r['field_id']for r in allrows})==193;counts['all_assignment_rows']=193
rest=json.loads((E/'POSTB_RESTORE_COMPLETION_VECTORS.json').read_text())
def key(x):return x['subsystem'],x['store_id'],x['store_generation'],x['projection_kind']
for c in rest['cases']:
 req=c['completion_request'];res=c['completion_result'];validate(pathlib.Path('schemas/privacy-checkpoint.schema.json'),req,True,'completion_request');validate(pathlib.Path('schemas/privacy-checkpoint.schema.json'),res,True,'completion_result');counts['restore_shapes']+=2;w=req['watermark'];current={key(x)for x in req['current_store_generations']};matches=[]
 for item in w['required_consumers']:
  ok=[a for a in req['checkpoints']if key(a)==key(item)and key(a)in current and all(a[k]==w[k]for k in ['scope_kind','tenant_id','global_owner_id','target_kind','target_id','manifest_digest'])and a['watermark_id']==w['id']and a['watermark_revision']==w['version']and a['target_revision']==a['required_revision']==w['target_version']and a['applied_revision']>=w['target_version']]
  if ok:matches.append(ok[0]['id'])
 confirmed=len(matches)==len(w['required_consumers']);assert confirmed==c['expected_barrier_confirmed']==res['confirmed']==c['affected_read_ready']
proof=json.loads((E/'POSTB_PROOF_SNAPSHOT_VECTORS.json').read_text())
def digest(x):return hashlib.sha256(json.dumps(x,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()).hexdigest()
for c in proof['normalizer_cases']:
 for e,key_ in [('auth_challenge','challenge_record'),('step_up_proof','proof_record')]:validate(pathlib.Path('schemas')/(e+'.entity.schema.json'),c[key_],True);counts['proof_records']+=1
 snapshot=c['challenge_record']['scope'];assert digest(c['canonical_nonsecret_mutation_input'])==c['evaluate_input_intent_hash']==snapshot['payload_commitment'];assert digest(c['server_digest_input'])==snapshot['intent_digest']==c['proof_record']['intent_digest'];assert snapshot['intent_digest']!=snapshot['payload_commitment'];assert digest(c['different_actual_payload_denied']['candidate'])!=snapshot['payload_commitment'];assert c['proof_record']['epoch']!=c['authority_epoch_change']['changed_authority']['identity_epoch']
secret=proof['custody_commitment'];assert'token'not in secret['nonsecret_metadata']and secret['raw_token_in_proof_hash']is False and secret['private_mac_A']!=secret['private_mac_B']
imp=json.loads((S/'custody-preparation-continuation.schema.json').read_text())
for name,definition in imp['$defs'].items():assert hashlib.sha256(json.dumps(definition,sort_keys=True,separators=(',',':')).encode()).hexdigest()==imp['x_source']['definition_sha256'][name];counts['exact_imported_defs']+=1
for case in json.loads((E/'POSTB_S4_CONTINUATION_VECTORS.json').read_text())['cases']:
 path,definition=case['schema'].split('#/$defs/');validate(pathlib.Path(path),case['value'],case['expected_schema_valid'],definition);counts['s4_port_shapes']+=1
report={'scope':'Post-B complete contract records/refs, exact current source dispositions, cross-scope RESTORE quorum, immutable proof commitments and exact imported S4 continuation shapes','base_counts':base['counts'],'postb_counts':counts,'public_operations':len(base['catalog']['operations']),'entities':len(source['protocols']),'dictionary_fields':base['iv']['typed_write_field_count'],'errors':[],'runtime':'NOT_RUN','sql':'NOT_RUN','external_provider_or_custodian':'NOT_RUN'}
print(json.dumps(report,indent=2))
