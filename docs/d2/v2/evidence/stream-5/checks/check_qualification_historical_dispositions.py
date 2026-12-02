"""Exact old/new full source payload and event identity disposition; no product execution."""
import json,hashlib,subprocess,argparse
from pathlib import Path
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
p=argparse.ArgumentParser();p.add_argument('--root',type=Path,required=True);p.add_argument('--source-sha',required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
root=a.root;e=Path(__file__).resolve().parent.parent;sha=a.source_sha;oldsha='fdaed342252a3ea2b382304b9e1ba84c1c9fbb54'
resources=[]
for p in (root/'schemas').glob('*.json'):
 s=json.loads(p.read_text());r=Resource.from_contents(s,default_specification=DRAFT202012)
 for k in [p.name,'schemas/'+p.name,s.get('$id',p.name)]:resources.append((k,r))
registry=Registry().with_resources(resources)
def pointer(x,p):
 for k in p.lstrip('/').split('/'):x=x[int(k)]if isinstance(x,list)else x[k]
 return x
def canon(x):return json.dumps(x,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()
def errors(ref,v):return [dict(path=list(x.absolute_path),keyword=x.validator,message=x.message)for x in Draft202012Validator({'$ref':ref},registry=registry,format_checker=FormatChecker()).iter_errors(v)]
def value(row):
 for k in ['request','result','value']:
  if k in row:return row[k]
 raise ValueError(row.keys())
def label(row):
 if 'branch'in row:return row['operation_id']+':'+row['branch']+':'+row['case']
 if 'operation_id'in row:return row['operation_id']+':'+row.get('case','')
 return row.get('case_id',row.get('id'))
bad={r['label']:r for r in json.loads((e/'M1_CURRENT_SOURCE_VECTOR_VALIDATION.json').read_text())['checks']if not r['matched']}
s3=json.loads((root/'evidence/streams/stream-3/PERSONAL_SOURCE_VECTOR_DISPOSITION.json').read_text());rows=[]
for r in s3['rows']:
 lab=label(r['old_case'])
 if lab not in bad:continue
 oldfile=subprocess.check_output(['git','show',oldsha+':docs/d2/v2/'+r['file']]);old=pointer(json.loads(oldfile),r['pointer']);new=pointer(json.loads((root/r['file']).read_text()),r['pointer'])
 assert old==r['old_case'];assert new==r['new_case'];oe=errors(r['schema_ref'],value(old));ne=errors(r['schema_ref'],value(new));assert oe and not ne,(lab,oe,ne)
 rows.append(dict(label=lab,old_source=oldsha,current_source=sha,file=r['file'],pointer=r['pointer'],schema_ref=r['schema_ref'],old_case=old,new_case=new,old_payload_sha256=hashlib.sha256(canon(value(old))).hexdigest(),new_payload_sha256=hashlib.sha256(canon(value(new))).hexdigest(),original_M1_diagnostics=bad[lab]['diagnostics'],old_payload_current_schema_errors=oe,new_payload_current_schema_errors=ne,disposition='STALE_SOURCE_POSITIVE_REPAIRED_OLD_PAYLOAD_REMAINS_REJECTED',reason=r['reason'],boundary='Full schema instance only, no procedure/SQL/authority PASS'))
assert len(rows)==14
oldcat=json.loads(subprocess.check_output(['git','show',oldsha+':docs/d2/v2/EVENT_CATALOG.json']))['events'];newcat=json.loads((root/'EVENT_CATALOG.json').read_text())['events'];ev=[]
for t,name in [('ST-215','ModerationWindowCreated.v1'),('ST-217','ModerationWindowResumed.v1')]:
 old=[x for x in oldcat if x.get('transition_id')==t and x['event_id']=='ModerationWindowActive.v1'];new=[x for x in newcat if x.get('transition_id')==t and x['event_id']==name];assert len(old)==len(new)==1
 ev.append(dict(transition_id=t,old_entry=old[0],current_entry=new[0],legacy_disposition='Ambiguous historical ID is non-dispatchable; no automatic upcast/fresh root/effect. Resolve historical records only under original pinned schema/provenance.',current_join_cardinality=len(new)))
a.output.write_text(json.dumps(dict(source=sha,old_source=oldsha,rows=rows,event_joins=ev,counts=dict(original_mismatches=14,old_payloads_still_rejected=14,new_full_instances_valid=14,event_joins_unique=2),runtime='NOT_RUN',independent_acceptance='NOT_ASSIGNED',checker_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest()),ensure_ascii=False,indent=2)+'\n')
print('14 old/new exact payloads and2 event joins independently checked')
