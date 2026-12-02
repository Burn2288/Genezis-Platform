"""Repeat independent synthetic probes against the untouched X2 release rlib.
Usage: run_independent.py --work DIR --replay DIR --toolchain DIR
Normal exit 0 means observations were captured; consult RESULT mismatches.
"""
import argparse, hashlib, json, os, subprocess
from pathlib import Path
from datetime import datetime, timezone
from fractions import Fraction

p=argparse.ArgumentParser(description=__doc__)
for name in ['work','replay','toolchain']:p.add_argument('--'+name,type=Path,required=True)
a=p.parse_args();w=a.work.resolve();replay=a.replay.resolve();tc=a.toolchain.resolve()
logs=w/'logs';logs.mkdir(exist_ok=True);target=replay/'target/release/deps'
env=dict(os.environ,CARGO_HOME=str(tc/'cargo'),RUSTUP_HOME=str(tc/'rustup'))
steps=[]
def sha(b):return hashlib.sha256(b).hexdigest()
def run(name,argv,data=None,expected=0):
 r=subprocess.run(list(map(str,argv)),input=data,capture_output=True,env=env,cwd=w,timeout=120)
 for k,b in [('stdout',r.stdout),('stderr',r.stderr)]:(logs/(name+'.'+k+'.txt')).write_bytes(b)
 steps.append({'id':name,'argv':list(map(str,argv)),'expected_exit':expected,'actual_exit':r.returncode,'stdout_sha256':sha(r.stdout),'stderr_sha256':sha(r.stderr)})
 assert r.returncode==expected,(name,r.stderr.decode(errors='replace'))
 return r
run('generate',['node',w/'generate.mjs',w,replay/'source/docs/development/DEV-02/fixtures'])
run('openssl_verify',['openssl','pkeyutl','-verify','-pubin','-inkey',w/'public.der','-keyform','DER','-rawin','-in',w/'canonical_payload.json','-sigfile',w/'signature.bin'])
argv=[tc/'cargo/bin/rustc','+1.85.0','--edition=2024',w/'probe.rs','-L','dependency='+str(target),'-o',w/'probe']
for name in ['genezis_runtime','serde_json']:
 libs=list(target.glob('lib'+name+'-*.rlib'));assert len(libs)==1
 argv+=['--extern',name+'='+str(libs[0])]
run('compile',argv)
r=run('execute',[w/'probe'],(w/'cases.jsonl').read_bytes())
rows=[json.loads(x)for x in r.stdout.splitlines()];m=[x for x in rows if not x['matched']]
run('artifact_verify_cli',[replay/'target/release/genezis-core','artifact','verify'],expected=64)
# Finite independent duration oracle, limited to the documented leap second
# 1990-12-31T23:59:60Z (RFC3339 section 5.8). It is NOT a general UTC provider.
origin=datetime(1990,12,25,tzinfo=timezone.utc)
posix=Fraction(int((datetime(1991,1,1,tzinfo=timezone.utc)-origin).total_seconds()))
duration={'authority':'https://www.rfc-editor.org/rfc/rfc3339#section-5.8','origin':'1990-12-25T00:00:00Z','known_inserted_leap_second':'1990-12-31T23:59:60Z','ordinary_second_labels_to_1991_01_01':str(posix),'elapsed_seconds_to_1991_01_01':str(posix+1),'elapsed_seconds_to_leap_start':str(posix),'elapsed_seconds_to_leap_start_plus_1e_minus_10':str(posix+Fraction(1,10**10)),'limit_seconds':604800}
(w/'duration_oracle.json').write_text(json.dumps(duration,indent=2)+'\n')
report={'source_sha':'26e8928fe4932e0106ac1d029ed48d13c5ab0e4e','source_tree':'718c80eb70c343ee029965d7a4042670ef0d5782','cases':len(rows),'matched':len(rows)-len(m),'mismatches':m,'rows':rows,'steps':steps,'harness_sha256':sha((w/'probe.rs').read_bytes()),'runner_sha256':sha(Path(__file__).read_bytes()),'runtime_rlib_sha256':sha(next(target.glob('libgenezis_runtime-*.rlib')).read_bytes()),'instrumentation':'External Rust harness links unmodified exact-X2 release library; no candidate source/test/lock edits. Node synthetic signing and canonicalization independent from implementation. Only finite published 1990 leap-second duration oracle.'}
(w/'RESULT.json').write_text(json.dumps(report,indent=2)+'\n')
print(json.dumps({k:v for k,v in report.items()if k not in ['rows','steps']},indent=2))
