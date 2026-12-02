"""Validate frozen operational fixtures directly; no consumed subreport/self-SHA cycle."""
import json
from inventory_namespaces import inventory_records
from jsonschema import Draft202012Validator, FormatChecker


def validate(root, path, registry):
    schemas = {p.name: json.loads(p.read_text()) for p in (root/'schemas').glob('*.json')}
    refs = set(); libraries = {'plan-policy-source.schema.json','op-tenant-case-adapter.schema.json','operational-records.schema.json'}
    for file in root.glob('*INVENTORY.json'):
        document = json.loads(file.read_text())
        for row in inventory_records(document, root):
            refs.add(row['schema'])
            if row.get('writer_schema'):refs.add(row['writer_schema'])
    def scan(value):
        if isinstance(value, dict):
            for k,v in value.items():
                if k.endswith('schema') and isinstance(v,str) and v.startswith('schemas/'):refs.add(v)
                else:scan(v)
        elif isinstance(value,list):
            for v in value:scan(v)
    for name in ['OP_CONTRACTS.json','OP_INTERNAL_PORTS.json','COLD_RESTORE_PORTS.json','INTERNAL_PROTOCOLS.json']:
        document=json.loads((root/name).read_text())
        if name=='INTERNAL_PROTOCOLS.json':document={k:v for k,v in document.items()if k!='protocols'}
        scan(document)
    libraries.update(r.split('#')[0].removeprefix('schemas/')for r in refs)
    libraries.update(n for n in schemas if 'custody'in n or 'sealed_credential'in n)
    for name in libraries:
        if name not in schemas:continue # Original unresolved ref stays in refs and fails validation.
        schema=schemas[name]
        if '$defs'in schema:
            for d in schema['$defs']:refs.add('schemas/'+name+'#/$defs/'+d)
            if 'type'not in schema:refs.discard('schemas/'+name)
        else:refs.add('schemas/'+name)
    document=json.loads(path.read_text());positive={r['schema']:r['value']for r in document['full_positive_fixtures']};cases=document['cases'];issues=[];count=0
    for ref in sorted(refs):
        if ref not in positive:issues.append(dict(kind='FROZEN_OPERATIONAL_POSITIVE_MISSING',schema=ref));continue
        try:
            validator=Draft202012Validator({'$ref':ref},registry=registry,format_checker=FormatChecker())
            if not validator.is_valid(positive[ref]):issues.append(dict(kind='FROZEN_OPERATIONAL_POSITIVE_REJECTED',schema=ref))
            count+=1
            negatives=[r for r in cases if r['schema']==ref and not r['expected_valid']]
            if not negatives:issues.append(dict(kind='FROZEN_OPERATIONAL_NEGATIVE_MISSING',schema=ref))
            for row in [r for r in cases if r['schema']==ref]:
                errors=list(validator.iter_errors(row['instance']));count+=1
                if bool(errors)==row['expected_valid']:issues.append(dict(kind='FROZEN_OPERATIONAL_EXPECTATION_MISMATCH',id=row['id'],expected_valid=row['expected_valid']))
                if row['id'].endswith(':unknown-property') and not any(e.validator=='additionalProperties' and 'm1_unknown_field'in e.message for e in errors):issues.append(dict(kind='FROZEN_OPERATIONAL_INTENDED_NEGATIVE_MISSING',id=row['id']))
                if ':required:'in row['id']:
                    field=row['id'].rsplit(':required:',1)[1]
                    if not any(e.validator=='required' and e.instance==row['instance'] and field in e.validator_value and field not in row['instance']for e in errors):issues.append(dict(kind='FROZEN_OPERATIONAL_INTENDED_NEGATIVE_MISSING',id=row['id']))
        except Exception as error:issues.append(dict(kind='FROZEN_OPERATIONAL_REF_OR_INSTANCE_ERROR',schema=ref,error=str(error)))
    return dict(status='BOUNDED_FROZEN_INSTANCE_CHECK',counts=dict(targets=len(refs),checks=count),gaps=issues,mismatches=issues)
