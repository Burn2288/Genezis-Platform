#!/usr/bin/env python3
"""External engineering probes; does not modify candidate or launch an auditor."""
import argparse,pathlib,tempfile,subprocess,os,json,shutil,hashlib,time
from privacy import fixture_values, check_output
p=argparse.ArgumentParser();p.add_argument('--source',required=True);p.add_argument('--output',required=True);p.add_argument('--cargo',default='cargo');a=p.parse_args()
x=pathlib.Path(a.source).resolve();out=pathlib.Path(a.output).resolve();out.mkdir(parents=True,exist_ok=False)
probe=pathlib.Path(__file__).resolve().parent
sha='ec2534650b3b61b9c6fa7c281153ac7987bee980';tree='c7b66b4970b93c7e907778cf18e05d4d1dd427c1'
def git(*args):return subprocess.check_output(['git','-C',str(x),*args],text=True).strip()
assert git('rev-parse','HEAD')==sha;assert git('rev-parse','HEAD^{tree}')==tree;assert not git('status','--porcelain')
work=pathlib.Path(tempfile.mkdtemp(prefix='closure-contract-probes-'));shutil.copytree(probe/'src',work/'src');shutil.copyfile(probe/'build.rs',work/'build.rs');shutil.copyfile(x/'Cargo.lock',work/'Cargo.lock')
(work/'Cargo.toml').write_text('[package]\nname="closure-contract-probes"\nversion="0.0.0"\nedition="2024"\n[dependencies]\ngenezis-runtime={path='+json.dumps(str(x/'crates/runtime'))+'}\ngenezis-contracts={path='+json.dumps(str(x/'crates/contracts'))+'}\nserde_json="=1.0.139"\n')
env=os.environ.copy();env['X6_ROOT']=str(x);env['CARGO_TARGET_DIR']=str(work/'target')
commands=[]
forbidden=fixture_values(probe/"src/main.rs",probe/"setup.sh")
def run(name,argv):
 start=time.time();r=subprocess.run(argv,env=env,cwd=work,capture_output=True)
 check_output((r.stdout,r.stderr),forbidden)  # check BOTH streams before saving either
 (out/(name+'.stdout')).write_bytes(r.stdout);(out/(name+'.stderr')).write_bytes(r.stderr)
 commands.append({'id':name,'argv':argv,'exit':r.returncode,'seconds':round(time.time()-start,3)})
 assert r.returncode==0, 'Probe command failed; guarded evidence contains diagnostics'

run('build',[a.cargo,'build','--offline']);run('public',[str(work/'target/debug/closure-contract-probes')]);run('snapshot',[a.cargo,'test','--locked','--offline','probe_','--','--nocapture'])
context=work/'docker';context.mkdir();shutil.copyfile(work/'target/debug/closure-contract-probes',context/'probe')
shutil.copyfile(probe/'setup.sh',context/'setup.sh')
(context/'Dockerfile').write_text('FROM debian:bookworm-slim\nCOPY probe /probe\nCOPY setup.sh /setup.sh\nRUN sh /setup.sh\nENTRYPOINT ["/probe","real-secrets"]\n')
run('docker-build',['docker','build','-t','genezis-closure-s3-probes',str(context)])
run('real-secrets',['docker','run','--rm','--network=none','--tmpfs','/tmp','genezis-closure-s3-probes'])
run('value-diagnostics',['docker','run','--rm','--network=none','--user=10001:10001','--entrypoint','/probe','genezis-closure-s3-probes','value-diagnostics'])
shutil.copyfile(work/'Cargo.lock',out/'Cargo.lock');shutil.copyfile(work/'Cargo.toml',out/'Cargo.toml');shutil.copyfile(context/'Dockerfile',out/'Dockerfile')
report={'source':sha,'tree':tree,'commands':commands,'status':'ENGINEERING_PROBES_COMPLETE','not_audit2':True,'harness':str(work),'artifacts':{p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in out.iterdir()}}
(out/'RESULT.json').write_text(json.dumps(report,indent=2)+'\n')
print(json.dumps(report,indent=2))
