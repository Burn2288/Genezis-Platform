import sys;sys.dont_write_bytecode=True
import json,hashlib,re,shutil
from pathlib import Path
root=Path('/tmp/dev09-c3-readback');repo=Path('/workspace/s5-dev09-completion');dest=Path('/workspace/s5-dev09-c3-readback/docs/development/DEV-09/stream-5/evidence/c3-ci-readback-01')
cmd=json.loads((root/'COMMAND.json').read_bytes());before=json.loads((root/'BEFORE.json').read_bytes());after=json.loads((root/'AFTER.json').read_bytes());assert cmd['actual_exit']==0 and cmd['collect_invocations']==1 and before==after and '--local-review'not in cmd['argv']
stdout=json.loads((root/'collect.stdout.txt').read_bytes());assert stdout['status']=='DERIVED_READONLY_AQ_VERIFIED_R_NOT_RUN'and stdout['execution_source']=='184a89c53557f676407c2e6328dbc9571a63876e'and stdout['verifier_source']=='4c2d6210c4f6e6ad2e6f208fa4bf4f6a6f19a5b0'
assert (root/'collect.stderr.txt').read_bytes()==b''
commands=[];entry=0;summary=0
for line in(root/'collect.execve.txt').read_text().splitlines():
 if 'execve('not in line and 'execveat('not in line:continue
 assert 'execveat('not in line and '<unfinished ...>'not in line
 m=re.search(r'execve\("([^"\n]+)", (\[.*\]), 0x[^\n]*\) = (.*)$',line);assert m
 argv=json.loads(m[2]);name=Path(m[1]).name
 if name in('python','python3'):
  if argv[1]==str(repo/'docs/development/DEV-09/qualification/dev09_completion.py'):
   assert argv[2]=='collect'
   if m[3]=='0':entry+=1
  else:
   assert argv[:4]==['python3','/workspace/s5-dev09-c2/docs/development/DEV-07/qualification/legacy_summary.py','--repo','/workspace/s5-dev09-c2']and len(argv)==6 and argv[4]=='--receipt'
   if m[3]=='0':summary+=1
 else:
  assert name=='git';words=argv[1:];verb=words[2]if len(words)>2 and words[0]=='-C'else words[0];assert verb in {'show','rev-parse','ls-tree','status','diff','ls-files','cat-file','merge-base'}
 if m[3]=='0':commands.append(argv)
assert entry==1 and summary>=1
receipt=dict(status='C3_ACTUAL_CI_LINUX_READBACK_VERIFIED',run=47183520131,job=144529016672,attempt=1,run_conclusion='success',job_conclusion='success',artifact=15764137567,artifact_name='dev09-DERIVED-READONLY-47183520131-1',official_digest='sha256:85961bbbace8d7313eeaf435f82efce1dce4554899631b5729395f12fc331efe',actual_zip_digest='sha256:85961bbbace8d7313eeaf435f82efce1dce4554899631b5729395f12fc331efe',report_control='0fd17b9161e964ae86a03e33bfa5bb6bac4d4400',report_control_tree='218587fd997fa7562408697813e6bb223318e477',execution_source='184a89c53557f676407c2e6328dbc9571a63876e',execution_tree='8cb53d605cdf86bb27a6b9c06df9c9fef33e9981',execution_control='c91b277c85c2606f9d9c3035f0b6f8fc70bf79ca',candidate_source=stdout['applicable_candidate_source'],verifier_source=stdout['verifier_source'],candidate_verifier_tree='72208067afb7c9758690e76f2b65bd46849f2874',finite_files=9,manifest_hashes_verified=8,collect_invocations=1,actual_exit=0,local_review=False,mandatory_derived_selfcheck_controls=25,input_before_after_equal=True,readback_trace_successful_execve=len(commands),readback_trace_entrypoints=entry,readback_trace_legacy_summaries=summary,product_test_bodies_executed=False,new_ci_runs_started=0,source_modified=False,R='NOT_RUN',independent_audit='NOT_CLAIMED',production_ready=False,achieved_level='NONE')
(root/'RECEIPT.json').write_text(json.dumps(receipt,indent=2)+'\n')
assert not dest.exists();shutil.copytree(root,dest)
shutil.copyfile('/tmp/C3_READBACK_ONCE.py',dest/'C3_READBACK_ONCE.py');shutil.copyfile('/tmp/FINALIZE_C3_READBACK.py',dest/'FINALIZE_C3_READBACK.py')
shutil.copyfile('/tmp/c3-frozen-completion-control.json',dest/'FROZEN_CONTROL.original.json')
(dest/'HANDOFF.md').write_text('''# Actual C3 CI — single Linux readback

Carrier starts at exact frozen candidate/verifier Source4c2d6210c4f6e6ad2e6f208fa4bf4f6a6f19a5b0 / tree72208067afb7c9758690e76f2b65bd46849f2874 and adds only this new stream-5 evidence prefix. Source entries remain unchanged.

Official run47183520131/job144529016672/attempt1 completed SUCCESS. Actual artifact15764137567 dev09-DERIVED-READONLY-47183520131-1 downloaded through GitHub connector. Official and actual ZIP digest both sha256:85961bbbace8d7313eeaf435f82efce1dce4554899631b5729395f12fc331efe. Official RUN/JOBS/ARTIFACT metadata retained. ZIP closed-set9, file types, eight manifest hashes and byte-exact frozen Control0fd17b9161e964ae86a03e33bfa5bb6bac4d4400 verified before collection.

Exactly ONE unchanged CLI collect executed on THIS actual CI package on clean Linux: actual executionC2 plus actual candidate/verifier4c2, original exact C2 binding/ZIP, frozen C3 control, WITHOUT --local-review. Actual argv/exit0/duration/stdout/stderr/raw external execve retained. No complete/seal or prior standalone test stages repeated. Only mandatory collect selfchecks ran. BEFORE/AFTER are exactly equal for all9 input package hashes, original C2 ZIP/binding/control hashes and source/tree/clean snapshots. External trace contains only collect entrypoint, read-only Git verbs and unchanged legacy receipt-summary helper. No cargo/build/native/PG/module/legacy/product bodies executed. No overrides or source/header relabelling.

Execution remains actual C2; original FAILED/PARTIAL immutable. A–Q retained evidence verified applicable to candidate4c2; R stays NOT_RUN until Chief actualD9. Root owns the independent Windows semantic/Git/pin/byte comparison and D9/H9. This receipt is S5 Linux engineering readback, not an independent audit or full DEV09 PASS. S5 started no CI/freeze/ref changes and no retry qualification. C1 inner cause remains UNKNOWN. No main/merge/DEV10/audit2/production or new AI/subagent/session/delegation.

RECEIPT.json is the bounded result; COMMAND.json plus raw stdout/stderr/trace and BEFORE/AFTER bind its actual run. package/ is the extracted official immutable nine-file package. HASHES.json enumerates every other evidence file; Git binds HASHES itself. S5 bounded readback complete; IDLE after publication. achieved_level=NONE; production_ready=false.
''')
sys.path.insert(0,str(repo/'docs/development/DEV-09/qualification'));from dev09_diagnostics import guard_for
g=guard_for(Path('/workspace/s5-dev09-c2'))
for p in dest.rglob('*'):
 assert not p.is_symlink()
 if p.is_file():g.inspect(p.read_bytes())
hashes={p.relative_to(dest).as_posix():hashlib.sha256(p.read_bytes()).hexdigest()for p in sorted(dest.rglob('*'))if p.is_file()}
(dest/'HASHES.json').write_text(json.dumps(hashes,indent=2)+'\n');print('finite files',len(hashes)+1);print('HASHES sha256',hashlib.sha256((dest/'HASHES.json').read_bytes()).hexdigest());print(json.dumps(receipt,indent=2))
