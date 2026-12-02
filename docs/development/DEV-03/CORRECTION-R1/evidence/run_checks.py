"""Final-only DEV03-R1 clean qualification: unchanged regressions + signed paths.
A filename gate is not a credential/dump-content detector or build-provenance proof.
"""
import argparse,hashlib,json,os,subprocess
from pathlib import Path
HERE='docs/development/DEV-03/CORRECTION-R1/'
PARENT='docs/development/DEV-03/evidence/run_checks.py'
def sha(b):return hashlib.sha256(b).hexdigest()
def main():
 p=argparse.ArgumentParser(description=__doc__)
 for n in ['repo','output','cargo-home','rustup-home']:p.add_argument('--'+n,type=Path,required=True)
 for n in ['source-sha','source-tree','checker-sha']:p.add_argument('--'+n,required=True)
 p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args()
 if not __debug__ or not a.qualification_authorized or a.source_sha!=a.checker_sha:p.error('Chief exact X-prime and source-contained checker required')
 def git(*args):return subprocess.check_output(['git','-C',str(a.repo),*args])
 assert git('rev-parse',a.source_sha+'^{commit}').decode().strip()==a.source_sha and git('rev-parse',a.source_sha+'^{tree}').decode().strip()==a.source_tree
 assert Path(__file__).read_bytes()==git('show',a.source_sha+':'+HERE+'evidence/run_checks.py')
 req=json.loads(git('show',a.source_sha+':'+HERE+'evidence/test_requirements.json'));audit=git('show',a.source_sha+':'+HERE+'fixtures/audit_cases.jsonl');controls=git('show',a.source_sha+':'+HERE+'fixtures/controls/cases.jsonl');assert sha(audit)==req['audit_input_sha256']and sha(controls)==req['controls_sha256'];raw=audit+controls;cases=[json.loads(s)for s in raw.splitlines()];assert len(cases)==35 and sum(c['expected_integrity']for c in cases)==13
 out=a.output.resolve();assert not out.exists();out.mkdir(parents=True);logs=out/'logs';logs.mkdir();env={k:v for k,v in os.environ.items()if not k.startswith(('CARGO_','RUSTUP_'))and k not in ['RUSTFLAGS','RUSTDOCFLAGS','RUSTC','RUSTC_WRAPPER','RUSTC_WORKSPACE_WRAPPER']};env.update(CARGO_HOME=str(a.cargo_home.resolve()),RUSTUP_HOME=str(a.rustup_home.resolve()));env['PATH']=str(a.cargo_home.resolve()/'bin')+os.pathsep+env.get('PATH','');steps=[];inputs=[];root=None
 result={'status':'CHANGES_REQUIRED','source_sha':a.source_sha,'source_tree':a.source_tree,'checker_sha':a.checker_sha,'steps':steps,'scope':'Literal case-sensitive components only. No substring/glob/casefold/Unicode normalization/content scan/OS adapter/SQL/full verifier/startup/live/deploy. No extra AI/independent PASS.'}
 try:
  parent=out/'parent_runner.py';parent.write_bytes(git('show',a.source_sha+':'+PARENT));argv=['python',str(parent),'--repo',str(a.repo.resolve()),'--source-sha',a.source_sha,'--source-tree',a.source_tree,'--checker-sha',a.source_sha,'--output',str(out/'regression'),'--cargo-home',str(a.cargo_home.resolve()),'--rustup-home',str(a.rustup_home.resolve()),'--qualification-authorized'];ran=subprocess.run(argv,env=env,capture_output=True,timeout=1800);result['parent_invocation']={'argv':argv,'actual_exit':ran.returncode,'expected_exit':0,'stdout':ran.stdout.decode(errors='replace'),'stderr':ran.stderr.decode(errors='replace'),'runner_sha256':sha(parent.read_bytes())}
  r=json.loads((out/'regression/RESULT.json').read_bytes());result['clean_regression']=r;steps.extend(r['steps']);inputs=r['source_inputs'];root=out/'regression/regression/regression/source';target=out/'regression/regression/regression/target'
  for f in(out/'regression/logs').iterdir():(logs/f.name).write_bytes(f.read_bytes())
  assert ran.returncode==0 and r['status']=='S5_DEV03_ENGINEERING_CHECKS_COMPLETE';assert set(req['old130_tests'])<=set(r['Rust_tests']['names']);assert r['DEV03']['snapshot_variants']==66 and r['clean_regression']['clean_regression']['Rust_tests']['DEV02_vector_cases']==151 and r['clean_regression']['audit86']['matched']==86 and r['UTC106']['matched']==106
  probe=out/'paths.rs';probe.write_bytes(git('show',a.source_sha+':'+HERE+'fixtures/probe.rs'));deps=target/'release/deps';argv=[str(a.cargo_home.resolve()/'bin/rustc'),'+1.85.0','--edition=2024',str(probe),'-L','dependency='+str(deps),'-o',str(out/'paths')];library={}
  for name in ['genezis_runtime','serde_json']:
   libs=list(deps.glob('lib'+name+'-*.rlib'));assert len(libs)==1;argv+=['--extern',name+'='+str(libs[0])];library[name]=sha(libs[0].read_bytes())
  def run(name,args,data=None):
   p=subprocess.run(args,env=env,capture_output=True,input=data,cwd=out,timeout=120)
   for stream,b in [('stdout',p.stdout),('stderr',p.stderr)]:(logs/(name+'.'+stream+'.txt')).write_bytes(b)
   steps.append({'id':name,'argv':args,'expected_exit':0,'actual_exit':p.returncode,'stdout_sha256':sha(p.stdout),'stderr_sha256':sha(p.stderr)});assert p.returncode==0;return p.stdout
  run('excluded_paths_compile',argv);stdout=run('excluded_paths_execute',[str(out/'paths')],raw);rows=[json.loads(s)for s in stdout.splitlines()];assert len(rows)==35 and[r['id']for r in rows]==[c['id']for c in cases]
  mismatches=[]
  for case,row in zip(cases,rows):
   matched=row['integrity']==case['expected_integrity']and row['combined']==case['expected_combined']
   if not case['expected_integrity']:matched=matched and row['integrity_error']==case.get('expected_integrity_error','ExcludedPath')and row['combined_error']==case.get('expected_combined_error','InvalidIntegrity')
   row['matched']=matched
   if not matched:mismatches.append(row['id'])
  result['path_probes']={'total':35,'audit_cases':2,'reserved_controls':20,'positive_controls':13,'matched':35-len(mismatches),'mismatch_ids':mismatches,'rows':rows,'audit_input_sha256':sha(audit),'controls_sha256':sha(controls),'rlib_sha256':library,'probe_sha256':sha(probe.read_bytes()),'executable_sha256':sha((out/'paths').read_bytes())};assert not mismatches,mismatches
  result['status']='S5_DEV03_R1_ENGINEERING_CHECKS_COMPLETE';result['own_scope_status']='OWN_SCOPE_COMPLETE';result['Rust_tests']=r['Rust_tests'];result['binary']=r['binary']
 except Exception as e:result['failure']={'class':type(e).__name__,'detail':str(e)}
 finally:
  changed=[v['path']for v in inputs if not(root/v['path']).is_file()or sha((root/v['path']).read_bytes())!=v['sha256']];result['source_inputs']=inputs;result['source_files_changed']=changed
  if changed:result['status']='CHANGES_REQUIRED'
  (out/'RESULT.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps({'status':result['status'],'steps':len(steps),'source_files_changed':len(changed)}))
 return result['status']!='S5_DEV03_R1_ENGINEERING_CHECKS_COMPLETE'
if __name__=='__main__':raise SystemExit(main())
