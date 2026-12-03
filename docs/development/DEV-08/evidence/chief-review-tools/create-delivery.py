"""Append only verified DEV08 allowlisted CI outputs, preserving all qualified Git entries."""
import hashlib,json,os,subprocess,sys
from pathlib import Path
sys.dont_write_bytecode=True
repo=Path('.dev08-checkout').resolve();root=Path('.ci8').resolve();summary=json.loads((root/'SUCCESS_VERIFICATION.json').read_bytes())
source=summary['source'];run=summary['run_id'];b=json.loads(Path('.dev08-control/docs/development/DEV-08/qualification/control_binding.json').read_bytes())
assert summary['all_requirements_pass']and summary['CI_collection_manifest_identical']and source==b['source']and summary['tree']==b['tree']
sys.path.insert(0,str(Path('.dev08-source/docs/development/DEV-07/qualification').resolve()));from privacy import Guard
guard=Guard()
def git(*a,**kw):return subprocess.check_output(['git','-c','safe.directory='+repo.as_posix(),'-C',str(repo),*a],**kw)
def entries(ref):return{line.split(b'\t',1)[1].decode():line.split(b'\t',1)[0].decode()for line in git('ls-tree','-r','-z',ref).split(b'\0')if line}
before=entries(source);prefix='docs/development/DEV-08/evidence/final/';assert not any(p.startswith(prefix)for p in before)
actual=root/('validated-'+str(run))/'evidence';paths=sorted(b['artifact_paths']);assert set(paths)=={p.relative_to(actual).as_posix()for p in actual.rglob('*')if p.is_file()}
files=[actual/p for p in paths];assert all(not f.is_symlink()and '\n'not in f.as_posix()and '\r'not in f.as_posix()and '"'not in f.as_posix()for f in files)
oids=git('hash-object','-w','--no-filters','--stdin-paths',input=('\n'.join(f.as_posix()for f in files)+'\n').encode()).decode().splitlines();assert len(oids)==len(paths)
outputs=[]
for path,file,oid in zip(paths,files,oids):
 data=file.read_bytes();guard.inspect(data);assert hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()==oid
 outputs.append(dict(path=prefix+path,mode='100644',type='blob',git_blob=oid,sha256=hashlib.sha256(data).hexdigest(),bytes=len(data)))
index=root/'delivery.index';assert not index.exists();env=dict(os.environ,GIT_INDEX_FILE=str(index));git('read-tree',source,env=env)
git('update-index','-z','--index-info',input=b''.join(('100644 '+r['git_blob']+'\t'+r['path']).encode()+b'\0'for r in outputs),env=env)
tree=git('write-tree',env=env).decode().strip();commit=git('commit-tree',tree,'-p',source,input=b'delivery(dev08): preserve exact qualified source and actual allowlisted full CI outputs\n').decode().strip()
after=entries(commit);assert len(after)==len(before)+len(outputs)and all(after.get(p)==v for p,v in before.items())
assert set(after)-set(before)=={r['path']for r in outputs}
for r in outputs:assert after[r['path']]=='100644 blob '+r['git_blob']
assert git('rev-parse',commit+':docs/d2/v2').decode().strip()=='edc8f929ceea476e7a3a269e6417b69d10247f5f'
ref='refs/heads/dev/dev-08-delivery';git('update-ref',ref,commit,'0'*40)
proof=dict(status='ACTUAL_DEV08_DELIVERY_PRESERVES_ALL_QUALIFIED_ENTRIES',source=source,source_tree=b['tree'],delivery=commit,delivery_tree=tree,delivery_parent=source,qualified_source_entries=len(before),qualified_source_entries_unchanged=True,raw_output_entries=len(outputs),raw_output_prefix=prefix,only_allowlisted_raw_outputs_added=True,total_delivery_entries=len(after),control=summary['control'],run_id=run,job_id=summary['job_id'],artifact_id=summary['artifact_id'],artifact_zip_sha256=summary['artifact_zip_sha256'],frozen_D2_preserved=True,delivery_branch=ref,independent_audit_verdict=False,merge='NOT_MERGED',achieved_level='NONE',production_ready=False)
(root/'DELIVERY_APPLICABILITY.json').write_text(json.dumps(proof,indent=2)+'\n',encoding='utf-8');(root/'DELIVERY_OUTPUTS.json').write_text(json.dumps(outputs,indent=2)+'\n',encoding='utf-8');print(json.dumps(proof))
