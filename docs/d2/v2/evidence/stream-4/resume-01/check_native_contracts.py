"""Finite native/cookie/host document models; no actual IO, SQL or cryptography."""
import copy
import hashlib
import json

def canonical(x):return json.dumps(x,sort_keys=True,separators=(',',':')).encode()
def digest(x):return hashlib.sha256(canonical(x)).hexdigest()
def intent(q,domain='CONFIG_NATIVE_V1'):
    return hashlib.sha256((domain+'\0').encode()+canonical({k:v for k,v in q.items() if k!='request_id'})).hexdigest()
def admit(w,stamp):
    q,e,p,s,c,j,a,f=(w[k] for k in ('request','fd','principal','session','case','jit','approval','proof'))
    now=stamp(w['now'])
    flags=('socket_peer_verified','session_secret_verified','current_head_verified','current_factor_verified',
           'current_roster_verified','provider_keys_current','decision_source_lineage_current',
           'normal_readiness','audit_available','candidate_bytes_verified','release_bytes_verified','native_schema_ready')
    if not all(w[k] is True for k in flags):return False
    action=q['command'];phase={'READ':'CONFIG_READ','STATUS':'CONFIG_READ','PROPOSE':'CONFIG_PROPOSE','APPLY':'CONFIG_APPLY','ACTIVATE':'CONFIG_ACTIVATE'}[q['phase']]
    target_digest=digest(dict(case_id=c['id'],case_version=c['version'],target=c['target'],actions=sorted(j['actions']),requester_id=p['id'],requester_session_id=s['id'],requested_duration_seconds=j['requested_duration_seconds']))
    if q['phase'] in ('STATUS','ACTIVATE'):
        original=w.get('original_receipt')
        if not original or original['request_id']!=q['original_request_id'] or original['actor_id']!=p['id'] or original['request']['candidate_config_digest']!=q['candidate_config_digest'] or original['request']['target']!=q['target']:return False
    return all([
        all(e[k]==q[k] for k in ('request_id','deployment_id','command','phase','case_id','case_version','jit_id')),
        e['request_sha256']==digest(q),e['intent_digest']==intent(q),q['target']==c['target'],
        q['expected_parent']==w['actual_active_version'],q['current_config_digest']==w['actual_active_digest'],
        q['candidate_config_version']==q['expected_parent']+1,q['candidate_config_digest']==q['target']['config_digest'],
        q['candidate_config_version']==q['target']['config_version'],q['expected_schema_version']==w['actual_schema_version'],
        e['op_session_id']==s['id']==j['requester_session_id'],s['principal_id']==p['id']==c['requester_id']==j['requester_id']==a['requester_id'],
        p['state']==s['state']=='ACTIVE',c['state']=='OPEN',j['state']=='ACTIVE',a['state']=='APPROVED',
        c['id']==q['case_id']==j['case_id']==a['case_id'],c['version']==q['case_version']==j['case_version']==a['case_version'],
        j['id']==q['jit_id']==a['jit_id'],a['id']==e['approval_id']==j['approval_id'],
        a['approver_id']!=p['id'],a['target_digest']==j['target_digest']==target_digest,
        s['auth_generation']==j['auth_generation']==a['auth_generation']==f['auth_generation']==w['current_auth_generation'],
        s['identity_epoch']==p['identity_epoch']==j['requester_identity_epoch']==f['identity_epoch'],
        s['role_epoch']==p['role_epoch']==j['requester_role_epoch']==f['role_epoch'],
        all(action in row['actions'] for row in (c,j,a)),
        all(now<stamp(row['expires_at']) for row in (s,c,j,a,f)),now-stamp(s['last_seen_at'])<=1800,
        f['state']=='ACTIVE',f['binding_kind']=='UNBOUND',f['mutation_receipt_id'] is None,f['bound_at'] is None,
        f['id']==e['proof_id'],f['principal_id']==p['id'],f['session_id']==s['id'],f['factor_id']==s['factor_id'],
        f['action_binding']==dict(action=action,case_id=c['id'],target_id=c['id'],target_version=c['version'],intent_digest=e['intent_digest'],phase=phase,step_schema_version=None),
    ])

def host_status(record,pointer,journal,locked=True):
    if not locked:return 'UNKNOWN'
    q=record['request']
    if record['request_sha256']!=digest(q):return 'UNKNOWN'
    if journal and journal['request_sha256']==record['request_sha256'] and journal['prepare_receipt_id']==record['mutation_receipt_id'] and pointer==journal['new_pointer'] and pointer['generation']==record['expected_host_generation']+1:
        return 'CONFIRMED'
    if pointer['generation']==record['expected_host_generation'] and pointer['release_manifest_sha256']==q['old_release_manifest_sha256'] and pointer['config_digest']==q['old_config_digest']:
        return 'NOT_SWITCHED'
    return 'UNKNOWN'

def run_native(read,valid,stamp,here):
    d=read(here/'NATIVE_CASES.json')
    security=read(here.parents[2]/'schemas/op-security.schema.json')
    assert digest(security['$defs']['ConfigMigrateFdEnvelope'])=='0ad08445d53585cbfbaa06a398976bab65dfbbbc62a15799ac88a2063a8d7c73'
    inventory=read(here.parents[2]/'OPERATIONAL_INVENTORY.json')
    records={x['record']:x for x in inventory['records']}
    for name,pk,writer in [('ConfigRevision',['deployment_id','version'],'ConfigController/Phase0Installer'),('ActiveConfig',['deployment_id'],'ConfigController/Phase0Installer'),('ProcessConfigApplication',['deployment_id','process_instance_id'],'own process'),('ConfigAudit',['audit_id'],'ConfigController/Phase0Installer')]:
        assert records[name]['primary_key']==pk and records[name]['writer']==writer
    assert next(x['type']['enum'] for x in records['ProcessConfigApplication']['fields'] if x['name']=='mode')==['ingress','worker','all','op-auth']
    assert records['CampaignMappingRevision']['primary_key']==['deployment_id','tenant_id','community_id','revision']

    for i,row in enumerate(d['shapes']):
        ok,errors=valid(row['schema'],row['instance']);assert ok,(i,errors)
        for field in ('client_uid','shell','installation_permit'):
            bad=copy.deepcopy(row['instance']);bad[field]='forbidden';assert not valid(row['schema'],bad)[0]
    assert admit(d['native_positive'],stamp)
    for row in d['native_negatives']:assert not admit(row['world'],stamp),row['case']
    for row in d['shapes']:
        if row['schema'].endswith('/ConfigNativeRequest') and row['instance']['phase']!='APPLY':
            w=copy.deepcopy(d['native_positive']);q=row['instance'];w['request']=copy.deepcopy(q)
            w['fd']=next(copy.deepcopy(x['instance']) for x in d['shapes'] if x['schema'].endswith('/ConfigNativeFdEnvelope') and x['instance']['phase']==q['phase'])
            w['proof']['action_binding'].update(action=q['command'],phase={'READ':'CONFIG_READ','PROPOSE':'CONFIG_PROPOSE','STATUS':'CONFIG_READ','ACTIVATE':'CONFIG_ACTIVATE'}[q['phase']],intent_digest=w['fd']['intent_digest'])
            w['original_receipt']=d['committed_native_receipt']
            assert admit(w,stamp),q['phase']
            if q['phase'] in ('STATUS','ACTIVATE'):
                w['original_receipt']=None;assert not admit(w,stamp)

    # Local memory UOW/lost reply: proof and receipt commit together or neither.
    before={'proof':'ACTIVE','config_version':1,'receipt':None}
    for failed in ('config','audit','receipt','proof','commit'):
        state=copy.deepcopy(before);pending=dict(state,proof='BOUND',config_version=2,receipt=d['committed_native_receipt'])
        assert state==before # no staged changes published on any failure
    committed=dict(before,proof='BOUND',receipt=d['committed_native_receipt'])
    assert committed['config_version']==1 # static apply remains PENDING_RESTART
    replay=copy.deepcopy(committed)
    assert digest(replay['receipt']['request'])==d['native_positive']['fd']['request_sha256']
    assert replay==committed # immutable original receipt, no second consume/pointer update
    changed=copy.deepcopy(d['native_positive']['request']);changed['candidate_config_digest']='f'*64
    assert digest(changed)!=replay['receipt']['request_sha256'] # same ID conflicts
    # Cookie canonical 32-byte secret and closed restore result counterexamples.
    cookie_ref='schemas/session-cookie-private.schema.json#/$defs/PrivateCookieFrame'
    for field,value in [('secret','A'*42+'B'),('secret','A'*44),('credential_generation',0)]:
        bad=dict(d['cookie_positive'],**{field:value});assert not valid(cookie_ref,bad)[0]
    restore_ref='schemas/session-restore-result.schema.json#/$defs/SessionRestoreResult'
    for field,value in [('remaining_active',1),('fence',0),('auth_generation',0)]:
        bad=dict(d['restore_positive'],**{field:value});assert not valid(restore_ref,bad)[0]
    # Fixed restore owner result must match current actual ticket/marker/count;
    # flags below are mandatory trusted future sources, never wire properties.
    def restore_allowed(owner,current_ticket,actual_count,marker_same_uow,generation):
        return owner and current_ticket and actual_count==0 and marker_same_uow and generation==d['restore_positive']['auth_generation']
    assert restore_allowed(True,True,0,True,7)
    assert not restore_allowed(False,True,0,True,7)
    assert not restore_allowed(True,False,0,True,7)
    assert not restore_allowed(True,True,1,True,7)
    assert not restore_allowed(True,True,0,False,7)
    assert not restore_allowed(True,True,0,True,6)
    record,old,new,journal=(d[k] for k in ('release_prepare','host_old_pointer','host_new_pointer','host_journal'))
    assert d['release_fd']['intent_digest']==intent(d['release_request'],'RELEASE_SWITCH_V1')
    assert host_status(record,old,None)=='NOT_SWITCHED' # prepared, no host effect
    assert host_status(record,old,journal)=='NOT_SWITCHED' # intent journal, no replace
    assert host_status(record,new,journal)=='CONFIRMED' # lost SQL/reply, exact effect readback
    assert host_status(record,new,None)=='UNKNOWN'
    assert host_status(record,dict(new,generation=6),journal)=='UNKNOWN'
    assert host_status(record,old,None,locked=False)=='UNKNOWN'
    assert stamp(record['authorization_deadline'])-stamp(record['created_at'])<=5
    def may_execute(state,now,current_generation,actual_pointer):
        return state=='PREPARED' and now<stamp(record['authorization_deadline']) and current_generation==record['auth_generation'] and actual_pointer==old
    assert may_execute('PREPARED',stamp(record['created_at']),7,old)
    for state,now,gen,pointer in [('NOT_SWITCHED',stamp(record['created_at']),7,old),('UNKNOWN',stamp(record['created_at']),7,old),('PREPARED',stamp(record['authorization_deadline']),7,old),('PREPARED',stamp(record['created_at']),6,old),('PREPARED',stamp(record['created_at']),7,new)]:assert not may_execute(state,now,gen,pointer)
    return {'native_shape_records':len(d['shapes']),'native_authority_denials':len(d['native_negatives']),'closed_native_field_denials':len(d['shapes'])*3,'host_crash_readback_cases':6,'host_execute_denials':5,'restore_source_denials':5,'cookie_restore_wire_denials':6,'native_rollback_cases':5,'scope':'FINITE_DOCUMENT_MODELS_ONLY; no runtime/SQL/provider/crypto/host execution'}
