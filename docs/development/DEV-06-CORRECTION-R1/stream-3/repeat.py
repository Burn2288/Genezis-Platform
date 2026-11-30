#!/usr/bin/env python3
"""Fixed-count targeted checks, fail immediately; never retry a failure."""
import argparse, hashlib, json, os, pathlib, subprocess
p=argparse.ArgumentParser();p.add_argument('--cargo',default='cargo');p.add_argument('--output',required=True);a=p.parse_args()
root=pathlib.Path.cwd();out=pathlib.Path(a.output);out.mkdir(parents=True,exist_ok=False)
source='c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c'
def git(*args):return subprocess.check_output(['git',*args],text=True).strip()
assert git('rev-parse','HEAD')==source
assert os.geteuid()!=0,'Target checks require nonroot'
version=subprocess.check_output([a.cargo,'--version'],text=True).strip();assert version.split()[1]=='1.85.0'
test='secret_resolver::linux::tests::exact_service_custody_and_metadata_policy'
rows=[]
commands=[('target-%02d'%i,[a.cargo,'test','--locked','-p','genezis-runtime','--lib',test,'--','--exact']) for i in range(1,31)]
commands.append(('resolver-component',[a.cargo,'test','--locked','-p','genezis-runtime','--lib','secret_resolver::']))
for name,argv in commands:
 r=subprocess.run(argv,capture_output=True)
 (out/(name+'.stdout')).write_bytes(r.stdout);(out/(name+'.stderr')).write_bytes(r.stderr)
 rows.append({'id':name,'argv':argv,'exit_code':r.returncode})
 result={'source':source,'source_tree':git('rev-parse',source+'^{tree}'),'uid':os.geteuid(),'cargo':version,'fixed_target_executions':30,'retry_policy':'none; stop at first nonzero','temp_policy':'ordinary std::env::temp_dir; no TMPDIR or other filesystem workaround introduced','commands':rows,'status':'RUNNING' if r.returncode==0 else 'FAILED'}
 (out/'RESULT.json').write_text(json.dumps(result,indent=2)+'\n')
 if r.returncode:raise SystemExit('Target check failed; no retry')
 expected=b'1 passed; 0 failed' if name.startswith('target-') else b'12 passed; 0 failed'
 assert expected in r.stdout,'Unexpected test inventory; no retry'
result['status']='TARGETED_CHECKS_COMPLETE_FULL_CI_PENDING';result['artifact_sha256']={x.name:hashlib.sha256(x.read_bytes()).hexdigest() for x in out.iterdir() if x.name!='RESULT.json'}
(out/'RESULT.json').write_text(json.dumps(result,indent=2)+'\n')
print('30/30 exact targeted executions and 12/12 resolver component tests passed; full CI not run')
