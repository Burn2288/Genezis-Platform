import hashlib,json,os,subprocess,sys
from pathlib import Path
sys.dont_write_bytecode=True
repo=Path('.dev07-control').resolve();source='47b4d2a5f5d2adaad8f8f586b62a15f5de82e567';source_tree='6a89495e5dc7c401b50ce5126d136a142660d9ea'
q=Path('.dev07-next-source/docs/development/DEV-07/qualification').resolve();sys.path.insert(0,str(q))
from privacy import Guard
guard=Guard();b=json.loads((repo/'docs/development/DEV-07/qualification/control_binding.json').read_bytes());assert b['source']==source and b['tree']==source_tree
root=Path('.ci7/validated-46917495160/evidence').resolve();summary=json.loads(Path('.ci7/SUCCESS_VERIFICATION.json').read_bytes());assert summary['all_requirements_pass']and summary['source']==source
git=lambda *args,**kw:subprocess.check_output(['git','-c','safe.directory='+repo.as_posix(),'-C',str(repo),*args],**kw)
def entries(ref):return{line.split(b'\t',1)[1].decode():line.split(b'\t',1)[0].decode()for line in git('ls-tree','-r','-z',ref).split(b'\0')if line}
before=entries(source);prefix='docs/development/DEV-07/evidence/final/';assert not any(p.startswith(prefix)for p in before)
paths=sorted(b['artifact_paths']);assert set(paths)=={p.relative_to(root).as_posix()for p in root.rglob('*')if p.is_file()}
files=[root/p for p in paths];assert all('\n'not in p.as_posix()and '\r'not in p.as_posix()and '"'not in p.as_posix()for p in files)
oids=git('hash-object','-w','--no-filters','--stdin-paths',input=('\n'.join(p.as_posix()for p in files)+'\n').encode()).decode().splitlines();assert len(oids)==len(paths)
outputs=[]
for path,file,oid in zip(paths,files,oids):
 data=file.read_bytes();guard.inspect(data);assert hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()==oid
 outputs.append({'path':prefix+path,'mode':'100644','type':'blob','git_blob':oid,'sha256':hashlib.sha256(data).hexdigest(),'bytes':len(data)})
index=Path('.ci7/delivery.index').resolve();assert not index.exists();env=dict(os.environ,GIT_INDEX_FILE=str(index));git('read-tree',source,env=env)
records=b''.join(('100644 '+row['git_blob']+'\t'+row['path']).encode()+b'\0'for row in outputs)
git('update-index','-z','--index-info',input=records,env=env)
tree=git('write-tree',env=env).decode().strip();commit=git('commit-tree',tree,'-p',source,input=b'delivery(dev07): preserve exact qualified source and actual allowlisted CI outputs\n').decode().strip()
after=entries(commit);assert len(after)==len(before)+len(outputs);assert all(after.get(p)==v for p,v in before.items());assert set(after)-set(before)=={row['path']for row in outputs}
for row in outputs:assert after[row['path']]==row['mode']+' '+row['type']+' '+row['git_blob']
assert git('rev-parse',commit+':docs/d2/v2').decode().strip()=='edc8f929ceea476e7a3a269e6417b69d10247f5f'
git('update-ref','refs/heads/dev/dev-07-delivery',commit,'0'*40)
proof={'status':'ACTUAL_MINIMAL_DELIVERY_PRESERVES_ALL_QUALIFIED_ENTRIES','source':source,'source_tree':source_tree,'delivery':commit,'delivery_tree':tree,'delivery_parent':source,'qualified_source_entries':len(before),'qualified_source_entries_unchanged':True,'raw_output_entries':len(outputs),'raw_output_prefix':prefix,'only_allowlisted_raw_outputs_added':True,'total_delivery_entries':len(after),'control':'5c4c6b66041321c535ca8f27e7c4d23684a4b9c9','run_id':46917495160,'job_id':143589443631,'artifact_id':15627001385,'artifact_zip_sha256':summary['artifact_zip_sha256'],'source_sha256_inventory_path':prefix+'SOURCE_INPUTS.json','source_sha256_inventory_verified_by_exact_source_collector':True,'frozen_D2_preserved':True,'audit_1':'PENDING','audit_2':'PENDING','merge':'NOT_MERGED','achieved_level':'NONE','production_ready':False}
Path('.ci7/DELIVERY_APPLICABILITY.json').write_bytes((json.dumps(proof,indent=2)+'\n').encode());Path('.ci7/DELIVERY_OUTPUTS.json').write_bytes((json.dumps(outputs,indent=2)+'\n').encode());print(json.dumps(proof))
