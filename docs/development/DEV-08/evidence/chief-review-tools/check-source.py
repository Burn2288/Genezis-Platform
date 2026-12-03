"""Static source-scope verification using batched Git objects; no product execution."""
import hashlib,json,subprocess,sys
from pathlib import Path
repo=Path('.dev08-checkout').resolve();base='e235e7c64d75cbc8a2023b845ddb889b8168989c'
def git(*a,**kw):return subprocess.check_output(['git','-c','safe.directory='+repo.as_posix(),'-C',str(repo),*a],**kw)
def entries(ref):return{v.split(b'\t',1)[1].decode():v.split(b'\t',1)[0].decode()for v in git('ls-tree','-r','-z',ref).split(b'\0')if v}
source=git('rev-parse',sys.argv[1]if len(sys.argv)>1 else'HEAD').decode().strip();before=entries(base);after=entries(source)
assert not set(before)-set(after),'SOURCE_DELETION'
changed={p:v for p,v in after.items()if before.get(p)!=v}
allowed={'AGENTS.md','crates/runtime/src/postgres/mod.rs','.github/workflows/dev08-qualification.yml','crates/runtime/tests/dev08_transaction_real.rs','crates/runtime/src/postgres/unit_of_work.rs','crates/runtime/src/postgres/record_version.rs','crates/runtime/src/postgres/cas.rs','crates/runtime/src/postgres/idempotency.rs','crates/runtime/src/postgres/transaction_audit.rs'}
for path,entry in changed.items():
 assert path in allowed or path.startswith(('docs/development/DEV-08/','crates/runtime/src/postgres/unit_of_work/')),path
 assert entry.startswith(('100644 blob ','100755 blob ')),(path,entry)
for path in before:
 if path.startswith('docs/d2/v2/'):assert before[path]==after[path],path
assert git('rev-parse',source+':docs/d2/v2').decode().strip()=='edc8f929ceea476e7a3a269e6417b69d10247f5f'
mod='crates/runtime/src/postgres/mod.rs';assert git('show',source+':'+mod).startswith(git('show',base+':'+mod))
for path in ('Cargo.toml','Cargo.lock','crates/runtime/Cargo.toml','crates/runtime/src/postgres/connection.rs','crates/runtime/src/postgres/inspection.rs','crates/runtime/src/postgres/migration.rs','crates/runtime/src/postgres/startup.rs','migrations/phase0.sql'):assert before[path]==after[path],path
paths=sorted(changed);raw=git('cat-file','--batch',input=''.join(changed[p].split()[-1]+'\n'for p in paths).encode());offset=0;rows=[]
for path in paths:
 end=raw.index(b'\n',offset);oid,kind,size=raw[offset:end].split();size=int(size);offset=end+1;data=raw[offset:offset+size];offset+=size
 assert kind==b'blob'and len(data)==size and raw[offset:offset+1]==b'\n';offset+=1
 assert oid.decode()==changed[path].split()[-1]
 rows.append(dict(status='M'if path in before else'A',path=path,entry=changed[path],sha256=hashlib.sha256(data).hexdigest()))
assert offset==len(raw)
report=dict(status='ALLOWED_SOURCE_DIFF_VERIFIED',source=source,tree=git('rev-parse',source+'^{tree}').decode().strip(),baseline=base,D2_unchanged=True,old_programs_tests_dependencies_unchanged=True,changed_paths=rows,qualified=False,verification_kind='static_git_input_identity_not_test_execution')
Path('.dev08-review/SOURCE_SCOPE_REVIEW.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print(json.dumps({k:v for k,v in report.items()if k!='changed_paths'}|{'changed_paths':len(rows)}))
