"""Affected internal/private Approval/event/realm witness checks only; not full qualification."""
import argparse,copy,csv,hashlib,json
from pathlib import Path
from jsonschema import Draft202012Validator,FormatChecker
from referencing import Registry,Resource
from referencing.jsonschema import DRAFT202012
from source_provenance import verify


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for k in ['root','fixtures','field-fixtures','internal-fixtures','affected','output']:p.add_argument('--'+k,type=Path,required=True)
    p.add_argument('--source-sha',required=True);a=p.parse_args();resources=[];sourcefiles=[];checks=[];gaps=[]
    def read(path):sourcefiles.append(path);return json.loads(path.read_text())
    for file in(a.root/'schemas').glob('*.json'):
        s=read(file);r=Resource.from_contents(s,default_specification=DRAFT202012)
        for k in [file.name,'schemas/'+file.name,s.get('$id',file.name)]:resources.append((k,r))
    eventdoc=read(a.root/'EVENT_CATALOG.json');resources.extend((k,Resource.from_contents(eventdoc,default_specification=DRAFT202012))for k in ['../EVENT_CATALOG.json','EVENT_CATALOG.json']);registry=Registry().with_resources(resources)
    def check(id,actual,expected):checks.append(dict(id=id,observed=actual,expected=expected,matched=actual==expected))
    def schema(id,ref,instance,expected=True):check(id,Draft202012Validator({'$ref':ref},registry=registry,format_checker=FormatChecker()).is_valid(instance),expected)
    affected=json.loads(a.affected.read_text());protocols={r['protocol_id']:r for r in read(a.root/'INTERNAL_PROTOCOLS.json')['protocols']};internal={r['procedure_id']:r for r in json.loads(a.internal_fixtures.read_text())['vectors']}
    for id in affected['affected_internal_ids']:
        for part in ['request','result','error']:
            row=internal[id];schema(id+':'+part,protocols[id][part+'_schema'],row[part]);schema(id+':negative-'+part,protocols[id][part+'_schema'],row['negative_'+part]['value'],False)
    for row in json.loads(a.field_fixtures.read_text()):
        if row['id']not in affected['affected_field_ids']:continue
        for t in row['tests']:
            instance=copy.deepcopy(t.get('fullInstance')or row['baseEntity'])
            if not t.get('fullInstance'):
                if t['mutation']=='required_missing':instance.pop(row['field'],None)
                else:instance[row['field']]=t['replacement']
            schema(row['id']+':'+t['mutation'],row['schema'],instance,t['expectedSchemaValid'])
    data=json.loads(a.fixtures.read_text());events={r['event_id']:r for r in eventdoc['events']}
    for row in data['states']:
        schema(row['transition_id']+':'+row['record']['state'],row['schema'],row['record'])
        definition=events[row['event']['event_type']];check(row['transition_id']+':event-shape',Draft202012Validator(definition['schema'],registry=registry,format_checker=FormatChecker()).is_valid(row['event']),True)
        bad=copy.deepcopy(row['event']);bad['payload']['op_session_id']='forbidden';check(row['transition_id']+':no-private-identifier',Draft202012Validator(definition['schema'],registry=registry,format_checker=FormatChecker()).is_valid(bad),False)
        check(row['transition_id']+':private-consumers',definition['consumers'],['op_case_private_read_models','redacted_security_audit'])
    for index,history in enumerate(data.get('historical_event_dispositions',[])):
        definition=events[history['previous_event']['event_type']];validator=Draft202012Validator(definition['schema'],registry=registry,format_checker=FormatChecker());errors=list(validator.iter_errors(history['previous_event']))
        check('historical-private-reason:'+str(index),not errors,history['current_expected_schema_valid'])
        check('historical-private-reason-intent:'+str(index),any(e.validator=='const'and list(e.absolute_path)==['payload','reason_code']for e in errors),True)
    for index,row in enumerate(data['states']):
        definition=events[row['event']['event_type']];bad=copy.deepcopy(row['event']);bad['scope']={'kind':'GLOBAL_OWNER','owner_subject_id':'synthetic-owner'}
        check('private-event-tenant-only:'+str(index),Draft202012Validator(definition['schema'],registry=registry,format_checker=FormatChecker()).is_valid(bad),False)
    source=data['decision_source'];approval=source['approval'];grant=source['jit_grant'];receipt=source['request_receipt'];context=source['context']
    for row in data['realm_cases']:
        allowed=(row['realm']=='OP_CASE'and row['assigned']and row['receipt']and context['principal_id']==approval['approver_subject_id'] and approval['intent_id']==grant['id']and grant['approval_id']==approval['id']and receipt['result_ref']==grant['id']and receipt['target_id']==grant['operator_case_id'])
        check('realm:'+row['realm']+':'+str(row['assigned'])+str(row['receipt']),allowed,row['allowed'])
    for name in ['STATE_TRANSITIONS.csv','TRANSITION_RESULT_TARGETS.csv']:
        sourcefiles.append(a.root/name)
    transitions=list(csv.DictReader(open(a.root/'STATE_TRANSITIONS.csv')));targets=list(csv.DictReader(open(a.root/'TRANSITION_RESULT_TARGETS.csv')));full=read(a.root/'evidence/streams/stream-3/FULL_STATE_RECORD_VALIDATION.json')
    for id in ['ST-277','ST-278']:
        if sum(r['transition_id']==id for r in transitions)!=1:gaps.append(dict(kind='PRIVATE_TRANSITION_NOT_UNIQUE',id=id))
        count=sum(r['transition_id']==id for r in targets)
        if count!=1:gaps.append(dict(kind='PRIVATE_RESULT_MAPPING_NOT_UNIQUE',id=id,count=count))
        if not any(r['transition_id']==id for r in full['transition_cases']):gaps.append(dict(kind='SOURCE_PRIVATE_FULL_STATE_FIXTURE_ABSENT',id=id))
    report=dict(norm_source_sha=a.source_sha,checks=checks,source_gaps=gaps,status='BOUNDED_DOCUMENTARY_WITNESSES_CHECKED'if not gaps and all(c['matched']for c in checks)else'DOCUMENTARY_SOURCE_GAPS_OR_MISMATCH',provenance=verify(a.root,sorted(set(sourcefiles)),a.source_sha,a.root/'SOURCE_MANIFEST.json'),input_hashes={str(p):hashlib.sha256(p.read_bytes()).hexdigest()for p in [a.fixtures,a.field_fixtures,a.internal_fixtures,a.affected,Path(__file__)]},runtime='NOT_RUN',independent_acceptance='NOT_ASSIGNED',limits='Schema and finite relational documentary witnesses; no dispatcher/authorizer/SQL transaction/event consumer executed. Own states do not silently replace missing canonical source fixtures or duplicate mappings.')
    a.output.write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(dict(checks=len(checks),mismatches=sum(not c['matched']for c in checks),source_gaps=len(gaps))))
    return bool(gaps or report['provenance']['failures']or any(not c['matched']for c in checks))

if __name__=='__main__':raise SystemExit(main())
