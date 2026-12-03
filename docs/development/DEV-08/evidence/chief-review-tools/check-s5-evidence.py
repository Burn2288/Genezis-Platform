"""Read exact published targeted evidence, never execute native or full qualification."""
import hashlib,importlib.util,json,subprocess,sys
from pathlib import Path
sys.dont_write_bytecode=True
repo=Path('.dev08-checkout').resolve();ref='815feb779fd82ee16294dcbd045a46f1e3b824a6';prefix='docs/development/DEV-08/evidence/stream-5/native-integration/'
def git(*a,**kw):return subprocess.check_output(['git','-c','safe.directory='+repo.as_posix(),'-C',str(repo),*a],**kw)
entries={v.split(b'\t',1)[1].decode():v.split(b'\t',1)[0].split()for v in git('ls-tree','-r','-z',ref,'--',prefix).split(b'\0')if v}
paths=sorted(entries);raw=git('cat-file','--batch',input=''.join(entries[p][-1].decode()+'\n'for p in paths).encode());offset=0;data={}
for path in paths:
 end=raw.index(b'\n',offset);oid,kind,size=raw[offset:end].split();size=int(size);offset=end+1;body=raw[offset:offset+size];offset+=size
 assert kind==b'blob'and len(body)==size and raw[offset:offset+1]==b'\n';offset+=1;assert entries[path][0]==b'100644'
 data[path[len(prefix):]]=body
assert offset==len(raw)and len(data)==2562
hashes=json.loads(data['HASHES.json']);assert set(hashes)==set(data)-{'HASHES.json'}and len(hashes)==2561
for path,h in hashes.items():assert hashlib.sha256(data[path]).hexdigest()==h,path
sys.path.insert(0,str(repo/'docs/development/DEV-07/qualification'));from privacy import Guard
guard=Guard();out=Path('.dev08-review/s5-native-evidence').resolve()
for path,body in data.items():
 guard.inspect(body);file=out/path
 if file.exists():assert file.read_bytes()==body
 else:guard.persist(file,body)
app=json.loads(data['SOURCE_APPLICABILITY.json']);coverage=json.loads(data['TARGETED_COVERAGE.json']);rows=coverage['cases'];assert len(rows)==len({r['id']for r in rows})==33
assert sum(r['actual_native_invocations']for r in app['attempts'])==coverage['actual_development_native_invocations']==36
for role in ('temporary_composed','compiled'):
 src=app[role+'_source']if role!='compiled'else app['compiled_native_subject'];tree=app[role+'_tree']
 assert git('rev-parse',src+'^{tree}').decode().strip()==tree
# Reproduce the historical review using its exact validator/case bytes, never
# silently import the newer final-source timing/probe contract for older raw.
program_root=Path('.dev08-review/s5-review-programs').resolve();program_source=app['S5_source']
for path in ('docs/development/DEV-08/qualification/dev08_native_facts.py','docs/development/DEV-08/qualification/dev08_observer.py','docs/development/DEV-08/fixtures/native_cases.json'):
 file=program_root/path;body=git('show',program_source+':'+path);file.parent.mkdir(parents=True,exist_ok=True)
 if file.exists():assert file.read_bytes()==body
 else:file.write_bytes(body)
sys.path.insert(0,str(program_root/'docs/development/DEV-08/qualification'));from dev08_native_facts import validate_case,cases
specs={v['id']:v for v in cases(program_root)};assert set(specs)=={r['id']for r in rows}
for row in rows:
 assert row['actual']=='PASS'and row['actual_exit']==0
 assert git('rev-parse',row['actual_source']+'^{tree}').decode().strip()==row['actual_tree']
 assert validate_case(out/row['evidence'],specs[row['id']])==row['facts']
source=app['temporary_composed_source'];compiled=app['compiled_native_subject']
for path in app['runtime_native_paths_byte_identical']:assert git('rev-parse',source+':'+path)==git('rev-parse',compiled+':'+path)
cas='crates/runtime/src/postgres/cas.rs';new=git('show',source+':'+cas);old=git('show',compiled+':'+cas)
assert new.replace(b'        target_os = "linux",\n        dev08_real_qualification\n',b'        target_os = "linux"\n',1)==old
workflow=git('show',ref+':.github/workflows/dev08-qualification.yml');assert b'  push:'in workflow and b'branches: [auditor/dev08-approved-qualification]'in workflow
proof=dict(status='TARGETED_S5_PUBLISHED_HASHES_AND_33_SEMANTIC_CASES_VERIFIED_NOT_FULL_QUALIFICATION',carrier=ref,S5_source=app['S5_source'],S5_tree=app['S5_tree'],temporary_composition=source,compiled_native_subject=compiled,verified_files=2562,verified_hashes=2561,semantic_cases=33,development_native_invocations=36,all_current_cases_revalidated_read_only=True,actual_native_reexecution=False,full_CI=False,remaining='Owner patches; final source/control freeze; one integrated locked qualification; exact-source collection and delivery',INT02='CLOSED_VERIFIED_RESTRICTED_PUSH_NO_MAIN_CHANGE',S5_credited_percent=80)
Path('.dev08-review/S5_TARGETED_REPRODUCIBILITY.json').write_text(json.dumps(proof,indent=2)+'\n',encoding='utf-8');print(json.dumps(proof))
