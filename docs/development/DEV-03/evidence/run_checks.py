"""Final-only DEV03 clean locked build, signed snapshot cases and UTC applicability.
Run only from the exact integrated X3 supplied by chief. No OS release adapter.
"""
import argparse,hashlib,json,os,subprocess,time
from pathlib import Path
HERE='docs/development/DEV-03/'
PARENT='docs/development/DEV-02/CORRECTION-R1/evidence/run_checks.py'
BASE='71c2a6cd592db5027d84ff147ec9cb209fd3b11c'
UTC='docs/auditor/DEV-02-REAUDIT-2026-11-30-R1/evidence/independent/'
def sha(data):return hashlib.sha256(data).hexdigest()
def main():
 p=argparse.ArgumentParser(description=__doc__)
 for n in ['repo','output','cargo-home','rustup-home']:p.add_argument('--'+n,type=Path,required=True)
 for n in ['source-sha','source-tree','checker-sha']:p.add_argument('--'+n,required=True)
 p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args()
 if not __debug__ or not a.qualification_authorized or a.source_sha!=a.checker_sha:p.error('Exact chief X3 and source-contained checker authorization required')
 repo=a.repo.resolve();out=a.output.resolve()
 def git(*args):return subprocess.check_output(['git','-C',str(repo),*args])
 assert git('rev-parse',a.source_sha+'^{commit}').decode().strip()==a.source_sha
 assert git('rev-parse',a.source_sha+'^{tree}').decode().strip()==a.source_tree
 assert Path(__file__).read_bytes()==git('show',a.source_sha+':'+HERE+'evidence/run_checks.py')
 assert not out.exists();out.mkdir(parents=True);logs=out/'logs';logs.mkdir()
 env={k:v for k,v in os.environ.items()if not k.startswith(('CARGO_','RUSTUP_'))and k not in ['RUSTFLAGS','RUSTDOCFLAGS','RUSTC','RUSTC_WRAPPER','RUSTC_WORKSPACE_WRAPPER']};env.update(CARGO_HOME=str(a.cargo_home.resolve()),RUSTUP_HOME=str(a.rustup_home.resolve()));env['PATH']=str(a.cargo_home.resolve()/'bin')+os.pathsep+env.get('PATH','')
 result={'status':'CHANGES_REQUIRED','source_sha':a.source_sha,'source_tree':a.source_tree,'checker_sha':a.checker_sha,'steps':[],'scope':'Synthetic detached snapshot integrity/signature only; no OS filesystem adapter/artifact CLI implementation/SQL execution/provisioning/startup/live/deploy. No additional AI or independent PASS.'};steps=result['steps'];root=None;inputs=[]
 try:
  parent=out/'parent_runner.py';parent.write_bytes(git('show',a.source_sha+':'+PARENT));argv=['python',str(parent),'--repo',str(repo),'--source-sha',a.source_sha,'--source-tree',a.source_tree,'--checker-sha',a.source_sha,'--mode','final','--output',str(out/'regression'),'--cargo-home',str(a.cargo_home.resolve()),'--rustup-home',str(a.rustup_home.resolve()),'--qualification-authorized'];ran=subprocess.run(argv,capture_output=True,env=env,timeout=1800);result['parent_invocation']={'argv':argv,'actual_exit':ran.returncode,'expected_exit':0,'stdout':ran.stdout.decode(errors='replace'),'stderr':ran.stderr.decode(errors='replace'),'sha256':sha(parent.read_bytes())}
  r=json.loads((out/'regression/RESULT.json').read_bytes());result['clean_regression']=r;steps.extend(r['steps']);inputs=r['source_inputs'];root=out/'regression/regression/source';target=out/'regression/regression/target'
  for file in(out/'regression/logs').iterdir():(logs/file.name).write_bytes(file.read_bytes())
  assert ran.returncode==0 and r['status']=='S5_DEV02_R1_ENGINEERING_CHECKS_COMPLETE'
  actual=r['clean_regression']['Rust_tests'];requirements=json.loads((root/(HERE+'evidence/test_requirements.json')).read_bytes());assert set(requirements['old66_tests'])<=set(actual['names']);assert set(requirements['DEV03_required_tests'])<=set(actual['names'])
  assert r['audit86']['matched']==86 and r['clean_regression']['finding_probes']['matched']==12 and actual['DEV02_vector_cases']==151
  f=root/(HERE+'fixtures');provenance=json.loads((f/'provenance.json').read_bytes());assert sha((root/(HERE+'evidence/generate_snapshots.py')).read_bytes())==provenance['generator_sha256']
  for name,digest in provenance['blobs'].items():assert sha((f/'blobs'/name).read_bytes())==digest
  cases=json.loads((f/'cases.json').read_bytes());assert len(cases)==36 and sum(c['id'].startswith('P')for c in cases)==6 and sum(len(c['variants'])for c in cases)==requirements['snapshot_variants']
  result['DEV03']={'test_names_executed':requirements['DEV03_required_tests'],'positives':6,'negative_case_families':30,'snapshot_variants':requirements['snapshot_variants'],'manifest_numeric_probes':6,'material_blob_count':len(provenance['blobs']),'fixture_provenance_sha256':sha((f/'provenance.json').read_bytes()),'independent_primary_signature_provenance':provenance['independent_primary_signature']}
  applicability=[]
  for path in ['crates/runtime/src/release_authorization/mod.rs','crates/runtime/src/release_authorization/time.rs','crates/contracts/src/positive_integer.rs']:
   current=git('show',a.source_sha+':'+path);old=git('show',BASE+':'+path);applicability.append({'path':path,'sha256':sha(current),'unchanged':current==old})
  for name in ['cases.jsonl','probe.rs']:
   assert(f/'utc106'/name).read_bytes()==git('show',BASE+':'+UTC+name)
  result['UTC106_applicability']={'component_inputs':applicability,'original_input_bytes_unchanged':True,'result_not_inherited':'Also actually execute106against newly linked rlibs, so changed composition/features are not assumed irrelevant'}
  raw=(f/'utc106/cases.jsonl').read_bytes();assert len(raw.splitlines())==106;probe=out/'utc106.rs';probe.write_bytes((f/'utc106/probe.rs').read_bytes());deps=target/'release/deps';argv=[str(a.cargo_home.resolve()/'bin/rustc'),'+1.85.0','--edition=2024',str(probe),'-L','dependency='+str(deps),'-o',str(out/'utc106')]
  for name in ['genezis_runtime','serde_json']:
   libs=list(deps.glob('lib'+name+'-*.rlib'));assert len(libs)==1;argv+=['--extern',name+'='+str(libs[0])]
  def run(name,command,data=None):
   began=time.monotonic();r=subprocess.run(command,capture_output=True,input=data,env=env,cwd=out,timeout=120)
   for stream,b in [('stdout',r.stdout),('stderr',r.stderr)]:(logs/(name+'.'+stream+'.txt')).write_bytes(b)
   steps.append({'id':name,'argv':command,'actual_exit':r.returncode,'expected_exit':0,'stdout_sha256':sha(r.stdout),'stderr_sha256':sha(r.stderr),'elapsed_seconds':round(time.monotonic()-began,3)});assert r.returncode==0;return r.stdout
  run('utc106_compile',argv);stdout=run('utc106_execute',[str(out/'utc106')],raw);rows=[json.loads(line)for line in stdout.splitlines()];assert len(rows)==106 and all(row['matched']for row in rows)
  originals=[json.loads(line)for line in raw.splitlines()];assert[r['id']for r in rows]==[c['id']for c in originals]and[r['expected']for r in rows]==[c['expect']for c in originals]
  result['UTC106']={'matched':106,'rows':rows,'input_sha256':sha(raw),'probe_sha256':sha(probe.read_bytes()),'executable_sha256':sha((out/'utc106').read_bytes())};result['binary']=r['clean_regression']['binary'];result['Rust_tests']=actual;result['status']='S5_DEV03_ENGINEERING_CHECKS_COMPLETE';result['own_scope_status']='OWN_SCOPE_COMPLETE'
 except Exception as e:result['failure']={'class':type(e).__name__,'detail':str(e)}
 finally:
  changed=[v['path']for v in inputs if not(root/v['path']).is_file()or sha((root/v['path']).read_bytes())!=v['sha256']];result['source_inputs']=inputs;result['source_files_changed']=changed
  if changed:result['status']='CHANGES_REQUIRED'
  (out/'RESULT.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps({'status':result['status'],'steps':len(steps),'source_files_changed':len(changed)}))
 return result['status']!='S5_DEV03_ENGINEERING_CHECKS_COMPLETE'
if __name__=='__main__':raise SystemExit(main())
