"""Independent complete fixed-table snapshots and immutable atomic-set joins."""
import json,re
TABLES=('record','idempotency_record','mutation_receipt','audit_event','event','authority')
KEYS={'record':('scope_kind','scope_id','record_id'),**{t:('id',)for t in TABLES if t!='record'}}
def snapshot_sql():
 # One SQL statement obtains one PG snapshot; every complete ordered row is retained.
 pairs=[]
 for name in TABLES:
  order=','.join('t.'+k for k in KEYS[name]);pairs += ["'"+name+"'","(SELECT COALESCE(jsonb_agg(to_jsonb(t) ORDER BY "+order+"),'[]'::jsonb) FROM public.dev08_fixture_"+name+" t)"]
 return "SELECT jsonb_build_object('database',current_database(),'database_oid',(SELECT oid::bigint FROM pg_database WHERE datname=current_database()),'server_version',current_setting('server_version_num'),'tables',jsonb_build_object("+','.join(pairs)+"))::text;"
def decode(raw):
 lines=raw.decode().splitlines();assert len(lines)==1;v=json.loads(lines[0]);assert set(v)=={'database','database_oid','server_version','tables'}and v['server_version']=='160008'and type(v['database_oid'])is int and v['database_oid']>0
 assert set(v['tables'])==set(TABLES)
 for name,rows in v['tables'].items():
  assert type(rows)is list;keys=[tuple(row[k]for k in KEYS[name])for row in rows];assert keys==sorted(keys)and len(keys)==len(set(keys))
  for row in rows:
   assert row['scope_kind']in('TENANT','GLOBAL_OWNER')and row['scope_id']and type(row['version'])is int and row['version']>0
   if name!='record':assert (row['tenant_id']is not None)==(row['scope_kind']=='TENANT')and (row['global_owner_id']is not None)==(row['scope_kind']=='GLOBAL_OWNER')and (row['tenant_id']or row['global_owner_id'])==row['scope_id']
 return v
def unchanged(before,after):assert before==after,'REFUSED_OR_READONLY_OPERATION_CHANGED_DATABASE'
def same_database(before,after):assert (before['database'],before['database_oid'],before['server_version'])==(after['database'],after['database_oid'],after['server_version'])
def linked(snapshot):
 t=snapshot['tables'];records={(x['scope_kind'],x['scope_id'],x['record_id']):x for x in t['record']};receipts={x['id']:x for x in t['mutation_receipt']};audits={x['id']:x for x in t['audit_event']};events={x['id']:x for x in t['event']};used_r=set();used_a=set();used_e=set();semantic=set()
 for i in t['idempotency_record']:
  assert i['state']=='COMMITTED'and i['version']==1 and re.fullmatch('[0-9a-f]{64}',i['payload_digest'])
  key=tuple(i[k]for k in ('scope_kind','scope_id','actor_id','command_id','contract_version','target_key','client_key'));assert key not in semantic;semantic.add(key)
  assert i['target_key']is None or i['target_key']!='';out=i['result'];assert type(out)is dict and set(out)=={'record_id','version','mutation_receipt_id','audit_event_id','event_id'}
  assert i['mutation_receipt_id']==out['mutation_receipt_id'];r=receipts[out['mutation_receipt_id']];a=audits[out['audit_event_id']];e=events[out['event_id']]
  scope=(i['scope_kind'],i['scope_id']);record=records[(*scope,out['record_id'])];assert type(out['version'])is int and 0<out['version']<=record['version']
  for row in (r,a,e):assert (row['scope_kind'],row['scope_id'])==scope and row['actor_id']==i['actor_id']and row['semantic_claim_id']==i['id']and row['aggregate_id']==out['record_id']and row['aggregate_version']==out['version']
  assert r['command_id']==i['command_id']and r['intent_id']==i['id']and r['payload_digest']==i['payload_digest']
  for row in (a,e):assert row['mutation_receipt_id']==r['id']and row['event_type']=='dev08.fixture.mutated.v1'
  assert a['correlation_id']==i['id']and a['safe_metadata']=={'fixture':'dev08','result':'APPLIED'}
  assert r['id']not in used_r and a['id']not in used_a and e['id']not in used_e;used_r.add(r['id']);used_a.add(a['id']);used_e.add(e['id'])
 assert used_r==set(receipts)and used_a==set(audits)and used_e==set(events),'ORPHAN_OR_PARTIAL_ATOMIC_SET'
 # A record may legitimately be seeded for version-boundary tests; driver labels and binds seeds separately.
 return {'records':len(records),'committed_results':len(semantic),'receipts':len(used_r),'audits':len(used_a),'events':len(used_e)}
def one_commit(before,after):
 same_database(before,after);assert before['tables']['authority']==after['tables']['authority'];counts=linked(after)
 for name in TABLES:
  delta=len(after['tables'][name])-len(before['tables'][name]);assert delta==(0 if name=='authority'else 1)
 return counts

# Exact projection prevents truncated rows from passing merely on a sentinel.
COMMON={'id','version','created_at','updated_at','scope_kind','tenant_id','global_owner_id','scope_id'}
COLUMNS={
'record':{'scope_kind','scope_id','record_id','version','payload_sha256','created_at','updated_at'},
'idempotency_record':COMMON|{'actor_id','command_id','contract_version','target_key','client_key','payload_digest','result','expires_at','state','mutation_receipt_id'},
'mutation_receipt':COMMON|{'actor_id','command_id','intent_id','payload_digest','aggregate_id','aggregate_version','committed_at','semantic_claim_id'},
'audit_event':COMMON|{'actor_id','event_type','aggregate_id','aggregate_version','correlation_id','safe_metadata','mutation_receipt_id','semantic_claim_id'},
'event':COMMON|{'actor_id','event_type','aggregate_id','aggregate_version','mutation_receipt_id','semantic_claim_id'},
'authority':COMMON|{'actor_id','command_id','contract_version','allowed','revoked','deleted','restore_ready','epoch','expires_at'},
}
_original_decode=decode
def decode(raw):
 from datetime import datetime
 v=_original_decode(raw)
 for table,rows in v['tables'].items():
  for row in rows:
   assert set(row)==COLUMNS[table],'INCOMPLETE_OR_EXTRA_OBSERVED_COLUMNS'
   for field in ('created_at','updated_at','expires_at','committed_at'):
    if field in row:assert datetime.fromisoformat(row[field]).utcoffset().total_seconds()==0
 return v
