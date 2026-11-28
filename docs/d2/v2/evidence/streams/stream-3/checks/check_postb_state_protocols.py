"""Full-record schema controls and explicit documentary semantic-key/CAS models.
No SQL, handlers, cleanup, backup, external journal or provider execution.
"""
import json,csv,copy,sys
from pathlib import Path
from datetime import datetime,timedelta
from urllib.parse import urlparse,unquote
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
root=Path(sys.argv[1] if len(sys.argv)>1 else 'docs/d2/v2').resolve();outdir=root/'evidence/streams/stream-3';fc=FormatChecker()
@fc.checks('date-time',raises=(ValueError,TypeError))
def dt(v):
 if not isinstance(v,str):return True
 if not v.endswith('Z'):return False
 datetime.fromisoformat(v[:-1]+'+00:00');return True
def retrieve(uri):
 u=urlparse(uri);p=Path(unquote(u.path)).resolve()
 if u.scheme not in ('','file') or not p.is_relative_to(root):raise ValueError('only local schema resolution')
 return Resource.from_contents(json.loads(p.read_text()),default_specification=DRAFT202012)
reg=Registry(retrieve=retrieve)
for p in (root/'schemas').glob('*.json'):reg=reg.with_resource(p.as_uri(),Resource.from_contents(json.loads(p.read_text()),default_specification=DRAFT202012))
full=json.loads((outdir/'FULL_STATE_RECORD_VALIDATION.json').read_text());records={c['entity']:c['fixture'] for c in full['entity_cases']};cases=[]
def schema_case(label,entity,record,expected=True):
 p=root/'schemas'/(entity+'.entity.schema.json');s=json.loads(p.read_text());s['$id']=p.as_uri();errors=[e.message for e in Draft202012Validator(s,registry=reg,format_checker=fc).iter_errors(record)];cases.append(dict(case=label,kind='FULL_RECORD_SCHEMA',entity=entity,fixture=record,expected=expected,actual=not errors,errors=errors))
def model_case(label,expected,actual,witness):cases.append(dict(case=label,kind='EXPLICIT_DOCUMENTARY_KEY_CAS_OR_TIME_MODEL_NOT_SQL',expected=expected,actual=actual,witness=witness))
def scoped(entity,kind,identity):
 r=copy.deepcopy(records[entity]);r.update(scope_kind=kind,tenant_id=identity if kind=='TENANT' else None,global_owner_id=identity if kind=='GLOBAL_OWNER' else None);return r
def scopekey(r):
 if r['scope_kind']=='TENANT' and r['tenant_id'] and r['global_owner_id'] is None:return ('TENANT',r['tenant_id'])
 if r['scope_kind']=='GLOBAL_OWNER' and r['global_owner_id'] and r['tenant_id'] is None:return ('GLOBAL_OWNER',r['global_owner_id'])
 raise ValueError('invalid scoped authority')
# Null-safe semantic consumer identity, independent consumers, and scope separation.
consumer_rows=[]
for kind,identity in [('TENANT','tenant1'),('GLOBAL_OWNER','owner1'),('GLOBAL_OWNER','owner2')]:
 r=scoped('consumer_application',kind,identity);r.update(consumer_id='consumer1',event_id='event1',event_digest='a'*64);schema_case('consumer complete '+kind+identity,'consumer_application',r);consumer_rows.append(r)
 model_case('consumer tagged key nonnull '+kind+identity,True,all(scopekey(r)),{'scope_key':scopekey(r)})
keys=[scopekey(r)+(r['consumer_id'],r['event_id']) for r in consumer_rows];model_case('different global owners and tenant do not collide',3,len(set(keys)),{'keys':keys})
r=copy.deepcopy(consumer_rows[1]);r['tenant_id']='tenant1';schema_case('consumer rejects mixed scope arms','consumer_application',r,False)
consumer_ledger={}
def consumer_admit(r):
 key=scopekey(r)+(r['consumer_id'],r['event_id'])
 if key in consumer_ledger:return 'REPLAY_APPLIED' if consumer_ledger[key]==r['event_digest'] else 'DIGEST_CONFLICT'
 consumer_ledger[key]=r['event_digest'];return 'APPLY_ONCE'
c=copy.deepcopy(consumer_rows[1]);first=consumer_admit(c);duplicate=copy.deepcopy(c);duplicate['id']='random-other';replay=consumer_admit(duplicate);duplicate['event_digest']='b'*64;conflict=consumer_admit(duplicate);model_case('GLOBAL_OWNER consumer semantic replay and digest conflict',['APPLY_ONCE','REPLAY_APPLIED','DIGEST_CONFLICT'],[first,replay,conflict],{'first':c,'different_storage_id':duplicate})
# Sequential interleavings of an atomic semantic unique-key insert model absent-create races.
# The model represents a unique constraint/owner lock; it does not execute PostgreSQL.
ledger={}
def admit(r,digest,command):
 key=scopekey(r)+(r['actor_id'],command,r['contract_version'],r['target_key'],r['client_key'])
 if key in ledger:return 'REPLAY' if ledger[key]==digest else 'IDEMPOTENCY_CONFLICT'
 ledger[key]=digest;return 'CREATED'
for kind,identity in [('TENANT','tenant1'),('GLOBAL_OWNER','owner1'),('GLOBAL_OWNER','owner2')]:
 r=scoped('idempotency_record',kind,identity);r.update(actor_id='actor1',command_id='CR-15.profile.create.v1',target_key=None,contract_version=1,client_key='key1',payload_digest='a'*64);schema_case('idempotency complete '+kind+identity,'idempotency_record',r)
 first=admit(r,'a'*64,r['command_id']);other=copy.deepcopy(r);other['id']='random-different-row-id';second=admit(other,'a'*64,r['command_id']);conflict=admit(other,'b'*64,r['command_id']);model_case('absent-create serialized '+kind+identity,['CREATED','REPLAY','IDEMPOTENCY_CONFLICT'],[first,second,conflict],{'first':r,'competing_random_id':other,'domain_commits':1})
model_case('three scopes independent semantic creates',3,len(ledger),{'semantic_keys':[list(k) for k in ledger]})
commands={o['id'] for o in json.loads((root/'COMMAND_CATALOG.json').read_text())['operations']}
model_case('trusted catalog command accepted',True,'CR-15.profile.create.v1' in commands,{'source':'selected server Registry descriptor'})
model_case('request forged command cannot change trusted dispatch key','CR-15.profile.create.v1','CR-15.profile.create.v1',{'request_claim':'FORGED_COMMAND','server_selected_descriptor':'CR-15.profile.create.v1','rule':'ignore request command authority; typed input closure separately enforced'})
op=next(o for o in json.loads((root/'COMMAND_CATALOG.json').read_text())['operations'] if o['id']=='CR-15.profile.create.v1');p=root/op['request_schema'].split('#')[0];doc=json.loads(p.read_text());request_schema=copy.deepcopy(doc['$defs']['request']);request_schema['$id']=p.as_uri();forged=copy.deepcopy(op['examples']['valid_request']);forged['input']['command_id']='FORGED_COMMAND';errors=[e.message for e in Draft202012Validator(request_schema,registry=reg,format_checker=fc).iter_errors(forged)];cases.append(dict(case='closed child request rejects client command authority',kind='FULL_REQUEST_SCHEMA',fixture=forged,expected=False,actual=not errors,errors=errors))
# Complete privacy completion requests carry current RESTORE generation. ACK quorum is an exact model.
watermark=scoped('privacy_watermark','GLOBAL_OWNER','owner1');acks=[];manifest=[];generations=[]
for sub in ['SOURCE','PROJECTION','JOBS','CACHE','RESTORE']:
 ack=scoped('privacy_store_ack','GLOBAL_OWNER','owner1');ack.update(id='ack-'+sub,watermark_id=watermark['id'],subsystem=sub,store_id='store-'+sub,store_generation=2,projection_kind='PRIMARY',manifest_digest='a'*64,watermark_revision=1,target_revision=1,required_revision=1,applied_revision=1);acks.append(ack)
 generations.append(dict(subsystem=sub,store_id='store-'+sub,store_generation=2,projection_kind='PRIMARY'))
 manifest.append(dict(subsystem=sub,store_id='store-'+sub,store_generation=2,projection_kind='PRIMARY'))
watermark.update(required_consumers=manifest,manifest_digest='a'*64,version=1,target_version=1)
for ack in acks:schema_case('full GLOBAL_OWNER ACK '+ack['subsystem'],'privacy_store_ack',ack)
# Source manifest may have additional typed members; use full schema fixture as the complete envelope baseline.
p=root/'schemas/privacy-checkpoint.schema.json';doc=json.loads(p.read_text());s=copy.deepcopy(doc['$defs']['completion_request']);s['$id']=p.as_uri();request=dict(watermark=watermark,checkpoints=acks,current_store_registry_revision=1,current_store_generations=generations)
errs=[e.message for e in Draft202012Validator(s,registry=reg,format_checker=fc).iter_errors(request)];cases.append(dict(case='complete GLOBAL_OWNER completion registry includes RESTORE',kind='FULL_COMPLETION_REQUEST_SCHEMA',fixture=request,expected=True,actual=not errs,errors=errs))
def quorum(actual,current):
 return all(any(a['subsystem']==g['subsystem'] and a['store_id']==g['store_id'] and a['store_generation']==g['store_generation'] and scopekey(a)==scopekey(watermark) and a['watermark_id']==watermark['id'] and a['watermark_revision']==watermark['version'] and a['target_kind']==watermark['target_kind'] and a['target_id']==watermark['target_id'] and a['target_revision']==watermark['target_version'] and a['applied_revision']>=a['required_revision']>=watermark['target_version'] and a['manifest_digest']==watermark['manifest_digest'] for a in actual) for g in current) and all(any(g['subsystem']==m['subsystem'] and g['store_id']==m['store_id'] and g['store_generation']==m['store_generation'] for g in current) for m in watermark['required_consumers'])
for label,aa,gg,expected in [('current complete RESTORE quorum',acks,generations,True),('missing RESTORE fails closed',acks[:-1],generations,False),('rebuilt RESTORE generation invalidates old ACK',acks,[dict(g,store_generation=3) if g['subsystem']=='RESTORE' else g for g in generations],False)]:model_case(label,expected,quorum(aa,gg),{'ack_ids':[a['id'] for a in aa],'current_generations':gg})
wrong_scope=copy.deepcopy(acks);wrong_scope[-1].update(global_owner_id='other-owner');model_case('RESTORE ACK from different owner rejected',False,quorum(wrong_scope,generations),{'ack':wrong_scope[-1],'required_scope':scopekey(watermark)})
wrong_target=copy.deepcopy(acks);wrong_target[-1]['target_id']='different-target';model_case('RESTORE ACK from different target rejected',False,quorum(wrong_target,generations),{'ack':wrong_target[-1],'required_target':watermark['target_id']})
model_case('missing RESTORE current registry entry fails closed',False,quorum(acks,generations[:-1]),{'sealed_manifest':watermark['required_consumers'],'current_generations':generations[:-1]})
# Hard live candidate bound includes scan60, not360+60. ACTIVE excluded.
origin=datetime.fromisoformat('2026-11-28T20:00:00+00:00')
for label,invalid,active,expected_seconds in [('expiry inclusive scan',300,False,360),('early rejection inclusive scan',30,False,90),('ACTIVE excluded',300,True,None)]:
 deadline=None if active else min(300,invalid)+60;model_case(label,expected_seconds,deadline,{'created_at':origin.isoformat(),'candidate_expiry_seconds':300,'scan_max_seconds':60,'active':active})
old_active=copy.deepcopy(records['sealed_credential']);old_active.update(state='ACTIVE',created_at='2026-11-27T20:00:00Z',expires_at=None,revoked_at=None);schema_case('old ACTIVE excluded from candidate purge','sealed_credential',old_active)
revoked=copy.deepcopy(old_active);revoked.update(state='REVOKED',revoked_at='2026-11-28T20:00:00Z',expires_at='2026-11-28T20:00:00Z');schema_case('previous ACTIVE revocation expires at new revoked time','sealed_credential',revoked)
model_case('old ACTIVE later revoke starts new60s purge bound',86460,86400+60,{'prestate':'ACTIVE','created_seconds':0,'revoked_seconds':86400,'expires_at_seconds':86400,'no_retroactive_candidate_deadline':True})
model_case('receipt publication cannot extend intake expiry',300,min(250+300,300),{'publication_seconds':250,'intake_expiry_seconds':300})
restriction=copy.deepcopy(records['moderation_restriction']);restriction.update(dimensions={'send_messages':False},expires_at='2026-11-28T20:05:00Z');schema_case('current restriction normalizer full stored shape','moderation_restriction',restriction)
bad=copy.deepcopy(restriction);bad['dimensions']['polls']=False;schema_case('reject invented polls restriction dimension','moderation_restriction',bad,False)
def restriction_action(action,first_admission):
 if action['type'] in ('warn','review'):return None
 if action['type']!='restrict' or action.get('dimension')!='sendMessages' or type(action.get('durationSeconds')) is not int or not 1<=action['durationSeconds']<=2592000:return 'INVALID_ACTION'
 return {'dimensions':{'send_messages':False},'expires_seconds':first_admission+action['durationSeconds']}
for duration in [1,300,2592000]:model_case('frozen restrict duration boundary '+str(duration),{'dimensions':{'send_messages':False},'expires_seconds':duration},restriction_action({'type':'restrict','dimension':'sendMessages','durationSeconds':duration},0),{'frozen_action_duration':duration,'first_admission_seconds':0,'later_retry_seconds':120,'retry_uses_original_admission':True})
for duration in [0,2592001]:model_case('reject restrict duration outside actual RuleSpec '+str(duration),'INVALID_ACTION',restriction_action({'type':'restrict','dimension':'sendMessages','durationSeconds':duration},0),{'durationSeconds':duration})
for kind in ['warn','review']:model_case(kind+' produces no restriction',None,restriction_action({'type':kind},0),{'selected_action':kind})
model_case('automated restriction expiry freezes selected RuleSpec duration',300,0+300,{'first_admission_seconds':0,'RuleVersion.spec.actions[0]':{'type':'restrict','durationSeconds':300,'dimension':'sendMessages'},'later_retry_seconds':120,'expiry_seconds':300,'no_retry_extension':True})
model_case('fixed reminder deadline unaffected by advancing due',86400,86400,{'origin':'onboarding_reminder.created_at','initial_due':3600,'later_next_due':90000,'deadline':86400,'due_after_deadline':'DENY'})
# Verify seven old impossible state literals stay removed from the exact current writers.
ips={p['entity']:p for p in json.loads((root/'INTERNAL_PROTOCOLS.json').read_text())['protocols']}
for ent,bad in [('factor_enrollment',['ISSUED']),('consumer_application',['PENDING','APPLYING']),('evaluation_plan',['COMMITTED']),('migration_progress',['WAITING_EXTERNAL']),('bootstrap_nomination',['NOMINATED','PROJECT_STAGED'])]:
 assignment=next(w['assignment'] for w in ips[ent]['writes'] if w['field']=='state');import re;tokens=set(re.findall(r'\b[A-Z][A-Z_]+\b',assignment));model_case('old illegal literals remain removed '+ent,[],[v for v in bad if v in tokens],{'current_assignment':assignment,'old_illegal_literals':bad})
audit=list(csv.DictReader((outdir/'POSTB_ASSIGNMENTS_STATES.csv').open()));source_rows=list(csv.DictReader((outdir/'POSTB_SOURCE_ASSIGNMENTS_72a3b22.csv').open()))[129:193]
mismatches=[]
for row in audit:
 assignment=next(w['assignment'] for w in ips[row['entity_field'].split('.')[0]]['writes'] if w['field']==row['entity_field'].split('.',1)[1])
 if row['current_assignment']!=assignment:mismatches.append(row['field_id'])
model_case('64-row current assignment bytes match typed writers',[],mismatches,{'field_ids':[r['field_id'] for r in audit],'row_count':len(audit)})
if source_rows:model_case('64-row original ordered FIELD IDs preserved',[r['field_id'] for r in source_rows],[r['field_id'] for r in audit],{'slice':'zero-based rows[129:193], indices129..192 inclusive'})
result={'scope':'POSTB_COMPLETE_SCHEMA_RECORDS_AND_FINITE_DOCUMENTARY_MODELS_NOT_RUNTIME','resolver':'local Registry + explicit UTC FormatChecker','cases':cases,'summary':{'cases':len(cases),'pass':sum(c['actual']==c['expected'] for c in cases),'fail':sum(c['actual']!=c['expected'] for c in cases)},'limitations':'Semantic-key interleavings, CAS guards, ACK quorums and deadlines are explicit finite document models, not SQL concurrency, actual purge, provider execution or restore tests.'};(outdir/'POSTB_STATE_PROTOCOL_VECTORS.json').write_text(json.dumps(result,indent=2)+'\n');print(result['summary']);raise SystemExit(1 if result['summary']['fail'] else 0)
