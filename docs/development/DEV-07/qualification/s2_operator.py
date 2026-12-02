"""Run unchanged S2 ignored operator test on isolated loopback PG, not TLS admission."""
import argparse,hashlib,json,shutil,subprocess
from pathlib import Path
from environment import Environment
p=argparse.ArgumentParser(description=__doc__)
for name in ('repo','binary','output'):p.add_argument('--'+name,type=Path,required=True)
a=p.parse_args();repo=a.repo.resolve()
for name in ('s2_operator.py','environment.py','privacy.py'):assert Path(__file__).with_name(name).read_bytes()==(repo/'docs/development/DEV-07/qualification'/name).read_bytes()
env=Environment(a.output);r={'status':'PARTIAL','scope':'S2 operator-only real SQL/privileges; not S1 TLS/connection admission','ready':False,'source':subprocess.check_output(['git','-C',str(repo),'rev-parse','HEAD']).decode().strip(),'tree':subprocess.check_output(['git','-C',str(repo),'rev-parse','HEAD^{tree}']).decode().strip(),'native_binary_sha256':hashlib.sha256(a.binary.read_bytes()).hexdigest()}
try:
 env.start();env.sql('operator-database','CREATE DATABASE genezis_dev07_s2_disposable;')
 # Trust applies only to the privileged synthetic operator over server-local
 # loopback; no host port is exposed. Production driver/PG tests remain SCRAM/TLS.
 env.run('loopback-operator-hba',['docker','exec',env.pg,'sh','-c',"printf 'local all all trust\\nhost all postgres 127.0.0.1/32 trust\\nhost all all 0.0.0.0/0 scram-sha-256\\n' > /var/lib/postgresql/data/pg_hba.conf"])
 env.sql('reload-operator-hba','SELECT pg_reload_conf();')
 tools=env.private/'operator';tools.mkdir();shutil.copyfile(a.binary,tools/'tests');(tools/'tests').chmod(0o755);libs=tools/'libs';libs.mkdir()
 for name in ('ld-linux-x86-64.so.2','libc.so.6','libm.so.6','libgcc_s.so.1'):shutil.copyfile(Path('/lib/x86_64-linux-gnu')/name,libs/name);(libs/name).chmod(0o755)
 env.run('private-operator-copy',['docker','cp',str(tools),env.pg+':/tmp/dev07-operator'])
 raw=env.run('actual-S2-ignored',['docker','exec','--env','GENEZIS_DEV07_S2_PORT=5432',env.pg,'/tmp/dev07-operator/libs/ld-linux-x86-64.so.2','--library-path','/tmp/dev07-operator/libs','/tmp/dev07-operator/tests','--ignored','--exact','postgres::inspection::tests::real_postgres_inspection_and_phase0_semantics','--test-threads=1','--nocapture'],timeout=180)
 assert b'test result: ok. 1 passed; 0 failed; 0 ignored;'in raw
 r['status']='S2_ACTUAL_OPERATOR_TEST_COMPLETE_NOT_TLS_ADMISSION'
except Exception as error:r['failure_class']=type(error).__name__
finally:
 try:env.cleanup()
 except Exception as error:r.update(status='CLEANUP_FAILED',failure_class=type(error).__name__)
 r['steps']=env.steps;env.guard.persist(env.out/'RESULT.json',(json.dumps(r,indent=2)+'\n').encode())
print(json.dumps({'status':r['status'],'ready':False}));raise SystemExit(r['status']!='S2_ACTUAL_OPERATOR_TEST_COMPLETE_NOT_TLS_ADMISSION')
