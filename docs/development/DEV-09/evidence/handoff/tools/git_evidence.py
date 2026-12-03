"""Batched immutable Git reads for Chief evidence verification."""
import subprocess,hashlib
from pathlib import Path
repo=Path('.dev09-checkout').resolve()
def git(*a,**kw):return subprocess.check_output(['git','-c','safe.directory='+repo.as_posix(),'-C',str(repo),*a],**kw)
def entries(ref,prefix=None):
    args=['ls-tree','-r','-z',ref]
    if prefix:args+=['--',prefix]
    result={}
    for row in git(*args).split(b'\0'):
        if row:
            meta,path=row.split(b'\t',1);result[path.decode()]=tuple(meta.decode().split())
    return result
def objects(oids):
    oids=list(dict.fromkeys(oids));raw=git('cat-file','--batch',input=''.join(x+'\n'for x in oids).encode());offset=0;result={}
    for oid in oids:
        end=raw.index(b'\n',offset);actual,kind,size=raw[offset:end].split();size=int(size);offset=end+1
        assert actual.decode()==oid and kind==b'blob'
        data=raw[offset:offset+size];offset+=size;assert raw[offset:offset+1]==b'\n';offset+=1
        assert hashlib.sha1(b'blob '+str(size).encode()+b'\0'+data).hexdigest()==oid
        result[oid]=data
    assert offset==len(raw);return result
def evidence(ref,prefix):
    e=entries(ref,prefix);data=objects(x[2]for x in e.values())
    return{p[len(prefix):]:data[v[2]]for p,v in e.items()}
def verify_inputs(ref,rows):
    e=entries(ref);data=objects(x['blob']for x in rows)
    for row in rows:
        assert e[row['path']][1:] == ('blob',row['blob']),row['path']
        assert hashlib.sha256(data[row['blob']]).hexdigest()==row['sha256'],row['path']
    return len(rows)
