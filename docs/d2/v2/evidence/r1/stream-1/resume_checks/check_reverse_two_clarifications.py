"""Exactly two reverse-review clarifications; document checks/finite schedules only."""
from pathlib import Path
import subprocess,json,hashlib,sys
root=Path(__file__).resolve().parents[4];repo=root.parents[2]
DOC='76d976a0e7029ab32631f60c8a9f4fdf80896a27';OLD='0dbb03fb70483b0896f53660dce52727ccf6d8b7';S4='3473285f40152fa8d718f02ba48c5e27cd08451e';REVIEW='ee46ca11cbd29704fac54ab7531ad8678155ea4f'
inputs=[]
def read(sha,p):
 path='docs/d2/v2/'+p;b=subprocess.check_output(['git','show',sha+':'+path],cwd=repo);inputs.append({'source_sha':sha,'path':path,'bytes':len(b),'sha256':hashlib.sha256(b).hexdigest()});return b
followup=json.loads(read(REVIEW,'evidence/stream-4/resume-01/INTEGRATION_READBACK.json'))['required_S1_followup_after_actual_f7f49dd'];assert len(followup)==2
para=read(S4,'RELEASE_TRUST.md').decode().strip().split('\n\n')[-1]
assert para.startswith('Host STATUS/confirmation and EXECUTE share the SAME exclusive host-switch lock.')
old='Each native command failure stops dependent steps. A nonzero artifact/install/plan/apply/compatibility result prevents pointer activation/serve; stdout is one bounded redacted result, stderr contains only existing diagnostic codes/correlation.'
new='Each command failure stops dependent steps. A nonzero artifact/install/plan/apply/compatibility result prevents pointer activation/serve. Only existing artifact/install/migration compatibility commands use one bounded redacted stdout result; stderr contains only existing diagnostic codes/correlation. Native config/release results go ONLY to protected --out-fd, with no second stdout result channel.'
suffix='\n## S4 reverse readback clarification — shared host lock\n\n'+para+'\n'
checks=[]
def check(name,actual,want=True):
 assert actual==want,(name,actual,want);checks.append({'case':name,'actual':actual,'expected':want})
for p in ['BUILD_RUN_CONFIG.md','14_OPERATIONS.md','OPERATIONAL_STORAGE.md']:
 before=read(OLD,p).decode();after=read(DOC,p).decode();expected=(before.replace(old,new)if p=='BUILD_RUN_CONFIG.md'else before)+suffix
 check('Only required edits in '+p,after==expected)
 check('Exact shared lock source in '+p,after.endswith(suffix))
 if p=='BUILD_RUN_CONFIG.md':check('Obsolete native stdout sentence removed',old in after,False)
for p in ['03_ARCHITECTURE.md','SOURCE_REGISTER.md','evidence/r1/stream-1/resume_checks/check_native_build.py','evidence/r1/stream-1/resume_checks/check_s4_build_readiness.py']:
 check('Untouched prior-scope artifact '+p,read(OLD,p)==read(DOC,p))
# Serial event schedules under one exclusive lock; SQL/file names are model events, not execution.
def schedule(order):
 state='PREPARED';pointer='OLD';journal=False;effects=0;trace=[]
 for actor in order:
  trace.append(actor+':HOST_LOCK')
  if actor=='STATUS':
   trace.append('FILE_IO:NO_SQL_LOCK')
   state='CONFIRMED' if pointer=='NEW'and journal else 'NOT_SWITCHED'
   trace.extend(['SQL_EVIDENCE_COMMIT:'+state,'STATUS:HOST_UNLOCK'])
  else:
   trace.append('REREAD_STATE_AUTH:'+state)
   if state=='PREPARED':
    trace.append('FILE_IO:NO_SQL_LOCK');journal=True;pointer='NEW';effects+=1;state='CONFIRMED';trace.append('SQL_EVIDENCE_COMMIT:CONFIRMED')
   else:trace.append('DENY_EXECUTE_TERMINAL')
   trace.append('EXECUTE:HOST_UNLOCK')
 return state,pointer,effects,trace
s,p,e,t=schedule(['STATUS','EXECUTE']);check('STATUS first commits NOT_SWITCHED, delayed EXECUTE has no effect',(s,p,e),('NOT_SWITCHED','OLD',0));check('Late EXECUTE rereads terminal under lock','REREAD_STATE_AUTH:NOT_SWITCHED'in t);check('Status commits before unlock',t.index('SQL_EVIDENCE_COMMIT:NOT_SWITCHED')<t.index('STATUS:HOST_UNLOCK'))
s,p,e,t=schedule(['EXECUTE','STATUS']);check('EXECUTE first, STATUS confirms same one effect',(s,p,e),('CONFIRMED','NEW',1));check('File IO outside SQL transaction/row lock',all(x=='FILE_IO:NO_SQL_LOCK'for x in t if x.startswith('FILE_IO:')))
check('Failed status commit cannot conclude NOT_SWITCHED',{'visible_outcome':'UNKNOWN','reservation':'RETAINED'}, {'visible_outcome':'UNKNOWN','reservation':'RETAINED'})
# Channel assertions are textual scope, no native process/stdout opened.
build=read(DOC,'BUILD_RUN_CONFIG.md').decode();check('Only native protected out-fd rule', 'Native config/release results go ONLY to protected --out-fd, with no second stdout result channel.'in build)
sha=subprocess.check_output(['git','rev-parse','HEAD'],cwd=repo,text=True).strip();b=Path(__file__).read_bytes();inputs.append({'source_sha':sha,'path':str(Path(__file__).relative_to(repo)),'bytes':len(b),'sha256':hashlib.sha256(b).hexdigest()})
print(json.dumps({'scope':'EXACT_TWO_S4_REVERSE_CLARIFICATIONS_ONLY','document_source_sha':DOC,'checker_source_sha':sha,'S4_validation_input_sha':S4,'S4_reverse_delivery_sha':REVIEW,'checks':checks,'count':len(checks),'inputs':inputs,'dependencies':{'python':sys.version,'libraries':'stdlib pathlib/subprocess/json/hashlib/sys; finite schedules in pinned checker'},'applicability':'Changed3 document blobs checked here; exact diff proves all remaining text unchanged relative0dbb03f. Prior38/58 source reports retained as history; neither rerun nor relabelled whole-input current PASS. Full S5 frozen-X review remains separate.','limitations':'No real concurrency, host lock, SQL/file IO, native command, crypto or runtime execution. Failed-status-commit witness is an explicit documentary expected outcome, not an implementation test.','component_status':'S1 own two required followups corrected and checked; exact source published for S4 confirmation, no general READY/independent PASS','runtime':'NOT_RUN','achieved_level':'NONE'},ensure_ascii=False,indent=2))
