import hashlib,json,os,subprocess,sys,zipfile
from pathlib import Path,PurePosixPath
sys.dont_write_bytecode=True
repo=Path('.dev07-control').resolve();sys.path.insert(0,str(repo/'docs/development/DEV-07/qualification'))
from privacy import Guard
guard=Guard();source='bd5757b3c60ff042a54d7b6fafef45d80116d77c';control='7bd5d9d72f58bc4c3867668b636bcd69c8c91137';run='46912365618';job='143570952557';artifact='15622966703'
out=Path('.ci7/attempt1-public').resolve();out.mkdir(exist_ok=True)
git=lambda *args,**kwargs:subprocess.check_output(['git','-c','safe.directory='+repo.as_posix(),'-C',str(repo),*args],**kwargs)
def persist(name,data):guard.persist(out/name,data)
for name,endpoint in [('RUN.json',f'actions/runs/{run}'),('JOBS.json',f'actions/runs/{run}/jobs'),('ARTIFACTS.json',f'actions/runs/{run}/artifacts'),('JOB.log',f'actions/jobs/{job}/logs')]:
 if (out/name).exists():guard.inspect((out/name).read_bytes());continue
 data=subprocess.check_output(['gh','api','--allow-escape-sequences','repos/Burn2288/Genezis-Platform/'+endpoint]);persist(name,data)
actual=json.loads((out/'RUN.json').read_bytes());assert actual['head_sha']==control and actual['conclusion']=='failure'
zip_path=Path('.ci7/failed-46912365618.zip');digest=hashlib.sha256(zip_path.read_bytes()).hexdigest();assert digest=='91caa28afd97e83357f450c3672ad31fb662b28022064a6e8e8b2171440d56f3'
with zipfile.ZipFile(zip_path)as z:
 manifest=json.loads(z.read('FAILURE_MANIFEST.json'))
 for name in z.namelist():
  assert not PurePosixPath(name).is_absolute()and '..'not in PurePosixPath(name).parts and ':'not in name and '\\'not in name
  if name.startswith('diagnostics/'):assert hashlib.sha256(z.read(name)).hexdigest()==manifest['safe_hashes'][name.removeprefix('diagnostics/')]
  else:assert name=='FAILURE_MANIFEST.json'
  persist('artifact/'+name,z.read(name))
for original in ('docs/development/DEV-07/qualification/control_binding.json','docs/development/DEV-07/CONTROL_APPROVAL.json'):
 persist('control/'+original,git('show',control+':'+original))
summary={'status':'FAILED_QUALIFICATION_PRESERVED_NOT_READY','source':source,'tree':'2286d84da91e66f076c9b5d766446d55cf8ee1cf','control':control,'run_id':int(run),'job_id':int(job),'artifact_id':int(artifact),'artifact_zip_sha256':digest,'actual_failure':'legacy full_regression exit1; nested DEV04R1 reports16steps; deepest diagnosis excluded by the current failure-stage flattened success allowlist','root_cause':'NOT_YET_ESTABLISHED','action':'S5 directed to diagnose the unchanged failed child on exact source and preserve bounded guarded nested failure logs. No blind full CI rerun.','qualification_pass':False,'independent_verdict':False,'source_modified':False}
persist('ATTEMPT_REPORT.json',(json.dumps(summary,indent=2)+'\n').encode())
persist('PUBLICATION_PROCEDURE.py',Path(__file__).read_bytes())
files=sorted(p for p in out.rglob('*')if p.is_file());hashes={p.relative_to(out).as_posix():hashlib.sha256(p.read_bytes()).hexdigest()for p in files};persist('PUBLICATION_HASHES.json',(json.dumps(hashes,indent=2)+'\n').encode());files=sorted(p for p in out.rglob('*')if p.is_file())
index=Path('.ci7/attempt1.index').resolve();assert not index.exists();env=dict(os.environ,GIT_INDEX_FILE=str(index))
git('read-tree',source,env=env)
prefix='docs/development/DEV-07/evidence/qualification-attempt-1/'
for file in files:
 name=prefix+file.relative_to(out).as_posix();oid=git('hash-object','-w','--stdin',input=file.read_bytes()).decode().strip();git('update-index','--add','--cacheinfo','100644,'+oid+','+name,env=env)
tree=git('write-tree',env=env).decode().strip();commit=git('commit-tree',tree,'-p',source,input=b'docs(dev07): preserve failed exact X7 qualification and guarded diagnostics\n').decode().strip()
def entries(ref):return{line.split(b'\t',1)[1]:line.split(b'\t',1)[0]for line in git('ls-tree','-r','-z',ref).split(b'\0')if line}
before=entries(source);after=entries(commit);assert all(after.get(p)==v for p,v in before.items());assert all(p.decode().startswith(prefix)for p in after.keys()-before.keys())
git('update-ref','refs/heads/dev/dev-07-qualification-attempt-1',commit,'0'*40)
print(json.dumps({'commit':commit,'tree':tree,'added_files':len(files),'source_entries_preserved':len(before),'branch':'dev/dev-07-qualification-attempt-1','status':'FAILED_NOT_QUALIFIED'}))
