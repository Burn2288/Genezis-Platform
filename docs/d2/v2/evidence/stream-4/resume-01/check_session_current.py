"""Affected-only current Session/bootstrap record check; no runtime/crypto/SQL."""
import argparse,copy,hashlib,json,subprocess,sys,importlib.metadata
from pathlib import Path
import check_security_contracts as core

def main():
    args=argparse.ArgumentParser();args.add_argument('--source-sha',default='WORKTREE_PREVIEW');a=args.parse_args()
    core.USED.add(Path(__file__).resolve());core.USED.add(Path(core.__file__).resolve())
    dependency_evidence=core.read(core.HERE/'CURRENT_SESSION_DEPENDENCIES.json')
    prior=core.read(core.HERE/'FINITE_CHECK_REPORT.json')
    for name,entry in prior['dependencies'].items():
        dist=importlib.metadata.distribution(name);assert dist.version==entry['version']
        for path,h in entry['files_sha256'].items():assert hashlib.sha256(dist.locate_file(path).read_bytes()).hexdigest()==h
    d=core.read(core.HERE/'FINITE_CASES.json');n=0
    for row in d['bootstrap_records']:
        ok,errors=core.valid(row['schema'],row['instance']);assert ok,errors;n+=1
    w=d['bootstrap_positive'];assert core.bootstrap(w)
    for row in d['bootstrap_negative_models']:assert not core.bootstrap(row['world']),row['case']
    session=w['output_records'][3];identity=w['output_records'][0]
    def current(s,now,identity_epoch=1,binding=None,purpose='BOOTSTRAP_RESTRICTED',generation=1):
        issue=core.stamp(s['created_at']);t=core.stamp(now)
        return all([s['state']=='BOOTSTRAP',s['purpose']==purpose,s['subject_id']==identity['id']==s['global_owner_id'],s['tenant_id'] is None,s['scope_kind']=='GLOBAL_OWNER',s['authority_class']=='BOOTSTRAP',s['inactivity_seconds']==900,s['identity_epoch']==s['privacy_epoch']==identity_epoch,s['audience_source_kind']=='INDEPENDENT_BOOTSTRAP',s['audience']==w['policy']['bootstrap_audience'],s['bootstrap_nomination_id']==w['nomination']['receipt_id'],s['binding_epoch'] is None,s['audience_binding_id'] is binding is None,s['credential_hash_key_version']==1,s['refresh_generation']==generation,s['access_token_hash']!=s['refresh_token_hash'],core.stamp(s['hard_expires_at'])==issue+8*3600,core.stamp(s['expires_at'])==min(issue+900,core.stamp(s['hard_expires_at']),core.stamp(s['last_activity_at'])+900),t<core.stamp(s['expires_at']),t<core.stamp(s['last_activity_at'])+900,t<core.stamp(s['hard_expires_at'])])
    assert current(session,w['now'])
    assert current(session,'2026-11-29T12:05:00Z') # authenticated, nomination is expired
    later=copy.deepcopy(w);later['now']='2026-11-29T12:05:00Z';assert not core.bootstrap(later)
    denied=0
    for k,v in [('state','REVOKED'),('purpose','STANDARD'),('authority_class','MEMBER'),('inactivity_seconds',86400),('identity_epoch',2),('privacy_epoch',2),('refresh_generation',2),('audience','foreign'),('audience_source_kind','BOT_BINDING'),('audience_binding_id','invented-bot'),('binding_epoch',1),('hard_expires_at','2026-11-30T20:00:00Z'),('access_token_hash',session['refresh_token_hash'])]:
        bad=dict(session,**{k:v});assert not current(bad,w['now']),k;denied+=1
    assert not current(session,'2026-11-29T12:15:00Z');denied+=1
    ref='schemas/session.entity.schema.json'
    for k in ('last_activity_at','hard_expires_at','inactivity_seconds','authority_class','access_token_hash','refresh_token_hash','credential_hash_key_version','refresh_generation','identity_epoch','binding_epoch','privacy_epoch','audience_source_kind','audience_binding_id'):
        bad=dict(session);bad.pop(k);assert not core.valid(ref,bad)[0],k
    for path in ('schemas/common.schema.json','schemas/session.entity.schema.json','12_AUTH_PRIVACY.md','OP_INTEGRATION.md','OP_S3_DELTA.md'):
        core.USED.add(core.ROOT/path)
    hashes={str(p.relative_to(core.ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(core.USED)}
    if a.source_sha!='WORKTREE_PREVIEW':
        for p in core.USED:
            raw=subprocess.check_output(['git','show',a.source_sha+':'+str(p.relative_to(core.ROOT.parents[2]))],cwd=core.ROOT)
            assert raw==p.read_bytes(),str(p)
    print(json.dumps({'source_sha':a.source_sha,'scope':'AFFECTED_BOOTSTRAP_FULL_RECORDS_AND_CURRENT_SESSION_ONLY','achieved_level':'NONE','runtime':'NOT_RUN','SQL':'NOT_RUN','crypto':'NOT_RUN; hashes are synthetic placeholders, not verified HMAC','bootstrap_full_records':n,'bootstrap_denials':len(d['bootstrap_negative_models']),'session_semantic_denials':denied,'missing_required_field_denials':13,'current_writer_source':'110ad669ccc18c992d1ff87a97052574f197bb06:INTERNAL_PROTOCOLS/IP-session.write.v1','dependencies':prior['dependencies'],'dependency_snapshot_verified':True,'input_sha256':hashes,'python':sys.version,'python_executable_sha256':hashlib.sha256(Path(sys.executable).read_bytes()).hexdigest()},indent=2))
if __name__=='__main__':main()
