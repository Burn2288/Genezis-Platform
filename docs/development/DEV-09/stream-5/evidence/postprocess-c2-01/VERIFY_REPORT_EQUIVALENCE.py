import sys;sys.dont_write_bytecode=True
import json,subprocess,hashlib,copy
from pathlib import Path
repo=Path('/workspace/s5-dev09-report');base='184a89c53557f676407c2e6328dbc9571a63876e';candidate='5ca0e847c2363a4f799565dd32a721eee0eba2be';out=Path('/tmp/dev09-report-evidence')
def entries(ref):
 return {p.decode():meta.decode().split()for row in subprocess.check_output(['git','-C',str(repo),'ls-tree','-r','-z',ref]).split(b'\0')if row for meta,p in [row.split(b'\t',1)]}
a=entries(base);b=entries(candidate);allowed={'docs/development/DEV-09/qualification/dev09_collect.py'}
def equivalent(actual):
 assert set(actual)==set(a)
 assert all(actual[p]==v for p,v in a.items()if p not in allowed)
equivalent(b);negative=[]
for prefix in ['crates/runtime/src/','docs/development/DEV-09/fixtures/','docs/development/DEV-08/qualification/','Cargo.lock']:
 p=next(p for p in a if p.startswith(prefix));tampered=copy.deepcopy(b);tampered[p][2]='0'*40
 try:equivalent(tampered)
 except AssertionError:negative.append(dict(path=p,rejected=True))
 else:raise AssertionError('INPUT_DELTA_ACCEPTED')
original=Path('/tmp/dev09-c2-official-partial');manifest=json.loads((original/'DIAGNOSTIC_MANIFEST.json').read_bytes())
for p,h in manifest['hashes'].items():assert hashlib.sha256((original/p).read_bytes()).hexdigest()==h
(out/'INPUT_EQUIVALENCE.json').write_text(json.dumps(dict(execution_source=base,verifier_source=candidate,executed_source_entry_count=len(a),identical_entries=len(a)-1,changed_paths=sorted(allowed),all_product_runtime_schema_fixtures_old_programs_equal=True,criterion='Every Git tree entry identical except exactly the new DEV09 reporting collector; no additions or deletions',changed_collector_blobs=dict(executed=a[next(iter(allowed))][2],verifier=b[next(iter(allowed))][2]),future_candidate='NOT_FROZEN_MUST_RECHECK',negative_input_equivalence_probes=negative,original_payload_hashes_reverified=len(manifest['hashes']),original_result_status=json.loads((original/'RESULT.json').read_bytes())['status']),indent=2)+'\n')
print('INPUT_EQUIVALENCE_VERIFIED; four input-delta probes rejected; original payload unchanged')
