"""Targeted private schema/UX check; not a service or crypto/provider test."""
import csv,json,subprocess,hashlib,re,importlib.metadata
from pathlib import Path
from jsonschema import Draft202012Validator,RefResolver
R=Path('docs/d2/v2');E=R/'evidence/streams/stream-2';O=E/'resume';S='673a987ed51926452e4e9a107049bc1e5fb7e191';C='fa09ddae28765d35133a52ce5e535752a380c003';P='95c3184b036e57216bae956ae4fc54ffb0db5b8e';used={};docs={}
def raw(s,p):
 b=subprocess.check_output(['git','show',s+':'+str(p)],stderr=subprocess.DEVNULL);used[s+':'+str(p)]=hashlib.sha256(b).hexdigest();return b
def load(name):
 if name not in docs:
  src=S if name in ['op-case-reader.schema.json','bootstrap-telegram-identity-source.schema.json'] else C
  docs[name]=json.loads(raw(src,R/'schemas'/name))
 return docs[name]
seen=set()
def walk(name,node):
 if isinstance(node,dict):
  if '$ref' in node:
   ref=node['$ref'];file,_,ptr=ref.partition('#');file=file or name
   key=(file,ptr)
   if key not in seen:
    seen.add(key);v=load(file)
    for part in ptr.strip('/').split('/'):
     if part:v=v[part.replace('~1','/').replace('~0','~')]
    walk(file,v)
  for x in node.values():walk(name,x)
 elif isinstance(node,list):
  for x in node:walk(name,x)
for f in ['op-case-reader.schema.json','bootstrap-telegram-identity-source.schema.json']:walk(f,load(f));Draft202012Validator.check_schema(load(f))
d=load('op-case-reader.schema.json');bs=load('bootstrap-telegram-identity-source.schema.json')
def valid(key,value):
 resolver=RefResolver.from_schema(d,store={v.get('$id',f):v for f,v in docs.items()})
 return not list(Draft202012Validator(d['$defs'][key],resolver=resolver).iter_errors(value))
req=dict(request_id='synthetic-read',scope=dict(kind='TENANT',tenant_id='synthetic-tenant'),input=dict(operator_case_id='synthetic-case',jit_grant_id='synthetic-grant',operation_id=None,limit=10,cursor=None))
cases=[]
def case(n,key,v,want):
 actual=valid(key,v);assert actual==want,n;cases.append(dict(id=n,expected_valid=want,observed_valid=actual))
case('nullable-operation-filter-required-and-accepted','OpCaseDiagnosticsReadRequest',req,True)
x=json.loads(json.dumps(req));del x['input']['operation_id'];case('omitted-operation-filter-rejected','OpCaseDiagnosticsReadRequest',x,False)
x=json.loads(json.dumps(req));x['input']['limit']=11;case('page-over10-rejected','OpCaseDiagnosticsReadRequest',x,False)
x=json.loads(json.dumps(req));x['verified_context']=True;case('client-context-boolean-rejected','OpCaseDiagnosticsReadRequest',x,False)
x=dict(request_id='synthetic-status',scope=dict(kind='TENANT',tenant_id='synthetic-tenant'),input=dict(operator_case_id='synthetic-case',jit_grant_id=None));case('status-with-no-grant-selector','OpCaseJitReadRequest',x,True)
x['input']['jit_grant_id']='synthetic-pending';case('status-selects-pending-without-active-input','OpCaseJitReadRequest',x,True)
status=dict(operator_case_id='synthetic-case',case_version=1,case_state='OPEN',case_expires_at='2026-11-29T15:00:00Z',jit_grant_id=None,jit_version=None,stored_state=None,effective_state='ABSENT',expires_at=None,actions=[],resource_ids=[],diagnostics_ready=False);case('absent-status-real-null-fields','OpCaseJitStatus',status,True)
x=dict(status);x['diagnostics_ready']=True;case('absent-cannot-claim-diagnostics','OpCaseJitStatus',x,False)
x=dict(status);x.update(jit_grant_id='synthetic-pending',jit_version=1,stored_state='PENDING',effective_state='PENDING',expires_at='2026-11-29T14:59:00Z');case('pending-status-result-reachable','OpCaseJitStatus',x,True)
assert bs['$defs']['VerifiedTelegramBootstrapReceipt']['properties']['identity_admission']['enum']==['CREATE_RESERVED','EXISTING_EXACT_BINDING']
assert bs['$defs']['VerifiedTelegramBootstrapReceipt']['properties']['identity_link_receipt_id']=={'type':'null'}
a=list(csv.DictReader((R/'UX_ACTIONS.csv').open()));am={x['operation_id']:x for x in a};binding=json.load(open(O/'PRIVATE_BINDINGS.json'))
for b in binding['readers']:
 for k in ['request','result']:assert json.loads(am[b['operation_id']][k+'_fields'])==d['$defs'][b[k]]
original=list(csv.DictReader(raw('6bdf5c5682f255088445b1484dacc5669dfedbdb',E/'PERSONAL_105_GAP_DISPOSITIONS.csv').decode().splitlines()));now=list(csv.DictReader((E/'PERSONAL_105_GAP_DISPOSITIONS.csv').open()));assert len(original)==len(now)==59
for x,y in zip(original,now):
 for k in original[0]:assert x[k]==y[k],(x['feature_id'],k)
old=list(csv.DictReader(raw(P,E/'JOURNEY_REVIEW_105.csv').decode().splitlines()));new=list(csv.DictReader((E/'JOURNEY_REVIEW_105.csv').open()));assert len(new)==105
for x,y in zip(old,new):
 for k in ['feature_id','requirement_id','positive','negative','retry_or_recovery','ru_en_a11y','acceptance_ids']:assert x[k]==y[k]
for key,h in json.load(open(O/'PRIVATE_INPUTS.json'))['inputs'].items():
 b=Path(key[8:]).read_bytes() if key.startswith('working:') else raw(*key.split(':',1));assert hashlib.sha256(b).hexdigest()==h,key
paths=subprocess.check_output(['git','diff','--name-only',P],text=True).splitlines()+subprocess.check_output(['git','ls-files','--others','--exclude-standard'],text=True).splitlines()
for p in paths:
 assert p in [str(R/x) for x in ['05_UX.md','06_ONBOARDING.md','07_SUPPORT_ENTITLEMENTS_UX.md','UX_ACTIONS.csv','SCREEN_CATALOG.csv']] or p.startswith(str(E)+'/'),p
 assert not re.search(rb'-----BEGIN (?:RSA |OPENSSH )?PRIVATE KEY-----|gh[pousr]_[A-Za-z0-9]{30,}|AKIA[A-Z0-9]{16}',Path(p).read_bytes()),p
report=dict(status='PRIVATE_SCHEMA_UX_READBACK_CHECKED_COMMON_PRODUCER_PENDING',private_source=S,common_source=C,cases=cases,private_refs_resolved=len(seen),referenced_schema_inputs=used,bootstrap_admission_modes='CREATE_RESERVED/EXISTING_EXACT_BINDING only; explicit link no producer, denied',adapters=len(binding['bootstrap_adapters']),gap_items=59,journeys=105,original_gap_and_requirement_fields_preserved=True,checker_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),dependency=dict(jsonschema=importlib.metadata.version('jsonschema'),bytes_inventory='VALIDATOR_DEPENDENCIES.json'),runtime='NONE',independent_acceptance='NOT_ASSIGNED',limits='Schema branch/structural checks only; authority, signatures, transactions, network and actual service operation were not executed; no claim S4 files are integrated into fa09dda')
(O/'PRIVATE_CHECKS.json').write_text(json.dumps(report,indent=2)+'\n');print('9 private schema witnesses checked;refs resolved',len(seen),';2 reader definitions/8 adapters;59 original gaps/105 journey requirement fields preserved;common integration pending')
