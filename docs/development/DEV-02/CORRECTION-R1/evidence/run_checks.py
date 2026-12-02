"""DEV-02-R1 source-pinned baseline and final regression checks, personally run.
Original 86 audit inputs and expected decisions are immutable, not regenerated.
"""
import argparse,hashlib,io,json,os,re,subprocess,tarfile,time
from pathlib import Path
HERE='docs/development/DEV-02/CORRECTION-R1/'
AUDIT='docs/auditor/DEV-02-AUDIT-2026-11-30/evidence/independent/'
BASE='4afd9298c37781dd11943d086cf8ba18213dfd65'
OLD='26e8928fe4932e0106ac1d029ed48d13c5ab0e4e'
PARENT='docs/development/DEV-02/evidence/run_checks.py'
KNOWN={'invalid_leap_issued_at','invalid_leap_expires_at','invalid_leap_known_utc','invalid_leap_key_not_before','invalid_leap_key_expires_at','known_leap_interval_exceeds_7_days','known_leap_lifetime_over_by_subnano'}
def sha(data):return hashlib.sha256(data).hexdigest()
def main():
 p=argparse.ArgumentParser(description=__doc__)
 for n in ['repo','output','cargo-home','rustup-home']:p.add_argument('--'+n,type=Path,required=True)
 for n in ['source-sha','source-tree','checker-sha']:p.add_argument('--'+n,required=True)
 p.add_argument('--mode',choices=['baseline','final'],required=True);p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args()
 if not __debug__:p.error('Assertions must be enabled')
 if not all(re.fullmatch('[a-f0-9]{40}',v)for v in [a.source_sha,a.source_tree,a.checker_sha]):p.error('Exact source/tree/checker commits required')
 if a.mode=='baseline'and a.source_sha!=OLD:p.error('Baseline is immutable old X2 only')
 if a.mode=='final'and(not a.qualification_authorized or a.checker_sha!=a.source_sha):p.error('Chief exact X-prime and source-contained checker required')
 repo=a.repo.resolve();out=a.output.resolve()
 def git(*args):return subprocess.check_output(['git','-C',str(repo),*args])
 assert git('rev-parse',a.source_sha+'^{tree}').decode().strip()==a.source_tree
 assert Path(__file__).read_bytes()==git('show',a.checker_sha+':'+HERE+'evidence/run_checks.py')
 checks={}
 for name in ['cases.jsonl','probe.rs','duration_oracle.json','provenance.json']:
  data=git('show',a.checker_sha+':'+HERE+'fixtures/'+name);assert data==git('show',BASE+':'+AUDIT+name);checks[HERE+'fixtures/'+name]=sha(data)
 raw=git('show',a.checker_sha+':'+HERE+'fixtures/cases.jsonl');assert len(raw.splitlines())==86
 requirements=json.loads(git('show',a.checker_sha+':'+HERE+'evidence/test_requirements.json'))
 assert not out.exists();out.mkdir(parents=True);logs=out/'logs';logs.mkdir();bin=a.cargo_home.resolve()/'bin'
 env={k:v for k,v in os.environ.items()if not k.startswith(('CARGO_','RUSTUP_'))and k not in ['RUSTFLAGS','RUSTDOCFLAGS','RUSTC','RUSTC_WRAPPER','RUSTC_WORKSPACE_WRAPPER']};env.update(CARGO_HOME=str(a.cargo_home.resolve()),RUSTUP_HOME=str(a.rustup_home.resolve()),CARGO_INCREMENTAL='0',CARGO_TARGET_DIR=str(out/'target'));env['PATH']=str(bin)+os.pathsep+env.get('PATH','')
 steps=[];result={'status':'CHANGES_REQUIRED','mode':a.mode,'source_sha':a.source_sha,'source_tree':a.source_tree,'checker_sha':a.checker_sha,'fixture_pins':checks,'steps':steps,'limits':'Synthetic engineering check only. No new dependencies, network time/provisioning/startup/full artifact verifier/DB/live/deploy. No extra AI, independent PASS or general reproducibility claim.'};inputs=[];root=None
 def run(name,argv,data=None,expected=0,cwd=None):
  began=time.monotonic()
  try:r=subprocess.run(argv,cwd=cwd or out,env=env,input=data,capture_output=True,timeout=600);code=r.returncode;stdout=r.stdout;stderr=r.stderr
  except subprocess.TimeoutExpired as e:code=None;stdout=e.stdout or b'';stderr=e.stderr or b''
  for stream,b in [('stdout',stdout),('stderr',stderr)]:(logs/(name+'.'+stream+'.txt')).write_bytes(b)
  steps.append({'id':name,'argv':argv,'expected_exit':expected,'actual_exit':code,'stdout_sha256':sha(stdout),'stderr_sha256':sha(stderr),'elapsed_seconds':round(time.monotonic()-began,3)})
  assert code==expected,(name,code,expected);return stdout
 try:
  if a.mode=='final':
   parent=out/'parent_runner.py';parent.write_bytes(git('show',a.source_sha+':'+PARENT))
   command=['python',str(parent),'--repo',str(repo),'--source-sha',a.source_sha,'--source-tree',a.source_tree,'--checker-sha',a.source_sha,'--mode','final','--output',str(out/'regression'),'--cargo-home',str(a.cargo_home.resolve()),'--rustup-home',str(a.rustup_home.resolve()),'--qualification-authorized']
   process=subprocess.run(command,capture_output=True,env=env,timeout=1800);result['parent_invocation']={'argv':command,'actual_exit':process.returncode,'expected_exit':0,'stdout':process.stdout.decode(errors='replace'),'stderr':process.stderr.decode(errors='replace'),'runner_sha256':sha(parent.read_bytes())}
   regression=json.loads((out/'regression/RESULT.json').read_bytes());result['clean_regression']=regression
   for file in (out/'regression/logs').iterdir():(logs/file.name).write_bytes(file.read_bytes())
   steps.extend(regression['steps']);root=out/'regression/source';inputs=regression['source_inputs'];target=out/'regression/target'
   assert process.returncode==0 and regression['status']=='S5_DEV02_ENGINEERING_CHECKS_COMPLETE'
   assert set(requirements['old63_tests'])<=set(regression['Rust_tests']['names'])
   assert regression['Rust_tests']['DEV02_vector_cases']==151 and regression['finding_probes']['matched']==12
   run('artifact_verify_cli',[str(target/'release/genezis-core'),'artifact','verify'],expected=64)
  else:
   root=out/'source';root.mkdir();archive=git('archive',a.source_sha);result['archive_sha256']=sha(archive)
   with tarfile.open(fileobj=io.BytesIO(archive))as tar:
    for item in tar:
     path=Path(item.name);assert not path.is_absolute()and '..'not in path.parts
     if item.isdir():continue
     assert item.isfile();b=tar.extractfile(item).read();dest=root/path;dest.parent.mkdir(parents=True,exist_ok=True);dest.write_bytes(b);dest.chmod(0o755 if item.mode&0o111 else 0o644);inputs.append({'path':str(path),'sha256':sha(b),'bytes':len(b)})
   run('rustc_version',[str(bin/'rustc'),'+1.85.0','--version','--verbose']);run('cargo_version',[str(bin/'cargo'),'+1.85.0','--version']);run('linux',['uname','-srmo']);run('glibc',['getconf','GNU_LIBC_VERSION'])
   run('runtime_build',[str(bin/'cargo'),'+1.85.0','build','-p','genezis-runtime','--release','--locked'],cwd=root);target=out/'target'
  probe=out/'audit_probe.rs';probe.write_bytes(git('show',a.checker_sha+':'+HERE+'fixtures/probe.rs'));deps=target/'release/deps';argv=[str(bin/'rustc'),'+1.85.0','--edition=2024',str(probe),'-L','dependency='+str(deps),'-o',str(out/'audit_probe')]
  library_pins={}
  for name in ['genezis_runtime','serde_json']:
   libs=list(deps.glob('lib'+name+'-*.rlib'));assert len(libs)==1;argv+=['--extern',name+'='+str(libs[0])];library_pins[name]=sha(libs[0].read_bytes())
  run('audit86_compile',argv);stdout=run('audit86_execute',[str(out/'audit_probe')],data=raw);rows=[json.loads(line)for line in stdout.splitlines()];assert len(rows)==86
  cases=[json.loads(line)for line in raw.splitlines()];assert [r['id']for r in rows]==[c['id']for c in cases]
  assert [r['expected']for r in rows]==[c['expect']for c in cases]
  mismatch={r['id']for r in rows if not r['matched']};result['audit86']={'cases':86,'matched':86-len(mismatch),'mismatch_ids':sorted(mismatch),'rows':rows,'input_sha256':sha(raw),'probe_sha256':sha(probe.read_bytes()),'rlib_sha256':library_pins,'executable_sha256':sha((out/'audit_probe').read_bytes())}
  if a.mode=='baseline':assert mismatch==KNOWN;result['status']='BASELINE_7_MISMATCHES_REPRODUCED'
  else:assert not mismatch,mismatch;result['status']='S5_DEV02_R1_ENGINEERING_CHECKS_COMPLETE';result['own_scope_status']='OWN_SCOPE_COMPLETE'
 except Exception as e:result['failure']={'class':type(e).__name__,'detail':str(e)}
 finally:
  changed=[v['path']for v in inputs if not(root/v['path']).is_file()or sha((root/v['path']).read_bytes())!=v['sha256']];result['source_inputs']=inputs;result['source_files_changed']=changed
  if changed:result['status']='CHANGES_REQUIRED'
  (out/'RESULT.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps({'status':result['status'],'mode':a.mode,'steps':len(steps),'source_files_changed':len(changed),'audit86':result.get('audit86',{}).get('matched')}))
 return result['status']not in ['BASELINE_7_MISMATCHES_REPRODUCED','S5_DEV02_R1_ENGINEERING_CHECKS_COMPLETE']
if __name__=='__main__':raise SystemExit(main())
