"""Independent finite documentary guard oracles. Never runs product code.
Cases constrain selected specifications; they do not prove provider/source availability.
"""
from pathlib import Path
import json,re,hashlib,subprocess,sys,copy
R=Path('docs/d2/v2');O=R/'evidence/streams/stream-3/resume-01'
def model(kind,x):
 if kind=='session':
  allow=x['epochs_current']and x['now']<min(x['access_expiry'],x['hard_expiry'],x['last_activity']+x['idle'])
  return {'allowed':allow,'last_activity':x['now']if allow and x['activity']=='BUSINESS'else x['last_activity'],'version':x['version'],'hard_expiry':x['hard_expiry']}
 if kind=='refresh':
  result={'hard_expiry':x['hard_expiry']}
  if not x['epochs_current']or x['now']>=x['hard_expiry']:return dict(result,outcome='FRESH_PROVIDER_LOGIN_REQUIRED')
  if x['spent']:return dict(result,outcome='SAFE_STATUS_NO_SECRET'if x['same_key']else'REVOKED_LINEAGE')
  if not x['hash_current']:return dict(result,outcome='FRESH_PROVIDER_LOGIN_REQUIRED')
  if x['idle_expired']and not x['actual_fido_proof']:return dict(result,outcome='STEP_UP_REQUIRED')
  return dict(result,outcome='ROTATED',generation=x['generation']+1,version=x['version']+1,spent_generation=x['generation'])
 if kind=='handle':
  raw=x['raw'];normalized=raw.strip(' '+chr(9)+chr(10)+chr(13)).lower()
  return normalized if len(raw)<=128 and re.fullmatch('[a-z][a-z0-9_]{2,23}',normalized,flags=re.ASCII)else None
 if kind=='handle_review':return all(x[k]for k in ['registry_current','purpose_exact','active_factor','fresh_proof','generation_current','cooldown_elapsed'])and x['reviewer']not in [x['former'],x['claimant']]
 if kind=='reentry':
  if (x['prior_external'],x['current_verified'],x['local_state'])!=('LEFT','PRESENT','LEFT'):return {'denied':True}
  reuse=x['policy']=='IF_RULES_CHANGED'and x['same_form_rules']and x['prior_submitted']and x['same_owner']
  return {'generation':x['old_generation']+1,'new_submission_state':'SUBMITTED'if reuse else'IN_PROGRESS','reused':reuse,'grant_count':0}
 if kind=='cohort':
  cohort=[p for p in x['population']if p['visible']and x['from']<=p['attempt']<x['to']]
  return {'eligible':len(cohort),'answered':sum(p['completion']is not None and p['completion']<=x['as_of']for p in cohort)}
 if kind=='cursor':
  if not all(x[k]for k in ['actor_current','session_current','scope_current','privacy_current','head_equal','filter_equal'])or x['now']>=x['expires']:return 'DENIED_NEW_SNAPSHOT'
  return 'SUPPRESSED_NO_CURSOR'if x['suppressed']else'PAGE'
 if kind=='detector_exception':
  if x['kind']=='SUBJECT':return set(x)=={'kind','subject_id'}and bool(x['subject_id'])
  if x['kind']=='ROLE':return set(x)=={'kind','required_capability'}and x['required_capability']in ['request.decide','resource.manage','moderation.protection.manage']
  if x['kind']=='DOMAIN':
   domain=x['domain'];labels=domain.split('.')
   return set(x)=={'kind','domain'}and len(domain)<=253 and all(re.fullmatch('[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?',z)for z in labels)
  return False
 if kind=='locale':
  fallback=x['locale']=='en'and x['en']is None
  return {'text':x['ru']if x['locale']=='ru'or fallback else x['en'],'fallback':fallback}
 if kind=='ticket':return not x['ticket_closed']and (x['visibility']=='PUBLIC'or x['ticket_resolve'])
 if kind=='grant':return {'state':'RECORDED'if x['main_admitted']else None,'grant_count':int(x['main_admitted']and x['outcome']=='GRANTED'),'home_receipts':int(x['main_admitted'])}
 if kind=='bot':return 'UNKNOWN'if not x['trusted']or x['flag']is None else'TRUE'if x['flag']else'FALSE'
 if kind=='evaluation':return {'domain_events':int(x['status']=='MATCH'),'completed_event_id':x['domain_event_id']if x['status']=='MATCH'else x['audit_id'],'audit_id':x['audit_id']}
 if kind=='export':
  state=x['receipt_state'];allow=False
  if x['cleanup']:
   if state=='ISSUED'and x['now']>=x['expires']:state='EXPIRED'
  elif state=='ISSUED'and x['now']<x['expires']and all(x[k]for k in ['same_session','epochs_current','job_ready','job_version_equal','hash_equal','scope_current','privacy_current','audit_available']):state='REDEEMED';allow=True
  return {'state':state,'stream_allowed':allow,'bytes_delivered_proved':False}
 raise ValueError(kind)
cases=json.loads((O/'PRODUCT_FINITE_CASES.json').read_text())['cases'];results=[]
for case in cases:
 actual=model(case['model'],copy.deepcopy(case['input']));results.append({'model':case['model'],'case':case['case'],'matches':actual==case['expected'],'actual':actual,'expected':case['expected']})
# Cross-check vocabulary and actual wire boundaries; the oracle is not allowed to invent a state.
from jsonschema import Draft202012Validator,FormatChecker
states=json.loads((R/'schemas/onboarding_submission.entity.schema.json').read_text())['properties']['state']['enum']
for c in results:
 if c['model']=='reentry'and 'new_submission_state'in c['actual']:c['matches'] &= c['actual']['new_submission_state']in states
schema=json.loads((R/'schemas/CR-16.handle.claim.v1.schema.json').read_text())['$defs']['request']['properties']['input']['properties']['handle'];validator=Draft202012Validator(schema)
for case in cases:
 if case['model']=='handle':
  accepted=validator.is_valid(case['input']['raw']);results.append({'model':'handle_wire','case':case['case'],'matches':accepted==(case['expected']is not None),'wire_accepts':accepted,'expected_accepts':case['expected']is not None})
paths=[Path(__file__).resolve().relative_to(Path.cwd().resolve()),O/'PRODUCT_FINITE_CASES.json',R/'COMMAND_CATALOG.json',R/'INTERNAL_PROTOCOLS.json',R/'DATA_DICTIONARY.csv',R/'09_DATA.md',R/'STATE_TRANSITIONS.csv',R/'schemas/onboarding_submission.entity.schema.json',R/'schemas/CR-16.handle.claim.v1.schema.json'];sha=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip();inputs=[];exact=True
for p in paths:
 inputs.append({'path':str(p),'sha256':hashlib.sha256(p.read_bytes()).hexdigest()});old=subprocess.run(['git','show',sha+':'+str(p)],capture_output=True)
 if old.returncode or old.stdout!=p.read_bytes():exact=False
report={'scope':'FINITE_SYNTHETIC_DOCUMENTARY_MODELS_NOT_RUNTIME_OR_PROVIDER_PROOF','source_sha':sha if exact else None,'source_parent_sha':sha,'all_inputs_identical_to_source_commit':exact,'inputs':inputs,'summary':{'cases':len(results),'mismatches':sum(not x['matches']for x in results)},'results':results,'runtime':'NOT_RUN','SQL':'NOT_RUN','crypto':'NOT_RUN','achieved_level':'NONE'}
(O/'PRODUCT_FINITE_CHECK.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n');print(report['summary']);print([x for x in results if not x['matches']]);sys.exit(bool(report['summary']['mismatches']))
