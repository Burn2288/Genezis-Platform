"""S5 clean DEV-01 reproduction. Requires chief's exact integrated source X.
No source editing, additional members, config harness injection or service launch.
"""
import argparse,hashlib,io,json,os,re,shutil,subprocess,sys,tarfile,time
from pathlib import Path
HERE='docs/development/DEV-01/evidence/'
REQUIRED={'valid_defaults','duplicate_key','unknown_key','missing_required','wrong_type','oversize','invalid_utf8','enum','bounds','static_combination'}
def sha(data):return hashlib.sha256(data).hexdigest()
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--repo',type=Path,required=True);p.add_argument('--source-sha',required=True);p.add_argument('--source-tree',required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--cargo-bin',type=Path,required=True);p.add_argument('--cargo-home',type=Path,required=True);p.add_argument('--rustup-home',type=Path,required=True);p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args()
 if not a.qualification_authorized:p.error('Chief exact X authorization is required')
 if not all(re.fullmatch('[0-9a-f]{40}',s)for s in [a.source_sha,a.source_tree]):p.error('Exact commit and tree required')
 repo=a.repo.resolve();out=a.output.resolve()
 if out.exists():p.error('Use a new output directory; prior results are never overwritten')
 def git(*args):return subprocess.check_output(['git','-C',str(repo),*args])
 assert git('rev-parse',a.source_sha+'^{commit}').decode().strip()==a.source_sha
 assert git('rev-parse',a.source_sha+'^{tree}').decode().strip()==a.source_tree
 assert Path(__file__).read_bytes()==git('show',a.source_sha+':'+HERE+'run_checks.py'),'Runner must be included unchanged in X'
 coverage=json.loads(git('show',a.source_sha+':'+HERE+'config_coverage.json'))
 assert coverage['status']=='REVIEWED_AGAINST_S4_SOURCE','Map actual S4 test names before freezing X'
 assert set(coverage['requirements'])==REQUIRED
 assert all(v.get('tests')and v.get('source_refs')and v.get('assertion_review')for v in coverage['requirements'].values())
 out.mkdir(parents=True);root=out/'source';root.mkdir();logs=out/'logs';logs.mkdir();inputs=[]
 archive=git('archive','--format=tar',a.source_sha)
 with tarfile.open(fileobj=io.BytesIO(archive))as tar:
  for member in tar:
   path=Path(member.name)
   assert not path.is_absolute()and '..'not in path.parts
   if member.isdir():continue
   assert member.isfile(),'Only ordinary source files supported'
   data=tar.extractfile(member).read();dest=root/path;dest.parent.mkdir(parents=True,exist_ok=True);dest.write_bytes(data);dest.chmod(0o755 if member.mode&0o111 else 0o644)
   inputs.append({'path':str(path),'sha256':sha(data),'bytes':len(data)})
 # Targets live outside pristine source, and ambient build/config overrides are removed.
 env={k:v for k,v in os.environ.items()if not k.startswith(('CARGO_','RUSTUP_'))and k not in ['RUSTFLAGS','RUSTDOCFLAGS','RUSTC','RUSTC_WRAPPER','RUSTC_WORKSPACE_WRAPPER']}
 env.update(CARGO_HOME=str(a.cargo_home.resolve()),RUSTUP_HOME=str(a.rustup_home.resolve()),CARGO_TARGET_DIR=str(out/'target'),CARGO_INCREMENTAL='0',SOURCE_DATE_EPOCH=git('show','-s','--format=%ct',a.source_sha).decode().strip())
 env['PATH']=str(a.cargo_bin.resolve())+os.pathsep+env.get('PATH','')
 cargo=[str(a.cargo_bin.resolve()/'cargo'),'+1.85.0'];steps=[];result={'status':'CHANGES_REQUIRED','source_sha':a.source_sha,'source_tree':a.source_tree,'steps':steps,'source_inputs':inputs,'source_archive_sha256':sha(archive),'runner_sha256':sha(Path(__file__).read_bytes()),'scratch_instrumentation':'NONE','independent_audit':'NOT_ASSIGNED','audit_2':'UNASSIGNED','boundary':'Build/CLI/static config engineering verification only; no DB/listener/serve/readiness/domain/live/deploy/purchases. No bitwise reproducibility claim.'}
 def record(name,argv,expected=0,stdin=None):
  started=time.monotonic()
  try:
   process=subprocess.run(argv,cwd=root,env=env,input=stdin,capture_output=True,timeout=600);code=process.returncode;stdout=process.stdout;stderr=process.stderr
  except subprocess.TimeoutExpired as error:
   code=None;stdout=error.stdout or b'';stderr=error.stderr or b''
  for stream,data in [('stdout',stdout),('stderr',stderr)]:
   (logs/(name+'.'+stream+'.txt')).write_bytes(data)
  entry={'id':name,'argv':[str(s).replace(str(root),'$SOURCE').replace(str(a.cargo_bin.resolve()),'$CARGO_BIN')for s in argv],'expected_exit':expected,'actual_exit':code,'matched':code==expected,'elapsed_seconds':round(time.monotonic()-started,3),'stdout_sha256':sha(stdout),'stderr_sha256':sha(stderr)};steps.append(entry)
  assert code==expected,(name,code,expected)
  return stdout.decode('utf-8',errors='replace'),stderr.decode('utf-8',errors='replace')
 try:
  text,_=record('rustc_version',[str(a.cargo_bin.resolve()/'rustc'),'+1.85.0','--version','--verbose']);assert 'release: 1.85.0'in text
  text,_=record('cargo_version',cargo+['--version']);assert text.startswith('cargo 1.85.0 ')
  metadata,_=record('workspace',cargo+['metadata','--no-deps','--format-version','1','--locked']);metadata=json.loads(metadata)
  packages={v['id']:v for v in metadata['packages']};members=[packages[k]for k in metadata['workspace_members']]
  assert {str(Path(v['manifest_path']).parent.relative_to(root))for v in members}=={'apps/core','crates/contracts','crates/runtime'}
  core=next(v for v in members if Path(v['manifest_path']).parent==root/'apps/core');assert any(t['name']=='genezis-core'and 'bin'in t['kind']for t in core['targets'])
  record('release_build',cargo+['build','--workspace','--release','--locked'])
  binary=out/'target/release/genezis-core';result['binary']={'sha256':sha(binary.read_bytes()),'bytes':binary.stat().st_size,'version':core['version']}
  text,_=record('help',[str(binary),'--help']);assert '--help'in text and '--version'in text
  text,_=record('version',[str(binary),'--version']);assert text.strip()=='genezis-core '+core['version']
  for name,args in [('serve',['serve']),('unknown',['__dev01_unsupported__']),('unknown_option',['--__dev01_unsupported__']),('empty',[])]:
   stdout,stderr=record(name,[str(binary),*args],64);assert (stdout+stderr).strip(),'Unsupported command must explain refusal'
  text,_=record('workspace_tests',cargo+['test','--workspace','--locked','--','--test-threads=1'])
  passed=set(re.findall(r'^test (\S+) \.\.\. ok$',text,re.M));assert passed,'Must actually execute Rust tests'
  result['config_coverage']={}
  for requirement,item in coverage['requirements'].items():
   assert set(item['tests'])<=passed,(requirement,'required test did not execute successfully')
   for ref in item['source_refs']:
    assert ref['path']in {r['path']for r in inputs};data=(root/ref['path']).read_bytes();assert sha(data)==ref['sha256']
   result['config_coverage'][requirement]={'tests':item['tests'],'all_passed':True,'assertion_review':item['assertion_review']}
  result['status']='S5_ENGINEERING_CHECKS_COMPLETE'
 except Exception as error:
  result['failure']={'class':type(error).__name__,'detail':str(error).replace(str(root),'$SOURCE')};result['status']='CHANGES_REQUIRED'
 finally:
  changed=[v['path']for v in inputs if not(root/v['path']).is_file()or sha((root/v['path']).read_bytes())!=v['sha256']]
  result['source_files_changed']=changed
  if changed:result['status']='CHANGES_REQUIRED'
  result['input_manifest_sha256']=sha(json.dumps(inputs,sort_keys=True,separators=(',',':')).encode())
  (out/'RESULT.json').write_text(json.dumps(result,indent=2)+'\n')
  print(json.dumps({'status':result['status'],'source_sha':a.source_sha,'steps':len(steps),'source_files_changed':len(changed)}))
 return result['status']!='S5_ENGINEERING_CHECKS_COMPLETE'
if __name__=='__main__':raise SystemExit(main())
