"""Append a finite validated file set to an exact parent without changing any entry.

Chief packaging only; this does not qualify evidence or grant an audit verdict.
Caller supplies the separately verified allowlist and parent, never a branch HEAD.
"""
import argparse,hashlib,json,os,re,subprocess,sys
from pathlib import Path,PurePosixPath
sys.dont_write_bytecode=True
p=argparse.ArgumentParser(description=__doc__)
for n in ('parent','input','allowlist','prefix','branch','receipt','message'):p.add_argument('--'+n,required=True)
a=p.parse_args();repo=Path('.dev09-checkout').resolve();root=Path(a.input).resolve()
assert re.fullmatch('[0-9a-f]{40}',a.parent)
assert a.branch.startswith('dev/dev-09-') and a.branch not in ('dev/dev-09-registry-dispatch','dev/dev-09-source')
prefix=PurePosixPath(a.prefix)
assert not prefix.is_absolute() and '..' not in prefix.parts and a.prefix.startswith('docs/development/DEV-09/')
paths=json.loads(Path(a.allowlist).read_bytes());assert type(paths)is list and len(paths)==len(set(paths))
assert all(type(x)is str and x and PurePosixPath(x).as_posix()==x and not PurePosixPath(x).is_absolute() and '..'not in PurePosixPath(x).parts and ':'not in x and '\\'not in x and '\n'not in x and '\r'not in x and '"'not in x for x in paths)
assert root.is_dir() and not root.is_symlink()
actual=[]
for f in root.rglob('*'):
    assert not f.is_symlink()
    if f.is_file():actual.append(f.relative_to(root).as_posix())
assert set(actual)==set(paths),'INPUT_SET_DIFFERS_FROM_VALIDATED_ALLOWLIST'
def git(*args,**kw):return subprocess.check_output(['git','-c','safe.directory='+repo.as_posix(),'-C',str(repo),*args],**kw)
def entries(ref):return{v.split(b'\t',1)[1].decode():v.split(b'\t',1)[0].decode()for v in git('ls-tree','-r','-z',ref).split(b'\0')if v}
before=entries(a.parent);paths.sort();dest=[(prefix/PurePosixPath(x)).as_posix() for x in paths]
assert not set(before)&set(dest),'CARRIER_CANNOT_OVERWRITE_QUALIFIED_ENTRIES'
sys.path.insert(0,str(repo/'docs/development/DEV-07/qualification'));from privacy import Guard
guard=Guard();files=[root/x for x in paths]
for f in files:guard.inspect(f.read_bytes())
oids=git('hash-object','-w','--no-filters','--stdin-paths',input=('\n'.join(f.as_posix()for f in files)+'\n').encode()).decode().splitlines();assert len(oids)==len(paths)
rows=[]
for path,f,oid in zip(dest,files,oids):
    data=f.read_bytes();assert hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()==oid
    rows.append({'path':path,'mode':'100644','type':'blob','git_blob':oid,'sha256':hashlib.sha256(data).hexdigest(),'bytes':len(data)})
receipt=Path(a.receipt).resolve();assert not receipt.exists();receipt.parent.mkdir(exist_ok=True,parents=True)
index=receipt.with_suffix('.index');assert not index.exists()
env=dict(os.environ,GIT_INDEX_FILE=str(index));git('read-tree',a.parent,env=env)
git('update-index','-z','--index-info',input=b''.join(('100644 '+r['git_blob']+'\t'+r['path']).encode()+b'\0'for r in rows),env=env)
tree=git('write-tree',env=env).decode().strip()
commit=git('commit-tree',tree,'-p',a.parent,input=(a.message+'\n').encode()).decode().strip()
after=entries(commit);assert len(after)==len(before)+len(rows)and all(after.get(x)==v for x,v in before.items())
assert set(after)-set(before)==set(dest)
assert git('rev-parse',commit+':docs/d2/v2').decode().strip()=='edc8f929ceea476e7a3a269e6417b69d10247f5f'
git('update-ref','refs/heads/'+a.branch,commit,'0'*40)
proof={'status':'APPEND_ONLY_ENTRY_IDENTITY_VERIFIED','parent':a.parent,'parent_tree':git('rev-parse',a.parent+'^{tree}').decode().strip(),'commit':commit,'tree':tree,'branch':a.branch,'preserved_entries':len(before),'added_entries':len(rows),'total_entries':len(after),'outputs':rows,'qualification_or_audit_claim':False,'production_ready':False,'achieved_level':'NONE'}
receipt.write_text(json.dumps(proof,indent=2)+'\n',encoding='utf-8')
print(json.dumps({k:v for k,v in proof.items()if k!='outputs'}))
