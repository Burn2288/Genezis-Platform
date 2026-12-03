"""Metadata-only recorder/privacy verification. Never imports/runs a product driver."""
import ast,hashlib,json,pathlib,subprocess,tempfile,types
base=pathlib.Path('docs/development/DEV-10/stream-3');root=base/'evidence';prior='9b057d54d866577990b425461839d9ed63f2f51c';checked=[]
def sha(b):return hashlib.sha256(b).hexdigest()
for p in sorted(root.rglob('driver.py')):
 tree=ast.parse(p.read_text());nodes=[n for n in tree.body if isinstance(n,ast.FunctionDef) and n.name in ['public_command','run']];assert len(nodes)==2,'missing actual recorder helpers'
 with tempfile.TemporaryDirectory(prefix='s3-int03-metadata-') as tmp:
  records=[]
  fake=types.SimpleNamespace(run=lambda *a,**k:types.SimpleNamespace(returncode=101,stdout=b'metadata-only\n',stderr=b''))
  scope={'hashlib':hashlib,'json':json,'subprocess':fake,'out':pathlib.Path(tmp),'root':pathlib.Path(tmp),'env':{},'records':records}
  exec(compile(ast.Module(body=nodes,type_ignores=[]),str(p),'exec'),scope)
  canary='NONOPERATIONAL_CANARY_ONLY';args=['metadata-shell','-c','postgresql'+':/'+'/user:'+canary+'@invalid.invalid/db']
  scope['run']('probe-create',args,False) if 'mounted-' in str(p) else scope['run']('probe-create',args,check=False)
  r=records[0];assert canary not in json.dumps(r),'private canary leaked'
  assert r['exit_code']==101 and r['original_argv_sha256']==sha(json.dumps(args,ensure_ascii=False,separators=(',',':')).encode()),'outcome/hash changed'
  assert r['command']==['PRIVATE_PROVISIONING_ARGV_REDACTED','probe-create'],'missing fixed label'
  normal=scope['public_command']('probe',['metadata-process','--bounded'],0);assert normal['command']==['metadata-process','--bounded'],'ordinary argv changed'
 checked.append(str(p))
record_count=0
for p in sorted(root.rglob('RECORD.json')):
 x=json.loads(p.read_text())
 if 'public_diagnostic_redaction' not in x:continue
 old_bytes=subprocess.check_output(['git','show',prior+':'+str(p)]);old=json.loads(old_bytes)
 assert x['public_diagnostic_redaction']['original_record_sha256']==sha(old_bytes),'original record hash mismatch'
 assert {k:v for k,v in x.items() if k not in ['commands','public_diagnostic_redaction']}=={k:v for k,v in old.items() if k!='commands'},'subject/result changed'
 for a,b in zip(old['commands'],x['commands']):
  if b.get('public_argv'):
   assert a.get('exit_code',a.get('exit'))==b.get('exit_code',b.get('exit')),'exit changed'
   assert b['original_argv_sha256']==sha(json.dumps(a.get('command',a.get('argv')),ensure_ascii=False,separators=(',',':')).encode()),'original argv hash mismatch'
  else:assert a==b,'unrelated command changed'
 record_count+=1
for p in root.rglob('*.json'):
 text=p.read_text();json.loads(text)
 assert 'postgresql'+':/'+'/' not in text and 'postgres'+':/'+'/' not in text,'URI in public JSON diagnostics'
# No original stdout/stderr/bounded facts or runtime source was changed.
changed=subprocess.check_output(['git','diff','--name-only',prior],text=True).splitlines()
baseline_paths=set(subprocess.check_output(['git','ls-tree','-r','--name-only',prior,'--',str(base)],text=True).splitlines())
assert not any((p in baseline_paths and p.endswith(('.stdout','.stderr','.stdout.txt','.stderr.txt'))) or p.startswith('crates/') for p in changed),'original raw output/runtime change'
for p in [root/'HASHES.json',root/'V2_HASHES.json',root/'int05/HASHES.json']:
 for rel,value in json.loads(p.read_text()).items():assert sha((p.parent/rel).read_bytes())==value,'public inventory mismatch'
print(json.dumps({'status':'PASS_METADATA_ONLY','recorder_helpers':len(checked),'redacted_records':record_count,'baseline':prior,'product_execution':'NOT_RUN','checks':['actual helpers with nonoperational canary and failed exit','fixed marker and original argv hash','original record hash/subject/outcomes','all public JSON URI scan','runtime/raw bounded facts unchanged','public inventories readback']}))
