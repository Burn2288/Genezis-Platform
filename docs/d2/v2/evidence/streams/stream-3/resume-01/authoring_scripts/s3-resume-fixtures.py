import json,copy,hashlib
from pathlib import Path
r=Path('docs/d2/v2');e=r/'evidence/streams/stream-3';out=e/'resume-01';p=e/'R1_INTERNAL_VECTORS.json';data=json.loads(p.read_text());ips=json.loads((r/'INTERNAL_PROTOCOLS.json').read_text())['protocols'];samples={x['entity']:x['fixture']for x in json.loads((e/'FULL_STATE_RECORD_VALIDATION.json').read_text())['entity_cases']};changes=[]
def h(x):return hashlib.sha256(json.dumps(x,sort_keys=True,separators=(',',':')).encode()).hexdigest()
def source(v,entity):return {'source_value':v,'authority_record_id':'synthetic-'+entity+'-source1','authority_record_version':1,'observed_at':'2026-11-28T20:00:00Z'}
for v in data['vectors']:
 ip=next(z for z in ips if z['protocol_id']==v['protocol_id']);entity=ip['entity'];props=json.loads((r/'schemas'/f'{entity}.entity.schema.json').read_text())['properties'];old=copy.deepcopy(v);req=v['cases']['request']['positive'];res=v['cases']['result']['positive']
 for field in props:
  if field not in res['write_set']:
   val=samples[entity][field];res['write_set'][field]=val;req['source_records'][field]=source(val,entity)
 if entity=='ticket_message':res['write_set']['visibility']='PUBLIC';req['source_records']['visibility']['source_value']='PUBLIC'
 if entity=='admission_space_grant':res['write_set']['state']='RECORDED';req['source_records']['state']['source_value']='RECORDED'
 # Source assignment hash tracks the actual definition, independently from the synthetic instance hash.
 v['literal_assignments_sha256']=h(ip['writes'])
 if old!=v:changes.append({'protocol_id':v['protocol_id'],'old_source_sha':'7000614147ee37b1b3ea297880a5f8a4b232acf3','old_value':old,'new_value_sha256':h(v),'normative_source':'Current exact INTERNAL_PROTOCOLS writes + closed entity required properties; WIP endpoint e0777cf and D2-RESUME-01 explicit completeness. Original negative cases retained unchanged.'})
for ip in ips:
 if any(x['protocol_id']==ip['protocol_id']for x in data['vectors']):continue
 entity=ip['entity'];rec=copy.deepcopy(samples[entity]);template=copy.deepcopy(data['vectors'][0]);template.update(protocol_id=ip['protocol_id'],entity=entity,schema=ip['request_schema'].split('#')[0],literal_assignments_sha256=h(ip['writes']),source_derivation_status='Explicit synthetic current full-record witness, not an executed writer or proof of authoritative source availability. Named writer/source guards are checked separately.')
 req=template['cases']['request']['positive'];req.update(procedure_id=ip['protocol_id'],caller_id=ip['coordinator']['coordinator_id'],target_id=rec['id'],expected_version=1,old_target=None,source_records={k:source(v,entity)for k,v in rec.items()});req['trusted_context'].update(module_id=ip['owner_module'],scope={'kind':'TENANT','tenant_id':rec.get('tenant_id','tenant1')});res=template['cases']['result']['positive'];res.update(procedure_id=ip['protocol_id'],target_id=rec['id'],committed_version=1,write_set=rec)
 for phase in ['request','result']:
  neg=copy.deepcopy(template['cases'][phase]['positive']);neg['undeclared_field']='rejected';template['cases'][phase]['negative']=neg
 data['vectors'].append(template)
data['protocol_count']=len(data['vectors']);data['typed_write_field_count']=sum(len(x['writes'])for x in ips);data['counts']={k:len(data['vectors'])for k in data['counts']};p.write_text(json.dumps(data,ensure_ascii=False,indent=2)+'\n')
p=e/'R1_FOCUSED_VECTORS.json';data=json.loads(p.read_text());v=next(z for z in data['vectors']if z['case_id']=='STORAGE-admission_space_grant');changes.append({'case_id':v['case_id'],'old_source_sha':'7000614147ee37b1b3ea297880a5f8a4b232acf3','old_value':copy.deepcopy(v),'normative_source':'Receipt records outcome GRANTED or DENIED, state is RECORDED; no schema weakening.'});v['value']['state']='RECORDED';p.write_text(json.dumps(data,ensure_ascii=False,indent=2)+'\n')
(out/'CURRENT_FIXTURE_SOURCE_DISPOSITIONS.json').write_text(json.dumps({'historical_payloads_preserved':True,'expected_validity_not_flipped':True,'changes':changes,'new_internal_fixture_entities':['session_refresh_use','export_download_receipt','analytics_projection_head'],'runtime':'NOT_RUN'},ensure_ascii=False,indent=2)+'\n')
print('existing vector updates',len(changes),'current internal protocol fixtures',len(ips))
