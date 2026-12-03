"""Targeted production startup on S5 disposable PG16.8; no full qualification."""
import argparse,hashlib,json,os,re,shutil,subprocess,sys,time
from datetime import datetime,timedelta,timezone
from pathlib import Path
import rfc8785
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[4]
sys.path.insert(0,str(ROOT/'docs/development/DEV-07/qualification'))
from environment import Environment,IMAGE
p=argparse.ArgumentParser();p.add_argument('--output',type=Path,required=True);p.add_argument('--probe',type=Path,required=True);p.add_argument('--core',type=Path,required=True);a=p.parse_args()
env=Environment(a.output);result={'status':'NOT_RUN','source':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT).decode().strip(),'tree':subprocess.check_output(['git','rev-parse','HEAD^{tree}'],cwd=ROOT).decode().strip(),'cases':[],'ready':False}
mounts={'release':'/opt/genezis/release','context':'/etc/genezis/release-verifier','registry':'/etc/genezis/release-trust','input':'/inputs','secrets':'/run/genezis-s5/secrets','tools':'/tools'}
try:
 env.run('pull',['docker','pull',IMAGE],timeout=180);env.start()
 env.sql('runtime-grants','REVOKE ALL ON DATABASE synthetic FROM PUBLIC; GRANT CONNECT ON DATABASE synthetic TO fixture_actor; REVOKE ALL ON SCHEMA public FROM PUBLIC; GRANT USAGE ON SCHEMA public TO fixture_actor;')
 now=datetime.now(timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
 env.run('synthetic-release-material',[sys.executable,str(ROOT/'docs/development/DEV-05/fixtures/generate.py'),'--output',str(env.private/'material'),'--utc',now])
 v=json.loads((env.private/'material/material.json').read_text())['variants']['initial']
 # Explicit isolated fixture binds the ACTUAL literal S2 phase0 bytes. This is
 # admin setup, not a product installer/permit or migration execution claim.
 phase0=(ROOT/'migrations/phase0.sql').read_bytes();digest=lambda b:hashlib.sha256(b).hexdigest()
 phase0_sha=digest(phase0);v['files']['migrations/phase0.sql']=phase0.hex()
 manifest=json.loads(bytes.fromhex(v['files']['release.json']));manifest['phase0_checksum']=phase0_sha
 for row in manifest['files']:
  if row['path']=='migrations/phase0.sql':row.update(sha256=phase0_sha,bytes=len(phase0))
 manifest_bytes=rfc8785.dumps(manifest);v['files']['release.json']=manifest_bytes.hex()
 fixture_signer=Ed25519PrivateKey.from_private_bytes(hashlib.sha256(b'GENEZIS DEV05 S5 PUBLIC SYNTHETIC SEED NEVER PRODUCTION').digest())
 import base64
 for field in ['authorization_hex','expired_authorization_hex']:
  document=json.loads(bytes.fromhex(v[field]));document.pop('signature');document.update(phase0_checksum=phase0_sha,release_manifest_sha256=digest(manifest_bytes))
  document['signature']=base64.urlsafe_b64encode(fixture_signer.sign(rfc8785.dumps(document))).rstrip(b'=').decode();v[field]=rfc8785.dumps(document).hex()
 result['phase0_artifact_sha256']=phase0_sha
 result['fixture_scope']='Literal phase0 explicitly executed by isolated admin; APPLIED ledger rows are conditional synthetic history, not migration SQL/authorized installation evidence.'

 staging=env.private/'staging';staging.mkdir()
 for key in mounts:(staging/key).mkdir()
 for path,body in v['files'].items():
  f=staging/'release'/path;f.parent.mkdir(parents=True,exist_ok=True);f.write_bytes(bytes.fromhex(body))
 (staging/'registry/registry.json').write_bytes(bytes.fromhex(v['registry_hex']))
 (staging/'input/authorization.json').write_bytes(bytes.fromhex(v['authorization_hex']))
 (staging/'input/expired.json').write_bytes(bytes.fromhex(v['expired_authorization_hex']))
 shutil.copyfile(env.private/'ca.pem',staging/'input/ca.pem')
 config=json.loads((ROOT/'docs/development/DEV-06/fixtures/synthetic.json').read_text());config['deployment_id']=v['context_template']['deployment_id'];config['secrets_root']=mounts['secrets']
 dsn='postgresql://fixture_actor:'+env.password+'@dev07-pg:5432/synthetic';env.guard.register(dsn)
 for field,ref in config.items():
  if not field.endswith('_ref'):continue
  key,version=ref.removeprefix('file:///').split('?version=');f=staging/'secrets'/key/version;f.parent.mkdir(parents=True,exist_ok=True);f.write_text(dsn)
 for version,value in [('2',dsn.replace(env.password,'DEV07_PRIVATE_wrong_credential')),('3',dsn.replace(':5432/',':6543/'))]:
  env.guard.register(value);(staging/'secrets/database'/version).write_text(value)
 for name,delta in [('config',{}),('mismatch',{'deployment_id':'s4-other-deployment'}),('bad',{'database_ref':'file:///database?version=2'}),('unavailable',{'database_ref':'file:///database?version=3'})]:
  (staging/('input/'+name+'.json')).write_text(json.dumps(dict(config,**delta)))
 shutil.copyfile(a.probe,staging/'tools/startup-probe');shutil.copyfile(a.core,staging/'tools/core')
 libs=staging/'tools/runtime-libs';libs.mkdir();abi={}
 for binary in [a.probe,a.core]:
  output=subprocess.check_output(['ldd',str(binary)]).decode()
  for path in re.findall(r'(/[^^\s()]+)',output):
   f=Path(path)
   if f.is_file():shutil.copyfile(f,libs/f.name);abi[f.name]=hashlib.sha256(f.read_bytes()).hexdigest()
 result['abi_sha256']=abi
 volumes={k:env.volume('startup-'+k) for k in mounts}
 mountargs=[]
 for k,dest in mounts.items():mountargs+=['--mount','type=volume,src='+volumes[k]+',dst='+dest]
 setup=['docker','run','--rm','--network','none','--user','0:0','--mount','type=bind,src='+str(staging)+',dst=/staging,readonly',*mountargs,'--entrypoint','sh',IMAGE,'-ec']
 script='\n'.join('cp -a /staging/'+k+'/. '+d+'/' for k,d in mounts.items())
 script+='\nchmod 755 /tools/startup-probe /tools/core /tools/runtime-libs/ld-linux-x86-64.so.2; chown -R 0:0 /opt/genezis/release /etc/genezis /inputs /tools; chmod 755 /opt/genezis/release /etc/genezis /etc/genezis/release-verifier /etc/genezis/release-trust /inputs /tools; chmod 600 /etc/genezis/release-trust/registry.json; chown -R 10001:10001 /run/genezis-s5/secrets; find /run/genezis-s5/secrets -type d -exec chmod 700 {} +; find /run/genezis-s5/secrets -type f -exec chmod 600 {} +; stat -c "%d %i" /opt/genezis/release'
 identity=env.run('startup-custody',setup+[script]).decode().strip().split();assert len(identity)==2
 context=dict(v['context_template'],release_root_dev=int(identity[0]),release_root_ino=int(identity[1]))
 def refresh():
  current=datetime.now(timezone.utc).replace(microsecond=0);context['authoritative_utc']=current.strftime('%Y-%m-%dT%H:%M:%SZ');context['authoritative_until_utc']=(current+timedelta(seconds=30)).strftime('%Y-%m-%dT%H:%M:%SZ')
  (staging/'context/context.json').write_text(json.dumps(context))
  env.run('refresh-context-'+str(len(result['cases'])),setup+['cp /staging/context/context.json /etc/genezis/release-verifier/context.json; chown 0:0 /etc/genezis/release-verifier/context.json; chmod 600 /etc/genezis/release-verifier/context.json'])
 readonly=[]
 for k,dest in mounts.items():readonly+=['--mount','type=volume,src='+volumes[k]+',dst='+dest+',readonly']
 command=['docker','run','--rm','--network',env.network,'--read-only','--cap-drop','ALL','--cap-add','DAC_OVERRIDE','--user','0:0',*readonly,'--entrypoint','/tools/runtime-libs/ld-linux-x86-64.so.2',IMAGE,'--library-path','/tools/runtime-libs']
 def invoke(id,args,expected=(0,)):
  name=env.run_id+'-native-'+id;env.containers.append(name)
  cmd=command[:3]+['--name',name,'--label','genezis.dev07.run='+env.run_id]+command[3:]
  return env.run(id,cmd+args,expected=expected,timeout=45)
 for case in ['schema_zero','mismatch','wrong_manifest','expired','bad_credential','unavailable','no_policy','root_history']:
  refresh();out=invoke('startup-'+case,['/tools/startup-probe',case])
  assert ('case='+case+';').encode() in out and b'ready=false' in out;result['cases'].append({'id':case,'exit':0,'observed':out.decode().strip()})
 refresh();serve=['/tools/core','serve','--mode','all','--config','/inputs/config.json','--release','/opt/genezis/release/release.json','--release-authorization','/inputs/authorization.json','--release-trust','/etc/genezis/release-trust/registry.json']
 invoke('actual-serve-no-provisioning',serve,expected=(69,));result['cases'].append({'id':'actual_serve_unavailable_provisioning','exit':69,'ready':False})
 before=env.sql('no-implicit-ddl',"SELECT count(*) FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND c.relkind IN ('r','p');")
 assert before.strip()==b'0';result['no_tables_before_explicit_fixture_ddl']=True
 env.sql('explicit-isolated-phase0',phase0)
 quote=lambda s:"'"+s.replace("'","''")+"'"
 deployment=quote(v['context_template']['deployment_id']);release_id=quote(manifest['release_id'])
 env.sql('explicit-isolated-marker',"INSERT INTO bootstrap_metadata(deployment_id,phase0_checksum,state,version,created_at) VALUES("+deployment+",'"+phase0_sha+"','READY',1,clock_timestamp()); GRANT SELECT ON ALL TABLES IN SCHEMA public TO fixture_actor;")
 for sequence in [1,2]:
  checksum=digest(bytes.fromhex(v['files']['migrations/'+str(sequence)+'_synthetic.sql']))
  # Sequential, nonoverlapping conditional history; no fabricated age policy.
  start_seconds=(3-sequence)*2+2;finish_seconds=start_seconds-1
  env.sql('conditional-applied-ledger-'+str(sequence),"INSERT INTO schema_migrations(version,checksum,release_id,started_at,finished_at,status) VALUES("+str(sequence)+",'"+checksum+"',"+release_id+",clock_timestamp()-interval '"+str(start_seconds)+" seconds',clock_timestamp()-interval '"+str(finish_seconds)+" seconds','APPLIED');")
 refresh();out=invoke('startup-compatible',['/tools/startup-probe','compatible']);assert b'PrerequisitesVerified' in out;result['cases'].append({'id':'compatible','exit':0,'observed':out.decode().strip()})
 env.sql('explicit-in-progress',"UPDATE schema_migrations SET status='IN_PROGRESS',finished_at=NULL WHERE version=2; UPDATE bootstrap_metadata SET state='MIGRATING';")
 refresh();out=invoke('startup-in-progress',['/tools/startup-probe','in_progress']);result['cases'].append({'id':'in_progress','exit':0,'observed':out.decode().strip()})
 env.sql('explicit-drift',"UPDATE schema_migrations SET status='APPLIED',finished_at=clock_timestamp() WHERE version=2; UPDATE bootstrap_metadata SET state='READY'; UPDATE schema_migrations SET checksum='"+'b'*64+"' WHERE version=1;")
 refresh();out=invoke('startup-checksum-drift',['/tools/startup-probe','checksum_drift']);result['cases'].append({'id':'checksum_drift','exit':0,'observed':out.decode().strip()})
 count=env.sql('post-startup-no-implicit-ddl',"SELECT count(*) FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND c.relkind IN ('r','p');")
 assert count.strip()==b'8';result['literal_phase0_table_count']=8;result['status']='TARGETED_REAL_STARTUP_COMPLETE_NOT_FULL_QUALIFICATION'
except Exception as error:
 result['failure_class']=type(error).__name__;raise
finally:
 env.cleanup();result['steps']=env.steps;env.guard.persist(a.output/'RESULT.json',(json.dumps(result,indent=2)+'\n').encode())
print(json.dumps({'status':result['status'],'cases':len(result['cases']),'ready':False}))
