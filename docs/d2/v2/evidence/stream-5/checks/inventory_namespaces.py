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
                row['fields'] = [(dict(f, name=f.get('name', f.get('field'))) if isinstance(f,dict) else dict(name=f)) for f in row.get('fields', [])]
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
