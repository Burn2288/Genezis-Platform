import sys;sys.dont_write_bytecode=True
import json,hashlib,zipfile,stat
from pathlib import Path,PurePosixPath
repo=Path('/workspace/s5-dev09-c2');root=Path('/tmp/dev09-c2-official-partial');out=Path('/tmp/dev09-report-evidence');archive=Path('/workspace/attachments/cb808bb6-731c-4e50-ae91-9c583e65dfea/c2-partial.zip')
sha=lambda data:hashlib.sha256(data).hexdigest()
assert sha(archive.read_bytes())=='4f1157ac8344ed9c55d1cae848ad7658f65702099453b0aaf30f8f073539f892'
with zipfile.ZipFile(archive)as z:
 assert len(z.namelist())==len(set(z.namelist()))
 for row in z.infolist():
  p=PurePosixPath(row.filename);assert not p.is_absolute()and '..'not in p.parts and not stat.S_ISLNK(row.external_attr>>16)
sys.path.insert(0,str(repo/'docs/development/DEV-09/qualification'))
from dev09_binding import validate_binding
binding=json.loads(Path('/tmp/dev09-c2-official-binding.json').read_bytes());validate_binding(repo,binding)
sys.path.insert(0,str(repo/'docs/development/DEV-07/qualification'));from privacy import Guard
g=Guard();g.register('DEV08'+'_PRIVATE'+'_');g.register('DEV09'+'_PRIVATE'+'_')
m=json.loads((root/'DIAGNOSTIC_MANIFEST.json').read_bytes());assert m['status']=='PARTIAL' and m['source']==binding['source']and m['tree']==binding['tree']
assert set(m['hashes'])|set(m['missing'])==set(binding['artifact_paths']) and not(set(m['hashes'])&set(m['missing']))
assert m['missing']==['REQUIREMENTS_RESULTS.json','SELF_CHECK.json','SOURCE_DIFF_VERIFICATION.json']
actual={p.relative_to(root).as_posix()for p in root.rglob('*')if p.is_file()};assert actual==set(m['hashes'])|{'DIAGNOSTIC_MANIFEST.json'}
for p in root.rglob('*'):assert not p.is_symlink()and (p.is_dir()or p.is_file())
for p,h in m['hashes'].items():
 data=(root/p).read_bytes();assert sha(data)==h;g.inspect(data)
r=json.loads((root/'RESULT.json').read_bytes());assert r['status']=='PARTIAL'and r['failure_class']=='KeyError'and r['source']==binding['source']and r['tree']==binding['tree']and not r['ready']and not r['production_ready']and r['achieved_level']=='NONE'
for p,h in r['output_hashes'].items():assert sha((root/p).read_bytes())==h
assert all(step['actual_exit']==0 for step in r['steps'])
assert json.loads((root/'CLEANUP.json').read_bytes())['status']=='CLEANUP_COMPLETE'
(out/'ARTIFACT_VERIFICATION.json').write_text(json.dumps(dict(zip_sha256=sha(archive.read_bytes()),finite_payload_hashes_verified=len(m['hashes']),canonical_binding_validated=True,source=binding['source'],tree=binding['tree'],original_status=r['status'],original_failure_class=r['failure_class'],missing=m['missing'],guard='unchanged DEV07 Guard plus DEV08/DEV09 canary prefixes',producer_steps=[dict(id=s['id'],actual_exit=s['actual_exit'])for s in r['steps']],product_test_bodies_executed=False),indent=2)+'\n')
print('Official ZIP, canonical binding, finite manifest, payload/producer hashes and privacy verified')
