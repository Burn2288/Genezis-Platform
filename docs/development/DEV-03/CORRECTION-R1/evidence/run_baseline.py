"""Pinned real Rust reproduction of the two exact signed audit snapshots on old X3."""
import argparse,hashlib,io,json,os,subprocess,tarfile
from pathlib import Path
HERE='docs/development/DEV-03/CORRECTION-R1/'
OLD='f1f447e984f7f9d8448360ae78949beefdcf1798'
def sha(b):return hashlib.sha256(b).hexdigest()
def main():
 p=argparse.ArgumentParser(description=__doc__)
 for n in ['repo','output','cargo-home','rustup-home']:p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--checker-sha',required=True);a=p.parse_args();out=a.output.resolve()
 def git(*args):return subprocess.check_output(['git','-C',str(a.repo),*args])
 assert Path(__file__).read_bytes()==git('show',a.checker_sha+':'+HERE+'evidence/run_baseline.py');raw=git('show',a.checker_sha+':'+HERE+'fixtures/audit_cases.jsonl');cases=[json.loads(s)for s in raw.splitlines()];assert len(cases)==2
 for c in cases:
  added=next(e for e in c['entries']if e['path']==c['proof']['added_path']);manifest=next(e for e in c['entries']if e['path']=='release.json');assert sha(bytes.fromhex(added['bytes_hex']))==c['proof']['file_sha256'];assert sha(bytes.fromhex(manifest['bytes_hex']))==c['proof']['manifest_sha256'];assert sha(c['authorization'].encode())==c['proof']['authorization_sha256']
 assert not out.exists();out.mkdir(parents=True);root=out/'source';root.mkdir();logs=out/'logs';logs.mkdir();inputs=[]
 with tarfile.open(fileobj=io.BytesIO(git('archive',OLD)))as tar:
  for item in tar:
   path=Path(item.name);assert not path.is_absolute()and '..'not in path.parts
   if item.isdir():continue
   assert item.isfile();b=tar.extractfile(item).read();f=root/path;f.parent.mkdir(parents=True,exist_ok=True);f.write_bytes(b);f.chmod(0o755 if item.mode&0o111 else 0o644);inputs.append({'path':str(path),'sha256':sha(b),'bytes':len(b)})
 env={k:v for k,v in os.environ.items()if not k.startswith(('CARGO_','RUSTUP_'))and k not in ['RUSTFLAGS','RUSTDOCFLAGS','RUSTC','RUSTC_WRAPPER']};env.update(CARGO_HOME=str(a.cargo_home.resolve()),RUSTUP_HOME=str(a.rustup_home.resolve()),CARGO_TARGET_DIR=str(out/'target'));bin=a.cargo_home.resolve()/'bin';env['PATH']=str(bin)+os.pathsep+env.get('PATH','');steps=[]
 result={'status':'CHANGES_REQUIRED','source_sha':OLD,'source_tree':git('rev-parse',OLD+'^{tree}').decode().strip(),'checker_sha':a.checker_sha,'source_inputs':inputs,'steps':steps,'input_sha256':sha(raw),'scope':'Fresh old-X3 runtime release build and external harness only. Synthetic; no OS adapter/SQL/startup/live/full verifier; no extra AI/PASS.'}
 def run(name,args,data=None):
  r=subprocess.run(args,cwd=root,env=env,input=data,capture_output=True,timeout=600)
  for stream,b in [('stdout',r.stdout),('stderr',r.stderr)]:(logs/(name+'.'+stream+'.txt')).write_bytes(b)
  steps.append({'id':name,'argv':args,'expected_exit':0,'actual_exit':r.returncode,'stdout_sha256':sha(r.stdout),'stderr_sha256':sha(r.stderr)});assert r.returncode==0;return r.stdout
 try:
  run('rustc_version',[str(bin/'rustc'),'+1.85.0','--version','--verbose']);run('cargo_version',[str(bin/'cargo'),'+1.85.0','--version']);run('linux',['uname','-srmo']);run('glibc',['getconf','GNU_LIBC_VERSION']);run('runtime_build',[str(bin/'cargo'),'+1.85.0','build','-p','genezis-runtime','--release','--locked'])
  probe=out/'probe.rs';probe.write_bytes(git('show',a.checker_sha+':'+HERE+'fixtures/probe.rs'));deps=out/'target/release/deps';argv=[str(bin/'rustc'),'+1.85.0','--edition=2024',str(probe),'-L','dependency='+str(deps),'-o',str(out/'probe')];pins={}
  for name in ['genezis_runtime','serde_json']:
   libs=list(deps.glob('lib'+name+'-*.rlib'));assert len(libs)==1;argv+=['--extern',name+'='+str(libs[0])];pins[name]=sha(libs[0].read_bytes())
  run('probe_compile',argv);stdout=run('probe_execute',[str(out/'probe')],raw);rows=[json.loads(s)for s in stdout.splitlines()];assert len(rows)==2 and all(r['integrity']is True and r['combined']is True for r in rows)
  result.update(status='BASELINE_BOTH_SIGNED_EXCLUDED_SNAPSHOTS_ACCEPTED',rows=rows,rlib_sha256=pins,probe_sha256=sha(probe.read_bytes()),executable_sha256=sha((out/'probe').read_bytes()),report_digests_match=[c['proof']for c in cases])
 except Exception as e:result['failure']={'class':type(e).__name__,'detail':str(e)}
 finally:
  changed=[r['path']for r in inputs if sha((root/r['path']).read_bytes())!=r['sha256']];result['source_files_changed']=changed
  if changed:result['status']='CHANGES_REQUIRED'
  (out/'RESULT.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps({'status':result['status'],'rows':result.get('rows'),'source_files_changed':len(changed)}))
 return result['status']!='BASELINE_BOTH_SIGNED_EXCLUDED_SNAPSHOTS_ACCEPTED'
if __name__=='__main__':raise SystemExit(main())
