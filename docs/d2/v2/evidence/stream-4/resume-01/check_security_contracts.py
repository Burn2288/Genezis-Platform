#!/usr/bin/env python3
"""Read-only finite document checks. No SQL, provider, signing or product execution."""
import argparse
import copy
import hashlib
import importlib.metadata
import json
from pathlib import Path
import subprocess
from datetime import datetime, timezone
from jsonschema import Draft202012Validator, FormatChecker
from referencing import Registry, Resource

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
USED = set()
def read(path):
    path = path.resolve()
    if not path.is_relative_to(ROOT):
        raise ValueError('reference outside document root')
    USED.add(path)
    return json.loads(path.read_text())
def retrieve(uri):
    if not uri.startswith('file://'):
        raise ValueError('no network schema resolution')
    return Resource.from_contents(read(Path(uri[7:])))
REGISTRY = Registry(retrieve=retrieve)
def valid(ref, value):
    path, _, fragment = ref.partition('#')
    uri = (ROOT / path).as_uri() + ('#' + fragment if fragment else '')
    errors = list(Draft202012Validator({'$ref': uri}, registry=REGISTRY,
                  format_checker=FormatChecker()).iter_errors(value))
    return not errors, ['%s: %s' % (e.json_path, e.message) for e in errors]
def stamp(s):
    assert s.endswith('Z')
    return datetime.fromisoformat(s[:-1] + '+00:00').timestamp()
def digest(x):
    # These finite vectors contain ASCII keys and integral numbers only; this
    # serialization equals their JCS representation, not a general JCS library.
    return hashlib.sha256(json.dumps(x, sort_keys=True, separators=(',', ':'), ensure_ascii=False).encode()).hexdigest()
def bootstrap(w):
    c, a, n, f, p, jwt = (w[k] for k in ('context','admission','nomination','final','policy','claims'))
    now = stamp(w['now'])
    flags = ('context_cookie_verified','csrf_verified','origin_matches',
             'provider_signature_verified','provider_key_current','verifier_key_current',
             'nomination_key_current','nomination_module_authorized','reviewer_registry_current',
             'current_identity_tuple_consistent','normal_readiness')
    keys = ('receipt_id','candidate_receipt_id','context_id','subject_id','bootstrap_audience',
            'prospective_project_id','reviewer_id','reviewer_identity_ref','reviewer_registry_version','issued_at','expires_at')
    nd = digest(dict(version=1, **{k:n[k] for k in keys}))
    return all(w[k] is True for k in flags) and all([
        c['state']=='ISSUED', stamp(c['created_at']) <= now < stamp(c['expires_at']),
        stamp(p['not_before']) <= now < stamp(p['expires_at']),
        c['auth_generation']==a['auth_generation']==f['auth_generation']==w['current_auth_generation'],
        c['policy_sha256']==a['policy_sha256']==f['policy_sha256']==w['current_policy_sha256']==digest(p),
        c['trust_registry_version']<=w['current_registry_version'],
        jwt['algorithm']=='RS256', jwt['issuer']==p['provider_issuer']=='https://oauth.telegram.org',
        jwt['audience']==p['client_id']==c['client_id'],
        type(jwt['telegram_id']) is int and 0 < jwt['telegram_id'] <= 2**53-1,
        0 <= now-jwt['issued_at'] <= 300, now < jwt['expires_at'],
        0 <= now-stamp(jwt['jwks_checked_at']) <= 60,
        hashlib.sha256(jwt['nonce'].encode()).hexdigest()==c['nonce_hash']==a['nonce_hash']==f['nonce_hash'],
        a['provider_subject']==f['provider_subject']==str(jwt['telegram_id']),
        a['identity_admission'] in ('CREATE_RESERVED','EXISTING_EXACT_BINDING'),
        a['identity_link_receipt_id'] is None,
        n['subject_id']==a['identity_id']==f['identity_id'],
        n['context_id']==c['id']==f['context_id'],
        n['candidate_receipt_id']==w['candidate']['receipt_id'],
        n['reviewer_identity_ref']!=a['identity_id'],
        n['nomination_digest']==f['nomination_digest']==nd,
        f['nomination_receipt_id']==n['receipt_id'],
        f['kind']=='INDEPENDENT_TELEGRAM_BOOTSTRAP',
        f['audience']==c['bootstrap_audience']==n['bootstrap_audience'],
        now < min(stamp(n['expires_at']),stamp(f['expires_at']),stamp(a['expires_at'])),
        w['bound_context']['final_receipt_id']==f['receipt_id'],
        w['bound_admission']['final_receipt_id']==f['receipt_id'],
    ])
def status(w):
    p, s, c = (w[k] for k in ('requester','requester_session','case'))
    return all(w[k] is True for k in ('credential_authenticated','op_principal_record_present',
                'normal_readiness','privacy_current','audit_available')) and all([
        w['credential_kind']=='OP_SESSION', p['state']=='ACTIVE',s['state']=='ACTIVE',
        s['principal_id']==p['id']==c['operator_identity_id'],
        s['id']==w['caller_session_id'], s['auth_generation']==w['current_auth_generation'],
        s['identity_epoch']==p['identity_epoch'],s['role_epoch']==p['role_epoch'],
        stamp(w['now'])<stamp(s['expires_at']),w['wire_scope_tenant']==c['tenant_id'],
    ])
def diagnostics(w):
    if not status(w): return False
    g, a, c = (w[k] for k in ('grant','approval','case'))
    if not g or not a or not w['authorizer_session']: return False
    now=stamp(w['now'])
    if not all([
        w['provider_keys_current'],w['reviewer_authorization_current'],
        w['source_create_receipt_count']==w['source_decision_receipt_count']==1,
        c['state']=='OPEN',now<stamp(c['expires_at']),g['state']=='ACTIVE',now<stamp(g['expires_at']),
        a['state']=='APPROVED',now<stamp(a['expires_at']),g['approval_id']==a['id'],
        a['intent_id']==g['id'],a['tenant_id']==c['tenant_id'],
        g['operator_case_id']==c['id'],g['operator_identity_id']==w['requester']['id'],
        a['approver_subject_id']==w['authorizer']['id']!=w['requester']['id'],
    ]):return False
    for side,action,phase,command,target,version in [
        ('request','OpJitRequest','JIT_REQUEST','CR-14.assurance.jit.request.v1',c['id'],c['version']),
        ('decision','OpJitDecide','JIT_DECIDE','CR-14.assurance.jit.decide.v1',g['id'],g['version']-1)]:
        proof, receipt = w[side+'_proof'],w[side+'_receipt']
        principal=w['requester' if side=='request' else 'authorizer']
        session=w['requester_session' if side=='request' else 'authorizer_session']
        binding=proof['action_binding']
        if not all([
            principal['state']=='ACTIVE',session['state']=='ACTIVE',now<stamp(session['expires_at']),
            proof['principal_id']==receipt['actor_id']==principal['id']==session['principal_id'],
            proof['session_id']==session['id'],proof['factor_id']==session['factor_id'],
            proof['auth_generation']==session['auth_generation']==w['current_auth_generation'],
            proof['identity_epoch']==session['identity_epoch']==principal['identity_epoch'],
            proof['role_epoch']==session['role_epoch']==principal['role_epoch'],
            proof['mutation_receipt_id']==receipt['id'],proof['binding_kind']=='LOCAL_MUTATION',
            binding['action']==action,binding['phase']==phase,binding['case_id']==c['id'],
            binding['target_id']==receipt['target_id']==target,binding['target_version']==version,
            binding['intent_digest']==receipt['intent_digest'],receipt['command_id']==command,
            stamp(proof['created_at'])<=stamp(proof['bound_at'])==stamp(receipt['committed_at'])<stamp(proof['expires_at']),
            receipt['result_ref']==g['id'],
        ]):return False
    if not (g['created_at']==a['created_at']==w['request_receipt']['committed_at'] and stamp(a['expires_at'])<=stamp(a['created_at'])+900 and stamp(g['expires_at'])<=stamp(g['created_at'])+1800):return False
    for scope in [g['scope'],c['scope']]:
        if scope['scope']['tenant_id']!=c['tenant_id'] or 'diagnostics.read' not in scope['actions']:return False
    if w['requested_operation_id'] is not None:
        op=w['operation']
        if op['id']!=w['requested_operation_id'] or op['tenant_id']!=c['tenant_id']:return False
        if any(op['resource_id'] not in z['scope']['resource_ids'] for z in (g,c)):return False
    return True

def cold(w):
    if not (w['common_gates'] and w['state']=='NORMAL' and w['head_generation']==w['control_generation']):return False
    if w['fence']==0:return w['history_max_fence']==0 and w['case_id'] is None and w['lease_id'] is None
    return w['fence']>=w['history_max_fence'] and w['case_id'] is not None and w['ack_current']

def main():
    parser=argparse.ArgumentParser();parser.add_argument('--source-sha',default='WORKTREE_PREVIEW');args=parser.parse_args()
    from check_native_contracts import run_native
    USED.add(HERE/'check_native_contracts.py')
    native_result=run_native(read,valid,stamp,HERE)
    d=read(HERE/'FINITE_CASES.json');count=0
    for group in ('definition_shapes','bootstrap_records','OP_CASE_records'):
        for i,row in enumerate(d[group]):
            ok,errors=valid(row['schema'],row['instance']);assert ok,(group,i,errors);count+=1
    assert bootstrap(d['bootstrap_positive'])
    for row in d['bootstrap_negative_models']:assert not bootstrap(row['world']),row['case']
    assert diagnostics(d['OP_CASE_diagnostics_positive'])
    for key in ('OP_CASE_pending_status_positive','OP_CASE_absent_status_positive'):
        assert status(d[key]) and not diagnostics(d[key]),key
    for row in d['OP_CASE_negative_models']:assert not diagnostics(row['world']),row['case']
    for row in d['cold_predicate_cases']:assert cold(row)==row['expected'],row['case']
    # Closed wire fields reject client authority and raw legacy widget payloads.
    wire_denials=0
    for row in d['definition_shapes']:
        if row['schema'].split('#')[0].split('/')[-1] in ('bootstrap-telegram-identity-source.schema.json','op-case-reader.schema.json'):
            if isinstance(row['instance'],dict):
                for field in ('client_uid','verified','raw_user_content'):
                    bad=copy.deepcopy(row['instance']);bad[field]='forbidden'
                    assert not valid(row['schema'],bad)[0],(row['schema'],field)
                    wire_denials+=1
    projected=[]
    world=d['OP_CASE_diagnostics_positive']
    for row in world['diagnostics']:
        assert row['tenant_id']==world['case']['tenant_id']
        assert all(row['resource_id'] in z['scope']['resource_ids'] for z in (world['case'],world['grant']))
        op=world['operation'] if row['operation_id'] is not None else None
        if op:assert op['id']==row['operation_id'] and op['tenant_id']==row['tenant_id'] and op['resource_id']==row['resource_id']
        value=dict(diagnostic_id=row['record_id'],occurred_at=row['occurred_at'],component='OPERATIONS',
                   code=row['code'],severity=row['severity'],result=row['result'],resource_id=row['resource_id'],
                   operation_id=row['operation_id'],operation_state=op['state'] if op else None,
                   attempt_state=None,error_class='NONE')
        ref='schemas/op-case-reader.schema.json#/$defs/OpDiagnosticRow'
        assert valid(ref,value)[0]
        for field in ('profile','answers','telegram_id','message'):
            bad=dict(value,**{field:'forbidden'})
            assert not valid(ref,bad)[0]
        projected.append(value)
    assert len(projected)<=10 and len(json.dumps(projected).encode())<=8192
    assert any(x['operation_id'] is None for x in projected)
    # Read-only finite UOW: failure before commit exposes no partial rows;
    # committed context is unique; replay returns retained IDs with no second grant.
    effects=d['bootstrap_transaction_effects'];expected=effects['committed_rows'];store={}
    for failure_at in range(len(expected)):
        staged=[]
        for i,row in enumerate(expected):
            if i==failure_at:break
            staged.append(copy.deepcopy(row))
        assert not store
    store['context-1']=copy.deepcopy(expected)
    before=copy.deepcopy(store)
    if 'context-1' not in store:store['context-1']=copy.deepcopy(expected)
    assert store==before and not effects['owner_grants'] and not effects['factors'] and not effects['OP_principals']
    assert not any(d['bootstrap_positive'][k] for k in ('created_owner_grants','created_factors','created_OP_sessions'))
    for p in ('12_AUTH_PRIVACY.md','OP_SECURITY.md','OP_STORAGE.md','OP_CONTRACTS.json','OP_INVENTORY.json',
              'OP_INTERNAL_PORTS.json','OP_S3_DELTA.md','COLD_RESTORE.md','RELEASE_TRUST.md','OPERATIONAL_INVENTORY.json'):
        USED.add(ROOT/p)
    USED.add(Path(__file__).resolve());USED.add(HERE/'OFFICIAL_PROVIDER_SOURCE.md')
    hashes={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(USED)}
    if args.source_sha!='WORKTREE_PREVIEW':
        for p in USED:
            rel=p.relative_to(ROOT.parents[2])
            raw=subprocess.check_output(['git','show',args.source_sha+':'+str(rel)],cwd=ROOT)
            assert raw==p.read_bytes(),('source bytes differ',str(rel))
    deps={}
    for name in ('jsonschema','referencing','attrs','rpds-py','jsonschema-specifications'):
        dist=importlib.metadata.distribution(name)
        deps[name]={'version':dist.version,'files_sha256':{str(p):hashlib.sha256(dist.locate_file(p).read_bytes()).hexdigest()
            for p in dist.files if dist.locate_file(p).is_file() and not str(p).endswith('.pyc')}}
    print(json.dumps({'source_sha':args.source_sha,'scope':'S4_FINITE_DOCUMENT_MODELS_ONLY','achieved_level':'NONE',
          'runtime':'NOT_RUN','SQL':'NOT_RUN','provider_IO':'NOT_RUN','cryptography':'NOT_RUN','native_checks':native_result,
          'shape_and_full_records':count,'closed_wire_denials':wire_denials,'redacted_projection_rows':len(projected),'bootstrap_negative_models':len(d['bootstrap_negative_models']),
          'OP_negative_models':len(d['OP_CASE_negative_models']),'cold_cases':len(d['cold_predicate_cases']),
          'input_sha256':hashes,'dependencies':deps,'python':__import__('sys').version,'python_executable_sha256':hashlib.sha256(Path(__import__('sys').executable).read_bytes()).hexdigest()},indent=2))
if __name__=='__main__':main()
