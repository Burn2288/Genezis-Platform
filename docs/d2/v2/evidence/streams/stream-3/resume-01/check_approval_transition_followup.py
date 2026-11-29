"""Only actual S5 ST277/278 residual on chief8afbbc8; no global regression."""
from pathlib import Path
import json,csv,hashlib,subprocess,sys,copy,importlib.metadata
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
from jsonschema import Draft202012Validator,FormatChecker
R=Path('docs/d2/v2');O=R/'evidence/streams/stream-3/resume-01';chief='8afbbc84083a47d86b623e39a0220dfff5d1dcf3';used=set();checks=[]
def read(p):used.add(p);return p.read_bytes()
def load(p):return json.loads(read(p))
def check(name,v):checks.append({'check':name,'valid':bool(v)})
p=R/'evidence/streams/stream-3/FULL_STATE_RECORD_VALIDATION.json';full=load(p);original=json.loads(subprocess.check_output(['git','show',chief+':'+str(p)]));check('full record evidence already present byte exact chief8afbbc8',full==original)
reg=Registry()
for p in sorted((R/'schemas').glob('*.json')):
 s=load(p);s['$id']=p.resolve().as_uri();reg=reg.with_resource(p.resolve().as_uri(),Resource.from_contents(s,default_specification=DRAFT202012))
transitions=list(csv.DictReader(read(R/'STATE_TRANSITIONS.csv').decode().splitlines()));bindings=list(csv.DictReader(read(R/'TRANSITION_RESULT_TARGETS.csv').decode().splitlines()));events={x['event_id']:x for x in load(R/'EVENT_CATALOG.json')['events']};source=load(O/'SECURITY_CROSS_RECORD_FIXTURE.json')['op_case'];schema=load(R/'schemas/approval.entity.schema.json');v=Draft202012Validator(schema,registry=reg,format_checker=FormatChecker())
for tid,targets in [('ST-277',['PENDING']),('ST-278',['APPROVED','DECLINED'])]:
 t=next(x for x in transitions if x['transition_id']==tid);rows=[x for x in bindings if x['transition_id']==tid];check('single result binding '+tid,len(rows)==1);check('exact internal result target '+tid,rows[0]['result_target_entity']=='Approval'and rows[0]['result_projection']=='INTERNAL_ONLY'and rows[0]['to_state']==t['to_state'])
 cases=[x for x in full['transition_cases']if x['transition_id']==tid];check('exact existing full witness targets '+tid,sorted(x['target_state']for x in cases)==sorted(targets))
 for c in cases:
  check('complete stored Approval '+tid+c['target_state'],c['status']=='PASS'and c['entity']=='approval'and v.is_valid(c['fixture']))
  expected=copy.deepcopy(source['pending_approval']if tid=='ST-277'else source['approved_approval']);expected['state']=c['target_state'];check('exact actual source fixture '+tid+c['target_state'],c['fixture']==expected)
  event=c['full_event_check'];check('full closed private event '+tid+c['target_state'],not list(Draft202012Validator(events[t['event_id']]['schema'],registry=reg,format_checker=FormatChecker()).iter_errors(event['fixture'])))
 check('private consumers preserved '+tid,events[t['event_id']]['consumers']==['op_case_private_read_models','redacted_security_audit'])
# Only one byte-identical redundant row removed for each targeted transition.
old=list(csv.DictReader(subprocess.check_output(['git','show',chief+':'+str(R/'TRANSITION_RESULT_TARGETS.csv')],text=True).splitlines()));expected=[];seen=set()
for row in old:
 tid=row['transition_id']
 if tid in ['ST-277','ST-278']:
  if tid in seen:continue
  seen.add(tid)
 expected.append(row)
check('only duplicate rows removed, all other bindings exact',bindings==expected)
used.add(Path(__file__).resolve().relative_to(Path.cwd()));sha=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip();inputs=[]
for p in sorted(used):
 data=p.read_bytes();assert data==subprocess.check_output(['git','show',sha+':'+str(p)]),p;inputs.append({'path':str(p),'sha256':hashlib.sha256(data).hexdigest()})
report={'source_sha':sha,'source_tree':subprocess.check_output(['git','rev-parse',sha+'^{tree}'],text=True).strip(),'chief_inspected_sha':chief,'scope':'ONLY_ST277_278_RESULT_BINDING_AND_EXISTING_FULL_WITNESSES','summary':{'checks':len(checks),'failures':sum(not x['valid']for x in checks)},'checks':checks,'inputs':inputs,'dependencies':{'python':sys.version,'jsonschema':importlib.metadata.version('jsonschema'),'referencing':importlib.metadata.version('referencing')},'achieved_level':'NONE','runtime':'NOT_RUN','SQL':'NOT_RUN','crypto':'NOT_RUN','deployment':'NOT_RUN'}
(O/'APPROVAL_TRANSITION_FOLLOWUP_CHECK.json').write_text(json.dumps(report,indent=2)+'\n');print(report['summary']);print([x for x in checks if not x['valid']]);sys.exit(bool(report['summary']['failures']))
