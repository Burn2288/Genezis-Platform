"""Guarded partial diagnostics only; never qualification success or rerun."""
import argparse,hashlib,json
from pathlib import Path
from privacy import Guard,PrivateOutputBlocked
from inventory import expected
p=argparse.ArgumentParser(description=__doc__)
for name in ('repo','binding','output','stage'):p.add_argument('--'+name,type=Path,required=True)
a=p.parse_args();b=json.loads(a.binding.read_bytes());assert b['status']=='FROZEN_FOR_SINGLE_QUALIFICATION';assert set(b['artifact_paths'])==set(expected(a.repo))
assert not a.stage.exists();a.stage.mkdir(parents=True);guard=Guard();manifest={'status':'FAILED_OR_PARTIAL_DIAGNOSTICS_NOT_QUALIFICATION','source':b['source'],'tree':b['tree'],'missing':[],'blocked':[],'safe_hashes':{},'audit_verdict_granted':False}
optional=[name+'/logs/failed-initialization.'+stream+'.txt'for name in ('postgres','expired','no_tls','s2-operator')for stream in ('stdout','stderr')]
for path in b['artifact_paths']+optional:
 assert not Path(path).is_absolute()and '..'not in Path(path).parts
 file=a.output/path
 if not file.is_file()or file.is_symlink():manifest['missing'].append(path);continue
 data=file.read_bytes()
 try:guard.persist(a.stage/'diagnostics'/path,data)
 except PrivateOutputBlocked:manifest['blocked'].append(path);continue
 manifest['safe_hashes'][path]=hashlib.sha256(data).hexdigest()
guard.persist(a.stage/'FAILURE_MANIFEST.json',(json.dumps(manifest,indent=2)+'\n').encode())
print('FAILED_OR_PARTIAL_DIAGNOSTICS_ONLY_NO_QUALIFICATION_PASS')
