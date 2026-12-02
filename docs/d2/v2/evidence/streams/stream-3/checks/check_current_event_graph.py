"""Unique canonical event identity, exact state joins, and non-dispatchable legacy alias."""
from pathlib import Path
import json,csv,collections,sys,copy
from jsonschema import Draft202012Validator,FormatChecker
root=Path(sys.argv[1]if len(sys.argv)>1 else'docs/d2/v2');out=root/'evidence/streams/stream-3';cat=json.load(open(root/'EVENT_CATALOG.json'));events=cat['events'];st=list(csv.DictReader(open(root/'STATE_TRANSITIONS.csv')));errors=[]
for key,vals in [('event_id',[e['event_id']for e in events]),('schema_id',[e['schema']['$id']for e in events])]:
 for k,v in collections.Counter(vals).items():
  if v!=1:errors.append([key,k,v])
by={e['event_id']:e for e in events}
for e in events:
 if e['schema']['properties']['event_type'].get('const')!=e['event_id']:errors.append(['event_type const mismatch',e['event_id']])
for e in events:
 prop=e['schema'].get('properties',{}).get('payload',{}).get('properties',{}).get('state',{});vals=[prop['const']]if'const'in prop else prop.get('enum',[])
 if vals and 'state'in e.get('payload',{}) and e['payload']['state']!='|'.join(vals):errors.append(['descriptive target state diverges from canonical schema',e['event_id']])
for row in st:
 if row['alias_of_transition'] and not row['event_id']:continue
 e=by.get(row['event_id'])
 if not e or e.get('transition_id')not in[row['transition_id'],row['alias_of_transition']]:errors.append(['ST/event identity mismatch',row['transition_id'],row['event_id']])
full=json.load(open(out/'FULL_STATE_RECORD_VALIDATION.json'));cases=[]
for tid,name,prev in [('ST-215','ModerationWindowCreated.v1','ABSENT'),('ST-217','ModerationWindowResumed.v1','OVERFLOW')]:
 c=next(x for x in full['transition_cases']if x['transition_id']==tid);sample=c['full_event_check']['fixture'];s=by[name]['schema'];v=Draft202012Validator(s,format_checker=FormatChecker());assert not list(v.iter_errors(sample))
 for label,value,want in [('canonical',sample,True),('wrong previous state',dict(sample,payload=dict(sample['payload'],previous_state='OVERFLOW'if prev=='ABSENT'else'ABSENT')),False),('old ambiguous type',dict(sample,event_type='ModerationWindowActive.v1'),False)]:
  valid=not list(v.iter_errors(value));cases.append({'transition_id':tid,'case':label,'value':value,'expected_valid':want,'actual_valid':valid})
  if valid!=want:errors.append([tid,label])
assert 'ModerationWindowActive.v1'not in by
report={'scope':'CANONICAL_EVENT_IDENTITY_AND_COMPLETE_CURRENT_EVENTS_NOT_RUNTIME','counts':{'canonical_events':len(events),'transition_rows':len(st),'event_controls':len(cases)},'legacy':'ModerationWindowActive.v1 historical ambiguous identity is not current dispatchable; no automatic upcast/effect/root','cases':cases,'errors':errors,'runtime':'NOT_RUN'};(out/'PERSONAL_EVENT_GRAPH_CHECKS.json').write_text(json.dumps(report,indent=2)+'\n');print({'counts':report['counts'],'errors':errors});raise SystemExit(bool(errors))
