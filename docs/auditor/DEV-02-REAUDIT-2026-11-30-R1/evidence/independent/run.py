"""Independent finite UTC re-audit, outside the unchanged candidate workspace."""
import argparse, hashlib, json, os, subprocess
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__)
for k in ['work','replay','toolchain']:p.add_argument('--'+k,type=Path,required=True)
a=p.parse_args();w=a.work.resolve();replay=a.replay.resolve();tc=a.toolchain.resolve()
source=replay/'regression/source';target=replay/'regression/target/release/deps';logs=w/'logs';logs.mkdir(exist_ok=True)
fixtures=source/'docs/development/DEV-02/CORRECTION-R1/fixtures'
env=dict(os.environ,CARGO_HOME=str(tc/'cargo'),RUSTUP_HOME=str(tc/'rustup'))
steps=[]
def sha(b):return hashlib.sha256(b).hexdigest()
def run(name,argv,data=None):
 r=subprocess.run(list(map(str,argv)),input=data,capture_output=True,cwd=w,env=env,timeout=120)
 for stream,b in [('stdout',r.stdout),('stderr',r.stderr)]:(logs/(name+'.'+stream+'.txt')).write_bytes(b)
 steps.append({'id':name,'argv':list(map(str,argv)),'exit':r.returncode,'stdout_sha256':sha(r.stdout),'stderr_sha256':sha(r.stderr)})
 assert r.returncode==0,(name,r.stderr.decode(errors='replace'))
 return r.stdout
run('generate',['node',w/'generate.mjs',w,fixtures,source])
run('openssl_verify',['openssl','pkeyutl','-verify','-pubin','-inkey',w/'public.der','-keyform','DER','-rawin','-in',w/'canonical_payload.json','-sigfile',w/'signature.bin'])
probe=w/'probe.rs';probe.write_bytes((fixtures/'probe.rs').read_bytes())
argv=[tc/'cargo/bin/rustc','+1.85.0','--edition=2024',probe,'-L','dependency='+str(target),'-o',w/'probe']
libraries={}
for name in ['genezis_runtime','serde_json']:
 files=list(target.glob('lib'+name+'-*.rlib'));assert len(files)==1
 libraries[name]=sha(files[0].read_bytes());argv+=['--extern',name+'='+str(files[0])]
run('compile',argv)
raw=(w/'cases.jsonl').read_bytes();output=run('execute',[w/'probe'],raw)
rows=[json.loads(line)for line in output.splitlines()];mismatch=[r for r in rows if not r['matched']]
assert len(rows)==106
result={'status':'PASS' if not mismatch else 'CHANGES_REQUIRED','source_sha':'085a0461b2b6269782da87ffd485e4279bd81c5d','source_tree':'e46c1d85ea7f60de7d5a20975b1e6ea2f6214647','cases':len(rows),'matched':len(rows)-len(mismatch),'mismatches':mismatch,'rows':rows,'steps':steps,'libraries_sha256':libraries,'probe_sha256':sha(probe.read_bytes()),'runner_sha256':sha(Path(__file__).read_bytes()),'cases_sha256':sha(raw),'instrumentation':'External unmodified auditor probe, freshly linked to exact X-prime release rlib. New independently signed cases from verified NIST table, no candidate source/test/lock modifications.'}
(w/'RESULT.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps({k:v for k,v in result.items()if k not in ['rows','steps']},indent=2))
raise SystemExit(bool(mismatch))
