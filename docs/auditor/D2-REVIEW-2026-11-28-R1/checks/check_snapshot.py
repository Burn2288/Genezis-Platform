import csv, copy, datetime, hashlib, importlib.metadata, json, pathlib, re, subprocess, sys, zipfile
from jsonschema import Draft202012Validator, FormatChecker
from referencing import Registry, Resource
from referencing.jsonschema import DRAFT202012

root = pathlib.Path(sys.argv[1]).resolve()
out = pathlib.Path(sys.argv[2]).resolve()
out.mkdir(parents=True, exist_ok=True)
b = root / 'docs/d2/v1'
def read(p): return json.loads(p.read_text(encoding='utf-8-sig'))
def rows(p): return list(csv.DictReader(p.open(encoding='utf-8-sig', newline='')))
def sha256(data): return hashlib.sha256(data).hexdigest()
tree_path = root/'SUBJECT_TREE.json'
if not tree_path.exists(): tree_path=pathlib.Path(__file__).resolve().parents[1]/'evidence/SUBJECT_TREE.json'
tree = read(tree_path)
failures = []
for item in tree:
    p = root/item['path']
    data = p.read_bytes()
    actual = hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()
    if actual != item['sha'] or len(data) != item['size']:
        failures.append({'path':item['path'],'kind':'GIT_BLOB_MISMATCH'})
manifest = read(b/'MANIFEST.json')
listed = {x['path'] for x in manifest['files']}
expected = {x['path'] for x in tree if x['path']!='docs/d2/v1/MANIFEST.json'}
for item in manifest['files']:
    data = (root/item['path']).read_bytes()
    if sha256(data)!=item['sha256'] or len(data)!=item['bytes']:
        failures.append({'path':item['path'],'kind':'MANIFEST_MISMATCH'})
if listed!=expected or len(manifest['files'])!=len(listed):
    failures.append({'kind':'MANIFEST_SET_MISMATCH','missing':sorted(expected-listed),'extra':sorted(listed-expected)})
original_checks={}
for name in ['check_contracts.py','check_references.py']:
    proc=subprocess.run([sys.executable,str(b/'evidence/checks'/name)],cwd=root,capture_output=True,text=True)
    original_checks[name]={'exit_code':proc.returncode,'result':json.loads(proc.stdout),'stderr':proc.stderr}
schemas={p.name:read(p) for p in (b/'schemas').glob('*.json')}
resources=[]
for k,v in schemas.items():
    resource=Resource.from_contents(v,default_specification=DRAFT202012)
    for uri in [k,'schemas/'+k,'../schemas/'+k,(b/'schemas'/k).as_uri()]:
        resources.append((uri,resource))
event_resource=Resource.from_contents(read(b/'EVENT_CATALOG.json'),default_specification=DRAFT202012)
for uri in ['EVENT_CATALOG.json','../EVENT_CATALOG.json',(b/'EVENT_CATALOG.json').as_uri()]:
    resources.append((uri,event_resource))
registry=Registry().with_resources(resources)
format_checker=FormatChecker()
@format_checker.checks('date-time')
def fixture_calendar_timestamp(value):
    # Finite fixtures use ordinary Gregorian UTC seconds, never leap seconds.
    # Supply an explicit calendar check because the optional RFC3339 plugin
    # is absent from this executor. This is not full RFC3339 certification.
    if not isinstance(value,str): return True
    if not re.fullmatch(r'\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})',value): return False
    try: datetime.datetime.fromisoformat(value.replace('Z','+00:00')); return True
    except ValueError: return False
def resolve(ref):
    filename,_,frag=ref.partition('#')
    schema=schemas[pathlib.PurePosixPath(filename).name]
    for token in frag.lstrip('/').split('/') if frag else []:
        schema=schema[token.replace('~1','/').replace('~0','~')]
    return schema
def valid(schema,data):
    return Draft202012Validator(schema,registry=registry,format_checker=format_checker).is_valid(data)
catalog=read(b/'COMMAND_CATALOG.json')['operations']
protocols=read(b/'INTERNAL_PROTOCOLS.json')['protocols']
events=read(b/'EVENT_CATALOG.json')['events']
field_vectors=read(b/'examples/FIELD_VECTORS.json')
field_result={'rows':len(field_vectors),'checks':0,'valid_expected':0,'invalid_expected':0,'mismatches':[]}
for row in field_vectors:
    schema=resolve(row['schema'])
    for test in row['tests']:
        entity=copy.deepcopy(row['baseEntity'])
        if test['mutation']=='required_missing': entity.pop(row['mappedField'],None)
        else: entity[row['mappedField']]=test['replacement']
        actual=valid(schema,entity)
        field_result['checks']+=1
        field_result['valid_expected' if test['expectedSchemaValid'] else 'invalid_expected']+=1
        if actual!=test['expectedSchemaValid']:
            field_result['mismatches'].append({'id':row['id'],'entity':row['entity'],'field':row['field'],'mutation':test['mutation'],'expected':test['expectedSchemaValid'],'actual':actual})
ip_vectors=read(b/'evidence/streams/stream-3/INTERNAL_PROTOCOL_TYPED_VECTORS.json')['vectors']
ip_map={p['protocol_id']:p for p in protocols}
ip_result={'procedures':len(ip_vectors),'positive':0,'negative':0,'mismatches':[]}
for row in ip_vectors:
    protocol=ip_map[row['procedure_id']]
    for part in ['request','result']:
        schema=resolve(protocol[part+'_schema'])
        ok=valid(schema,row[part]); bad=valid(schema,row['negative_'+part]['value'])
        ip_result['positive']+=ok;ip_result['negative']+=not bad
        if not ok or bad:ip_result['mismatches'].append({'id':row['procedure_id'],'part':part,'positive':ok,'negative_rejected':not bad})
inputs=[]
workspace=root.parent
for name in ['GENEZIS_Developer_Documentation_Handoff_2026-11-20.zip','PROJECT_INTENT_AND_PROGRESS_RU.md']:
    if not (workspace/'upload'/name).exists():
        inputs.append({'name':name,'status':'NOT_AVAILABLE_FOR_THIS_REPRODUCTION'});continue
    data=(workspace/'upload'/name).read_bytes();item={'name':name,'bytes':len(data),'sha256':sha256(data)}
    if name.endswith('.zip'):
        with zipfile.ZipFile(workspace/'upload'/name) as z: item['entries']=len(z.infolist());item['file_entries']=sum(not x.is_dir() for x in z.infolist())
    inputs.append(item)
result={
    'subject_commit':'3564b6bc4273e6098aec05bdac487e7b91ca189b',
    'subject_tree':'1e6d4c841b8b7f0b47e49306750e95a3ba4c6c0f',
    'scope':'DOCUMENTARY_VALIDATION_ONLY',
    'tools':{'python':sys.version.split()[0],'jsonschema':importlib.metadata.version('jsonschema'),'date_time_validation':'Explicit Gregorian calendar checker for the supplied finite timestamp fixtures; optional RFC3339 plugin absent; no claim for untested leap-second syntax'},
    'tree_files':len(tree),'manifest_payloads':len(manifest['files']),
    'bytes':sum(e['size'] for e in tree),'byte_integrity_failures':failures,
    'inputs':inputs,'reproduced_engineer_checks':original_checks,
    'counts':{'operations':len(catalog),'unique_operations':len({x['id'] for x in catalog}),'internal_protocols':len(protocols),'fields':len(rows(b/'DATA_DICTIONARY.csv')),'events':len(events),'transitions':len(rows(b/'STATE_TRANSITIONS.csv')),'features':len(rows(b/'FEATURE_CATALOG.csv')),'levels':len(rows(b/'IMPLEMENTATION_LEVEL_MATRIX.csv'))},
    'field_vector_recheck_with_format_checker':field_result,
    'internal_protocol_vector_recheck_with_format_checker':ip_result,
    'runtime_live':'NOT_RUN',
    'limits':'Schema and byte checks do not establish semantic sufficiency, execution, authority or provider effects.'
}
(out/'INDEPENDENT_VALIDATION.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n')
print(json.dumps({k:v for k,v in result.items() if k not in ['inputs','reproduced_engineer_checks','field_vector_recheck_with_format_checker','internal_protocol_vector_recheck_with_format_checker']},ensure_ascii=False,indent=2))
print(json.dumps({'field_checks':field_result['checks'],'field_mismatches':len(field_result['mismatches']),'field_first':field_result['mismatches'][:5],'internal_checks':ip_result},ensure_ascii=False))
