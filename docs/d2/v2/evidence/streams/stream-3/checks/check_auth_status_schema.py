"""Document-schema conformance only. Usage: python script.py path/to/docs/d2/v2."""
from pathlib import Path
import csv,json
from jsonschema import Draft202012Validator, FormatChecker
import sys
p=Path(sys.argv[1]).resolve();rows=[r for r in csv.DictReader((p/'STATE_TRANSITIONS.csv').open()) if r.get('transition_kind','ACTIVE')!='ALIAS'];schema=json.load((p/'schemas/CR-14.assurance.read.v1.schema.json').open())['$defs']['result'];kinds={'Challenge':'CHALLENGE','StepUpProof':'PROOF','Approval':'APPROVAL','JIT':'JIT','Recovery':'RECOVERY','FactorEnrollment':'ENROLLMENT','BrowserFlow':'BROWSER','BootstrapPermit':'BOOTSTRAP_PERMIT','InvitedFactorPermit':'INVITED_FACTOR_PERMIT','RecoveryAuthorization':'RECOVERY_AUTHORIZATION'};cases=[]
for r in rows:
 if r['machine'] not in kinds:continue
 for state in r['to_state'].split('|'):
  sample={'request_id':'rq1','result':{'reference_id':'ref1','record_kind':kinds[r['machine']],'state':state,'expires_at':'2026-11-28T20:00:00Z','version':2},'correlation_id':'corr1'}
  if r['machine']=='StepUpProof':sample['result']['binding']={'kind':'LOCAL_MUTATION','mutation_receipt_id':'receipt1'} if state in ['BOUND','EXPIRED','REVOKED'] else None
  errors=[e.message for e in Draft202012Validator(schema, format_checker=FormatChecker()).iter_errors(sample)];cases.append({'transition_id':r['transition_id'],'record_kind':kinds[r['machine']],'state':state,'valid':not errors,'errors':errors})
negative=[]
for machine,state in [('StepUpProof','INVALID'),('FactorEnrollment','COMPLETED'),('BrowserFlow','ISSUED'),('Approval','REJECTED')]:
 sample={'request_id':'rq1','result':{'reference_id':'ref1','record_kind':kinds[machine],'state':state,'expires_at':'2026-11-28T20:00:00Z','version':2},'correlation_id':'corr1'}
 negative.append({'machine':machine,'state':state,'expected_valid':False,'actual_valid':Draft202012Validator(schema, format_checker=FormatChecker()).is_valid(sample)})
out={'scope':'DOCUMENT_SCHEMA_ONLY_NOT_RUNTIME','positive_status_cases':cases,'negative_controls':negative,'positive_failures':[x for x in cases if not x['valid']],'negative_failures':[x for x in negative if x['actual_valid']]};(p/'evidence/streams/stream-3/AUTH_STATUS_SCHEMA_VALIDATION.json').write_text(json.dumps(out,indent=2)+'\n');print('statuspositive',len(cases),'fail',len(out['positive_failures']),'negative',len(negative),'fail',len(out['negative_failures']))

raise SystemExit(1 if out["positive_failures"] or out["negative_failures"] else 0)
