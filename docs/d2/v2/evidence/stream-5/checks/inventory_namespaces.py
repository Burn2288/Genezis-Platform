"""Read declared inventory namespaces without flattening trust realms into product records."""
import copy
import json


def inventory_records(document, root=None):
    def walk(node, prefix=''):
        if not isinstance(node, dict):
            return
        for collection in ['records', 'transient_codecs']:
            for source in node.get(collection, []):
                if not isinstance(source, dict) or not source.get('schema'):
                    continue
                row = copy.deepcopy(source)
                row['inventory_namespace'] = prefix
                row['inventory_key'] = prefix+row.get('record', row.get('name', row['schema']))
                if row.get('fields_apply_to') and row.get('codec_variants'):
                    arm = row['fields_apply_to'].split()[0]
                    matches = [ref for ref in row['codec_variants'] if ref.endswith('/'+arm)]
                    if len(matches) != 1:raise ValueError('Ambiguous declared inventory field arm: '+row['record'])
                    row['field_schema'] = matches[0]
                row['fields'] = [(dict(f, name=f.get('name', f.get('field'))) if isinstance(f,dict) else dict(name=f)) for f in row.get('fields', [])]
                if not row['fields'] and root is not None:
                    file, _, pointer = row['schema'].partition('#')
                    schema = json.loads((root/file).read_text())
                    for part in pointer.strip('/').split('/') if pointer else []:
                        schema = schema[part.replace('~1','/').replace('~0','~')]
                    row['fields'] = [dict(name=k, schema=v, assignment='Declared record field from exact schema; writer='+row.get('writer','')+'; guard='+row.get('guard','')) for k,v in schema.get('properties',{}).items()]
                yield row
        # Namespace-declared input and audit codecs have no SQL table; schema fields
        # are typed input coverage, never a fabricated persistent owner/writer.
        if root is not None and node.get('schema'):
            names = [n for n in node.get('input_records', []) if isinstance(n, str)]
            if isinstance(node.get('audit'), dict) and node['audit'].get('codec'):
                names.append(node['audit']['codec'])
            for name in names:
                file = node['schema'].split('#')[0]
                schema = json.loads((root/file).read_text())['$defs'][name]
                yield dict(record=name, inventory_namespace=prefix, inventory_key=prefix+name,
                           schema=file+'#/$defs/'+name, table='DECLARED_PRIVATE_INPUT_CODEC',
                           writer='Namespace-declared input codec, no SQL writer claim',
                           fields=[dict(name=k, schema=v, assignment='Actual closed input schema; semantic producer/authority verified separately') for k, v in schema.get('properties', {}).items()])
        for key, value in node.items():
            if key not in ['records', 'transient_codecs'] and isinstance(value, dict) and (key.endswith('_namespace') or 'records' in value or 'transient_codecs' in value):
                yield from walk(value, prefix+key+'.')
    yield from walk(document)


def inventory_ports(document):
    """Named fixed ports inherit explicit namespace DTOs; child DTOs override them."""
    def walk(node, inherited=None):
        if isinstance(node,dict):
            defaults=dict(inherited or {})
            defaults.update({k:v for k,v in node.items() if k.endswith('_schema')})
            if 'id' in node and any(k in defaults for k in ['request_schema','result_schema']):
                yield dict(defaults,**{k:v for k,v in node.items() if not k.endswith('_schema')})
            elif 'command_id' in node and 'request_schema' in defaults:
                yield dict(defaults,**{k:v for k,v in node.items() if not k.endswith('_schema')},id=node['command_id'])
            else:
                for key,value in node.items():
                    if not key.endswith('_schema'):yield from walk(value,defaults)
        elif isinstance(node,list):
            for value in node:yield from walk(value,inherited)
    yield from walk(document)
