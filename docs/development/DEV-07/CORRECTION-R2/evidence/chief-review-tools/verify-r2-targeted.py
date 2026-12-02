"""Read-only original S5 proof hashes, source identity and SQL rollback facts."""
import hashlib,json,os,subprocess,sys
from pathlib import Path
sys.dont_write_bytecode=True
repo=Path('.dev07-r2-source').resolve();root=repo/'docs/development/DEV-07/CORRECTION-R2';e=root/'evidence/stream-5/targeted'
def git(*a,**kw):return subprocess.check_output(['git','-c','safe.directory='+repo.as_posix(),'-C',str(repo),*a],**kw)
assert not git('status','--porcelain')
h=json.loads((e/'HASHES.json').read_bytes());assert set(h)=={p.relative_to(e).as_posix()for p in e.rglob('*')if p.is_file()}-{'HASHES.json'}
for path,digest in h.items():assert hashlib.sha256((e/path).read_bytes()).hexdigest()==digest,path
m=json.loads((e/'COMPOSED_GIT_INPUT_MANIFEST.json').read_bytes());assert git('rev-parse',m['source']+'^{tree}').decode().strip()==m['tree']
entries={line.split(b'\t',1)[1].decode():line.split(b'\t',1)[0].decode().split()for line in git('ls-tree','-r','-z',m['source']).split(b'\0')if line}
assert len(entries)==len(m['files']) and len({row['path']for row in m['files']})==len(entries)
for row in m['files']:
 assert entries[row['path']]==[row['mode'],row['type'],row['blob']]
 # Git hash-object validates the complete manifest preimages in one batch below.
raw=git('cat-file','--batch',input=''.join(row['blob']+'\n'for row in m['files']).encode());offset=0
for row in m['files']:
 end=raw.index(b'\n',offset);header=raw[offset:end].split();size=int(header[2]);data=raw[end+1:end+1+size];offset=end+2+size
 assert header[0].decode()==row['blob'] and size==row['bytes'] and hashlib.sha256(data).hexdigest()==row['sha256'],row['path']
assert offset==len(raw)
app=json.loads((e/'SOURCE_APPLICABILITY.json').read_bytes())
for subject in app:
 assert git('rev-parse',subject['actual_source']+'^{tree}').decode().strip()==subject['actual_tree']
 assert not git('diff','--name-only',subject['actual_source'],'HEAD','--','crates','apps','Cargo.toml','Cargo.lock','migrations','vendor').strip()
 for path in subject['identical_product_native_and_SQL_inputs']:
  assert git('show',subject['actual_source']+':'+path)==git('show','HEAD:'+path),path
rollback=e/'rollback-02';r=json.loads((rollback/'RESULT.json').read_bytes());assert len(r['cases'])==1 and r['cases'][0]['id']=='M-rollback' and r['cases'][0]['actual']=='PASS'
logs=rollback/'logs'
assert(logs/'M-rollback-before-catalog-ledger.stdout.txt').read_bytes()==(logs/'M-rollback-after-catalog-ledger.stdout.txt').read_bytes()
assert(logs/'atomic-rollback-proof.stdout.txt').read_bytes().splitlines()==[b'0',b't']
assert(logs/'M-rollback-second-preserved.stdout.txt').read_bytes().strip()==b't'
error=b''.join((logs/('M-rollback-postgresql-error-log.'+s+'.txt')).read_bytes()for s in ('stdout','stderr'))
assert b'relation "dev07_fixture_second" already exists'in error
spec=next(c for c in json.loads((repo/'docs/development/DEV-07/fixtures/cases.json').read_bytes())if c['id']=='M-rollback');assert spec['expected']=='SqlFailed'
stdout=(rollback/'cases/M-rollback/stdout.txt').read_bytes();assert b'DEV07_CASE_PASS M-rollback'in stdout and b'1 passed; 0 failed; 0 ignored;'in stdout
assert r['source_checkout']=='f707d4c5be45dc70a0ddcf933b1c2ae08a772cbf' and r['source_tree']=='8964c08668db464940f3559b5d6f06b1e5173d4f' and not r['uncompleted_cases'] and not r['privacy_blocked']
for step in r['steps']:assert step['actual_exit']in step['expected_exits']
cleanup=json.loads((rollback/'CLEANUP.json').read_bytes());assert cleanup['status']=='CLEANUP_COMPLETE' and not cleanup['failures'] and cleanup['private_host_staging_absent'] and cleanup['network_absent']
mapping=json.loads((e/'observations/signed-rollback-mapping.json').read_bytes())
for name in ('before','after'):
 assert hashlib.sha256(mapping[name]['sql'].encode()).hexdigest()==mapping[name]['sql_sha256'] and mapping[name]['signature_cryptographically_verified']
assert mapping['after']['sql_sha256']==json.loads((rollback/'M-rollback-signed-bindings.json').read_bytes())['step1_sha256']
assert not mapping['old_product_replayed']
assert(e/'cleanup-now/containers.stdout.txt').read_bytes()==b'' and(e/'cleanup-now/volumes.stdout.txt').read_bytes()==b''
result={'status':'CHIEF_TARGETED_HASH_SOURCE_AND_REAL_SQL_ERROR_ROLLBACK_VERIFIED','source':git('rev-parse','HEAD').decode().strip(),'tree':git('rev-parse','HEAD^{tree}').decode().strip(),'hashed_evidence_files':len(h),'exact_composed_manifest_entries':len(m['files']),'native_product_inputs_identical_to_both_actual_subjects':True,'rollback_sqlfailed_preserved':True,'rollback_catalog_ledger_equal':True,'signed_mapping_reports_verified_hash_bindings':True,'mapping_limit':'Original private fresh signed materials are not republished; signature verification is attributed to the recorded exact mapping program, not independently reexecuted by Chief. New signed execution is also qualified in full CI.','product_tests_reexecuted':False}
Path('.dev07-review/R2_TARGETED_SOURCE_ROLLBACK_READBACK.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8');print(json.dumps(result))
