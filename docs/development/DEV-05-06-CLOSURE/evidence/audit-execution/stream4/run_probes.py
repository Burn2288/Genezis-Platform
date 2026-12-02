"""Build unchanged exact X6, link external probes, retain source/hash bindings."""
import argparse,hashlib,io,json,os,subprocess,tarfile,sys
sys.dont_write_bytecode=True
from pathlib import Path
from generate_cases import generate
X='ec2534650b3b61b9c6fa7c281153ac7987bee980';XT='c7b66b4970b93c7e907778cf18e05d4d1dd427c1'
M='4c3f0cfe2bc5d3f4eca2a25d5696fc051088b96d';MT='6e463651be01d19db030affff3b3eef8b977489a'
HERE=Path(__file__).resolve().parent;ROOT=HERE.parents[5]
def git(*a):return subprocess.check_output(['git',*a],cwd=ROOT)
def sha(b):return hashlib.sha256(b).hexdigest()
def tree(sha):return git('rev-parse',sha+'^{tree}').decode().strip()
def entries(sha):
 return dict(row.split(b'\t',1)[::-1] for row in git('ls-tree','-rz','--full-tree',sha).split(b'\0') if row)
def main():
 p=argparse.ArgumentParser();p.add_argument('--work',type=Path,required=True);a=p.parse_args();a.work.mkdir();src=a.work/'source';src.mkdir()
 assert tree(X)==XT and tree(M)==MT
 x,m=entries(X),entries(M);assert all(m.get(k)==v for k,v in x.items())
 with tarfile.open(fileobj=io.BytesIO(git('archive',X))) as t:t.extractall(src,filter='data')
 before={str(p.relative_to(src)):sha(p.read_bytes()) for p in src.rglob('*') if p.is_file()}
 schema=json.loads((src/'docs/d2/v2/schemas/deployment-config.schema.json').read_text());cases=generate(schema)
 wire=''.join(json.dumps(c,ensure_ascii=False)+'\n' for c in cases);(HERE/'cases.jsonl').write_text(wire)
 commands=[]
 def run(name,cmd,input=None):
  r=subprocess.run(cmd,cwd=src,input=input,capture_output=True);(HERE/(name+'.stdout.txt')).write_bytes(r.stdout);(HERE/(name+'.stderr.txt')).write_bytes(r.stderr)
  commands.append({'name':name,'argv':[str(x) for x in cmd],'exit':r.returncode,'stdout_sha256':sha(r.stdout),'stderr_sha256':sha(r.stderr)})
  r.check_returncode();return r.stdout
 cargo=Path(os.environ.get('CARGO_HOME',str(Path.home()/'.cargo')))/'bin/cargo'
 rustc=Path(os.environ.get('CARGO_HOME',str(Path.home()/'.cargo')))/'bin/rustc'
 run('cargo_version',[str(cargo),'--version']);run('rustc_version',[str(rustc),'--version'])
 target=a.work/'target'
 run('build',[str(cargo),'build','-p','genezis-runtime','--release','--locked','--offline','--target-dir',str(target)])
 deps=target/'release/deps'
 external=[]
 for name in ['genezis_runtime','genezis_contracts','serde_json']:
  libs=list(deps.glob('lib'+name+'-*.rlib'));assert len(libs)==1,(name,libs)
  external += ['--extern',name+'='+str(libs[0])]
 binary=a.work/'probe'
 run('compile',[str(rustc),'--edition=2024',str(HERE/'probe.rs'),*external,'-L','dependency='+str(deps),'-o',str(binary)])
 raw=run('execute',[str(binary)],wire.encode());observations=[json.loads(line) for line in raw.splitlines()]
 assert len(observations)==len(cases)
 failures=[];groups={}
 for c,o in zip(cases,observations):
  assert c['id']==o['id'];want=c['expected'];actual=o['actual'];matched=True
  for k,v in want.items():
   if k=='provenance_subset':matched &= all(actual.get('inspection',{}).get('provenance',{}).get(f)==p for f,p in v.items())
   elif k=='dependency_kind':f,kind=v;matched &= actual.get('dependency_kinds',{}).get(f)==kind
   else:matched &= actual.get(k)==v
  if c['op'] in ('effective','diff','ref'):
   diagnostic=json.dumps(actual,ensure_ascii=False)
   matched &= 'cross_synthetic' not in diagnostic and '/nonexistent/cross' not in diagnostic
  if not matched:failures.append({'id':c['id'],'expected':want,'actual':actual})
  g=groups.setdefault(c['group'],{'cases':0,'matched':0});g['cases']+=1;g['matched']+=int(matched)
 changed=[p for p,h in before.items() if not (src/p).is_file() or sha((src/p).read_bytes())!=h];assert not changed
 inputs=['Cargo.toml','Cargo.lock','rust-toolchain.toml','crates/runtime/Cargo.toml','crates/runtime/src/config/mod.rs','crates/runtime/src/config/parse.rs','crates/runtime/src/config/validate.rs','crates/runtime/src/effective_config.rs','crates/runtime/src/secret_resolver/mod.rs','crates/contracts/src/positive_integer.rs','docs/d2/v2/BUILD_RUN_CONFIG.md','docs/d2/v2/schemas/deployment-config.schema.json']
 result={'kind':'ENGINEERING_CROSS_REVIEW_NOT_AUDIT2_VERDICT','source':X,'source_tree':XT,'merge_subject':M,'merge_tree':MT,'source_entries_preserved_in_M':len(x),'source_files_changed':changed,'cases':len(cases),'groups':groups,'mismatches':failures,'commands':commands,'inputs':[{ 'path':p,'sha256':before[p]} for p in inputs],'probe_sha256':sha((HERE/'probe.rs').read_bytes()),'generator_sha256':sha((HERE/'generate_cases.py').read_bytes()),'runner_sha256':sha(Path(__file__).read_bytes()),'cases_sha256':sha(wire.encode()),'authorship_limit':'S4 authored historical loader, release authorization/composition, CLI and snapshots; no independent credit for these. Focus non-authored S2 numeric/effective and S3 grammar; source mutation prohibited.'}
 (HERE/'CROSS_REVIEW.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n')
 print(json.dumps({'cases':len(cases),'groups':groups,'mismatches':len(failures),'source_changed':changed}));return bool(failures)
if __name__=='__main__':raise SystemExit(main())
