"""One fixed locked/offline S5 target build; immutable binary capture BEFORE use."""
import sys;sys.dont_write_bytecode=True
import argparse,json,os,subprocess,time
from pathlib import Path
from reporting import require,Guard,digest,encoded,regular_bytes
from dev10_source import clean,head,tree,git

def build(repo,output,cargo,archive):
 source=head(repo);clean(repo,source);require(not output.exists(),'OUTPUT_EXISTS');output.mkdir(parents=True)
 selected=dict(CARGO_HOME='/workspace/dev01-s5-tools/cargo',RUSTUP_HOME='/workspace/dev01-s5-tools/rustup',CARGO_TARGET_DIR='/workspace/dev10-s5-native-target',RUSTFLAGS='--cfg dev10_real_qualification --check-cfg=cfg(dev10_real_qualification)')
 env={k:v for k,v in os.environ.items()if k not in ('RUSTFLAGS','RUSTDOCFLAGS','RUSTC_WRAPPER','RUSTC_WORKSPACE_WRAPPER')};env.update(selected)
 argv=[str(cargo),'+1.85.0','test','-p','genezis-runtime','--test','dev10_identity_real','--features','dev07-isolated-harness','--locked','--offline','--no-run','--message-format=json']
 start=time.monotonic();p=subprocess.run(argv,cwd=repo,env=env,capture_output=True,timeout=600)
 guard=Guard();guard.persist(output/'stdout.jsonl',p.stdout);guard.persist(output/'stderr.txt',p.stderr)
 tracked=[v.decode().split('\t',1)[1]for v in git(repo,'ls-tree','-r',source).splitlines()]
 paths=[v for v in tracked if(v.startswith('crates/')and v.endswith(('.rs','.toml')))or v in ('Cargo.toml','Cargo.lock','rust-toolchain.toml')]
 pins={v:digest(regular_bytes(repo,v))for v in paths}
 record=dict(source=source,tree=tree(repo,source),argv=argv,selected_environment=selected,actual_exit=p.returncode,duration_seconds=time.monotonic()-start,body_processes_executed=0,pins=pins,stdout_sha256=digest(p.stdout),stderr_sha256=digest(p.stderr),git_inventory_sha256=digest(git(repo,'ls-tree','-rz',source)),builder_sha256=digest(Path(__file__).read_bytes()))
 if p.returncode==0:
  artifacts=[json.loads(line)for line in p.stdout.splitlines()if line.startswith(b'{')];binaries=[v['executable']for v in artifacts if v.get('reason')=='compiler-artifact'and v.get('executable')and v['target']['name']=='dev10_identity_real'];require(len(binaries)==1,'BINARY_INVENTORY')
  binary=Path(binaries[0]);raw=binary.read_bytes();sha=digest(raw);archive.mkdir(parents=True,exist_ok=True);target=archive/sha
  if target.exists():require(digest(target.read_bytes())==sha,'BINARY_ARCHIVE_CONFLICT')
  else:target.write_bytes(raw);target.chmod(0o555)
  record['binaries']=[dict(path=str(target),sha256=sha,original_path=str(binary))]
  for label,args in [('normal',['--list','--format','terse']),('ignored',['--ignored','--list','--format','terse'])]:
   q=subprocess.run([str(target),*args],capture_output=True,timeout=30);guard.persist(output/(label+'.stdout.txt'),q.stdout);guard.persist(output/(label+'.stderr.txt'),q.stderr);record[label]=dict(actual_exit=q.returncode,stdout_sha256=digest(q.stdout),stderr_sha256=digest(q.stderr));require(q.returncode==0 and q.stdout==b'dev10_identity_real: test\n','EXACT_IGNORED_TARGET_INVENTORY')
 guard.persist(output/'RECORD.json',encoded(record));return p.returncode
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','output','cargo','archive'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--qualification-authorized',action='store_true');a=p.parse_args()
 try:require(a.qualification_authorized,'NOT_AUTHORIZED');code=build(a.repo.resolve(),a.output,a.cargo,a.archive)
 except Exception as e:print(json.dumps(dict(status='BUILD_REJECTED',error_class=type(e).__name__,product_execution='NOT_RUN')));code=1
 raise SystemExit(code)
