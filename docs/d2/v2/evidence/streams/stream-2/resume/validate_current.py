"""Validate documentary action binding; known missing private refs stay blockers."""
import csv,json,hashlib,re,subprocess,importlib.metadata,sys
from pathlib import Path
import jsonschema
R=Path('docs/d2/v2'); E=R/'evidence/streams/stream-2';O=E/'resume'
S='fa09ddae28765d35133a52ce5e535752a380c003';P='96337d9dfe0e271dc41a0bc6d360ff8882dc77cf'
def get(sha,path):return subprocess.check_output(['git','show',sha+':'+str(path)])
def rows(p):return list(csv.DictReader(p.open()))
a=rows(R/'UX_ACTIONS.csv');cat=json.loads(get(S,R/'COMMAND_CATALOG.json'))['operations'];assert {x['operation_id'] for x in a}=={x['id'] for x in cat};am={x['operation_id']:x for x in a}
for op in cat:
 for k in ['request','result','error']:
  f,ptr=op[k+'_schema'].split('#');v=json.loads(get(S,R/f))
  for b in ptr.strip('/').split('/'):v=v[b]
  jsonschema.Draft202012Validator.check_schema(v)
  if k!='error':assert json.loads(am[op['id']][k+'_fields'])==v
b=json.load(open(O/'API_BINDINGS_CURRENT.json'));assert len(b['bindings'])==20 and all(all(x['unchanged_from_exact_wip_target'].values()) for x in b['bindings'])
u=b['unresolved_schema_refs'];assert len(u)==6 and all('op-case-reader.schema.json' in x['ref'] for x in u)
old=list(csv.DictReader(get(P,E/'PERSONAL_105_GAP_DISPOSITIONS.csv').decode().splitlines()));new=rows(E/'PERSONAL_105_GAP_DISPOSITIONS.csv');assert len(old)==len(new)==59
# Preserve original gap texts and original prior verdict, source pins and evidence; resume/current columns may advance.
for x,y in zip(old,new):
 for k in ['feature_id','gap_index','source_gap','disposition','current_binding_or_required_dependency','ux_surface','source_notes','contract_source','runtime','independent_acceptance']:
  assert x[k]==y[k],(x['feature_id'],k)
assert len(rows(E/'JOURNEY_REVIEW_105.csv'))==105
jold=list(csv.DictReader(get(P,E/'JOURNEY_REVIEW_105.csv').decode().splitlines()));jnew=rows(E/'JOURNEY_REVIEW_105.csv');changed=[]
for x,y in zip(jold,jnew):
 assert x['feature_id']==y['feature_id']
 if x!=y:changed.append(x['feature_id'])
 # Do not rewrite original acceptance/positive/negative/recovery/a11y requirements.
 for k in ['requirement_id','positive','negative','retry_or_recovery','ru_en_a11y','acceptance_ids']:assert x[k]==y[k]
ins=json.load(open(O/'CURRENT_INPUTS.json'))['inputs']
for key,h in ins.items():
 if key.startswith('working:'):bb=Path(key[8:]).read_bytes()
 else:sha,path=key.split(':',1);bb=get(sha,path)
 assert hashlib.sha256(bb).hexdigest()==h,key
# Review new owned payload only; no real identity/credential literals were added.
changed_paths=subprocess.check_output(['git','diff','--name-only',P],text=True).splitlines()
paths=[Path(x) for x in changed_paths if Path(x).is_file()]+[O/x for x in ['bind_current.py','current_prose.py','API_BINDINGS_CURRENT.json','CURRENT_INPUTS.json','validate_current.py']]
for p in set(paths):
 assert not re.search(rb'-----BEGIN (?:RSA |OPENSSH )?PRIVATE KEY-----|gh[pousr]_[A-Za-z0-9]{30,}|AKIA[A-Z0-9]{16}',p.read_bytes()),str(p)
dependency_files={}
for name in ['jsonschema','attrs','jsonschema-specifications','referencing','rpds-py']:
 dist=importlib.metadata.distribution(name);files={}
 for f in dist.files or []:
  if '__pycache__' in str(f) or str(f).endswith('.pyc'):continue
  actual=dist.locate_file(f)
  if actual.is_file():files[str(f)]=hashlib.sha256(actual.read_bytes()).hexdigest()
 dependency_files[name]={'version':dist.version,'files':files}
(O/'VALIDATOR_DEPENDENCIES.json').write_text(json.dumps(dict(python=sys.version,executable_sha256=hashlib.sha256(Path(sys.executable).read_bytes()).hexdigest(),distributions=dependency_files),indent=2)+'\n')
report=dict(status='DOCUMENTARY_BINDING_CHECKED_PRIVATE_SOURCE_PENDING',source_sha=S,operations=len(a),schema_targets=len(cat)*3,exact_target_equality=True,preview_targets_unchanged=20,known_unresolved_action_refs=u,gap_items=59,journeys=105,affected_journey_ids=changed,preserved_criteria='Original per-journey positive/negative/retry/accessibility/acceptance fields unchanged; no criteria regeneration',source_inputs_unchanged=True,dependency=dict(python='stdlib plus jsonschema',jsonschema=importlib.metadata.version('jsonschema')),validator_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),runtime='NONE',independent_acceptance='NOT_ASSIGNED',scan='Limited key/token signature scan of new owned payload: zero matches; personally reviewed synthetic specification; not universal absence proof')
(O/'CURRENT_CHECKS.json').write_text(json.dumps(report,indent=2)+'\n')
print('Checked',len(a),'actions/',len(cat)*3,'targets;20 preview targets unchanged;59 original gaps retained;105 journey requirements retained;6 private refs pending')
