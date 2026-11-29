"""Local documentary cross-reference checks only; no product/network/SQL execution."""
from pathlib import Path
from datetime import datetime, timedelta, timezone
import hashlib,json,subprocess,sys
root=Path(__file__).resolve().parents[4]
build=(root/'BUILD_RUN_CONFIG.md').read_text()
config=json.loads((root/'schemas/deployment-config.schema.json').read_text())
classes={}
for line in build.splitlines():
 if line.startswith('| HOT |') or line.startswith('| STATIC |'):
  kind=line.split('|')[1].strip();classes[kind]=line.split('|')[2].split(';')[0].strip().split(', ')
classes['FIXED']=['audit_required','operations_profile'];classes['CAS']=['config_version']
flat=sum(classes.values(),[])
assert len(flat)==len(set(flat)) and set(flat)==set(config['properties'])
assert 'migrations/phase0.sql' in build and 'independently provisioned host trust, never candidate' in build
assert 'stop product ingress/worker/all, retain the separately compatible op serve controller' in build
assert 'Do not seed Tenant, Resource, CapabilityGrant' in build
assert 'OpAuthFdEnvelope.command is const ConfigMigrate' in build
assert json.loads((root/'schemas/op-security.schema.json').read_text())['$defs']['OpAuthFdEnvelope']['properties']['command']=={'const':'ConfigMigrate'}
# Preserve mismatch as explicit owner input; no enum widened by this checker.
mode=json.loads((root/'schemas/operational-records.schema.json').read_text())['$defs']['ProcessConfigApplication']['properties']['mode']['enum']
assert mode==['ingress','worker','all','op-auth']
inv=json.loads((root/'OPERATIONAL_INVENTORY.json').read_text())
inventory_mode=next(f['type']['enum'] for rec in inv['records'] if rec['record']=='ProcessConfigApplication' for f in rec['fields'] if f['name']=='mode')
assert inventory_mode==['ingress','worker','all']
assert "'op-auth'" in (root/'OPERATIONAL_STORAGE.md').read_text()
a=json.loads((root/'evidence/r1/stream-1/RESUME_ARCHITECTURE_EDGES.json').read_text())
assert len(a['edges'])==10 and all(set(x)=={'doc_p','accepted_feature','component','input_output','dependency','finite_criterion','status'} for x in a['edges'])
# Bounded support-window model, not measured incident behavior.
def work_hours(start,end):
 total=0;day=start.replace(hour=0,minute=0,second=0,microsecond=0)
 while day<end:
  if day.weekday()<5:
   lo=max(start,day+timedelta(hours=7));hi=min(end,day+timedelta(hours=15));total+=max(0,(hi-lo).total_seconds())
  day+=timedelta(days=1)
 return total/3600
parse=lambda s:datetime.fromisoformat(s).replace(tzinfo=timezone.utc)
checks=[('Friday14 to Monday10',work_hours(parse('2026-11-27T14:00'),parse('2026-11-30T10:00')),4),('Sunday to Monday07',work_hours(parse('2026-11-29T00:00'),parse('2026-11-30T07:00')),0),('Friday15 excluded',work_hours(parse('2026-11-27T15:00'),parse('2026-11-30T07:00')),0)]
assert all(actual==want for _,actual,want in checks)
paths=['BUILD_RUN_CONFIG.md','14_OPERATIONS.md','OPERATIONAL_STORAGE.md','03_ARCHITECTURE.md','SOURCE_REGISTER.md','schemas/deployment-config.schema.json','schemas/operational-records.schema.json','OPERATIONAL_INVENTORY.json','schemas/op-security.schema.json','evidence/r1/stream-1/RESUME_ARCHITECTURE_EDGES.json','evidence/r1/stream-1/RESUME_INTERFACE_DELTA.json','evidence/r1/stream-1/RESUME_INPUTS.json','evidence/r1/stream-1/resume_checks/check_build_edges.py']
report={'status':'TARGETED_LOCAL_DOCUMENT_ASSERTIONS_MATCHED_INPUTS_STILL_REQUIRED','source_sha':subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip(),'checks':['All deployment config keys classified exactly once','Phase0/vendor output and trusted pre-candidate verifier','Product-only drain and independent OP process','Clean start excludes seeded product identity/resources','Missing config codec and op-auth enum mismatch explicitly retained','Ten affected feature/component/input-output/dependency/criterion edges','Three finite UTC support-window witnesses'],'config_key_count':len(flat),'working_hour_models':checks,'open_interfaces':json.loads((root/'evidence/r1/stream-1/RESUME_INTERFACE_DELTA.json').read_text())['items'],'inputs':[{'path':'docs/d2/v2/'+p,'bytes':len(b),'sha256':hashlib.sha256(b).hexdigest()} for p in paths for b in [(root/p).read_bytes()]],'dependencies':{'python':sys.version,'libraries':'stdlib only; checker uses pathlib/datetime/hashlib/json/subprocess/sys, no remote refs or external fixtures'},'runtime':'NOT_RUN','SQL':'NOT_RUN','independent_acceptance':'NOT_ASSIGNED'}
print(json.dumps(report,ensure_ascii=False,indent=2))
