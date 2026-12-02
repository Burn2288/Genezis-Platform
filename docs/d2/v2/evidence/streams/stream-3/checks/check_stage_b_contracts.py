"""Document-only complete-record/schema checks; no product or provider execution."""
import copy,datetime,hashlib,json,pathlib,re,warnings
warnings.filterwarnings('ignore',category=DeprecationWarning)
from jsonschema import Draft202012Validator,FormatChecker,RefResolver
R=pathlib.Path(__file__).resolve().parents[4];S=R/'schemas';E=R/'evidence/streams/stream-3';checker=FormatChecker()
@checker.checks('date-time',raises=(ValueError,TypeError))
def calendar(value):
 if not isinstance(value,str):return True
 if not re.fullmatch(r'\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?Z',value):return False
 datetime.datetime.fromisoformat(value[:-1]+'+00:00');return True
store={p.resolve().as_uri():json.loads(p.read_text())for p in S.glob('*.json')};store.update({d['$id']:d for d in list(store.values())if'$id'in d});counts={'schemas':0,'public_positive':0,'public_negative':0,'internal_positive':0,'internal_negative':0,'entity_records':0,'branch_vectors':0,'phase_records':0,'calendar_negative':0};errors=[]
def validate(path,value,want,definition=None):
 path=R/path if not path.is_absolute()else path;doc=json.loads(path.read_text());sub=doc['$defs'][definition]if definition else doc;es=list(Draft202012Validator(sub,resolver=RefResolver(path.resolve().as_uri(),doc,store=store),format_checker=checker).iter_errors(value));assert(not es)==want,(str(path),definition,[e.message for e in es])
for p in S.glob('*.json'):Draft202012Validator.check_schema(json.loads(p.read_text()));counts['schemas']+=1
catalog=json.loads((R/'COMMAND_CATALOG.json').read_text());assert len({o['id']for o in catalog['operations']})==len(catalog['operations'])
public_vectors={v['operation_id']:v for v in json.loads((E/'R1_PUBLIC_VECTORS.json').read_text())['vectors']}
assert set(public_vectors)=={o['id'] for o in catalog['operations']}
for o in catalog['operations']:
 for typ in ['request','result','error']:
  ref=o[typ+'_schema'];path=pathlib.Path(ref.split('#')[0]);definition=ref.split('#/$defs/')[1]
  pair=public_vectors[o['id']]['examples'][typ]
  for label,want in [('positive',True),('negative',False)]:validate(path,pair[label],want,definition);counts['public_'+label]+=1
source=json.loads((R/'INTERNAL_PROTOCOLS.json').read_text());assignments={p['protocol_id']:p for p in source['protocols']};iv=json.loads((E/'R1_INTERNAL_VECTORS.json').read_text());assert len(iv['vectors'])==len(assignments)
for v in iv['vectors']:
 assert v['literal_assignments_sha256']==hashlib.sha256(json.dumps(assignments[v['protocol_id']]['writes'],sort_keys=True).encode()).hexdigest()
 for typ,pair in v['cases'].items():
  for label,want in [('positive',True),('negative',False)]:validate(pathlib.Path(v['schema']),pair[label],want,typ);counts['internal_'+label]+=1
for case in json.loads((E/'FULL_STATE_RECORD_VALIDATION.json').read_text())['entity_cases']:
 validate(pathlib.Path('schemas')/(case['entity']+'.entity.schema.json'),case['fixture'],True);counts['entity_records']+=1
for v in json.loads((E/'CE16B_PUBLIC_BRANCH_VECTORS.json').read_text())['vectors']:validate(pathlib.Path(v['schema']),v['value'],v['expected_schema_valid'],v['definition']);counts['branch_vectors']+=1
phase=json.loads((E/'CE16B_PHASE_VECTORS.json').read_text())
for v in phase['vectors']:validate(pathlib.Path('schemas')/(v['entity']+'.entity.schema.json'),v['record'],v['expected_schema_valid']);counts['phase_records']+=1
for v in phase['semantic_vectors']:
 if v['phase']=='ROLLING_NOTICE':assert datetime.datetime.fromisoformat(v['attempt_at'])<datetime.datetime.fromisoformat(v['record']['next_eligible_at']);continue
 for label,want in [('positive',True),('negative',False)]:
  x=v[label];held=x['compute_upper_bound'];actual=x['actual_compute_units'];ok=x['compute_units']==held
  if v['phase']in['E1','R_AMBIGUOUS']:ok=ok and x['compute_debited']==held and x['compute_refunded']==0 and actual is None and not x['completion_proven']and x['action_units']==x['event_units']==0 and x['committed_plan_id']is None
  else:ok=ok and x['completion_proven']and actual is not None and x['compute_debited']==actual and x['compute_refunded']==held-actual
  assert ok==want,(v['phase'],label)
# Calendar must reject a syntactically plausible impossible date in a complete record.
record=copy.deepcopy(iv['vectors'][0]['cases']['result']['positive']);record['write_set']['created_at']='2026-02-30T20:00:00Z';validate(pathlib.Path(iv['vectors'][0]['schema']),record,False,'result');counts['calendar_negative']+=1
report={'scope':'Full public/internal/entity records plus explicit branch/phase vectors; calendar check independent of optional RFC3339 packages','counts':counts,'public_operations':len(catalog['operations']),'internal_protocols':len(assignments),'dictionary_fields':iv['typed_write_field_count'],'errors':errors,'runtime':'NOT_RUN','sql':'NOT_RUN','external_prepare_boundary':'S4 adopted specification at7a8c8d4; exact local continuation checked in PostB. Runtime custodian and final common-SHA peer review remain unexecuted.'}
print(json.dumps(report,indent=2))
