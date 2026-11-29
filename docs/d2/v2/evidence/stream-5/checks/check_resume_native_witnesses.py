"""Affected native/private/cookie/current-Session document witnesses, never host or product IO."""
import argparse,copy,datetime,hashlib,importlib.util,json
from pathlib import Path
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
from source_provenance import verify
from inventory_namespaces import inventory_ports


def host_step(world,step):
    w=copy.deepcopy(world);action=step['action']
    if action=='LOCK':
        if w['lock']is not None:return w,'BUSY'
        w['lock']=step['actor'];return w,'LOCKED'
    if w['lock']!=step['actor']:return w,'DENY_NO_LOCK'
    if action=='STATUS_TERMINAL':
        if not step.get('commit',True):w['record']='UNKNOWN';return w,'UNKNOWN'
        w['record']='NOT_SWITCHED';return w,'NOT_SWITCHED'
    if action=='UNLOCK':w['lock']=None;return w,'UNLOCKED'
    if action=='EXECUTE':
        if w['record']!='PREPARED' or not step.get('current_authority',True) or step.get('expired',False):return w,'DENY_NO_EFFECT'
        w.update(record='UNKNOWN',journal=True,pointer='NEW',generation=w['generation']+1,effects=w['effects']+1);return w,'SWITCHED_PENDING_SQL'
    if action=='CONFIRM':
        if w['journal'] and w['pointer']=='NEW':w['record']='CONFIRMED';return w,'CONFIRMED_EVIDENCE_ONLY'
        return w,'UNKNOWN'
    raise ValueError(action)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ['root','fixtures','output']:p.add_argument('--'+n,type=Path,required=True)
    p.add_argument('--source-sha',required=True);a=p.parse_args();used=set();resources=[];checks=[]
    def read(path):used.add(path);return json.loads(path.read_text())
    for path in(a.root/'schemas').glob('*.json'):
        s=read(path);r=Resource.from_contents(s,default_specification=DRAFT202012)
        for k in [path.name,'schemas/'+path.name,s.get('$id',path.name)]:resources.append((k,r))
    registry=Registry().with_resources(resources)
    def valid(ref,value):
        errors=list(Draft202012Validator({'$ref':ref},registry=registry,format_checker=FormatChecker()).iter_errors(value))
        return not errors,[dict(path=list(e.absolute_path),keyword=e.validator,message=e.message)for e in errors]
    def check(id,observed,expected):checks.append(dict(id=id,observed=observed,expected=expected,matched=observed==expected))
    def stamp(t):return datetime.datetime.fromisoformat(t.replace('Z','+00:00')).timestamp()
    peer=a.root/'evidence/stream-4/resume-01/check_native_contracts.py';used.add(peer)
    spec=importlib.util.spec_from_file_location('native_document_model',peer);model=importlib.util.module_from_spec(spec);spec.loader.exec_module(model)
    peer_result=model.run_native(read,valid,stamp,peer.parent)
    data=read(a.fixtures)
    for row in data['host_lock_cases']:
        state=copy.deepcopy(data['host_initial']);outcomes=[]
        for step in row['steps']:state,outcome=host_step(state,step);outcomes.append(outcome)
        check(row['id']+':outcomes',outcomes,row['expected_outcomes']);check(row['id']+':effects',state['effects'],row['expected_effects'])
    full=read(peer.parent/'FINITE_CASES.json');world=full['bootstrap_positive'];session=world['output_records'][3]
    check('CURRENT_SESSION_FULL_SCHEMA',valid('schemas/session.entity.schema.json',session)[0],True)
    for field in data['current_session_required_fields']:
        bad=copy.deepcopy(session);bad.pop(field);check('CURRENT_SESSION_REQUIRED:'+field,valid('schemas/session.entity.schema.json',bad)[0],False)
    identity=world['output_records'][0]
    def session_current(value,now):
        issue=stamp(value['created_at']);t=stamp(now)
        return (value['state']=='BOOTSTRAP' and value['purpose']=='BOOTSTRAP_RESTRICTED' and value['authority_class']=='BOOTSTRAP' and
                value['scope_kind']=='GLOBAL_OWNER' and value['tenant_id']is None and value['subject_id']==value['global_owner_id']==identity['id'] and
                value['audience_source_kind']=='INDEPENDENT_BOOTSTRAP' and value['audience']==world['policy']['bootstrap_audience'] and
                value['bootstrap_nomination_id']==world['nomination']['receipt_id'] and value['binding_epoch']is None and value['audience_binding_id']is None and
                value['identity_epoch']==identity['identity_epoch'] and value['privacy_epoch']==session['privacy_epoch'] and
                value['refresh_generation']==session['refresh_generation'] and value['credential_hash_key_version']==session['credential_hash_key_version'] and
                value['access_token_hash']!=value['refresh_token_hash'] and value['inactivity_seconds']==900 and
                stamp(value['hard_expires_at'])==issue+8*3600 and
                stamp(value['expires_at'])==min(issue+900,stamp(value['hard_expires_at']),stamp(value['last_activity_at'])+900) and
                t<min(stamp(value['expires_at']),stamp(value['last_activity_at'])+900,stamp(value['hard_expires_at'])))
    check('CURRENT_SESSION_RELATIONAL',session_current(session,world['now']),True)
    # ST-183 stored bootstrap stage; ACTIVE is a public projection until ST-220.
    active_before_activation=copy.deepcopy(session);active_before_activation['state']='ACTIVE'
    check('BOOTSTRAP_SESSION_ACTIVE_BEFORE_ST220_DENIED',session_current(active_before_activation,world['now']),False)
    for index,mutation in enumerate(data['session_semantic_negatives']):
        bad=copy.deepcopy(session);bad.update(mutation.get('fields',{}))
        if mutation.get('same_access_refresh'):bad['access_token_hash']=bad['refresh_token_hash']
        check('CURRENT_SESSION_SEMANTIC_DENIAL:'+str(index),session_current(bad,mutation.get('now',world['now'])),False)
    schema=read(a.root/'schemas/session.entity.schema.json')
    check('CURRENT_SESSION_13_FIELDS_REQUIRED',set(data['current_session_required_fields'])<=set(schema['required']),True)
    # Current policy/table identities and namespace inherited DTOs are checked against actual documents.
    inventory=read(a.root/'OPERATIONAL_INVENTORY.json');records={v['record']:v for v in inventory['records']}
    for name,expected in data['preserved_config_identities'].items():
        check(name+':writer',records[name]['writer'],expected['writer']);check(name+':key',records[name]['primary_key'],expected['primary_key'])
    ports=list(inventory_ports(read(a.root/'OP_INTERNAL_PORTS.json')));by={v['id']:v for v in ports}
    for id in data['native_port_ids']:
        check(id+':DTOs',all(by.get(id,{}).get(k)for k in ['request_schema','result_schema','error_schema']),True)
    # Exact approved out-FD/lock/terminal text is a source join, not a host execution claim.
    for path,tokens in data['normative_source_markers'].items():
        file=a.root/path;used.add(file);text=file.read_text()
        for token in tokens:check(path+':'+token,token in text,True)
    provenance=verify(a.root,sorted(p for p in used if p.is_relative_to(a.root)),a.source_sha,a.root/'SOURCE_MANIFEST.json')
    report=dict(source_sha=a.source_sha,status='AFFECTED_PREPARATION_NOT_FINAL_QUALIFICATION',checks=checks,peer_model_reexecution=peer_result,provenance=provenance,model_fixture_sha256=hashlib.sha256(a.fixtures.read_bytes()).hexdigest(),checker_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),runtime='NOT_RUN',SQL='NOT_RUN',crypto='NOT_RUN',host='NOT_RUN',independent_acceptance='NOT_ASSIGNED',limits='Actual schema inputs and authored finite document models only. Peer model is explicitly reexecuted, not inherited by report. Lock/UOW/UNKNOWN witnesses do not run SQL, host locks, pointer files, signatures, native commands or handlers.')
    a.output.write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(dict(checks=len(checks),mismatches=sum(not c['matched']for c in checks),peer_native_models=peer_result)))
    return bool(provenance['failures']or any(not c['matched']for c in checks))

if __name__=='__main__':raise SystemExit(main())
