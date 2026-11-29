"""DEV-02 clean source checks, independent signed vector and old R1 regression probes.
Final only: exact chief X2 must include this unchanged runner and all inputs.
"""
import argparse,base64,hashlib,io,json,os,re,subprocess,tarfile,time
from pathlib import Path
HERE='docs/development/DEV-02/evidence/'
LEGACY='docs/development/DEV-01/CORRECTION-R1/evidence/'
def sha(data):return hashlib.sha256(data).hexdigest()
def main():
 p=argparse.ArgumentParser(description=__doc__)
 for name in ['repo','output','cargo-home','rustup-home']:p.add_argument('--'+name,type=Path,required=True)
 for name in ['source-sha','source-tree','checker-sha']:p.add_argument('--'+name,required=True)
 p.add_argument('--mode',choices=['final'],required=True);p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args()
 if not __debug__:p.error('Do not disable checker assertions')
 if not all(re.fullmatch('[a-f0-9]{40}',s)for s in [a.source_sha,a.source_tree,a.checker_sha]):p.error('Exact source/tree/checker commits required')
 if a.mode=='final'and not a.qualification_authorized:p.error('Chief exact X2 authorization required')
 if a.mode=='final'and a.checker_sha!=a.source_sha:p.error('Final checker must be included in the exact tested X2')
 repo=a.repo.resolve();out=a.output.resolve()
 def git(*args):return subprocess.check_output(['git','-C',str(repo),*args])
 assert git('rev-parse',a.source_sha+'^{tree}').decode().strip()==a.source_tree
 assert Path(__file__).read_bytes()==git('show',a.checker_sha+':'+HERE+'run_checks.py')
 pins={}
 for path in [HERE+'run_checks.py',HERE+'artifact_paths.json',HERE+'test_requirements.json',HERE+'generate_vectors.py','crates/runtime/tests/dev02_release_authorization.rs',*[f'docs/development/DEV-02/fixtures/{n}'for n in ['authorization.json','registry.json','expected.json','canonical_payload.json','vectors.json','provenance.json']],LEGACY+'probe.rs',LEGACY+'probe_cases.json']:
  pins[path]=sha(git('show',a.checker_sha+':'+path))
 requirements=json.loads(git('show',a.checker_sha+':'+HERE+'test_requirements.json'))
 case_bytes=git('show',a.checker_sha+':'+LEGACY+'probe_cases.json');cases=json.loads(case_bytes);assert len(cases)==12
 assert case_bytes==git('show','a71eb3e0cbef12a4dc711a72eda8827dfb6470c7:docs/auditor/DEV-01-AUDIT-2026-11-29/evidence/probes/probe_cases.json'),'Preserve all twelve audit inputs unchanged'
 assert not out.exists(),'New scratch/target required';out.mkdir(parents=True);root=out/'source';root.mkdir();logs=out/'logs';logs.mkdir();inputs=[]
 archive=git('archive','--format=tar',a.source_sha)
 with tarfile.open(fileobj=io.BytesIO(archive))as tar:
  for item in tar:
   path=Path(item.name);assert not path.is_absolute()and '..'not in path.parts
   if item.isdir():continue
   assert item.isfile();data=tar.extractfile(item).read();dest=root/path;dest.parent.mkdir(parents=True,exist_ok=True);dest.write_bytes(data);dest.chmod(0o755 if item.mode&0o111 else 0o644);inputs.append({'path':str(path),'sha256':sha(data),'bytes':len(data)})
 env={k:v for k,v in os.environ.items()if not k.startswith(('CARGO_','RUSTUP_'))and k not in ['RUSTFLAGS','RUSTDOCFLAGS','RUSTC','RUSTC_WRAPPER','RUSTC_WORKSPACE_WRAPPER']}
 env.update(CARGO_HOME=str(a.cargo_home.resolve()),RUSTUP_HOME=str(a.rustup_home.resolve()),CARGO_TARGET_DIR=str(out/'target'),CARGO_INCREMENTAL='0',SOURCE_DATE_EPOCH=git('show','-s','--format=%ct',a.source_sha).decode().strip());bin=a.cargo_home.resolve()/'bin';env['PATH']=str(bin)+os.pathsep+env.get('PATH','');cargo=[str(bin/'cargo'),'+1.85.0'];steps=[]
 result={'status':'CHANGES_REQUIRED','mode':a.mode,'source_sha':a.source_sha,'source_tree':a.source_tree,'checker_sha':a.checker_sha,'checker_inputs':pins,'source_archive_sha256':sha(archive),'source_inputs':inputs,'steps':steps,'environment_controls':{k:env[k]for k in ['CARGO_HOME','RUSTUP_HOME','CARGO_TARGET_DIR','CARGO_INCREMENTAL','SOURCE_DATE_EPOCH']},'instrumentation':'External rustc harness links exact runtime rlib; no source/manifest/lock changes or extra Cargo member','DEV01_audit_1':'PASS_FOR_DEV_01_SCOPE_HISTORICAL','DEV02_audit_1':'NOT_ASSIGNED','audit_2':'UNASSIGNED','independent_PASS':'NOT_ASSIGNED','limits':'Synthetic engineering checks only; no DB, secret resolution, listeners, startup, live, deployment. No bitwise reproducibility guarantee. No extra AI.'}
 def run(name,argv,expected=0,stdin=None):
  began=time.monotonic()
  try:r=subprocess.run(argv,cwd=root,env=env,input=stdin,capture_output=True,timeout=600);code=r.returncode;stdout=r.stdout;stderr=r.stderr
  except subprocess.TimeoutExpired as e:code=None;stdout=e.stdout or b'';stderr=e.stderr or b''
  for stream,data in [('stdout',stdout),('stderr',stderr)]:(logs/(name+'.'+stream+'.txt')).write_bytes(data)
  steps.append({'id':name,'argv':argv,'expected_exit':expected,'actual_exit':code,'matched':code==expected,'elapsed_seconds':round(time.monotonic()-began,3),'stdout_sha256':sha(stdout),'stderr_sha256':sha(stderr)})
  assert code==expected,(name,code,expected);return stdout.decode('utf-8',errors='replace'),stderr.decode('utf-8',errors='replace')
 try:
  text,_=run('rustc_version',[str(bin/'rustc'),'+1.85.0','--version','--verbose']);assert 'release: 1.85.0'in text
  text,_=run('cargo_version',cargo+['--version']);assert text.startswith('cargo 1.85.0 ')
  run('linux',['uname','-srmo']);run('glibc',['getconf','GNU_LIBC_VERSION']);run('openssl_version',['openssl','version'])
  if a.mode=='final':
   text,_=run('workspace',cargo+['metadata','--no-deps','--format-version','1','--locked']);meta=json.loads(text);packages={v['id']:v for v in meta['packages']};members=[packages[k]for k in meta['workspace_members']];assert {str(Path(v['manifest_path']).parent.relative_to(root))for v in members}=={'apps/core','crates/contracts','crates/runtime'}
   core=next(v for v in members if Path(v['manifest_path']).parent==root/'apps/core')
   assert all(v['edition']=='2024'for v in members)
   fixture=root/'docs/development/DEV-02/fixtures';provenance=json.loads((fixture/'provenance.json').read_bytes())
   for name,digest in provenance['files'].items():assert sha((fixture/name).read_bytes())==digest
   assert sha((root/(HERE+'generate_vectors.py')).read_bytes())==provenance['generator_sha256']
   auth=json.loads((fixture/'authorization.json').read_bytes());registry=json.loads((fixture/'registry.json').read_bytes());payload=fixture/'canonical_payload.json';assert sha(payload.read_bytes())==provenance['canonical_payload_sha256']
   public=base64.urlsafe_b64decode(registry['issuers'][0]['public_key']+'=');signature=base64.urlsafe_b64decode(auth['signature']+'==');assert len(public)==32 and len(signature)==64
   public_file=out/'public.der';public_file.write_bytes(bytes.fromhex('302a300506032b6570032100')+public);signature_file=out/'signature.bin';signature_file.write_bytes(signature)
   run('independent_vector_verify',['openssl','pkeyutl','-verify','-pubin','-inkey',str(public_file),'-keyform','DER','-rawin','-in',str(payload),'-sigfile',str(signature_file)])
   result['independent_vector']={'canonical_payload_sha256':sha(payload.read_bytes()),'signature_base64url':auth['signature'],'openssl_verified':True,'fixture_file_hashes_verified':True}
   run('release_build',cargo+['build','--workspace','--release','--locked']);profile='release';executable=out/'target/release/genezis-core';result['binary']={'sha256':sha(executable.read_bytes()),'bytes':executable.stat().st_size}
   text,_=run('help',[str(executable),'--help']);assert '--help'in text and '--version'in text
   text,_=run('version',[str(executable),'--version']);assert text.strip()=='genezis-core '+core['version']
   for name,args in [('serve',['serve']),('unknown',['__r1_unsupported__']),('unknown_option',['--__r1_unsupported__']),('empty',[])]:
    stdout,stderr=run(name,[str(executable),*args],64);assert(stdout+stderr).strip()
   text,_=run('workspace_tests',cargo+['test','--workspace','--locked','--','--test-threads=1']);passed=re.findall(r'^test (\S+) \.\.\. ok$',text,re.M);assert set(requirements['legacy_required_tests'])<=set(passed),'Legacy Rust assertion did not execute successfully';assert set(requirements['DEV02_required_tests'])<=set(passed),'DEV02 Rust assertion did not execute successfully';result['Rust_tests']={'passed':len(passed),'names':passed,'DEV02_required_passed':len(requirements['DEV02_required_tests']),'legacy_required_passed':len(requirements['legacy_required_tests']),'DEV02_vector_cases':requirements['DEV02_case_count'],'DEV02_vector_groups':requirements['DEV02_case_groups']}
  deps=out/'target'/profile/'deps';rlibs=list(deps.glob('libgenezis_runtime-*.rlib'));assert len(rlibs)==1
  harness=out/'probe.rs';harness.write_bytes(git('show',a.checker_sha+':'+LEGACY+'probe.rs'));probe=out/'probe'
  run('probe_compile',[str(bin/'rustc'),'+1.85.0','--edition=2024',str(harness),'--extern','genezis_runtime='+str(rlibs[0]),'-L','dependency='+str(deps),'-o',str(probe)])
  text,_=run('probe_execute',[str(probe)],stdin=('\n'.join(c['input']for c in cases)+'\n').encode());lines=text.splitlines();assert len(lines)==12
  rows=[]
  for case,answer in zip(cases,lines):
   actual=answer.split(' ')[0];assert actual in ['ACCEPT','REJECT'];rows.append({'id':case['id'],'input_sha256':sha(case['input'].encode()),'bytes':len(case['input'].encode()),'expected_static':case['expected_static'],'actual':answer,'matched':actual==case['expected_static']})
  result['finding_probes']={'case_file_sha256':sha(case_bytes),'total':12,'matched':sum(r['matched']for r in rows),'cases':rows,'runtime_rlib_sha256':sha(rlibs[0].read_bytes()),'external_probe_sha256':sha(probe.read_bytes()),'format_adapter':'Only Display→Debug for config_version, to support approved PositiveInteger without changing test input, expected decision or loader invocation'}
  mismatch={r['id']for r in rows if not r['matched']}
  assert not mismatch,mismatch;result['status']='S5_DEV02_ENGINEERING_CHECKS_COMPLETE'
 except Exception as e:result['failure']={'class':type(e).__name__,'detail':str(e)}
 finally:
  changed=[v['path']for v in inputs if not(root/v['path']).is_file()or sha((root/v['path']).read_bytes())!=v['sha256']];result['source_files_changed']=changed
  if changed:result['status']='CHANGES_REQUIRED'
  result['input_manifest_sha256']=sha(json.dumps(inputs,sort_keys=True,separators=(',',':')).encode());(out/'RESULT.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps({'status':result['status'],'mode':a.mode,'steps':len(steps),'source_files_changed':len(changed)}))
 return result['status']!='S5_DEV02_ENGINEERING_CHECKS_COMPLETE'
if __name__=='__main__':raise SystemExit(main())
