"""Finite relational documentary witnesses. No product, SQL, provider or cryptographic execution."""
import argparse
import copy
import hashlib
import json
from pathlib import Path
from source_provenance import verify


def bootstrap(x):
    c,a,r,n,p=x['context'],x['admission'],x['receipt'],x['nomination'],x['policy']
    return (x['verified_signature'] and x['sealed_handle'] and x['ready'] and
            x['source']=='INDEPENDENT_TELEGRAM_BOOTSTRAP' and r['mode'] in ['CREATE_RESERVED','EXISTING_EXACT_BINDING'] and
            c['id']==a['context_id']==r['context_id']==n['context_id'] and
            a['id']==r['admission_id'] and r['nomination_receipt_id']==n['id'] and
            r['subject']==a['profile_id'] and
            r['audience']==c['audience']==p['audience'] and
            r['nonce_hash']==c['nonce_hash'] and r['generation']==c['generation']==p['generation'] and
            r['policy_version']==p['version'] and r['identity_id']==a['identity_id'] and
            n['reviewer']!=a['identity_id'] and not x['consumed'] and x['now']<min(c['expires'],r['expires'],n['expires']))


def uow(x):
    # Fixed seven actual common owner writers are checked separately from this model.
    if not bootstrap(x):return dict(writes=[],consumed=False)
    if x.get('failure_before_owner') is not None:return dict(writes=[],consumed=False)
    return dict(writes=list(range(7)),consumed=True)


def case_authority(x,diagnostic=False):
    if x['lane']!='OP_CASE' or not x['private_session'] or not x['session_current'] or not x['privacy_current']:return False
    if x['case_id']!=x['grant_case'] or x['principal']!=x['assigned_principal'] or x['tenant']!=x['case_tenant']:return False
    if x['now']>=x['case_expires']:return False
    if diagnostic:return (x['grant_state']=='ACTIVE' and x['now']<x['grant_expires'] and x['operation_resource']in x['approved_resources'] and x['action']in x['approved_actions'])
    return True # PENDING/EXPIRED JIT status must remain readable with current case/session.


def approval_join(x):
    return (x['reviewer']==x['assigned_approver'] and x['reviewer']!=x['requester'] and x['approval_state']=='PENDING' and
            x['request_receipt_command']=='CR-14.assurance.jit.request.v1' and x['request_receipt_target']==x['case_id'] and x['request_receipt_result']==x['grant_id'] and
            x['request_proof_receipt']==x['request_receipt_id'] and x['proof_binding']=='LOCAL_MUTATION' and
            x['decision_receipt_target']==x['grant_id']==x['decision_receipt_result'] and
            x['proof_target_version']+1==x['active_grant_version'] and x['decision_expires']<=x['original_expires'])


def readiness(x):
    if not (x['common_ready'] and x['roots_current'] and x['generation_current']) or x['state']!='NORMAL' or x['lease']is not None:return False
    if x['fence']==0:return x['case']is None and not x['ever_cold']
    return (x['fence']>=1 and x['case']=='COMPLETED' and x['ack_target']==x['target'] and x['ack_generation']==x['generation'] and x['signed_ack'] and x['barriers_current'])


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ['root','fixtures','output']:p.add_argument('--'+n,type=Path,required=True)
    p.add_argument('--source-sha',required=True);a=p.parse_args()
    fixture=json.loads(a.fixtures.read_text()); checks=[];gaps=[]
    functions=dict(bootstrap=bootstrap,uow=uow,case_status=case_authority,case_diagnostics=lambda x:case_authority(x,True),approval=approval_join,readiness=readiness)
    for row in fixture['cases']:
        observed=functions[row['model']](row['input'])
        checks.append(dict(id=row['id'],expected=row['expected'],observed=observed,matched=observed==row['expected']))
    ip=json.loads((a.root/'INTERNAL_PROTOCOLS.json').read_text()); protocols={r['protocol_id']:r for r in ip['protocols']}
    command='CR-02.bootstrap.session.establish.v1'
    for writer in fixture['seven_owner_writers']:
        row=protocols.get(writer,{})
        if command not in row.get('coordinator',{}).get('root_commands',[]):gaps.append(dict(id='BOOTSTRAP_OWNER_ROOT_MISSING',writer=writer))
    adapter=json.loads((a.root/'schemas/op-tenant-case-adapter.schema.json').read_text())['$defs']['request']['oneOf']
    commands={r['properties']['command_id']['const']for r in adapter}
    for command in ['CR-14.assurance.jit.read.v1','CR-10.op.case.diagnostics.read.v1']:
        if command not in commands:gaps.append(dict(id='PRIVATE_READER_ADAPTER_MISSING',command=command))
    sourcefiles=[a.root/ref for ref in fixture['source_files']]
    provenance=verify(a.root,sourcefiles,a.source_sha,a.root/'SOURCE_MANIFEST.json')
    report=dict(source_sha=a.source_sha,status='DOCUMENTARY_PREPARATION_ONLY_FINAL_SOURCE_RERUN_REQUIRED',checks=checks,gaps=gaps,provenance=provenance,fixture_sha256=hashlib.sha256(a.fixtures.read_bytes()).hexdigest(),checker_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),runtime='NOT_RUN',SQL='NOT_RUN',crypto='NOT_RUN',limits='Reduced relational model inputs are NOT schema-full authoritative records. Full typed examples are separately generated/validated. Signature flags represent unexecuted verifier obligations; no crypto authority is established. UOW failure witnesses model atomicity requirements, not a SQL transaction test. Actual source predicates/port joins require final source readback.',independent_acceptance='NOT_ASSIGNED')
    a.output.write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(dict(cases=len(checks),mismatches=sum(not r['matched']for r in checks),source_gaps=len(gaps))))
    return bool(gaps or provenance['failures'] or any(not r['matched']for r in checks))

if __name__=='__main__':raise SystemExit(main())
