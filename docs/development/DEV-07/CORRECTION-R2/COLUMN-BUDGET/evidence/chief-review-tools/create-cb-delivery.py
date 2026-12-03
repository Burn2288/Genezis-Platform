"""Minimal new R2 delivery, preserving all exact qualified source Git entries."""
import hashlib,json,os,subprocess,sys
from pathlib import Path
sys.dont_write_bytecode=True
repo=Path('.dev07-checkout').resolve();root=Path('.ci7-cb').resolve();summary=json.loads((root/'SUCCESS_VERIFICATION.json').read_bytes())
source=summary['source'];source_tree=summary['tree'];run=summary['run_id'];b=json.loads(Path('.dev07-control/docs/development/DEV-07/qualification/control_binding.json').read_bytes())
assert summary['all_requirements_pass']and summary['CI_collection_manifest_identical']and source==b['source']and source_tree==b['tree']
sys.path.insert(0,str(Path('.dev07-cb-source/docs/development/DEV-07/qualification').resolve()));from privacy import Guard
guard=Guard();git=lambda *args,**kw:subprocess.check_output(['git','-c','safe.directory='+repo.as_posix(),'-C',str(repo),*args],**kw)
def entries(ref):return{line.split(b'\t',1)[1].decode():line.split(b'\t',1)[0].decode()for line in git('ls-tree','-r','-z',ref).split(b'\0')if line}
before=entries(source);prefix='docs/development/DEV-07/CORRECTION-R2/COLUMN-BUDGET/evidence/final/';assert not any(p.startswith(prefix)for p in before)
actual=root/('validated-'+str(run))/'evidence';paths=sorted(b['artifact_paths']);assert set(paths)=={p.relative_to(actual).as_posix()for p in actual.rglob('*')if p.is_file()}
files=[actual/p for p in paths];assert all(not f.is_symlink()and '\n'not in f.as_posix()and '\r'not in f.as_posix()and '"'not in f.as_posix()for f in files)
oids=git('hash-object','-w','--no-filters','--stdin-paths',input=('\n'.join(f.as_posix()for f in files)+'\n').encode()).decode().splitlines();assert len(oids)==len(paths)
outputs=[]
for path,file,oid in zip(paths,files,oids):
 data=file.read_bytes();guard.inspect(data);assert hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()==oid
 outputs.append({'path':prefix+path,'mode':'100644','type':'blob','git_blob':oid,'sha256':hashlib.sha256(data).hexdigest(),'bytes':len(data)})
index=root/'delivery.index';assert not index.exists();env=dict(os.environ,GIT_INDEX_FILE=str(index));git('read-tree',source,env=env)
git('update-index','-z','--index-info',input=b''.join(('100644 '+row['git_blob']+'\t'+row['path']).encode()+b'\0'for row in outputs),env=env)
tree=git('write-tree',env=env).decode().strip();commit=git('commit-tree',tree,'-p',source,input=b'delivery(dev07-column-budget): preserve exact qualified source and actual allowlisted full CI outputs\n').decode().strip()
after=entries(commit);assert len(after)==len(before)+len(outputs)and all(after.get(p)==v for p,v in before.items())
assert set(after)-set(before)=={row['path']for row in outputs}
for row in outputs:assert after[row['path']]=='100644 blob '+row['git_blob']
assert git('rev-parse',commit+':docs/d2/v2').decode().strip()=='edc8f929ceea476e7a3a269e6417b69d10247f5f'
ref='refs/heads/dev/dev-07-r2-column-budget-delivery';git('update-ref',ref,commit,'0'*40)
proof={'status':'ACTUAL_COLUMN_BUDGET_MINIMAL_DELIVERY_PRESERVES_ALL_QUALIFIED_ENTRIES','source':source,'source_tree':source_tree,'delivery':commit,'delivery_tree':tree,'delivery_parent':source,'qualified_source_entries':len(before),'qualified_source_entries_unchanged':True,'raw_output_entries':len(outputs),'raw_output_prefix':prefix,'only_allowlisted_raw_outputs_added':True,'total_delivery_entries':len(after),'control':summary['control'],'run_id':run,'job_id':summary['job_id'],'artifact_id':summary['artifact_id'],'artifact_zip_sha256':summary['artifact_zip_sha256'],'source_sha256_inventory_path':prefix+'SOURCE_INPUTS.json','source_sha256_inventory_verified_by_exact_source_collector':True,'frozen_D2_preserved':True,'delivery_branch':ref,'audit1':'CORRECTIONS_REQUIRED','audit2':'CORRECTIONS_REQUIRED','merge':'NOT_MERGED','achieved_level':'NONE','production_ready':False}
(root/'DELIVERY_APPLICABILITY.json').write_bytes((json.dumps(proof,indent=2)+'\n').encode());(root/'DELIVERY_OUTPUTS.json').write_bytes((json.dumps(outputs,indent=2)+'\n').encode());print(json.dumps(proof))
