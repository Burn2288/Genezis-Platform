from pathlib import Path
import json,csv,subprocess
R=Path('docs/d2/v2')
def load(n):return json.loads((R/n).read_text())
def save(n,x):(R/n).write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n')
s=load('schemas/audit_event.entity.schema.json');old=s['properties']['safe_metadata'];s['properties']['safe_metadata']={'oneOf':[old,{'type':'object','properties':{'op_case_read':{'$ref':'op-case-reader.schema.json#/$defs/OpCaseReadAudit'}},'required':['op_case_read'],'additionalProperties':False}],'$comment':'Existing ordinary metadata unchanged. OP_CASE read audit stores exact S4 closed projection in existing JSONB field, no dropped actual source IDs or arbitrary details.'};save('schemas/audit_event.entity.schema.json',s)
x=load('INTERNAL_PROTOCOLS.json');ips={p['entity']:p for p in x['protocols']};boot='CR-02.bootstrap.session.establish.v1'
fields={
 'mutation_receipt':{'actor_id':'Ordinary verified Session actor. Bootstrap: actual reserved/existing InternalIdentity.id from current sealed verified source; no tenant/session is assumed before UOW.','intent_id':'Ordinary accepted immutable admitted intent. Bootstrap namespace: actual final VerifiedTelegramBootstrapReceipt.receipt_id, unique context/final receipt consume; no invented Intent row.','aggregate_id':'Actual changed local aggregate ID. Bootstrap: actual new restricted Session.id recorded in same BootstrapSessionConsume.','aggregate_version':'Actual committed aggregate version. Bootstrap new restricted Session.version=1.','scope_kind':'Verified actual authority scope. Bootstrap GLOBAL_OWNER, derived solely from actual verified identity source; no owner grant yet.','global_owner_id':'GLOBAL_OWNER actual admitted InternalIdentity.id; TENANT NULL. Bootstrap verified reserved/existing identity, not client UID.','tenant_id':'Actual TENANT scope tenant; GLOBAL_OWNER/bootstrap NULL, never fabricated Tenant.'},
 'audit_event':{'actor_id':'Actual authenticated actor or NULL for fixed denied/system audit. Bootstrap actual admitted InternalIdentity.id; OP_CASE actual separate OpPrincipal.id or NULL before authentication, no tenant identity alias.','aggregate_id':'Actual changed aggregate ID. Bootstrap actual committed restricted Session.id; OP_CASE resolved authorized OperatorCase.id or NULL before resolving authority, never unresolved client selector.','aggregate_version':'Actual changed aggregate.version. Bootstrap committed Session.version1; OP_CASE actual authorized OperatorCase.version or NULL for preauthorization denial.','tenant_id':'Actual authorized tenant for TENANT/OP_CASE assigned scope; GLOBAL_OWNER/bootstrap NULL; unresolved denied scope NULL.','safe_metadata':'Ordinary existing closed redacted metadata branch unchanged. OP_CASE read stores {op_case_read: exact OpCaseReadAudit} under closed source schema; actual IDs only, unresolved denied case/version NULL. No raw body/selectors/token/user content. Bootstrap safe request/result code only, no JWT/context secrets.'},
 'idempotency_record':{'actor_id':'Actual verified command actor; bootstrap reserved/existing InternalIdentity.id from sealed source, never caller UID.','tenant_id':'Actual tenant for TENANT; GLOBAL_OWNER/bootstrap NULL.','target_key':'Ordinary exact resolved typed target. Bootstrap exact final receipt_id in command-scoped key; bind private context/admission/candidate/nomination uniqueness before replay, changed source cannot replay another context.','result':'Exact validated actual child result in same UOW. Bootstrap committed Session/subject/nomination refs only, telegram_identity_verified=true; no session secret re-emission, raw JWT/cookie or private source dump; recheck current same context/visibility on replay.'}}
for e,values in fields.items():
 for w in ips[e]['writes']:
  if w['field']in values:w['assignment']=values[w['field']]
# Explicitly preserve the non-bootstrap InternalIdentity source arm.
base=json.loads(subprocess.check_output(['git','show','443334a:docs/d2/v2/INTERNAL_PROTOCOLS.json']))
old=next(p for p in base['protocols']if p['entity']=='internal_identity')
for w in ips['internal_identity']['writes']:
 if w['field']in ['id','identity_epoch']:w['assignment']='NON_BOOTSTRAP existing Identity owner source: '+next(v['assignment']for v in old['writes']if v['field']==w['field'])+' BOOTSTRAP: '+w['assignment']
for p in x['protocols']:
 fn=p['request_schema'].split('#')[0];s=load(fn)
 for w in p['writes']:
  prop=s['$defs']['request']['properties']['source_records']['properties'].get(w['field'])
  if prop:prop['description']='Trusted owner computes: '+w['assignment']
 # Existing duplicate write_set schemas must mirror the new closed audit branch too.
 if p['entity']=='audit_event':s['$defs']['result']['properties']['write_set']={'$ref':'audit_event.entity.schema.json'}
 save(fn,s)
save('INTERNAL_PROTOCOLS.json',x)
p=R/'DATA_DICTIONARY.csv';rows=list(csv.DictReader(p.open()))
for row in rows:row['purpose']=next(w['assignment']for w in ips[row['entity']]['writes']if w['field']==row['field'])
with p.open('w',newline='')as f:w=csv.DictWriter(f,list(rows[0]),lineterminator='\n');w.writeheader();w.writerows(rows)
p=R/'09_DATA.md';p.write_text(p.read_text()+'''\n\n### Exact673a987 source audit/storage joins\n\nOP_CASE readers store the complete closed OpCaseReadAudit under audit_event.safe_metadata.op_case_read (same existing JSONB column). The ordinary closed safe_metadata branch is unchanged; no arbitrary user details are accepted. Outer actor is actual separate OpPrincipal (NULL before authentication), outer tenant/case/version are actual resolved authorized source or NULL before authorization. Required MOD07 audit commit precedes response; audit failure returns no body. This is no new table or product domain Event/Operation. Bootstrap GLOBAL_OWNER MutationReceipt/audit/idempotency uses tenant_id=NULL and actual reserved/existing identity, Session/version1 and final-receipt namespace; no fake Tenant/Intent/previous Session. Existing normal/BYOB Identity source remains separate.\n''')
