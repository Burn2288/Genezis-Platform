"""Finite document checks. No GENEZIS runtime code is imported or executed."""
import argparse
import copy
import csv
import datetime
import json
import re
import hashlib
import subprocess
from pathlib import Path

from jsonschema import Draft202012Validator, FormatChecker
from referencing import Registry, Resource
from referencing.jsonschema import DRAFT202012

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--root', type=Path, required=True)
parser.add_argument('--output', type=Path, required=True)
parser.add_argument('--m1', action='store_true', help='Bounded current-universe M1 mode; no legacy semantic projections')
parser.add_argument('--completeness-only', action='store_true')
parser.add_argument('--operational-report', type=Path)
parser.add_argument('--full-state-fixtures', type=Path)
parser.add_argument('--internal-bindings', type=Path)
parser.add_argument('--result-bindings', type=Path)
parser.add_argument('--internal-fixtures', type=Path, help='Separate synthetic internal protocol controls')
parser.add_argument('--field-fixtures', type=Path, help='Separate generated controls; not canonical source bytes')
parser.add_argument('--source-sha', default='UNPINNED_WORKTREE')
parser.add_argument('--source-manifest', type=Path, help='Explicit per-file source pins for a mixed-source overlay')
parser.add_argument('--strict', action='store_true', help='Exit nonzero for unresolved gaps as well as failures')
parser.add_argument('--verify-source', action='store_true', help='Compare all inspected bytes against exact source-sha Git blobs')
args = parser.parse_args()
if args.m1:
    from m1_product_validation import run
    globals().update(run(args))
    if __name__ == '__main__':
        raise SystemExit(exit_code)
else:
    root = args.root.resolve()
    failures = []
    gaps = []
    counts = {}


    def read(path):
        return json.loads(path.read_text(encoding='utf-8-sig'))


    def record_count(key):
        counts[key] = counts.get(key, 0) + 1


    checker = FormatChecker()


    @checker.checks('date-time')
    def calendar_timestamp(value):
        # Finite Gregorian timestamp profile; leap seconds are outside these fixtures.
        if not isinstance(value, str):
            return True
        if not re.fullmatch(r'\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})', value):
            return False
        try:
            return datetime.datetime.fromisoformat(value.replace('Z', '+00:00')).tzinfo is not None
        except ValueError:
            return False


    calendar_schema = {'type': 'string', 'format': 'date-time', 'pattern': 'Z$'}
    calendar_cases = [
        ('2024-02-29T00:00:00Z', True),
        ('2026-02-28T23:59:59Z', True),
        ('2026-02-29T00:00:00Z', False),
        ('2026-13-01T00:00:00Z', False),
        ('2026-11-28T24:00:00Z', False),
        ('2026-11-28T12:00:00+02:00', False),
        ('2026-11-28T12:00:00', False),
    ]
    for value, expected in calendar_cases:
        actual = Draft202012Validator(calendar_schema, format_checker=checker).is_valid(value)
        record_count('calendar_controls')
        if actual != expected:
            failures.append({'kind': 'CALENDAR_CONTROL', 'value': value, 'expected': expected})

    schema_paths = sorted((root/'schemas').rglob('*.json'))
    schemas = {}
    schema_ids = {}
    for path in schema_paths:
        name = path.relative_to(root/'schemas').as_posix()
        value = read(path)
        if value.get('$id') in schema_ids:
            failures.append({'kind':'DUPLICATE_SCHEMA_ID','id':value['$id'],'paths':[schema_ids[value['$id']],name]})
        if '$id'in value:schema_ids[value['$id']]=name
        schemas[name]=value
    if not schema_paths:gaps.append({'kind':'SCHEMA_SET_MISSING'})
    registry_items = []
    for name, schema in schemas.items():
        try:
            Draft202012Validator.check_schema(schema)
            record_count('meta_schemas')
        except Exception as error:
            failures.append({'kind': 'META_SCHEMA', 'schema': name, 'error': str(error)})
        resource = Resource.from_contents(schema, default_specification=DRAFT202012)
        uris = {name, 'schemas/' + name, '../schemas/' + name, (root / 'schemas' / name).as_uri()}
        if '$id' in schema:
            uris.add(schema['$id'])
        registry_items.extend((uri, resource) for uri in uris)
    if (root / 'EVENT_CATALOG.json').is_file():
        resource = Resource.from_contents(read(root / 'EVENT_CATALOG.json'), default_specification=DRAFT202012)
        registry_items.extend((uri, resource) for uri in ['EVENT_CATALOG.json', '../EVENT_CATALOG.json'])
    registry = Registry().with_resources(registry_items)


    def pointer(document, fragment):
        for token in fragment.lstrip('/').split('/') if fragment else []:
            token = token.replace('~1', '/').replace('~0', '~')
            document = document[int(token)] if isinstance(document, list) else document[token]
        return document


    def resolve(ref):
        name, _, fragment = ref.partition('#')
        return pointer(read(root / name), fragment)


    def check_value(label, ref, value, expected=True, schema_override=None):
        try:
            schema = schema_override if schema_override is not None else {'$ref':ref}
            errors = list(Draft202012Validator(schema, registry=registry, format_checker=checker).iter_errors(value))
            record_count('schema_instance_checks')
            if bool(errors) == expected:
                failures.append({'kind': 'INSTANCE', 'label': label, 'schema': ref, 'expected_valid': expected,
                                 'errors': [{'instance': list(e.absolute_path), 'schema': list(e.absolute_schema_path),
                                             'message': e.message} for e in errors]})
        except Exception as error:
            failures.append({'kind': 'INSTANCE_RESOLUTION', 'label': label, 'ref': ref, 'error': str(error)})


    def walk_refs(value, resolver, name):
        if isinstance(value, dict):
            if '$id' in value:
                resolver = resolver.in_subresource(Resource.from_contents(value, default_specification=DRAFT202012))
            if '$ref' in value:
                record_count('ref_occurrences')
                try:
                    resolver.lookup(value['$ref'])
                except Exception as error:
                    failures.append({'kind': 'REF', 'schema': name, 'ref': value['$ref'], 'error': str(error)})
            for child in value.values():
                walk_refs(child, resolver, name)
        elif isinstance(value, list):
            for child in value:
                walk_refs(child, resolver, name)


    for name, schema in schemas.items():
        walk_refs(schema, registry.resolver(name), name)

    operations = read(root / 'COMMAND_CATALOG.json')['operations']
    by_operation = {o['id']: o for o in operations}
    if len(by_operation)!=len(operations):failures.append({'kind':'DUPLICATE_PUBLIC_OPERATION_ID'})
    for operation in operations:
        record_count('public_operations')
        examples = operation.get('examples', {})
        for part in ['request', 'result', 'error']:
            key = 'valid_' + part
            if key in examples:
                check_value(operation['id'] + ':' + part, operation[part + '_schema'], examples[key])
            else:
                gaps.append({'kind': 'MISSING_CANONICAL_EXAMPLE', 'operation': operation['id'], 'part': part})
        result=examples.get('valid_result',{}).get('result',{})
        request=examples.get('valid_request',{})
        post=operation.get('postcondition',{})
        version_field=post.get('version_field','version')
        if post.get('version_class')=='EXISTING_CAS' and version_field in result and 'expected_version'in request:
            record_count('fresh_CAS_version_relations')
            if result[version_field]!=request['expected_version']+1:
                failures.append({'kind':'CATALOG_VERSION_OWNER_METADATA_CONFLICT'if operation['id']in ['CR-08.grant.grant.v1','CR-01.binding.transfer.v1','CR-12.capability.accept.v1']else'FRESH_CAS_RESULT_REVISION','operation':operation['id'],'generic_metadata_expected':request['expected_version']+1,'actual_result_version':result[version_field],'specific_semantics':operation.get('semantics'),'interpretation':'Generic metadata conflicts with detailed create/new-target version owner; not a requirement to fabricate a new aggregate version2.'})
        if 'schema_invalid' in examples:
            check_value(operation['id'] + ':invalid', operation['request_schema'], examples['schema_invalid']['value'], False)
        if 'semantic_negative' in examples:
            check_value(operation['id'] + ':semantic-request', operation['request_schema'], examples['semantic_negative']['request'])

    field_fixture_path=args.field_fixtures or root/'examples/FIELD_VECTORS.json'
    if not field_fixture_path.is_file():gaps.append({'kind':'FIELD_FIXTURE_SET_MISSING'})
    if field_fixture_path.is_file():
        for fixture in read(field_fixture_path):
            field=fixture.get('mappedField',fixture['field'])
            for test in fixture['tests']:
                if 'expectedSchemaValid' not in test:
                    gaps.append({'kind':'BLOCKED_FIELD_CASE','field_id':fixture['id'],'mutation':test['mutation']})
                    continue
                entity=copy.deepcopy(fixture.get('baseEntity',{}))
                if test['mutation']=='required_missing':entity.pop(field,None)
                else:entity[field]=test['replacement']
                record_count('field_fixture_cases')
                if test.get('validationScope','FULL_ENTITY')!='FULL_ENTITY':
                    projection={'type':'object','properties':{field:fixture['fieldConstraints']},'required':[field]}
                    entity={} if test['mutation']=='required_missing' else {field:test['replacement']}
                    check_value(fixture['id']+':'+test['mutation'],fixture['schema']+' [exact field projection]',entity,test['expectedSchemaValid'],projection)
                    record_count('field_property_projection_cases')
                else:
                    check_value(fixture['id']+':'+test['mutation'],fixture['schema'],entity,test['expectedSchemaValid'])

    protocols = read(root / 'INTERNAL_PROTOCOLS.json')['protocols']
    by_protocol = {p['protocol_id']: p for p in protocols}
    ip_transition_bindings=[]
    if (root/'IP_TRANSITION_BINDINGS.csv').is_file():
        ip_transition_bindings=list(csv.DictReader((root/'IP_TRANSITION_BINDINGS.csv').open()))
        counts['source_internal_transition_bindings']=len(ip_transition_bindings)
        mapped_ids=[r['protocol_id']for r in ip_transition_bindings]
        for protocol_id in by_protocol:
            if protocol_id not in mapped_ids:gaps.append({'kind':'SOURCE_INTERNAL_BINDING_MISSING','protocol_id':protocol_id})
        for protocol_id in mapped_ids:
            if protocol_id not in by_protocol:failures.append({'kind':'SOURCE_INTERNAL_BINDING_UNKNOWN','protocol_id':protocol_id})
            if mapped_ids.count(protocol_id)>1:failures.append({'kind':'SOURCE_INTERNAL_BINDING_DUPLICATE','protocol_id':protocol_id})

    if len(by_protocol)!=len(protocols):failures.append({'kind':'DUPLICATE_INTERNAL_PROTOCOL_ID'})
    seen_protocol_vectors = []
    vector_paths = [args.internal_fixtures] if args.internal_fixtures else list(root.glob('evidence/**/INTERNAL_PROTOCOL_TYPED_VECTORS.json'))
    if not vector_paths:
        gaps.append({'kind': 'NO_INTERNAL_FIXTURE_SET'})
    for path in vector_paths:
        for row in read(path)['vectors']:
            seen_protocol_vectors.append(row['procedure_id'])
            if row['procedure_id'] not in by_protocol:
                failures.append({'kind':'UNEXPECTED_INTERNAL_VECTOR','protocol_id':row['procedure_id']})
                continue
            protocol = by_protocol[row['procedure_id']]
            record_count('internal_procedures_with_vectors')
            for part in ['request', 'result']:
                check_value(row['procedure_id'] + ':' + part, protocol[part + '_schema'], row[part])
                check_value(row['procedure_id'] + ':negative-' + part, protocol[part + '_schema'], row['negative_' + part]['value'], False)

    for protocol_id in by_protocol:
        if protocol_id not in seen_protocol_vectors:
            gaps.append({'kind':'MISSING_INTERNAL_VECTOR','protocol_id':protocol_id})
    for protocol_id in set(seen_protocol_vectors):
        if seen_protocol_vectors.count(protocol_id)>1:
            failures.append({'kind':'DUPLICATE_INTERNAL_VECTOR','protocol_id':protocol_id})

    # Every declared transition is reviewed, including machines without closed enum.
    with (root / 'STATE_TRANSITIONS.csv').open(encoding='utf-8-sig', newline='') as stream:
        transitions = list(csv.DictReader(stream))
    machine_overrides = {'OperationalIdentity': 'internal_identity', 'Operational identity': 'internal_identity', 'Challenge':'auth_challenge', 'JIT':'jit_grant', 'Recovery':'recovery_case', 'Evaluation':'rule_evaluation',
                         'Step-up challenge': 'auth_challenge', 'StepUpChallenge': 'auth_challenge',
                         'FactorEnrollment': 'factor_enrollment', 'RuleEvaluation': 'rule_evaluation',
                         'RuleVersion': 'rule_version', 'MigrationCampaign': 'migration_campaign'}
    entity_controls = {}
    if field_fixture_path.is_file():
        for control in read(field_fixture_path):
            if 'baseEntity' in control:entity_controls.setdefault(control['entity'],control['baseEntity'])
    full_poststate_records=[]
    source_full_states={}
    full_state_path=root/'evidence/streams/stream-3/FULL_STATE_RECORD_VALIDATION.json'
    if full_state_path.is_file():
        source_state_rows=read(full_state_path).get('transition_cases',[])
        for fixture in source_state_rows:
            if 'fixture' not in fixture:
                gaps.append({'kind':'PUBLISHED_FULL_STATE_INSTANCE_MISSING','transition_id':fixture.get('transition_id'),'reason':fixture.get('reason')})
                continue
            key=(fixture['transition_id'],fixture['entity'],fixture['target_state'])
            variants=source_full_states.setdefault(key,[])
            if fixture['fixture']in variants:failures.append({'kind':'IDENTICAL_DUPLICATE_FULL_STATE_FIXTURE','key':key})
            else:variants.append(fixture['fixture'])
            if fixture['transition_id'] not in {r['transition_id'] for r in transitions}:failures.append({'kind':'UNEXPECTED_FULL_STATE_FIXTURE','key':key})
        counts['published_full_state_instances']=sum(len(v)for v in source_full_states.values())
        for (transition_id, entity_name, target), variants in source_full_states.items():
            for variant_index,value in enumerate(variants):
                check_value(transition_id+':published-full-state:'+target+':'+str(variant_index),'schemas/'+entity_name+'.entity.schema.json',value)
                record_count('published_full_state_instance_checks')


    machine_bindings = read(Path(__file__).parent / 'MACHINE_BINDINGS.json')['bindings']
    # Actual source-owned mapping supersedes the reviewed historical map when present.
    if (root/'STATE_SCHEMA_BINDINGS.csv').is_file():
        source_bindings=list(csv.DictReader((root/'STATE_SCHEMA_BINDINGS.csv').open()))
        machine_bindings={}
        for binding in source_bindings:
            schema_ref=binding['state_schema']
            name,_,fragment=schema_ref.partition('#')
            machine_bindings[binding['machine']]={'entity_schema':name.removeprefix('schemas/'),'state_pointer':fragment,'status':'SOURCE_EXPLICIT_BINDING'}
        counts['source_machine_bindings']=len(source_bindings)
        if 'TenantSettings' not in machine_bindings:
            machine_bindings['TenantSettings']={'entity_schema':'tenant.entity.schema.json','state_pointer':'/properties/state','status':'NON_STATE_SETTINGS_PROJECTION','reason':'Published exact ST123 full-record control binds tenant; CURRENT/SAME is projection sentinel, not persisted lifecycle.'}
            gaps.append({'kind':'SOURCE_MACHINE_BINDING_MISSING_WITH_FULL_RECORD_CONTROL','machine':'TenantSettings','transition_id':'ST-123','entity':'tenant'})
    result_target_bindings = read(Path(__file__).parent/'RESULT_TARGET_BINDINGS.json')['bindings']
    if (root/'STATE_SCHEMA_BINDINGS.csv').is_file():
        result_target_bindings.update(read(Path(__file__).parent/'RESULT_TARGET_BINDINGS_A59.json')['bindings'])
    state_records = []
    auth_status_kinds = {'FactorEnrollment':'ENROLLMENT','StepUpProof':'PROOF','Challenge':'CHALLENGE','JIT':'JIT','Recovery':'RECOVERY'}
    source_result_targets={}
    if (root/'TRANSITION_RESULT_TARGETS.csv').is_file():
        target_rows=list(csv.DictReader((root/'TRANSITION_RESULT_TARGETS.csv').open()))
        source_result_targets={r['transition_id']:r for r in target_rows}
        counts['source_result_target_bindings']=len(target_rows)
        if len(source_result_targets)!=len(target_rows):failures.append({'kind':'DUPLICATE_SOURCE_RESULT_TARGET_BINDING'})
        for transition in transitions:
            if transition['transition_id']not in source_result_targets:gaps.append({'kind':'SOURCE_RESULT_TARGET_BINDING_MISSING','transition_id':transition['transition_id']})
    events = read(root/'EVENT_CATALOG.json')['events']
    by_event = {e['event_id']:e for e in events}
    if len(by_event)!=len(events):failures.append({'kind':'DUPLICATE_EVENT_ID'})
    for event in events:
        record_count('event_schemas_reviewed')
        try:Draft202012Validator.check_schema(event['schema'])
        except Exception as error:failures.append({'kind':'EVENT_META_SCHEMA','event_id':event['event_id'],'error':str(error)})
        walk_refs(event['schema'],registry.resolver(event['schema'].get('$id','EVENT_CATALOG.json')),event['event_id'])

    for row in transitions:
        record_count('transitions_reviewed')
        machine = row['machine']
        binding = machine_bindings.get(machine)
        filename = binding['entity_schema'] if binding else '__UNBOUND_MACHINE__'
        entity = filename.removesuffix('.entity.schema.json')
        entry = {'transition_id': row['transition_id'], 'machine': machine, 'entity_schema': filename,
                 'from_state': row['from_state'], 'to_state': row['to_state'], 'action': row['action']}
        if filename not in schemas:
            entry['status'] = 'NO_ENTITY_SCHEMA_MAPPING'
            gaps.append({'kind': 'TRANSITION_ENTITY_MAPPING', **entry})
        else:
            try:
                state_schema = pointer(schemas[filename],binding.get('state_pointer','/properties/state')) if binding else None
            except (KeyError, TypeError, ValueError):
                state_schema = None
                gaps.append({'kind':'SOURCE_STATE_SCHEMA_POINTER_NOT_RESOLVABLE','machine':machine,'pointer':binding.get('state_pointer')})
            if state_schema is None:
                entry['status'] = 'NO_STATE_PROPERTY'
                gaps.append({'kind': 'TRANSITION_STATE_MAPPING', **entry})
            else:
                target_text=row['from_state'] if row['to_state']=='SAME' else row['to_state']
                atoms = [v.strip() for v in re.split(r'\s*(?:\||/|,)\s*', target_text)]
                for atom in atoms:
                    if atom in ['CURRENT','SAME']:
                        record_count('non_state_projection_markers');continue
                    errors = list(Draft202012Validator(state_schema, registry=registry, format_checker=checker).iter_errors(atom))
                    if errors:
                        failures.append({'kind': 'POST_STATE_REJECTED', **entry, 'state': atom,
                                         'errors': [e.message for e in errors]})
                entry['status'] = 'CLOSED_STATE_CHECKED' if 'enum' in state_schema or 'const' in state_schema else 'OPEN_STRING_SCHEMA_ONLY'
                if entry['status'] == 'OPEN_STRING_SCHEMA_ONLY':
                    gaps.append({'kind': 'STATE_VOCABULARY_NOT_CLOSED', **entry})
        if filename in schemas and 'state' in schemas[filename].get('properties',{}):
            for source_state in re.split(r'\s*(?:\||/|,)\s*',row['from_state']):
                if source_state in ['ABSENT','ABSENT_RECORD','NONE','CURRENT','*','ANY']:continue
                record_count('from_state_checks')
                if not Draft202012Validator(schemas[filename]['properties']['state'],registry=registry).is_valid(source_state):
                    failures.append({'kind':'FROM_STATE_REJECTED',**entry,'state':source_state})
        event=by_event.get(row['event_id'])
        if event is None and row.get('transition_kind')=='ALIAS':
            record_count('alias_without_independent_event')
        elif event is None:
            gaps.append({'kind':'TRANSITION_EVENT_MISSING',**entry,'event_id':row['event_id']})
        else:
            payload_schema=event.get('schema',{}).get('properties',{}).get('payload',{})
            target_schema=payload_schema.get('properties',{}).get('state')
            if target_schema:
                event_targets=re.split(r'\s*(?:\||/|,)\s*',row['from_state'] if row['to_state']=='SAME' else row['to_state'])
                if any(not Draft202012Validator(target_schema).is_valid(target) for target in event_targets):
                    failures.append({'kind':'EVENT_POST_STATE_MISMATCH',**entry,'event_id':row['event_id']})
            else:gaps.append({'kind':'EVENT_STATE_JOIN_NOT_DECLARED',**entry,'event_id':row['event_id']})
        if filename in schemas and entity in entity_controls:
            target_text=row['from_state'] if row['to_state']=='SAME' else row['to_state']
            for target_state in re.split(r'\s*(?:\||/|,)\s*',target_text):
                source_instances=source_full_states.get((row['transition_id'],entity,target_state),[])
                source_instance=source_instances[0]if source_instances else None
                instance=copy.deepcopy(source_instance if source_instance is not None else entity_controls[entity])
                if 'state'in schemas[filename].get('properties',{}) and target_state not in ['CURRENT','SAME']:
                    instance['state']=target_state
                if target_state=='BOUND' and source_instance is None:
                    if 'binding_kind'in schemas[filename].get('properties',{}):
                        instance.update(binding_kind='LOCAL_MUTATION',mutation_receipt_id='synthetic_local_receipt',operation_id=None,bound_at='2026-11-28T20:00:00Z')
                    elif 'binding'in schemas[filename].get('properties',{}):
                        # A v2 discriminated binding must come from a canonical full fixture.
                        if not instance.get('binding'):gaps.append({'kind':'BOUND_BINDING_CONTROL_MISSING','transition_id':row['transition_id'],'entity':entity})
                    elif 'bound_mutation_id'in schemas[filename].get('properties',{}):
                        if not instance.get('bound_mutation_id') and not instance.get('operation_id'):gaps.append({'kind':'BOUND_TARGET_CONTROL_MISSING','transition_id':row['transition_id'],'entity':entity})
                    else:
                        # Explicit old external-operation control only, not local-only proof closure.
                        instance['operation_id']=instance.get('operation_id') or 'baseline_external_operation_control'
                errors=list(Draft202012Validator(schemas[filename],registry=registry,format_checker=checker).iter_errors(instance))
                record_count('full_poststate_instance_checks')
                full_poststate_records.append({'transition_id':row['transition_id'],'entity':entity,'instance':instance,'schema_valid':not errors,'errors':[{'instance':list(e.absolute_path),'schema':list(e.absolute_schema_path),'message':e.message}for e in errors]})
                if errors:gaps.append({'kind':'FULL_POSTSTATE_FIXTURE_NEEDS_REVIEW','transition_id':row['transition_id'],'entity':entity,'errors':[e.message for e in errors]})
        else:gaps.append({'kind':'FULL_POSTSTATE_FIXTURE_MISSING','transition_id':row['transition_id'],'entity':entity})
        action = row['action']
        internal_matches=[p['protocol_id'] for p in protocols if row['transition_id'] in p.get('state_transitions',[]) or action in str(p.get('callers',[]))]
        if ip_transition_bindings:
            internal_matches=[b['protocol_id']for b in ip_transition_bindings if row['transition_id']in b['transition_ids'].split(';') and action in b['writer_actions'].split(';')]
        entry['internal_procedure_mappings']=internal_matches
        if action not in by_operation and not internal_matches:
            gaps.append({'kind':'ACTION_REACHABILITY_MAPPING_OPEN',**entry})
        if action.startswith('CR-') and action not in by_operation:
            gaps.append({'kind': 'TRANSITION_ACTION_NOT_EXACT_PUBLIC_ID', **entry})
        if action in by_operation:
            operation=by_operation[action]
            operation_result=resolve(operation['result_schema'])
            result_state=operation_result.get('properties',{}).get('result',{}).get('properties',{}).get('state')
            post_state=operation.get('postcondition',{}).get('fresh_result_state')
            public_targets=re.split(r'\s*(?:\||/|,)\s*',row['from_state'] if row['to_state']=='SAME' else row['to_state'])
            result_binding=result_target_bindings.get(row['transition_id'])
            source_target=source_result_targets.get(row['transition_id'])
            if source_target:
                entry['source_result_target_binding']=source_target
                role=source_target['result_target_role'];projection=source_target['result_projection']
                pointer_text=source_target['result_state_pointer']
                if pointer_text not in ['NONE_INTERNAL','NONE']:
                    def field_nodes(node,parts):
                        if not parts:return [node]
                        if '$ref'in node:
                            try:node=resolve(node['$ref'])
                            except Exception:return []
                        values=[]
                        if parts[0]in node.get('properties',{}):values.extend(field_nodes(node['properties'][parts[0]],parts[1:]))
                        for branch_key in ['oneOf','anyOf','allOf']:
                            for branch in node.get(branch_key,[]):values.extend(field_nodes(branch,parts))
                        return values
                    candidates=field_nodes(operation_result,pointer_text.strip('/').split('/'))
                    result_state={'anyOf':candidates}if candidates else None
                    role_states={'DERIVED_PUBLICATION_RESULT':['PUBLISHED'],'DERIVED_CORRECTION_RESULT':['CORRECTED'],'CREATED_GRANT':['ACTIVE'],'CREATED_CHALLENGE_RESULT':['CHALLENGE'],'CREATED_PROOF':['ACTIVE'],'TERMINAL_EVALUATION_OUTCOME':['MATCH','NO_MATCH','STOPPED'],'CREATED_FACTOR':['ACTIVE'],'CREATED_TARGET_BINDING':['STAGED'],'ADAPTER_RESPONSE_RESULT':['CONFIRMED_ADAPTER_RESPONSE'],'CREATED_GRANT_FROM_INVITATION':['ACTIVE'],'CREATED_PERMIT':['ISSUED']}
                    if role in role_states:public_targets=role_states[role]
                    if role=='ADAPTER_RESPONSE_RESULT'and pointer_text=='/result/handoff_state':public_targets=['CONSUMED']
                    elif 'persisted INVITED maps waiting projection PENDING'in projection:public_targets=['PENDING']
                    elif 'stored BOOTSTRAP maps public ACTIVE'in projection:public_targets=['ACTIVE']
                    if pointer_text!='/result/state' or source_target['result_fixture_branch']!='DEFAULT':post_state=None
                result_binding=None # Exact source-owned result target supersedes historical convenience map.

            if result_binding and row['to_state']==result_binding['expected_transition_target']:
                entry['result_target_mapping']=result_binding
                public_targets=result_binding['response_states']
                if 'result_state_field'in result_binding:
                    result_state=operation_result.get('properties',{}).get('result',{}).get('properties',{}).get(result_binding['result_state_field'])
                    post_state=None # Canonical metadata describes adapter outcome, not handoff_state; checked below.
                    metadata=operation.get('postcondition',{}).get('fresh_result_state')
                    for outcome in result_binding.get('metadata_response_states',[]):
                        if metadata and not Draft202012Validator(metadata).is_valid(outcome):failures.append({'kind':'PUBLIC_PROJECTION_METADATA_MISMATCH',**entry,'outcome':outcome})
            if result_state is None:
                gaps.append({'kind':'PUBLIC_TRANSITION_RESULT_STATE_MAPPING_REQUIRED',**entry,'result_schema':operation['result_schema']})
            else:
                for public_target in public_targets:
                    record_count('public_transition_result_state_joins')
                    if not Draft202012Validator(result_state,registry=registry,format_checker=checker).is_valid(public_target):
                        failures.append({'kind':'PUBLIC_RESULT_POST_STATE_REJECTED',**entry,'target':public_target,'result_schema':operation['result_schema']})
                    if post_state and not Draft202012Validator(post_state,registry=registry,format_checker=checker).is_valid(public_target):
                        failures.append({'kind':'PUBLIC_METADATA_POST_STATE_REJECTED',**entry,'target':public_target})
        if machine in auth_status_kinds and 'CR-14.assurance.read.v1.schema.json' in schemas:
            # Exact public status record variant, independently of persisted-state schema.
            target = row['to_state']
            if re.fullmatch(r'[A-Z_]+', target):
                status_value = {'request_id':'check_request','result':{'reference_id':'check_reference','state':target,'expires_at':'2026-11-28T20:00:00Z','version':2,'record_kind':auth_status_kinds[machine]},'correlation_id':'check_correlation'}
                if machine=='StepUpProof':
                    stored=next(iter(source_full_states.get((row['transition_id'],entity,target),[])),{})
                    kind=stored.get('binding_kind','UNBOUND')
                    status_value['result']['binding']=({'kind':'LOCAL_MUTATION','mutation_receipt_id':stored['mutation_receipt_id']}if kind=='LOCAL_MUTATION'else {'kind':'EXTERNAL_OPERATION','operation_id':stored['operation_id']}if kind=='EXTERNAL_OPERATION'else None)
                status_schema = schemas['CR-14.assurance.read.v1.schema.json']['$defs']['result']
                status_errors = list(Draft202012Validator(status_schema,registry=registry,format_checker=checker).iter_errors(status_value))
                record_count('auth_transition_status_joins')
                if status_errors:
                    failures.append({'kind':'TRANSITION_STATUS_VARIANT_REJECTED',**entry,'errors':[e.message for e in status_errors]})
        state_records.append(entry)

    typed_join_inventory=[]
    for protocol in protocols:
        request_schema=resolve(protocol['request_schema']);result_schema=resolve(protocol['result_schema'])
        for write in protocol.get('writes',[]):
            record_count('internal_field_joins_reviewed')
            field=write['field'];target_ref=write.get('schema_pointer')
            item={'protocol_id':protocol['protocol_id'],'field':field,'storage_schema':target_ref,'assignment':write.get('assignment'),'writer':protocol.get('owner_module')}
            try:
                storage_schema=resolve(target_ref)
                source_value=request_schema.get('properties',{}).get('source_records',{}).get('properties',{}).get(field,{}).get('properties',{}).get('source_value')
                result_value=result_schema.get('properties',{}).get('write_set',{}).get('properties',{}).get(field)
                item['request_source_schema']=source_value;item['result_write_schema']=result_value;item['storage_constraints']=storage_schema
                if source_value is None or result_value is None:gaps.append({'kind':'INTERNAL_TYPED_FIELD_POINTER_NOT_DIRECT',**item})
                elif (resolve('schemas/'+source_value['$ref']) if isinstance(source_value,dict) and '$ref'in source_value else source_value)!=storage_schema or (resolve('schemas/'+result_value['$ref']) if isinstance(result_value,dict) and '$ref'in result_value else result_value)!=storage_schema:gaps.append({'kind':'INTERNAL_TYPED_FIELD_SCHEMA_NOT_IDENTICAL',**item})
            except Exception as error:failures.append({'kind':'INTERNAL_STORAGE_POINTER','protocol_id':protocol['protocol_id'],'field':field,'error':str(error)})
            typed_join_inventory.append(item)

    joins = []
    for left, right, field in [('privacy_watermark', 'privacy_store_ack', 'tenant_id'),
                                ('privacy_watermark', 'privacy_store_ack', 'subsystem')]:
        if left + '.entity.schema.json' not in schemas or right + '.entity.schema.json' not in schemas:
            gaps.append({'kind': 'CROSS_TYPE_ENTITY_MISSING', 'left': left, 'right': right})
            continue
        l = schemas[left + '.entity.schema.json']['properties']
        rr = schemas[right + '.entity.schema.json']['properties']
        lschema = l.get(field)
        if field == 'subsystem':
            lschema = l['required_consumers']['items']['properties']['subsystem']
        if lschema is None or field not in rr:
            gaps.append({'kind': 'CROSS_TYPE_FIELD_MISSING', 'left': left, 'right': right, 'field': field})
            continue
        controls = [None, 'tenant_demo'] if field == 'tenant_id' else ['SOURCE', 'PROJECTION', 'JOBS', 'CACHE', 'RESTORE']
        for value in controls:
            lv = Draft202012Validator(lschema).is_valid(value)
            rv = Draft202012Validator(rr[field]).is_valid(value)
            joins.append({'left': left, 'right': right, 'field': field, 'value': value, 'left_valid': lv, 'right_valid': rv})
            if lv != rv:
                failures.append({'kind': 'CROSS_TYPE_DOMAIN_MISMATCH', **joins[-1]})

    inspected_paths = set(schema_paths)
    if field_fixture_path.is_file():inspected_paths.add(field_fixture_path)
    for filename in ['COMMAND_CATALOG.json','INTERNAL_PROTOCOLS.json','EVENT_CATALOG.json','STATE_TRANSITIONS.csv','IP_TRANSITION_BINDINGS.csv','TRANSITION_RESULT_TARGETS.csv','STATE_SCHEMA_BINDINGS.csv','AUTOMATA_INVENTORY.csv','DATA_DICTIONARY.csv','examples/FIELD_VECTORS.json']:
        if (root/filename).is_file():inspected_paths.add(root/filename)
    inspected_paths.update(vector_paths)
    if full_state_path.is_file():inspected_paths.add(full_state_path)
    inspected_paths.add(Path(__file__).parent/'MACHINE_BINDINGS.json')
    inspected_paths.add(Path(__file__).parent/'RESULT_TARGET_BINDINGS.json')
    if (root/'STATE_SCHEMA_BINDINGS.csv').is_file():inspected_paths.add(Path(__file__).parent/'RESULT_TARGET_BINDINGS_A59.json')
    source_inventory=[]
    source_manifest=read(args.source_manifest) if args.source_manifest else None
    source_pins={x['path']:x for x in source_manifest['files']} if source_manifest else {}
    source_verification='CALLER_ASSERTED_SOURCE_SHA; bytes inventoried, no Git equality implied'
    for path in sorted(inspected_paths):
        try:relative=path.relative_to(root).as_posix()
        except ValueError:relative='CHECKER_INPUT/'+path.name
        entry={'path':relative,'sha256':hashlib.sha256(path.read_bytes()).hexdigest()}
        if args.verify_source and not relative.startswith('CHECKER_INPUT/'):
            pin=source_pins.get(relative) if source_manifest else None
            if source_manifest and not pin:
                failures.append({'kind':'SOURCE_PIN_MISSING','path':relative})
            source_sha=pin['source_sha'] if pin else args.source_sha
            git_path=pin['git_path'] if pin else 'docs/d2/'+root.name+'/'+relative
            entry['source_sha']=source_sha
            proc=subprocess.run(['git','show',source_sha+':'+git_path],capture_output=True)
            entry['source_blob_equal']=proc.returncode==0 and proc.stdout==path.read_bytes()
            if not entry['source_blob_equal']:failures.append({'kind':'SOURCE_BYTES_MISMATCH','path':git_path,'source_sha':source_sha})
        source_inventory.append(entry)
    if args.verify_source:source_verification='GIT_BLOB_EQUALITY_CHECK_EXECUTED; inspect mismatches'
    completion='COMPLETE_IN_DECLARED_MECHANICAL_SCOPE' if not failures and not gaps else 'INCOMPLETE'
    result = {'completion':completion,'source_verification':source_verification,'strict':args.strict,'type_join_boundary':'Schema equality is type compatibility only; no authoritative derivation or transaction execution established','source_sha':args.source_sha,'source_manifest':source_manifest,'source_schema_hashes':source_inventory,'checker_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),'scope': 'DOCUMENTS_ONLY', 'root': str(root), 'counts': counts, 'failures': failures, 'gaps': gaps,
              'transition_records': state_records,'full_poststate_instances':full_poststate_records,'typed_field_joins':typed_join_inventory, 'cross_type_controls': joins, 'runtime': 'NOT_RUN',
              'calendar_profile': 'Gregorian aware timestamps; canonical UTC checked separately; untested leap seconds excluded'}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    print(json.dumps({'counts': counts, 'failures': len(failures), 'gaps': len(gaps)}, ensure_ascii=False))
    if __name__ == '__main__':
        raise SystemExit(1 if failures or (args.strict and gaps) else 0)
