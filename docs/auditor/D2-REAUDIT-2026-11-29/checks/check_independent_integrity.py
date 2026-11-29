import collections, csv, hashlib, json, subprocess
from pathlib import Path

REPO=Path('/workspace/scratch/79af9559e060/d2-final-review-subject')
WORK=Path('/workspace/scratch/79af9559e060/d2-reaudit-work')
SOURCE='3526a68cbd9c2b83ef27125fd4b48d080ed3c950'
DELIVERY='5d1c3262e936c5a2bb3f8cdb1743cee099103842'
def git(*args):
    return subprocess.check_output(['git','-C',str(REPO),*args])
def tree(ref):
    out={}
    for row in git('ls-tree','-r','-z',ref).split(b'\0'):
        if row:
            h,p=row.split(b'\t',1);mode,kind,oid=h.decode().split()
            out[p.decode()]={'mode':mode,'type':kind,'sha':oid}
    return out
def sha(data):return hashlib.sha256(data).hexdigest()
def blob(data):return hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()
def read(path):return json.loads((REPO/path).read_bytes())
head=tree(DELIVERY);source=tree(SOURCE)
manifest=read('docs/d2/v2/MANIFEST.json')
used=read('docs/d2/v2/evidence/stream-5/RESUME_01_FINAL_USED_INPUTS.json')
policy=read('docs/d2/v2/evidence/chief/RESUME_01_DELIVERY_POLICY.json')
failures=[]
files=manifest['files'];listed=[x['path']for x in files]
expected={p for p in head if any(p.startswith(r)if r.endswith('/')else p==r for r in manifest['payload_roots'])}-{manifest['self_excluded']}
if set(listed)!=expected or len(set(listed))!=len(listed):
    failures.append({'kind':'MANIFEST_PATHS','missing':sorted(expected-set(listed)),'extra':sorted(set(listed)-expected)})
for row in files:
    p=row['path'];data=(REPO/p).read_bytes()
    if (len(data),sha(data),blob(data))!=(row['bytes'],row['sha256'],row['git_blob_sha']) or head[p]['sha']!=blob(data):
        failures.append({'kind':'MANIFEST_BYTES','path':p})
baseline=json.loads((WORK/'baseline-tree.json').read_text())['tree']
baseline=[x for x in baseline if x['type']=='blob']
for row in baseline:
    if head.get(row['path'])!={k:row[k]for k in ['mode','type','sha']}:
        failures.append({'kind':'BASELINE_CHANGED','path':row['path']})
changed=sorted(p for p in set(head)|set(source)if head.get(p)!=source.get(p))
if set(changed)!=set(policy['report_only_paths']):
    failures.append({'kind':'DELTA_CLASSIFICATION','actual':changed,'allowed':policy['report_only_paths']})
inputs=used['git_inputs']['source']['inputs']
if len({x['path']for x in inputs})!=len(inputs):failures.append({'kind':'DUPLICATE_INPUT'})
for row in inputs:
    p=row['path'];data=(REPO/p).read_bytes()
    if head.get(p)!=source.get(p)or sha(data)!=row['sha256']or blob(data)!=row['git_blob']or len(data)!=row['bytes']:
        failures.append({'kind':'INPUT_CHANGED','path':p})
if set(x['path']for x in inputs)&set(policy['report_only_paths']):
    failures.append({'kind':'OUTPUT_IN_INPUTS'})
index=read('docs/d2/v2/MACHINE_READABLE_INDEX.json')
if set(index['files'])!=expected|{manifest['self_excluded']}or len(index['files'])!=len(expected)+1:
    failures.append({'kind':'INDEX_PATHS'})
def table(path):
    with (REPO/path).open(newline='')as f:return list(csv.DictReader(f))
prefix='docs/d2/v2/'
features=table(prefix+'FEATURE_CATALOG.csv');levels=table(prefix+'IMPLEMENTATION_LEVEL_MATRIX.csv')
feature_ids={r['feature_id']for r in features}
if len(feature_ids)!=len(features):failures.append({'kind':'DUPLICATE_FEATURE'})
if set(r['feature_id']for r in levels)!=feature_ids:failures.append({'kind':'LEVEL_FEATURE_SET'})
if any(r['achieved_level']!='NONE'for r in levels):failures.append({'kind':'IMPLEMENTATION_CLAIM'})
if any(len([r for r in levels if r['feature_id']==f])!=3 for f in feature_ids):failures.append({'kind':'LEVEL_CARDINALITY'})
ops=read(prefix+'COMMAND_CATALOG.json')
operation_rows=ops.get('operations',ops.get('commands',[]))
opids={r['id']for r in operation_rows}
caps=table(prefix+'CAPABILITY_MATRIX.csv');ux=table(prefix+'UX_ACTIONS.csv')
capids={r['operation_id']for r in caps};uxkey='operation_id'if'operation_id'in ux[0]else'contract_id'
uxids={r[uxkey]for r in ux}
if opids!=capids or opids!=uxids:failures.append({'kind':'OPERATIONS_CAP_UX','missing_caps':sorted(opids-capids),'missing_ux':sorted(opids-uxids)})
report=dict(delivery_sha=DELIVERY,source_sha=SOURCE,delivery_tree=git('rev-parse',DELIVERY+'^{tree}').decode().strip(),manifest_payloads=len(files),manifest_sha256=sha((REPO/(prefix+'MANIFEST.json')).read_bytes()),historical_files=len(baseline),unchanged_selected_inputs=len(inputs),report_only_delta=changed,index_entries=len(index['files']),features=len(features),feature_classes=dict(collections.Counter(r['scope_class']for r in features)),normative_statuses=dict(collections.Counter(r['normative_status']for r in features)),implementation_rows=len(levels),operation_count=len(opids),capability_rows=len(caps),ux_rows=len(ux),failures=failures,implementation='NOT_RUN',scope='Independent raw bytes/path sets/history/source-to-delivery input equality and basic catalogue cardinality; no product runtime.')
(WORK/'INDEPENDENT_INTEGRITY.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n')
print(json.dumps(report,ensure_ascii=False))
raise SystemExit(bool(failures))

