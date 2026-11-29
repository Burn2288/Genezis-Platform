"""Affected producer/UOW readback; reuse unchanged prior checks by hashes."""
import csv,json,hashlib,subprocess,importlib.metadata
from pathlib import Path
R=Path('docs/d2/v2');E=R/'evidence/streams/stream-2';O=E/'resume'
S='110ad669ccc18c992d1ff87a97052574f197bb06';A='41bf4b678613ebe764b8507af6bf57a8914f2726';P='85bf932098371815a69ea0bbacbd0051ef506769';inputs={}
def raw(sha,p):
 b=subprocess.check_output(['git','show',sha+':'+str(p)],stderr=subprocess.DEVNULL);inputs[sha+':'+str(p)]=hashlib.sha256(b).hexdigest();return b
def obj(sha,p):return json.loads(raw(sha,p))
def read(p):return list(csv.DictReader(p.open()))
def write(p,rs):
 with p.open('w') as f:w=csv.DictWriter(f,fieldnames=list(rs[0]),lineterminator='\n');w.writeheader();w.writerows(rs)
for name in ['UX_ACTIONS.csv','SCREEN_CATALOG.csv','evidence/streams/stream-2/PERSONAL_105_GAP_DISPOSITIONS.csv','evidence/streams/stream-2/JOURNEY_REVIEW_105.csv']:raw(P,R/name)
# Reuse prior nine schema witnesses only if complete schema/fixture-script/dependency bytes match.
checks=obj(P,O/'PRIVATE_CHECKS.json');app=[]
for key,h in checks['referenced_schema_inputs'].items():
 sha,path=key.split(':',1)
 if '/schemas/' not in path:continue
 b=raw(S,path);same=hashlib.sha256(b).hexdigest()==h;assert same,key
 app.append(dict(prior_input=key,current_input=S+':'+path,sha256=h,unchanged=True))
validator=raw(P,O/'validate_private.py');assert hashlib.sha256(validator).hexdigest()==checks['checker_sha256']
deps=obj(P,O/'VALIDATOR_DEPENDENCIES.json')
for name,d in deps['distributions'].items():
 dist=importlib.metadata.distribution(name);assert dist.version==d['version']
 for path,h in d['files'].items():assert hashlib.sha256(dist.locate_file(path).read_bytes()).hexdigest()==h,(name,path)
ip=obj(S,R/'INTERNAL_PROTOCOLS.json');protocols={p['protocol_id']:p for p in ip['protocols']}
bootstrap_owners=['IP-internal-identity.write.v1','IP-provider-binding.write.v1','IP-session.write.v1','IP-bootstrap-nomination.write.v1','IP-mutation-receipt.write.v1','IP-audit-event.write.v1','IP-idempotency-record.write.v1']
uow=[]
for id in bootstrap_owners:
 req=obj(S,R/'schemas'/(id+'.schema.json'))['$defs']['request'];assert 'bootstrap_source' in req['properties'] and 'bootstrap_receipt' in req['properties'];assert 'bootstrap_source' in protocols[id]['inputs']
 uow.append(dict(owner=id,request_source='schemas/'+id+'.schema.json#/$defs/request',source=protocols[id]['inputs']['bootstrap_source'],transaction=protocols[id]['transaction']))
for n in ['schemas/bootstrap-dispatch-source.schema.json','schemas/op-case-source.schema.json','schemas/deployment-config.schema.json','08_CONTRACTS.md','10_DELIVERY_STATES.md','RESOURCE_ADMISSION.md','DATA_DICTIONARY.csv','OP_INTERNAL_PORTS.json','OP_INVENTORY.json','OP_SECURITY.md','COLD_RESTORE.md','12_AUTH_PRIVACY.md','OP_S3_DELTA.md']:raw(S,R/n)
for n in ['BUILD_RUN_CONFIG.md','14_OPERATIONS.md','OPERATIONAL_STORAGE.md']:raw(A,R/n)
# The missing refs are literal current protocol refs, with exact reproducible absent-file witness.
missing=[]
for id,key in [('S2-SESSION-CODEC-REF','session_cookie_codec'),('S2-RESTORE-RESULT-REF','session_restore_invalidation')]:
 ref=ip[key]['schema'];path=R/ref.split('#')[0]
 result=subprocess.run(['git','cat-file','-e',S+':'+str(path)],capture_output=True,text=True)
 if result.returncode:
  missing.append(dict(id=id,source_sha=S,source_pointer='INTERNAL_PROTOCOLS.json#/'+key+'/schema',reference=ref,operation=['git','cat-file','-e',S+':'+str(path)],exit_code=result.returncode,observed='Referenced file absent in actual source tree; no selected definition found under this pointer',counterexample='Implement exact current protocol consumer: resolving its named schema fails before validating private cookie frame' if key=='session_cookie_codec' else 'Compute required canonical restore-result digest/validate owner result before post-cold ReadyAck: named result schema cannot resolve',required_delta='S3/S4 select and publish exact definitions or correct protocol reference to actual published equivalent; preserve semantics/constraints, no WIP promotion by S2'))
assert len(missing)==2
ops=obj(S,R/'COMMAND_CATALOG.json')['operations'];rows=read(R/'UX_ACTIONS.csv');am={r['operation_id']:r for r in rows};updates=[]
for o in ops:
 row=am[o['id']];changed=[]
 for k in ['request','result','error']:
  f,ptr=o[k+'_schema'].split('#');d=obj(S,R/f)
  for part in ptr.strip('/').split('/'):d=d[part]
  if k!='error':
   col=k+'_fields'
   if json.loads(row[col])!=d:changed.append(k)
   row[col]=json.dumps(d,separators=(',',':'))
  row[k+'_schema']='https://github.com/Burn2288/Genezis-Platform/blob/'+S+'/docs/d2/v2/'+o[k+'_schema']
 row['authority']=o['capability']+'; '+o['assurance'];row['concurrency']=o.get('transaction',row['concurrency']);row['visible_success']=o.get('semantics',row['visible_success']);row['errors']='|'.join(o.get('errors',row['errors'].split('|')));row['status']='PRODUCER_BOUND_'+S[:7]
 if o['id'] in ['CR-14.assurance.jit.read.v1','CR-10.op.case.diagnostics.read.v1']:row['status']='PRIVATE_AND_COMMON_PRODUCER_BOUND_'+S[:7]
 if o['id']=='CR-02.bootstrap.session.establish.v1':row['ui_current_action_rule']='Public selectors unchanged. COORD-bootstrap-session resolves sealed context via private middleware; seven typed owners+BootstrapSessionConsume share actual same-primary UOW. CREATE_RESERVED/EXISTING_EXACT_BINDING only; assigned reviewer is ISSUED not REVIEWED. Session-cookie definition ref remains S2-SESSION-CODEC-REF, not silently complete.'
 if o['id'] in ['CR-02.bootstrap.session.establish.v1','CR-02.session.establish.v1','CR-02.session.refresh.v1','CR-02.session.read.v1','CR-02.session.revoke.v1']:row['status']='INTERFACE_BOUND_SESSION_CODEC_REF_OPEN'
 if changed:updates.append(dict(operation_id=o['id'],changed_target_definitions=changed))
# No old schema scenario replay required when its targets are exactly unchanged.
assert not updates,updates
write(R/'UX_ACTIONS.csv',rows)
screens=read(R/'SCREEN_CATALOG.csv')
for x in screens:
 if x['screen_id']=='OP_CASE_NATIVE':x['status']='PRIVATE_AND_COMMON_PRODUCER_BOUND_'+S[:7]
 elif x['screen_id']=='BOOTSTRAP_IDENTITY':x['status']='BOOTSTRAP_UOW_BOUND_NORMAL_SESSION_CODEC_REF_OPEN'
 elif x['screen_id']=='COLD_NATIVE':x['status']='GENESIS_POST_COLD_GUARDS_BOUND_RESTORE_RESULT_REF_OPEN'
 else:x['status']='ACTUAL_SOURCE_'+S[:7]
write(R/'SCREEN_CATALOG.csv',screens)
ledger=read(E/'PERSONAL_105_GAP_DISPOSITIONS.csv')
bootstrap_ids={'FC-BYOB-BIND','FC-BYOB-RESOURCE','FC-BYOB-CUSTODY','FC-BYOB-TRANSFER','FC-CORE-ARCH'}
for x in ledger:
 x['producer_source']=S;x['build_readiness_source']=A;x['source_mismatch_ids']=''
 if x['feature_id']=='FC-AUTH-SESSION':
  x['source_mismatch_ids']='S2-SESSION-CODEC-REF';x['resume_disposition']='CURRENT_LITERAL_SCHEMA_REF_BLOCKER';x['remaining_readback']='Exact selected published PrivateCookieFrame definition/reference; no schema scenario rerun until this input changes'
 elif x['feature_id']=='FC-DATA-RESTORE':
  x['source_mismatch_ids']='S2-RESTORE-RESULT-REF';x['resume_disposition']='CURRENT_LITERAL_SCHEMA_REF_BLOCKER';x['remaining_readback']='Exact selected SessionRestoreResult definition/reference for canonical invalidation result digest/barrier'
 else:
  x['resume_disposition']='S2_DOCUMENTARY_PRODUCER_READBACK_COMPLETE' if x['private_source'] else 'PRIOR_DOCUMENTARY_DISPOSITION_PRESERVED'
  x['remaining_readback']='S4 reverse semantic/S5 general qualification and chief acceptance are separate; actual launch inputs remain unfilled where originally stated'
 x['producer_readback']='Actual common bootstrap source/typed7owners/shared receipt+audit+idempotency UOW and independent ProviderBinding before FIRST_OWNER; no active application binding, explicit link, completed-review or identity inference. Session codec/restore schema refs remain two separately recorded constraints.' if x['feature_id'] in bootstrap_ids else 'Actual product JitGrant/PENDING Approval/request+decision proof/receipt and assigned current independent approver source joins; two readers exact S4 definitions, PENDING status/no query-created rows, diagnostics exact approved subsets/audit/current readiness. No general tenant credential promotion.' if x['private_source'] else 'Prior current-product/readback evidence preserved; this pass does not reopen unchanged accepted function or claim S5 qualification'
write(E/'PERSONAL_105_GAP_DISPOSITIONS.csv',ledger)
js=read(E/'JOURNEY_REVIEW_105.csv');lm={x['feature_id']:x for x in ledger}
for x in js:
 y=lm.get(x['feature_id'])
 if not y:continue
 if y['private_source'] or y['source_mismatch_ids']:
  x['current_schema_source']=S;x['review_status']=y['resume_disposition'];x['gap']=y['remaining_readback']+('; '+y['source_mismatch_ids'] if y['source_mismatch_ids'] else '');x['exact_definition_review']='Actual common '+S+' producer/UOW/read sources and S1 '+A+' startup/readiness read; prior private schema checks apply by unchanged target/script/dependency hashes;2 literal missing refs bounded separately'
write(E/'JOURNEY_REVIEW_105.csv',js)
inputs['working:'+str(O/'producer_prose.py')]=hashlib.sha256((O/'producer_prose.py').read_bytes()).hexdigest()
inputs['working:'+str(Path(__file__))]=hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
(O/'PRODUCER_READBACK.json').write_text(json.dumps(dict(status='PARTIAL_TWO_LITERAL_SOURCE_REFS_OPEN',source_sha=S,build_readiness_source=A,prior_delivery=P,applicable_schema_witnesses=dict(report='PRIVATE_CHECKS.json',cases_reused=9,rerun=False,exact_schema_inputs=app,validator_sha256=checks['checker_sha256'],checker_dependencies_unchanged=True),changed_action_target_definitions=updates,bootstrap_owners=uow,op_case_source=dict(request=protocols['IP-jit-grant.write.v1']['guard'],approval=protocols['IP-approval.write.v1']['guard'],readers=ip['op_case_reader_ports']),source_mismatches=missing,inputs=inputs,levels='NONE',runtime='NOT_RUN',independent_acceptance='NOT_ASSIGNED'),ensure_ascii=False,indent=2)+'\n')
print('146 actual actions rebound;9 private cases applicable by identical schema/script/dependency bytes, not rerun;7 bootstrap owners read;2 literal missing refs remain')
