import json,copy,csv
from pathlib import Path
r=Path('docs/d2/v2');p=r/'COMMAND_CATALOG.json';x=json.loads(p.read_text());o=next(z for z in x['operations'] if z['id']=='CR-13.export.download.issue.v1')
req={'request_id':'export-issue-request1','scope':{'kind':'TENANT','tenant_id':'tenant1'},'input':{'export_id':'export1'},'idempotency_key':'export-issue-key1','expected_version':2}
res={'request_id':req['request_id'],'result':{'download_receipt_id':'download-receipt1','export_id':'export1','version':1,'state':'ISSUED','expires_at':'2026-11-29T12:05:00Z','redeem_path':'/v2/exports/download'},'correlation_id':'export-correlation1'}
err={'code':'VERSION_CONFLICT','correlation_id':'export-correlation1','retryable':False}
o['examples']={'valid_request':req,'valid_result':res,'valid_error':err,'schema_invalid':{'value':dict(req,artifact_path='/untrusted/path'),'reason':'Public issue input cannot select an artifact path; closed envelope rejects extra field'},'semantic_negative':{'request':dict(req,expected_version=1),'precondition':'Authoritative own READY ExportJob.version=2; request expected_version=1','expected_error':'VERSION_CONFLICT','expected_effect_count':0,'runtime_status':'NOT_RUN'}}
o['transaction']='Lock verified current authority and own ExportJob before receipt-set rows; require READY/unexpired and exact expected Job.version; serialize max5 live receipts for this job/session using the Job lock; create ISSUED receipt v1, scoped MutationReceipt, redacted audit and idempotency result in one primary PG transaction. ExportJob.version unchanged. No artifact/file/network I/O in transaction.'
o['registry_descriptor']['port_ids']=['COORD-export-download-receipt.v1','IP-export-download-receipt.write.v1']
p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n')
vpath=r/'evidence/streams/stream-3/R1_PUBLIC_VECTORS.json';v=json.loads(vpath.read_text());assert not any(z['operation_id']==o['id']for z in v['vectors'])
bad=copy.deepcopy(req);bad.pop('expected_version')
v['vectors'].append({'operation_id':o['id'],'runtime':'NOT_RUN','source':'D2-RESUME-01 product source: ST-269 + immutable export receipt protocol; missing fixture completed without schema weakening','examples':{'request':{'positive':req,'negative':bad,'expected_negative':'SCHEMA_INVALID'},'result':{'positive':res,'negative':dict(res,result=dict(res['result'],version=2)),'expected_negative':'SCHEMA_INVALID'},'error':{'positive':err,'negative':dict(err,artifact_path='/untrusted/path'),'expected_negative':'SCHEMA_INVALID'}},'semantic_negative':o['examples']['semantic_negative']})
vpath.write_text(json.dumps(v,ensure_ascii=False,indent=2)+'\n')
p=r/'INTERNAL_PROTOCOLS.json';x=json.loads(p.read_text());ip=next(z for z in x['protocols'] if z['entity']=='export_download_receipt');ip['transaction']=o['transaction']+' Consume: lock Session/Job/receipt in that same declared order; current bound fields and deadlines match, then ISSUED->REDEEMED/version+1/redeemed_at=DB UTC plus audit/local receipt before releasing locks and opening the fixed artifact stream. Cleanup uses service authority, not expired user authentication.'
ip['guard']='ISSUE and CONSUME require current exact own Session/identity/privacy and Job READY/version/hash/deadlines. EXPIRE requires fixed cleanup service and DB now>=receipt.expires_at with ISSUED CAS; it does not require a still-valid user session. REVOKE requires fixed current revocation/privacy service plus actual barrier mismatch and ISSUED CAS, independent of expired actor authentication. These cleanup paths can only deny use and cannot stream, rebind or renew. IDs alone never authorize. Binding immutable; state/redeemed_at/version/updated_at only change.'
ip['coordinator']['root_commands']=[o['id']];ip['coordinator']['producer_ports']=['MOD04.export.download.serve.v1','MOD04.export.download.expire.v1','MOD04.export.download.revoke.v1']
ip['inputs']['expected_version']='ISSUE uses request expected ExportJob.version and creates absent Receipt v1; CONSUME/EXPIRE/REVOKE use locked Receipt.version. Never compare Job CAS to absent Receipt version.'
p.write_text(json.dumps(x,ensure_ascii=False,indent=2)+'\n')
p=r/'STATE_TRANSITIONS.csv';rows=list(csv.DictReader(p.open()))
for t in rows:
 if t['machine']!='ExportDownloadReceipt':continue
 t['guard']=ip['guard'];t['atomic_changes']=ip['transaction']
 t['concurrency']='ISSUE: expected ExportJob.version read CAS; created receipt version1, existing Job unchanged; max5 live serialized by Job lock. Internal receipt transitions: Receipt.version CAS +1. Same semantic key returns only original currently disclosable result, no expiry renewal.'
 t['authorization']='ISSUE: current data.export for exact own export/session; CONSUME: bound current authenticated Session. EXPIRE/REVOKE: fixed internal cleanup service with actual elapsed deadline or revocation barrier, no user-auth keepalive.'
with p.open('w',newline='')as f:w=csv.DictWriter(f,list(rows[0]),lineterminator='\n');w.writeheader();w.writerows(rows)
print('download.issue fixture added; immutable receipt cleanup/current-authority and CAS branches made explicit')
