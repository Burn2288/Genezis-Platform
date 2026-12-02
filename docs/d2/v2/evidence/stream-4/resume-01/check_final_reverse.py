#!/usr/bin/env python3
"""Six addressed S4 findings only, exact before/after Git sources; no product IO."""
import argparse,datetime,hashlib,importlib.metadata,json,subprocess,sys
from pathlib import Path
from urllib.parse import urlparse
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
ROOT=Path(__file__).resolve().parents[3];REPO=ROOT.parents[2]
BEFORE='f5959d0e9a68708fb1bb523f24177d340fec7943';AFTER='30374e575e6c05207bf1192d477b65e3c2ceceff';PEER_DELIVERY='fcd846753a21d6c480462ff6b863f11bc5e56078'
PREFIX='evidence/streams/stream-3/resume-01/'
USED={}
def raw(sha,path):
    b=subprocess.check_output(['git','show',sha+':docs/d2/v2/'+path],cwd=REPO);USED[sha+':'+path]=hashlib.sha256(b).hexdigest();return b
def get(sha,path):return json.loads(raw(sha,path))
def ts(x):return datetime.datetime.fromisoformat(x.replace('Z','+00:00')).timestamp()
def sha(x):return hashlib.sha256(x).hexdigest()
def main():
    parser=argparse.ArgumentParser();parser.add_argument('--source-sha',default='WORKTREE_PREVIEW');args=parser.parse_args()
    def own(path):
        b=(ROOT/path).read_bytes()
        if args.source_sha!='WORKTREE_PREVIEW':assert raw(args.source_sha,path)==b,path
        USED[args.source_sha+':'+path]=sha(b);return b
    private={'bootstrap-telegram-identity-source.schema.json','op-security.schema.json','op-case-reader.schema.json','op-registry-descriptor.schema.json','session-cookie-private.schema.json','session-restore-result.schema.json','op-config-native.schema.json'}
    def retrieve(uri):
        p=urlparse(uri).path.lstrip('/');assert p.startswith('schemas/') and '..' not in p
        return Resource.from_contents(json.loads(own(p) if Path(p).name in private else raw(AFTER,p)))
    registry=Registry(retrieve=retrieve)
    def validate(ref,value):
        errors=list(Draft202012Validator({'$ref':'https://s4.invalid/'+ref},registry=registry,format_checker=FormatChecker()).iter_errors(value))
        return not errors,[e.message for e in errors][:3]
    before_catalog=get(BEFORE,'COMMAND_CATALOG.json');catalog=get(AFTER,'COMMAND_CATALOG.json')
    boot=next(r for r in catalog['operations'] if r['id']=='CR-02.bootstrap.session.establish.v1')
    text=boot['all105_source_semantics'];assert 'never an enabled authentication or write arm' in text and 'EXPLICIT_LINK is denied' in text
    assert 'GENERIC_VERIFIED_IDENTITY can authenticate' not in text
    old=get(BEFORE,PREFIX+'SECURITY_CROSS_RECORD_FIXTURE.json');data=get(AFTER,PREFIX+'SECURITY_CROSS_RECORD_FIXTURE.json');b=data['bootstrap'];o=data['op_case']
    assert b['nomination']['issuer_id']==b['source']['nomination']['signature']['issuer_id']==b['source']['policy']['nomination_signing_issuer_id']
    assert b['nomination']['issuer_key_version']==b['source']['nomination']['signature']['key_version']
    session=b['session'];expiry=min(ts(session['created_at'])+900,ts(session['hard_expires_at']),ts(session['last_activity_at'])+session['inactivity_seconds'])
    assert ts(session['expires_at'])==expiry and b['result']['result']['expires_at']==session['expires_at']
    assert b['source']['nomination']['expires_at']==old['bootstrap']['source']['nomination']['expires_at']
    assert ts(b['source']['nomination']['expires_at'])<expiry # authority and authentication have distinct clocks
    assert ts(session['hard_expires_at'])==ts(session['created_at'])+8*3600
    assert session['state']=='BOOTSTRAP' and b['result']['result']['state']=='ACTIVE' and session['purpose']=='BOOTSTRAP_RESTRICTED'
    for row in o['assertions']:assert 0<ts(row['expires_at'])-ts(row['issued_at'])<=60,row['assertion_id']
    for k in ['request_proof','decision_proof']:
        row=o[k];assert ts(row['expires_at'])-ts(row['created_at'])==120,k
    login=[r for r in o['challenges'] if r['purpose']=='LOGIN'];assert len(login)==2
    for row in login:
        assert row['principal_id'] is row['session_id'] is None
        assert validate('schemas/op-security.schema.json#/$defs/OpChallenge',row)[0]
    bridge=get(AFTER,PREFIX+'FIRST_CONTROL_BOOTSTRAP_BRIDGE.json');owner=bridge['after_accepted_first_owner'];control=bridge['first_resource'];stages=bridge['fresh_record_stages']
    identity=b['identity'];assert b['source']['admission']['identity_admission']=='CREATE_RESERVED'
    assert bridge['bootstrap_binding']==b['binding'] and bridge['restricted_session']==session
    order=[stages[k]['at'] for k in ['bootstrap_commit','project_preparation','factor_verified','first_owner_commit','control_attempt','control_evidence']]
    assert all(ts(a)<ts(z) for a,z in zip(order,order[1:]))
    assert identity['created_at']==session['created_at']==stages['bootstrap_commit']['at']
    assert owner['tenant']['created_at']==control['community']['created_at']==control['initial_resource']['created_at']==stages['project_preparation']['at']
    assert owner['factor_registration']['created_at']==owner['factor_registration']['enrolled_at']==stages['factor_verified']['at']
    assert owner['capability_grant']['created_at']==owner['tenant']['updated_at']==owner['session']['updated_at']==stages['first_owner_commit']['at']
    assert owner['session']['created_at']==session['created_at'] and owner['session']['hard_expires_at']==session['hard_expires_at']
    for field in ['access_token_hash','refresh_token_hash','refresh_generation','subject_id','audience','bootstrap_nomination_id']:
        assert owner['session'][field]==session[field],field
    assert owner['capability_grant']['subject_id']==owner['factor_registration']['subject_id']==owner['session']['subject_id']==identity['id']
    assert owner['capability_grant']['tenant_id']==owner['session']['tenant_id']==owner['tenant']['id']==control['initial_resource']['tenant_id']
    assert owner['capability_grant']['action']=='binding.manage' and owner['session']['purpose']=='STANDARD'
    t0,t1,e,res=(control[k] for k in ['T0_attempt','T1_attempt','T1_evidence','T1_resource'])
    assert t0['created_at']==t1['created_at']==stages['control_attempt']['at']
    assert t1['updated_at']==e['created_at']==res['updated_at']==stages['control_evidence']['at']
    assert res['created_at']==control['initial_resource']['created_at'] and res['version']==control['initial_resource']['version']+1
    assert t0['expected_resource_version']==control['initial_resource']['version']
    assert t0['session_id']==owner['session']['id'] and t0['session_epoch']==owner['session']['session_epoch']
    assert t0['actor_id']==identity['id'] and t0['provider_binding_id']==b['binding']['id'] and t0['actor_provider_id']==b['binding']['provider_subject']
    assert t0['id']==t1['id']==e['attempt_id'] and t1['evidence_id']==e['id']==res['control_evidence_id']
    assert ts(t0['created_at'])<=ts(e['observed_at'])<=ts(t1['updated_at'])<ts(t0['deadline'])
    for k in ['resource_id','actor_id','provider_binding_id','provider_binding_version','session_id','session_epoch','identity_epoch','privacy_epoch','proof_id','mutation_receipt_id','fencing_token']:
        assert t0[k]==t1[k],k
    # Verify retained prerequisites and before payloads, not a fabricated narrative.
    for row in bridge['preserved_prerequisite_fixtures']:
        assert sha(raw(AFTER,row['path']))==row['sha256']
        assert raw(BEFORE,row['path'])==raw(AFTER,row['path'])
    proof=get(AFTER,PREFIX+'S4_READBACK_FIXTURE_DISPOSITIONS.json')
    for row in proof['changes']:
        p=row['path'].removeprefix('docs/d2/v2/');prior=raw(BEFORE,p)
        assert sha(prior)==row['previous_sha256'] and json.loads(prior)==row['previous_payload']
    causal=get(AFTER,PREFIX+'CREATE_RESERVED_CAUSALITY_DISPOSITION.json')
    assert causal['new_bridge_sha256']==sha(raw(AFTER,PREFIX+'FIRST_CONTROL_BOOTSTRAP_BRIDGE.json'))
    # Check only changed vector cases; unchanged groups retain previous readback.
    changed=[]
    for path in ['evidence/streams/stream-3/R1_SECURITY_FULL_VECTORS.json','evidence/streams/stream-3/R1_FIRST_CONTROL_BRIDGE_VECTORS.json']:
        a=get(BEFORE,path)['vectors'];z=get(AFTER,path)['vectors'];assert len(a)==len(z)
        for before,after in zip(a,z):
            if before==after:continue
            assert before['case_id']==after['case_id'] and before['schema']==after['schema'] and before['expected_schema_valid']==after['expected_schema_valid']
            ok,errors=validate(after['schema'],after['value']);assert ok==after['expected_schema_valid'],(after['case_id'],errors)
            changed.append(after['case_id'])
    # Actual generated child records match the bridge facts, not just their shapes.
    vectors=get(AFTER,'evidence/streams/stream-3/R1_FIRST_CONTROL_BRIDGE_VECTORS.json')['vectors']
    facts=[b['binding'],owner['session'],owner['tenant'],owner['capability_grant'],owner['factor_registration'],control['community'],control['initial_resource'],t0,t1,e,res]
    assert [r['value'] for r in vectors]==facts
    oldinternal=get(BEFORE,'evidence/streams/stream-3/R1_INTERNAL_VECTORS.json');newinternal=get(AFTER,'evidence/streams/stream-3/R1_INTERNAL_VECTORS.json')
    internal_changed=[r['protocol_id'] for a,r in zip(oldinternal['vectors'],newinternal['vectors']) if a!=r]
    for before,row in zip(oldinternal['vectors'],newinternal['vectors']):
        if before==row:continue
        assert row['protocol_id']=='IP-bootstrap-nomination.write.v1'
        request=row['cases']['request']['positive'];result=row['cases']['result']['positive']
        assert request['source_records']['issuer_id']['source_value']==result['write_set']['issuer_id']==b['nomination']['issuer_id']
        for kind,value in [('request',request),('result',result)]:
            ok,errors=validate(row['schema']+'#/$defs/'+kind,value);assert ok,(row['protocol_id'],kind,errors)

    # Protected predicates unchanged: no need to rerun pending/reader/close models.
    for id in ['CR-14.assurance.jit.read.v1','CR-10.op.case.diagnostics.read.v1','CR-14.assurance.jit.close.v1','CR-14.assurance.jit.request.v1','CR-14.assurance.jit.decide.v1']:
        assert next(r for r in before_catalog['operations'] if r['id']==id)==next(r for r in catalog['operations'] if r['id']==id),id
    oldip=get(BEFORE,'INTERNAL_PROTOCOLS.json');newip=get(AFTER,'INTERNAL_PROTOCOLS.json')
    for key in ['op_case_mutation_source','op_case_reader_ports','ordinary_readiness_guard','audit_read_projection_policy']:
        assert oldip[key]==newip[key],key
    for id in ['IP-approval.write.v1','IP-jit-grant.write.v1']:
        assert next(r for r in oldip['protocols'] if r['protocol_id']==id)==next(r for r in newip['protocols'] if r['protocol_id']==id),id
    peer=get(PEER_DELIVERY,PREFIX+'CAUSALITY_FOLLOWUP_APPLICABILITY.json');assert peer['source_sha']==AFTER

    previous_owner='f5b3e053738ad6d1a571c1782a924d6914c25442'
    previous=get(previous_owner,'evidence/stream-4/resume-01/ACTUAL_COMMON_SECURITY_CHECK.json')
    for path in ['12_AUTH_PRIVACY.md','OP_SECURITY.md','OP_STORAGE.md','OP_INTEGRATION.md','COLD_RESTORE.md']:
        expected=previous['input_sha256']['a9925f83ae0e2afeb007e2a6539b1d573a2c0f8e:'+path]
        assert sha(own(path))==expected,path
    prior_integration=get(previous_owner,'evidence/stream-4/resume-01/INTEGRATION_READBACK.json')
    assert prior_integration['inputs']['S1_reverse_two']['source_sha']=='d0d1db8a843bd4c3a7f50c82147278d5b3f2979b'
    assert prior_integration['required_S1_followup_after_actual_f7f49dd']==[]
    own('evidence/stream-4/resume-01/check_final_reverse.py')
    dependency=json.loads(own('evidence/stream-4/resume-01/FINITE_CHECK_REPORT.json'))
    for name,entry in dependency['dependencies'].items():
        dist=importlib.metadata.distribution(name);assert dist.version==entry['version']
        for path,h in entry['files_sha256'].items():assert sha(dist.locate_file(path).read_bytes())==h
    print(json.dumps({'source_sha':args.source_sha,'common_tested_source':AFTER,'common_tested_tree':'ec08a18fdb8cfbd62a2df6e4033ffdd24aefe392','common_delivery':PEER_DELIVERY,'common_delivery_tree':'408051736b1b4eb430d35ef7d39a731dfa35b471','status':'OWN_SCOPE_COMPLETE','scope':'Six addressed security reverse-readback classes only; prior accepted unchanged pending/reader/own-close predicates retained by exact object equality; no global READY/independent PASS.','closed_classes':['generic concrete producer denial','signed nomination issuer equality','access/idle/hard vs separate nomination TTL','provider assertion<=60s vs local OpProof120s','LOGIN principal/session NULL','fresh CREATE_RESERVED/bootstrap/project/factor/FIRST_OWNER/control child facts and immutable Resource.created_at T1'],'changed_vectors_checked':changed,'internal_changed_protocols':internal_changed,'input_sha256':USED,'dependencies':dependency['dependencies'],'python':sys.version,'python_executable_sha256':sha(Path(sys.executable).read_bytes()),'achieved_level':'NONE','runtime':'NOT_RUN','SQL':'NOT_RUN','crypto':'NOT_RUN','provider_IO':'NOT_RUN','host':'NOT_RUN','deploy':'NOT_RUN'},indent=2))
if __name__=='__main__':main()
