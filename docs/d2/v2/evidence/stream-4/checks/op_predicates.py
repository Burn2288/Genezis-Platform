"""Finite documentary models; no service, SQL or cryptographic implementation."""
import hashlib,json
from datetime import datetime
H=lambda x:hashlib.sha256(json.dumps(x,sort_keys=True,separators=(",", ":")).encode()).hexdigest()
def T(s):return datetime.fromisoformat(s.replace('Z','+00:00'))
def login_pred(x):
 roster=bundle['roster'][0];key=provider['keys'][0]
 return all([x['issuer_id']==provider['issuer_id'],x['issuer_epoch']==provider['issuer_epoch'],x['signature']['key_id']==key['key_id'],x['subject']==roster['subject'],x['fingerprint']==roster['credentials'][0]['fingerprint'],x['credential_epoch']==roster['credentials'][0]['credential_epoch'],x['challenge_id']==challenge['id'],x['nonce']==challenge['nonce'],x['purpose']=='LOGIN',x['audience']==provider['audience'],x['deployment_id']==bundle['deployment_id'],x['rp_id']==provider['rp_id'],x['origin']==provider['expected_origin'],x['method']=='FIDO2',x['uv'] is True,T(x['issued_at'])<=now<T(x['expires_at']),0<=(now-T(x['auth_time'])).total_seconds()<=60,0<(T(x['expires_at'])-T(x['issued_at'])).total_seconds()<=60])

def allowed(w):
 h=w['current_head'];a=w['approval'];j=w['jit'];c=w['case'];p=w['proof'];f=w['frame'];u=w['requester'];au=w['authorizer'];ss=w['requester_session'];aas=w['authorizer_session']
 if not h:return False
 checks=[w['session_authenticated_by_private_secret'],not w['provider_key_revoked'],w['verified_release_and_plan'],u['id']!=au['id'],a['approver_id']==au['id'],a['requester_id']==u['id'],au['roster_id']!=u['roster_id'],ss['principal_id']==u['id'],aas['principal_id']==au['id'],ss['id']==j['requester_session_id']==f['op_session_id']==p['session_id'],aas['id']==a['approver_session_id'],c['requester_id']==u['id'],j['requester_id']==u['id'],j['case_id']==a['case_id']==c['id']==f['case_id'],a['jit_id']==j['id']==f['jit_id'],j['approval_id']==a['id']==f['approval_id'],f['proof_id']==p['id'],c['state']=='OPEN',j['state']=='ACTIVE',a['state']=='APPROVED',p['state']=='ACTIVE',p['binding_kind']=='UNBOUND',p['mutation_receipt_id'] is None,'ConfigMigrate' in j['actions'] and set(j['actions'])<=set(c['actions']) and j['actions']==a['actions'],c['version']==j['case_version']==a['case_version']==f['case_version'],c['target']==f['target'],j['target_digest']==a['target_digest'],w['current_schema_version']==f['expected_schema_version'],f['step_target_version']==f['expected_schema_version']+1,p['action_binding']['intent_digest']==f['intent_digest'],p['action_binding']['target_version']==c['version'],p['action_binding']['phase']==f['phase']]
 checks += [ss['state']=='ACTIVE',aas['state']=='ACTIVE',u['state']=='ACTIVE',au['state']=='ACTIVE']
 for x in [ss,aas,c,j,a,p]:checks.append(T(x['expires_at'])>T(now))
 for x in [ss,j,a,p]:checks.append(x['auth_generation']==h['auth_generation'])
 checks += [ss['identity_epoch']==j['requester_identity_epoch']==w['current_requester_identity_epoch'],ss['role_epoch']==j['requester_role_epoch']==w['current_requester_role_epoch'],aas['identity_epoch']==a['approver_identity_epoch']==w['current_authorizer_identity_epoch'],aas['role_epoch']==a['approver_role_epoch']==w['current_authorizer_role_epoch']]
 checks.append(j['target_digest']==H({k:j[k] for k in ['case_id','case_version','actions','requester_id','requester_session_id','requested_duration_seconds']}|{'target':c['target']}))
 checks.append(f['intent_digest']==H({k:f[k] for k in ['command','phase','deployment_id','case_id','case_version','jit_id','target','expected_schema_version','step_target_version']}))
 return all(checks)
