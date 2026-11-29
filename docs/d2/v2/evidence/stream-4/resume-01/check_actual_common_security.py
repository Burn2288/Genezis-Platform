#!/usr/bin/env python3
"""Actual S3 common / latest S4 private document readback; no product execution."""
import argparse,hashlib,json,subprocess,sys
from pathlib import Path
from urllib.parse import urlparse
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
ROOT=Path(__file__).resolve().parents[3]
REPO=ROOT.parents[2]
S3='f5959d0e9a68708fb1bb523f24177d340fec7943'
USED={}
PRIVATE={'bootstrap-telegram-identity-source.schema.json','op-security.schema.json','op-registry-descriptor.schema.json','op-case-reader.schema.json','op-config-native.schema.json','session-cookie-private.schema.json','session-restore-result.schema.json'}
def gitread(sha,path):
    raw=subprocess.check_output(['git','show',sha+':docs/d2/v2/'+path],cwd=REPO)
    USED[sha+':'+path]=hashlib.sha256(raw).hexdigest();return raw

def main():
    args=argparse.ArgumentParser();args.add_argument('--source-sha',default='WORKTREE_PREVIEW');a=args.parse_args()
    def own(path):
        p=ROOT/path;raw=p.read_bytes()
        if a.source_sha!='WORKTREE_PREVIEW':assert gitread(a.source_sha,path)==raw,path
        USED[a.source_sha+':'+path]=hashlib.sha256(raw).hexdigest();return raw
    def retrieve(uri):
        path=urlparse(uri).path.lstrip('/')
        assert path.startswith('schemas/') and '..' not in path
        raw=own(path) if Path(path).name in PRIVATE else gitread(S3,path)
        return Resource.from_contents(json.loads(raw))
    registry=Registry(retrieve=retrieve)
    def validate(ref,value):
        return list(Draft202012Validator({'$ref':'https://s4.invalid/'+ref},registry=registry,format_checker=FormatChecker()).iter_errors(value))
    vectors=json.loads(gitread(S3,'evidence/streams/stream-3/R1_SECURITY_FULL_VECTORS.json'))['vectors']
    shape_mismatches=[]
    for row in vectors:
        errors=validate(row['schema'],row['value'])
        if (not errors)!=row['expected_schema_valid']:
            shape_mismatches.append({'case':row['case_id'],'expected':row['expected_schema_valid'],'actual':not errors,'errors':[e.message for e in errors][:3]})
    x=json.loads(gitread(S3,'evidence/streams/stream-3/resume-01/SECURITY_CROSS_RECORD_FIXTURE.json'))
    bridge=json.loads(gitread(S3,'evidence/streams/stream-3/resume-01/FIRST_CONTROL_BOOTSTRAP_BRIDGE.json'))
    catalog=json.loads(gitread(S3,'COMMAND_CATALOG.json'));ip=json.loads(gitread(S3,'INTERNAL_PROTOCOLS.json'))
    import datetime
    def ts(t):return datetime.datetime.fromisoformat(t.replace('Z','+00:00')).timestamp()
    findings=[]
    def finding(id,path,observed,required):findings.append(dict(id=id,path=path,observed=observed,required=required))
    boot=next(z for z in catalog['operations'] if z['id']=='CR-02.bootstrap.session.establish.v1')
    if 'GENERIC_VERIFIED_IDENTITY can authenticate' in boot['all105_source_semantics']:
        finding('S4-RB-GENERIC','COMMAND_CATALOG/CR-02.bootstrap.session.establish.v1/all105_source_semantics','Concrete generic authentication remains permitted in this field despite selected producer denial.','Remove concrete generic new-write/auth branch; compatibility shape may remain non-authorizing.')
    b=x['bootstrap'];o=x['op_case']
    if b['nomination']['issuer_id']!=b['source']['nomination']['signature']['issuer_id']:
        finding('S4-RB-NOMINATION-ISSUER','SECURITY_CROSS_RECORD_FIXTURE/bootstrap/nomination/issuer_id',{'stored':b['nomination']['issuer_id'],'verified_signature_issuer':b['source']['nomination']['signature']['issuer_id']},'Output actual verified signed nomination issuer; derived field equality, not shape-only value.')
    s=b['session'];expected=min(ts(s['created_at'])+900,ts(s['hard_expires_at']),ts(s['last_activity_at'])+s['inactivity_seconds'])
    if ts(s['expires_at'])!=expected:
        finding('S4-RB-SESSION-CLOCK','SECURITY_CROSS_RECORD_FIXTURE/bootstrap/session/expires_at + FIRST_CONTROL_BOOTSTRAP_BRIDGE/restricted_session',{'actual':s['expires_at'],'expected_epoch':expected,'source':'IP-session.write.v1/expires_at'},'Use exact current access expiry=min(issue+900s,hard,idle); nomination expiry separately gates bootstrap actions, never substitutes authentication expiry.')
    bad=[]
    for assertion in o['assertions']:
        lifetime=ts(assertion['expires_at'])-ts(assertion['issued_at'])
        if lifetime>60:bad.append({'assertion_id':assertion['assertion_id'],'seconds':lifetime})
    if bad:finding('S4-RB-PROVIDER-TTL','SECURITY_CROSS_RECORD_FIXTURE/op_case/assertions + generated R1_SECURITY_FULL_VECTORS',bad,'Actual OP provider assertion import max60s. Local OpProof may be120s; do not confuse these two clocks. Correct inputs and derived vector copies together.')
    owner=bridge['after_accepted_first_owner'];birth=ts(b['identity']['created_at']);early=[]
    for key in ['capability_grant','factor_registration']:
        row=owner[key]
        if ts(row['created_at'])<birth:early.append({'record':key,'created_at':row['created_at'],'identity_created_at':b['identity']['created_at']})
    if early:finding('S4-RB-FIRST-OWNER-CAUSALITY','FIRST_CONTROL_BOOTSTRAP_BRIDGE/after_accepted_first_owner',early,'For fresh CREATE_RESERVED identity, factor/enrollment and first owner grant occur after identity establish and actual respective ceremony/coordinator; use coherent causal timestamps and exact accepted prerequisite links, no pre-existing factor/grant for nonexistent identity.')
    # Actual positive source joins independent of field-name presence.
    assert o['pending_grant']['approval_id']==o['pending_approval']['id']
    assert o['pending_approval']['intent_id']==o['pending_grant']['id']
    assert o['pending_approval']['approver_subject_id']==o['approver']['id']!=o['principal']['id']
    assert o['pending_approval']['state']==o['pending_grant']['state']=='PENDING'
    for side,actor,target in [('request',o['principal'],o['case']),('decision',o['approver'],o['pending_grant'])]:
        proof=o[side+'_proof'];receipt=o[side+'_receipt']
        assert proof['mutation_receipt_id']==receipt['id'] and proof['principal_id']==receipt['actor_id']==actor['id']
        assert proof['action_binding']['target_id']==receipt['target_id']==target['id']
        assert proof['action_binding']['intent_digest']==receipt['intent_digest']
        assert proof['bound_at']==receipt['committed_at']
        assert receipt['result_ref']==o['pending_grant']['id']
    for name in ['CR-14.assurance.jit.read.v1','CR-10.op.case.diagnostics.read.v1']:
        row=next(z for z in catalog['operations'] if z['id']==name);assert row['scope_policy']['allowed_kinds']==['TENANT']
    source=json.loads(gitread(S3,'schemas/op-case-source.schema.json'))
    assert 'null' in json.dumps(source['$defs']['OpCaseMutationSource']['properties']['admitted_proof'])
    for p in ['STATE_TRANSITIONS.csv','EVENT_CATALOG.json','DATA_DICTIONARY.csv','IP_TRANSITION_BINDINGS.csv','schemas/IP-approval.write.v1.schema.json','schemas/IP-jit-grant.write.v1.schema.json','schemas/IP-audit-event.write.v1.schema.json','schemas/registry-descriptor.schema.json','schemas/op-tenant-case-adapter.schema.json','schemas/bootstrap-dispatch-source.schema.json']:
        gitread(S3,p)
    for p in ['12_AUTH_PRIVACY.md','OP_SECURITY.md','OP_STORAGE.md','OP_INTEGRATION.md','OP_S3_DELTA.md','COLD_RESTORE.md','evidence/stream-4/resume-01/check_actual_common_security.py']:
        own(p)
    prior=json.loads(own('evidence/stream-4/resume-01/FINITE_CHECK_REPORT.json'))
    import importlib.metadata
    for name,entry in prior['dependencies'].items():
        dist=importlib.metadata.distribution(name);assert dist.version==entry['version']
        for path,h in entry['files_sha256'].items():assert hashlib.sha256(dist.locate_file(path).read_bytes()).hexdigest()==h
    print(json.dumps({'source_sha':a.source_sha,'common_source_sha':S3,'common_tree':'a3d742ea6f7c45ab24cf39b3ed054a0328d7b1a3','scope':'ACTUAL_COMMON_SECURITY_REVERSE_READBACK_ONLY','status':'PARTIAL_ADDRESSED_COUNTEREXAMPLES' if findings or shape_mismatches else 'COMPONENT_READBACK_COMPLETE','shape_cases':len(vectors),'shape_mismatches':shape_mismatches,'findings':findings,'positive_joins':'Actual pending Approval/Grant/independent assignee; actual request/decision receipts and bound proofs/target/actor/intent/time; two TENANT-only readers and nullable admitted_proof own-close shape. Semantic common clauses read separately in INTEGRATION_READBACK.','input_sha256':USED,'dependencies':prior['dependencies'],'python':sys.version,'python_executable_sha256':hashlib.sha256(Path(sys.executable).read_bytes()).hexdigest(),'achieved_level':'NONE','runtime':'NOT_RUN','SQL':'NOT_RUN','crypto':'NOT_RUN','provider_IO':'NOT_RUN'},indent=2))
if __name__=='__main__':main()
