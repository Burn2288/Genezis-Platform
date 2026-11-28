"""Finite full event envelope controls and transition target joins; no event consumer runs."""
import argparse,copy,csv,datetime,hashlib,json,re
from pathlib import Path
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
from source_provenance import verify
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--source-sha',required=True);p.add_argument('--source-manifest',type=Path);p.add_argument('--fixtures',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args();resources=[];checker=FormatChecker()
@checker.checks('date-time')
def timestamp(v):
 if not isinstance(v,str):return True
 if not re.fullmatch(r'\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?(?:Z|[+-]\d\d:\d\d)',v):return False
 try:return datetime.datetime.fromisoformat(v.replace('Z','+00:00')).tzinfo is not None
 except ValueError:return False
for path in (a.root/'schemas').rglob('*.json'):
 s=json.loads(path.read_text());r=Resource.from_contents(s,default_specification=DRAFT202012)
 for n in [path.name,'schemas/'+path.name,s.get('$id',path.name)]:resources.append((n,r))
registry=Registry().with_resources(resources)
def sample(s,resolver):
 if '$ref'in s:
  r=resolver.lookup(s['$ref']);return sample(r.contents,r.resolver)
 if 'const'in s:return s['const']
 if 'enum'in s:return s['enum'][0]
 for key in ['anyOf','oneOf']:
  if key in s:return sample(s[key][0],resolver)
 t=s.get('type')
 if isinstance(t,list):t=t[0]
 if t=='object':return {k:sample(s['properties'][k],resolver)for k in s.get('required',[])}
 if t=='array':return [sample(s['items'],resolver)for _ in range(s.get('minItems',0))]
 if t in ['integer','number']:return s.get('minimum',0)
 if t=='boolean':return False
 if t=='null':return None
 if t=='string':
  if s.get('format')=='date-time':return '2026-11-28T20:01:00Z'
  if '64'in s.get('pattern',''):return 'a'*64
  if s.get('pattern','').startswith('^[0-9]'):return '1'
  return 'x'*max(1,s.get('minLength',0))
 raise ValueError(s)
events=json.loads((a.root/'EVENT_CATALOG.json').read_text())['events'];by_event={e['event_id']:e for e in events};vectors=[];checks=[];gaps=[]
def add(id,event,value,expected):
 errors=list(Draft202012Validator(event['schema'],registry=registry,format_checker=checker).iter_errors(value));vectors.append({'id':id,'event_type':event['event_id'],'value':value,'expected_schema_valid':expected});checks.append({'id':id,'expected':expected,'observed':not errors,'errors':[{'instance':list(e.absolute_path),'schema':list(e.absolute_schema_path),'message':e.message}for e in errors]})
for event in events:
 try:
  value=sample(event['schema'],registry.resolver());value['event_id']='event_'+str(len(vectors));add(event['event_id']+':full',event,value,True);negative=copy.deepcopy(value);negative.pop(event['schema']['required'][0]);add(event['event_id']+':required_missing',event,negative,False)
 except Exception as e:gaps.append({'event_type':event['event_id'],'error':str(e)})
for transition in csv.DictReader((a.root/'STATE_TRANSITIONS.csv').open()):
 if transition.get('transition_kind')=='ALIAS' and not transition['event_id']:continue
 if transition['event_id']not in by_event:
  gaps.append({'transition_id':transition['transition_id'],'reason':'No exact event entry'});continue
 event=by_event[transition['event_id']]
 try:
  value=sample(event['schema'],registry.resolver());payload=value.get('payload',{})
  if 'state'in payload:payload['state']=transition['from_state'].split('|')[0]if transition['to_state']=='SAME'else transition['to_state'].split('|')[0]
  if 'previous_state'in payload:payload['previous_state']=transition['from_state'].split('|')[0]
  add(transition['transition_id']+':event_target',event,value,True)
 except Exception as e:gaps.append({'transition_id':transition['transition_id'],'error':str(e)})
for event_id in {e['event_id']for e in events}:
 if sum(e['event_id']==event_id for e in events)>1:gaps.append({'kind':'DUPLICATE_EVENT_ID','event_id':event_id})
provenance=verify(a.root,list((a.root/'schemas').rglob('*.json'))+[a.root/'EVENT_CATALOG.json',a.root/'STATE_TRANSITIONS.csv'],a.source_sha,a.source_manifest)
a.fixtures.write_text(json.dumps({'scope':'FULL_EVENT_SHAPES_AND_TRANSITION_STATE_CONTROLS_NOT_PRODUCER_OR_CONSUMER_RUNTIME','runtime':'NOT_RUN','vectors':vectors},indent=2)+'\n');report={'source_sha':a.source_sha,'provenance':provenance,'runtime':'NOT_RUN','counts':{'catalog_events':len(events),'schema_cases':len(checks),'mismatches':sum(c['expected']!=c['observed']for c in checks),'gaps':len(gaps)},'mismatches':[c for c in checks if c['expected']!=c['observed']],'gaps':gaps,'fixture_sha256':hashlib.sha256(a.fixtures.read_bytes()).hexdigest(),'checker_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest()};a.output.write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report['counts']));raise SystemExit(1 if report['counts']['mismatches']or gaps or provenance['failures']else 0)
