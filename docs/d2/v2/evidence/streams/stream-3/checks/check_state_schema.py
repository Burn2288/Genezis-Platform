"""Document-schema conformance only. Usage: python script.py path/to/docs/d2/v2."""
from pathlib import Path
import csv,json
from jsonschema import Draft202012Validator, FormatChecker
import sys
p=Path(sys.argv[1]).resolve();all_rows=list(csv.DictReader((p/'STATE_TRANSITIONS.csv').open()));rs=[r for r in all_rows if r.get('transition_kind','ACTIVE')!='ALIAS'];alias_rows=[r for r in all_rows if r.get('transition_kind')=='ALIAS'];assert all(a['alias_of_transition'] in {r['transition_id'] for r in rs} and not a['event_id'] for a in alias_rows);inv=list(csv.DictReader((p/'AUTOMATA_INVENTORY.csv').open()));entity_by_machine={}
for x in inv:
 if x['kind']=='ENTITY' and x['machine']!='NO_SEPARATE_MACHINE':entity_by_machine.setdefault(x['machine'],[]).append(x['record_or_operation'])
entity_by_machine['FormDraft']=['form_version']
checks=[];missing=[]
for r in rs:
 candidates=entity_by_machine.get(r['machine'],[])
 validprops=[]
 for name in candidates:
  f=p/'schemas'/f'{name}.entity.schema.json'
  if not f.exists():continue
  s=json.loads(f.read_text());state=s.get('properties',{}).get('state')
  if state:validprops.append((name,state))
  elif name=='mutation_receipt':validprops.append((name+'#/committed_at projection COMMITTED',{'const':'COMMITTED'}))
 targets=r['from_state'].split('|') if r['to_state']=='SAME' else r['to_state'].split('|')
 targets=[t for t in targets if t not in ['ABSENT','ABSENT_RECORD','CURRENT']]
 for target in targets:
  outcomes=[(name,list(Draft202012Validator(prop).iter_errors(target))) for name,prop in validprops]
  ok=any(not errs for _,errs in outcomes)
  checks.append({'transition_id':r['transition_id'],'machine':r['machine'],'target_state':target,'schemas':[name for name,_ in outcomes],'valid':ok,'closed_enum':any('enum' in prop or 'const' in prop for _,prop in validprops)})
  if not ok:missing.append(checks[-1])
obj=json.load((p/'EVENT_CATALOG.json').open());events={e['event_id']:e for e in obj['events']};eventchecks=[]
for r in rs:
 e=events[r['event_id']];s=e['schema'];Draft202012Validator.check_schema(s)
 src=r['from_state'].split('|')[0];dst=src if r['to_state']=='SAME' else r['to_state'].split('|')[0]
 payload={'aggregate_id':'ag1','previous_state':src,'state':dst,'reason_code':'DOCUMENTARY_VECTOR'}
 if 'scope' in s['properties']['payload']['properties']:payload.update(scope={'kind':'TENANT','tenant_id':'t1'},manifest_digest='a'*64,watermark_id='wm1',watermark_revision=7,target_revision=7,target_kind='SUBMISSION',target_id='s1',ack_ids=['acksource','ackprojection','ackjobs','ackcache','ackrestore'])
 if 'generation' in s['properties']['payload']['properties']:payload.update(generation=1,coverage='LIMITED')
 if 'attestation_ref' in s['properties']['payload']['properties']:payload.update(prepare_ref='prepare1',attestation_ref='attestation1')
 if 'phase_ref' in s['properties']['payload']['properties']:payload.update(prepare_ref='prepare1',phase_ref='phase1')
 sample={'event_id':'ev1','event_type':r['event_id'],'schema_version':1,'aggregate_id':'ag1','aggregate_version':2,'tenant_id':'t1','resource_id':'r1','correlation_id':'corr1','causation_id':'cause1','occurred_at':'2026-11-28T20:00:00Z','recorded_at':'2026-11-28T20:00:00Z','payload':payload,'scope':{'kind':'TENANT','tenant_id':'t1'}}
 errs=list(Draft202012Validator(s, format_checker=FormatChecker()).iter_errors(sample));eventchecks.append({'transition_id':r['transition_id'],'event_id':r['event_id'],'valid':not errs,'errors':[x.message for x in errs]})

alias_checks=[]
for entity in sorted({name for names in entity_by_machine.values() for name in names}):
 path=p/'schemas'/f'{entity}.entity.schema.json'
 if not path.exists():continue
 prop=json.loads(path.read_text()).get('properties',{}).get('state')
 if not prop:continue
 forbidden=['SAME']
 if entity!='read_projection':forbidden.append('CURRENT')
 for alias in forbidden:
  alias_checks.append({'entity':entity,'alias':alias,'expected_valid':False,'actual_valid':Draft202012Validator(prop).is_valid(alias)})

out={'scope':'DOCUMENT_SCHEMA_ONLY','transition_count':len(rs),'state_checks':checks,'event_positive_checks':eventchecks,'missing_or_invalid_state_bindings':missing,'event_failures':[x for x in eventchecks if not x['valid']],'stored_alias_checks':alias_checks,'stored_alias_failures':[x for x in alias_checks if x['actual_valid']]}
(p/'evidence/streams/stream-3').mkdir(parents=True,exist_ok=True);(p/'evidence/streams/stream-3/STATE_SCHEMA_VALIDATION.json').write_text(json.dumps(out,indent=2)+'\n');print('transitions',len(rs),'statefail',len(missing),'eventfail',len(out['event_failures']));print([(x['machine'],x['target_state']) for x in missing][:40])

raise SystemExit(1 if missing or out["event_failures"] or out["stored_alias_failures"] or any(not case["closed_enum"] for case in checks) else 0)
