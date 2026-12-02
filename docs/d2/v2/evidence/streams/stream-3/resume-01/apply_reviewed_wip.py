"""Apply reviewed product endpoint delta only; refuses dirty destinations/conflicts.
Historical editing helpers are not executed. This is a documentary source tool.
"""
from pathlib import Path
import subprocess,json,tempfile,hashlib
B='7000614147ee37b1b3ea297880a5f8a4b232acf3';A='d8cd637367ebb8db611f03a4d026ace0c518b357';W='e0777cfa792a884062cfe9397a687d69dad029dd'
def run(*a):return subprocess.check_output(a)
def blob(s,p):
 x=subprocess.run(['git','show',s+':'+p],capture_output=True);return x.stdout if x.returncode==0 else None
owned={'08_CONTRACTS.md','09_DATA.md','10_DELIVERY_STATES.md','ALL105_SOURCE_RECONCILIATION.md','AUTOMATA_INVENTORY.csv','COMMAND_CATALOG.json','INTERNAL_PROTOCOLS.json','DATA_DICTIONARY.csv','EVENT_CATALOG.json','IP_TRANSITION_BINDINGS.csv','STATE_SCHEMA_BINDINGS.csv','STATE_TRANSITIONS.csv','TRANSITION_RESULT_TARGETS.csv','check_full_state_records.py'}
# These are S4 security sources; do not promote the WIP candidate without exact preview.
security_pending={'bootstrap-telegram-identity-source.schema.json','session-restore-result.schema.json','session-cookie-private.schema.json'}
paths=run('git','diff','--name-only',A,W,'--','docs/d2/v2').decode().splitlines();report=[]
for p in paths:
 name=Path(p).name
 selected=name in owned or '/schemas/' in p
 if not selected or name in security_pending:
  report.append({'path':p,'action':'not_applied','reason':'S4 exact security preview required' if name in security_pending else 'Non-owned/process/historical evidence is not an endpoint product input'})
  continue
 a=blob(A,p);b=blob(B,p);w=blob(W,p);target=Path(p)
 if target.exists() and target.read_bytes()!=b:raise SystemExit('Destination changed since base: '+p)
 if a==b:out=w
 elif b==w:out=b
 elif a is None:raise SystemExit('Independently added source requires explicit review: '+p)
 else:
  with tempfile.TemporaryDirectory() as td:
   tmp=[Path(td)/x for x in ['current','ancestor','wip']]
   for f,data in zip(tmp,[b,a,w]):f.write_bytes(data)
   x=subprocess.run(['git','merge-file','-p',*map(str,tmp)],capture_output=True)
   if x.returncode:raise SystemExit('Three-way conflict; no dependent application: '+p)
   out=x.stdout
 target.parent.mkdir(parents=True,exist_ok=True);target.write_bytes(out)
 report.append({'path':p,'action':'integrated_product_draft_pending_validation','base_sha256':hashlib.sha256(b).hexdigest() if b else None,'wip_sha256':hashlib.sha256(w).hexdigest(),'result_sha256':hashlib.sha256(out).hexdigest(),'reason':'Endpoint source transformation retained, with chief changes preserved by three-way merge; no source-cut report imported as current evidence'})
Path('docs/d2/v2/evidence/streams/stream-3/resume-01/ENDPOINT_APPLICATION.json').write_text(json.dumps({'base_sha':B,'ancestor_sha':A,'wip_sha':W,'paths':report,'status':'PRODUCT_DRAFT_INTEGRATION_NOT_FINAL_SECURITY_ACCEPTANCE'},indent=2)+'\n')
print('applied',sum(x['action'].startswith('integrated')for x in report),'excluded',sum(x['action']=='not_applied'for x in report))
