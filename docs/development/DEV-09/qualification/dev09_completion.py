"""Dedicated retained-C2 reporting completion; never a product execution or freeze."""
import sys;sys.dont_write_bytecode=True
if not __debug__:raise RuntimeError("OPTIMIZATION_FORBIDDEN")
import argparse,ast,copy,hashlib,json,os,re,shutil,stat,subprocess,tempfile,zipfile
from pathlib import Path,PurePosixPath
from collections import Counter
from dev09_common import git,sha,read,ROOT
from dev09_binding import validate_binding
from dev09_collect import requirement_rows,verify_outputs
from dev09_native_facts import validate as native_validate
from dev09_native_selfcheck import check_receipt as check_native_receipt
from dev09_diagnostics import guard_for
EXECUTION=dict(source='184a89c53557f676407c2e6328dbc9571a63876e',tree='8cb53d605cdf86bb27a6b9c06df9c9fef33e9981',control='c91b277c85c2606f9d9c3035f0b6f8fc70bf79ca',run='47159649900',job='144443251020',artifact='15754262387',attempt='1',artifact_name='dev09-PARTIAL-47159649900-1',zip_sha256='4f1157ac8344ed9c55d1cae848ad7658f65702099453b0aaf30f8f073539f892')
WORKFLOW='.github/workflows/dev09-qualification.yml'
SCHEMA=str(ROOT/'qualification/dev09_completion.schema.json')
SELF=str(ROOT/'qualification/dev09_completion_selfcheck.py')
PROGRAM=str(ROOT/'qualification/dev09_completion.py')
TEST=str(ROOT/'stream-5/COMPLETION_METADATA_CHECK.py')
COLLECTOR=str(ROOT/'qualification/dev09_collect.py')
ALLOW=(WORKFLOW,COLLECTOR,PROGRAM,SELF,SCHEMA,TEST)
FILES=('CONTROL.json','COMPLETION.json','APPLICABILITY.json','REQUIREMENTS_DERIVED.json','FACTS_DERIVED.json','SELF_CHECK_DERIVED.json','EXECVE.txt','TRACE_RECEIPT.json','MANIFEST.json')
MISSING=['REQUIREMENTS_RESULTS.json','SELF_CHECK.json','SOURCE_DIFF_VERIFICATION.json']
BINDING_PATH=str(ROOT/'qualification/control_binding.json')
SCHEMA_VERSION='DEV09_RETAINED_COMPLETION_V1'
def encoded(v):return (json.dumps(v,sort_keys=True,indent=2)+'\n').encode()
def equal(a,b):return encoded(a)==encoded(b)
def require_equal(a,b):assert equal(a,b),'CANONICAL_MISMATCH'
def object_schema(required):return dict(type='object',additionalProperties=False,required=list(required),properties=required)
def schema_check(v,s,defs=None):
 if 'anyOf'in s:
  accepted=False
  for option in s['anyOf']:
   try:schema_check(v,option,defs);accepted=True
   except (AssertionError,KeyError,ValueError):pass
  assert accepted
 if '$ref'in s:return schema_check(v,defs[s['$ref'].split('/')[-1]],defs)
 if 'const'in s:require_equal(v,s['const'])
 if 'enum'in s:assert any(equal(v,x)for x in s['enum'])
 t=s.get('type')
 if t=='object':
  assert type(v)is dict and set(s.get('required',[]))<=set(v)
  if s.get('additionalProperties')is False:assert set(v)<=set(s['properties'])
  for k,x in v.items():
   if k in s.get('properties',{}):schema_check(x,s['properties'][k],defs)
   elif isinstance(s.get('additionalProperties'),dict):schema_check(x,s['additionalProperties'],defs)
 elif t=='array':
  assert type(v)is list and s.get('minItems',0)<=len(v)<=s.get('maxItems',len(v))
  if s.get('uniqueItems'):assert len({encoded(x)for x in v})==len(v)
  for x in v:schema_check(x,s['items'],defs)
 elif t=='string':
  assert type(v)is str
  if 'pattern'in s:assert re.fullmatch(s['pattern'],v)
 elif t=='integer':assert type(v)is int and v>=s.get('minimum',v)
 elif t=='boolean':assert type(v)is bool
 elif t=='null':assert v is None
 elif t is not None:raise AssertionError('UNSUPPORTED_SCHEMA')
def schema(repo,name,value):
 doc=read(repo,SCHEMA);schema_check(value,doc['$defs'][name],doc['$defs'])
def head(repo):return git(repo,'rev-parse','HEAD').decode().strip()
def tree(repo,source):return git(repo,'rev-parse',source+'^{tree}').decode().strip()
def clean(repo,source):
 assert head(repo)==source
 for args in [('diff','--name-only'),('diff','--cached','--name-only'),('ls-files','--others','--exclude-standard')]:assert not git(repo,*args),'DIRTY_INPUT'
def entries(repo,source):
 return {p.decode():meta.decode().split()for row in git(repo,'ls-tree','-r','-z',source).split(b'\0')if row for meta,p in [row.split(b'\t',1)]}
def check_entries(old,new):
 assert set(old)<=set(new),'DELETED_INPUT'
 changed=sorted(p for p in set(old)|set(new)if old.get(p)!=new.get(p))
 assert set(changed)<=set(ALLOW),'UNREVIEWED_INPUT_DELTA'
 for p in changed:assert new[p][:2]==['100644','blob'],'NONREGULAR_REPORT_INPUT'
 return changed
STDLIB={'sys','argparse','ast','copy','hashlib','json','os','re','shutil','stat','subprocess','tempfile','zipfile','pathlib','collections','contextlib','io'}
def imports(repo,source,paths):
 found={}
 for path in paths:
  if not path.endswith('.py'):continue
  module=ast.parse(git(repo,'show',source+':'+path));names=[]
  for node in ast.walk(module):
   if isinstance(node,ast.Import):names.extend(a.name for a in node.names)
   if isinstance(node,ast.ImportFrom):assert node.level==0;names.append(node.module)
   if isinstance(node,ast.Call)and isinstance(node.func,ast.Name):assert node.func.id not in {'eval','exec','compile','__import__'}
  for name in names:
   assert name.split('.')[0]in STDLIB or name.startswith('dev09_') or name=='privacy','UNREVIEWED_IMPORT'
   if name.startswith('dev09_'):assert str(ROOT/'qualification'/(name+'.py'))in entries(repo,source)
  found[path]=sorted(set(names))
 return found

def applicability(execution,candidate,verifier):
 clean(execution,EXECUTION['source']);assert tree(execution,EXECUTION['source'])==EXECUTION['tree']
 old=entries(execution,EXECUTION['source']);results={}
 for role,repo in [('candidate',candidate),('verifier',verifier)]:
  source=head(repo);clean(repo,source);new=entries(repo,source);changed=check_entries(old,new)
  # The corrected legacy-manifest interpretation is an exact reviewed code input.
  assert new[COLLECTOR][2]=='725e5bf2a76befb88f48326684516b96066fc3da','UNREVIEWED_COLLECTOR'
  deps=imports(repo,source,[p for p in ALLOW if p in new])
  results[role]=dict(source=source,tree=tree(repo,source),changed={p:dict(before=old.get(p),after=new[p])for p in changed},report_imports=deps)
 # Both roles explicit; their reporting programs must be identical, not arbitrary tools.
 for path in ALLOW:
  assert git(candidate,'show',head(candidate)+':'+path)==git(verifier,'show',head(verifier)+':'+path),'DIFFERENT_VERIFIER_INPUT'
 return dict(execution_source=EXECUTION['source'],execution_tree=EXECUTION['tree'],reviewed_allowlist=list(ALLOW),unchanged_entry_count=len(old)-len(set(old)&set(results['candidate']['changed'])),all_executed_inputs_byte_equal=True,**results)
def propose(execution,candidate,verifier,binding_path):
 assert binding_path.is_file()and not binding_path.is_symlink()
 binding_raw=binding_path.read_bytes();assert binding_raw==git(execution,'show',EXECUTION['control']+':'+BINDING_PATH),'ORIGINAL_BINDING_MISMATCH'
 binding=json.loads(binding_raw);validate_binding(execution,binding)
 app=applicability(execution,candidate,verifier)
 value=dict(schema=SCHEMA_VERSION,status='PROPOSED_NOT_FROZEN',mode='RETAINED_READONLY',execution=EXECUTION,execution_binding_sha256=sha(binding_raw),verifier_source=head(verifier),verifier_tree=tree(verifier,head(verifier)),applicable_candidate_source=head(candidate),applicable_candidate_tree=tree(candidate,head(candidate)),reviewed_allowlist=list(ALLOW),program_sha256={p:sha(git(verifier,'show',head(verifier)+':'+p))for p in ALLOW},dependency_inputs='All non-allowlisted C2 entries identical; reviewed report imports only',derived_outputs=list(FILES),ready=False,production_ready=False,achieved_level='NONE')
 schema(verifier,'control',value);return value,app,binding

def control_check(control,execution,candidate,verifier,binding_path,local=False):
 schema(verifier,'control',control)
 expected,app,binding=propose(execution,candidate,verifier,binding_path)
 assert control['status']==('PROPOSED_NOT_FROZEN'if local else'FROZEN_RETAINED_READONLY')
 if local:assert os.getenv('GITHUB_ACTIONS')!='true','LOCAL_REVIEW_IN_CI'
 check=copy.deepcopy(control);check['status']='PROPOSED_NOT_FROZEN';require_equal(check,expected)
 return app,binding

def safe_root(path):
 for p in [path,*path.parents]:assert not p.is_symlink(),'SYMLINK'
 assert path.is_dir()
def file_set(root,expected=None):
 safe_root(root);files=[]
 for p in root.rglob('*'):
  assert not p.is_symlink()and(p.is_file()or p.is_dir()),'NONREGULAR'
  if p.is_file():files.append(p.relative_to(root).as_posix())
  elif expected is not None:assert any(v.startswith(p.relative_to(root).as_posix()+'/')for v in expected),'UNLISTED_DIRECTORY'
 return set(files)
def unpack(archive,root,guard):
 assert archive.is_file()and not archive.is_symlink()
 assert sha(archive.read_bytes())==EXECUTION['zip_sha256'],'OFFICIAL_ZIP_DIGEST'
 with zipfile.ZipFile(archive)as z:
  names=[]
  for info in z.infolist():
   p=PurePosixPath(info.filename);mode=info.external_attr>>16
   assert not p.is_absolute()and '..'not in p.parts and str(p)==info.filename.rstrip('/')and not stat.S_ISLNK(mode)
   assert not mode or stat.S_IFMT(mode)in(0,stat.S_IFREG,stat.S_IFDIR),'NONREGULAR_ZIP'
   if not info.is_dir():names.append(info.filename)
  assert len(names)==len(set(names))
  for name in names:guard.persist(root/name,z.read(name))
 return root

def retained(raw,binding,guard):
 m=read(raw,'DIAGNOSTIC_MANIFEST.json');assert m['status']=='PARTIAL'and m['source']==EXECUTION['source']and m['tree']==EXECUTION['tree']
 for key in ('control','run','attempt'):assert m[key]==EXECUTION[key]
 require_equal(m['missing'],MISSING);assert m['missing_count']==3
 assert set(m['hashes'])==set(binding['artifact_paths'])-set(MISSING)
 assert file_set(raw,set(m['hashes'])|{'DIAGNOSTIC_MANIFEST.json'})==set(m['hashes'])|{'DIAGNOSTIC_MANIFEST.json'}
 for p,h in m['hashes'].items():
  data=(raw/p).read_bytes();assert sha(data)==h;guard.inspect(data)
 r=read(raw,'RESULT.json');assert r['status']=='PARTIAL'and r['failure_class']=='KeyError'and r['source']==EXECUTION['source']and r['tree']==EXECUTION['tree']
 assert r['ready']is False and r['production_ready']is False and r['achieved_level']=='NONE'and not r['privacy_blocked']
 assert set(r['output_hashes'])==set(m['hashes'])-{'RESULT.json'}
 for p,h in r['output_hashes'].items():assert sha((raw/p).read_bytes())==h
 require_equal(r['steps'],read(raw,'commands.json'))
 require_equal([s['id']for s in r['steps']],['dev08-regression','locked-build','new-module-tests','dev09-native'])
 assert all(type(s['actual_exit'])is int and s['actual_exit']==0 for s in r['steps'])
 require_equal(read(raw,'CLEANUP.json'),dict(status='CLEANUP_COMPLETE',private_staging_absent=True,retained_regression=True,native=True))
 try:verify_outputs(raw,binding)
 except AssertionError:pass
 else:raise AssertionError('PARTIAL_AS_SUCCESS')
 return m,r

def derive(control,execution,candidate,verifier,binding_path,archive,local):
 app,binding=control_check(control,execution,candidate,verifier,binding_path,local)
 for name,module in list(sys.modules.items()):
  if name.startswith('dev09_')and getattr(module,'__file__',None):
   path=Path(module.__file__).resolve();expected=verifier/ROOT/'qualification'/(name+'.py')
   assert path==expected.resolve()and path.read_bytes()==git(verifier,'show',head(verifier)+':'+str(ROOT/'qualification'/(name+'.py'))),'UNPINNED_IMPORT'
 guard=guard_for(execution)
 with tempfile.TemporaryDirectory(prefix='dev09-retained-readonly-')as tmp:
  raw=unpack(archive,Path(tmp)/'original',guard);m,r=retained(raw,binding,guard)
  assert r['control_sha256']==sha(binding_path.read_bytes())
  require_equal(sorted(r['missing_outputs']),['REQUIREMENTS_RESULTS.json','SOURCE_DIFF_VERIFICATION.json'])
  rows=requirement_rows(execution,raw,binding)
  assert [row['actual']for row in rows]==['PASS']*17+['NOT_RUN']
  assert all(row['source_sha']==EXECUTION['source']for row in rows)
  require_equal(read(raw,'NATIVE_RECEIPT.json'),native_validate(execution,raw/'native',binding));check_native_receipt(read(raw,'NATIVE_SELF_CHECK.json'))
  old=read(raw,'regression/RESULT.json');module=Counter(n.decode()for n in re.findall(rb'^test (\S+) \.\.\. ok$',(raw/'logs/new-module-tests.stdout.txt').read_bytes(),re.M))
  context=dict(schema=SCHEMA_VERSION,execution=EXECUTION,verifier_source=control['verifier_source'],verifier_tree=control['verifier_tree'],applicable_candidate_source=control['applicable_candidate_source'],applicable_candidate_tree=control['applicable_candidate_tree'],original_result_status='PARTIAL',original_result_sha256=m['hashes']['RESULT.json'],original_manifest_sha256=sha((raw/'DIAGNOSTIC_MANIFEST.json').read_bytes()),ready=False,production_ready=False,achieved_level='NONE')
  completion=dict(**context,status='DERIVED_READONLY_AQ_VERIFIED_R_NOT_RUN',historical_selfcheck='MISSING_NOT_IMPERSONATED',product_tests_reexecuted=False)
  schema(verifier,'completion',completion)
  facts=dict(execution_source=EXECUTION['source'],execution_tree=EXECUTION['tree'],adapter=read(raw,'ADAPTER_RECEIPT.json'),execution_program_pins=dict(old=binding['old_program_sha256'],new=binding['new_program_sha256']),retained_ordinary=dict(Counter(old['ordinary_names'])),retained_isolated=old['isolated_name_executions'],module_counter=dict(module),native_counter=read(raw,'NATIVE_RECEIPT.json')['isolated_name_executions'],native_tamper_receipt=read(raw,'NATIVE_SELF_CHECK.json'),commands=r['steps'],cleanup=read(raw,'CLEANUP.json'),original_hashes=m['hashes'],original_missing=MISSING)
  return {'CONTROL.json':control,'COMPLETION.json':completion,'APPLICABILITY.json':app,'REQUIREMENTS_DERIVED.json':dict(execution_source=EXECUTION['source'],applicable_candidate_source=control['applicable_candidate_source'],rows=rows),'FACTS_DERIVED.json':facts}

def check_rows(rows,source):
 assert type(rows)is list and len(rows)==18
 assert [r['requirement_id']for r in rows]==['DEV09-'+g for g in 'ABCDEFGHIJKLMNOPQR']
 for i,row in enumerate(rows):
  assert row['source_sha']==source
  assert row['actual']==('NOT_RUN'if i==17 else'PASS')
  assert row['exit_status']is None if i==17 else type(row['exit_status'])is int and row['exit_status']==0

def trace_check(data,execution):
 # Trace paths describe the historical reporting process, not today's checkout.
 # Git identities/content are independently checked by control_check/derive.
 text=data.decode();calls=[];entries_seen=[];summary_roots=[];git_count=0
 program=PurePosixPath(PROGRAM);legacy=PurePosixPath('docs/development/DEV-07/qualification/legacy_summary.py')
 def path(value):
  p=PurePosixPath(value);assert '..'not in p.parts and '\\'not in value and str(p)==value,'NONCANONICAL_TRACE_PATH';return p
 for line in text.splitlines():
  if 'execve('not in line and 'execveat('not in line:continue
  assert 'execveat('not in line and '<unfinished ...>'not in line,'UNPARSED_EXECUTION'
  m=re.search(r'execve\("([^"\n]+)", (\[.*\]), 0x[^\n]*\) = (.*)$',line);assert m
  argv=json.loads(m[2]);name=PurePosixPath(m[1]).name
  if name in('python','python3'):
   assert len(argv)>1;script=path(argv[1])
   if script.parts[-len(program.parts):]==program.parts:
    assert len(argv)>2 and argv[2]=='complete','WRONG_TRACE_MODE'
    flags={}
    for flag in ('--execution-repo','--candidate-repo','--verifier-repo','--execution-binding','--control','--archive','--output'):
     assert argv.count(flag)==1;flags[flag]=path(argv[argv.index(flag)+1])
    assert script==flags['--verifier-repo']/program,'UNBOUND_TRACE_ENTRYPOINT'
    if m[3]=='0':entries_seen.append(flags)
   else:
    assert script.is_absolute()and script.parts[-len(legacy.parts):]==legacy.parts
    root=PurePosixPath(*script.parts[:-len(legacy.parts)])
    assert len(argv)==6 and argv[:4]==['python3',str(script),'--repo',str(root)]and argv[4]=='--receipt'
    assert path(argv[5]).is_absolute()and path(argv[5]).name=='RESULT.json'
    if m[3]=='0':summary_roots.append(root)
  elif name=='git':
   words=argv[1:];verb=words[2]if len(words)>2 and words[0]=='-C'else words[0]
   assert verb in {'show','rev-parse','ls-tree','status','diff','ls-files','cat-file','merge-base'}
   if m[3]=='0':git_count+=1
  else:raise AssertionError('NON_READONLY_EXECUTION')
  if m[3]=='0':calls.append(dict(executable=m[1],argv=argv))
 assert len(entries_seen)==1 and summary_roots and git_count>=1,'INCOMPLETE_COMPLETION_TRACE'
 roles=entries_seen[0];recorded_execution=roles['--execution-repo']
 for root in summary_roots:
  if recorded_execution.is_absolute():assert root==recorded_execution
  else:assert root.parts[-len(recorded_execution.parts):]==recorded_execution.parts
 return dict(status='READONLY_EXECVE_VERIFIED',trace_sha256=sha(data),successful_execve_count=len(calls),completion_entrypoints=1,legacy_summary_calls=len(summary_roots),git_metadata_calls=git_count,recorded_execution_argument=str(recorded_execution),recorded_verifier_argument=str(roles['--verifier-repo']),historical_paths_relabelled=False,product_tests_reexecuted=False)

def manifest(stage):return dict(schema=SCHEMA_VERSION,status='DERIVED_READONLY',hashes={p:sha((stage/p).read_bytes())for p in FILES if p!='MANIFEST.json'})
def package_check(stage,core,verifier,execution,trace_required=True):
 assert file_set(stage,set(FILES))==set(FILES),'FINITE_OUTPUT_SET'
 require_equal(read(stage,'MANIFEST.json'),manifest(stage))
 guard=guard_for(execution)
 for p in FILES:guard.inspect((stage/p).read_bytes())
 for p,value in core.items():require_equal(read(stage,p),value)
 schema(verifier,'completion',read(stage,'COMPLETION.json'));schema(verifier,'control',read(stage,'CONTROL.json'))
 schema(verifier,'manifest',read(stage,'MANIFEST.json'));schema(verifier,'selfcheck',read(stage,'SELF_CHECK_DERIVED.json'));schema(verifier,'requirements',read(stage,'REQUIREMENTS_DERIVED.json'))
 check_rows(read(stage,'REQUIREMENTS_DERIVED.json')['rows'],EXECUTION['source'])
 from dev09_completion_selfcheck import check_receipt
 check_receipt(read(stage,'SELF_CHECK_DERIVED.json'))
 if trace_required:require_equal(read(stage,'TRACE_RECEIPT.json'),trace_check((stage/'EXECVE.txt').read_bytes(),execution))
 else:
  assert (stage/'EXECVE.txt').read_bytes()==b''
  require_equal(read(stage,'TRACE_RECEIPT.json'),dict(status='TRACE_PENDING_NOT_PUBLISHABLE'))
 return dict(status='DERIVED_READONLY_AQ_VERIFIED_R_NOT_RUN',execution_source=EXECUTION['source'],verifier_source=core['CONTROL.json']['verifier_source'],applicable_candidate_source=core['CONTROL.json']['applicable_candidate_source'],ready=False,production_ready=False,achieved_level='NONE')

def write_core(stage,core,verifier,execution):
 assert not stage.exists()and not stage.is_symlink();stage.mkdir(parents=True)
 g=guard_for(execution)
 for p,v in core.items():g.persist(stage/p,encoded(v))
 from dev09_completion_selfcheck import receipt
 g.persist(stage/'SELF_CHECK_DERIVED.json',encoded(receipt()))
 g.persist(stage/'EXECVE.txt',b'');g.persist(stage/'TRACE_RECEIPT.json',encoded(dict(status='TRACE_PENDING_NOT_PUBLISHABLE')))
 g.persist(stage/'MANIFEST.json',encoded(manifest(stage)))

def audited_children(execution):
 # Fail closed for all subprocesses originating in this Python process. The only
 # Python child is the immutable receipt reader (which does not spawn children).
 def audit(event,args):
  if event in {'os.system','os.exec'}:raise AssertionError('NON_READONLY_EXECUTION')
  if event not in {'subprocess.Popen','os.posix_spawn'}:return
  if event=='subprocess.Popen':executable,argv,cwd,env=args
  else:executable,argv,env=args
  assert type(argv)is list
  if Path(executable).name=='git':
   words=argv[1:];verb=words[2]if len(words)>2 and words[0]=='-C'else words[0]
   assert verb in {'show','rev-parse','ls-tree','status','diff','ls-files','cat-file','merge-base'}
  else:
   assert Path(executable).name in {'python3','python'}and len(argv)==6
   assert argv[:4]==['python3',str(execution/'docs/development/DEV-07/qualification/legacy_summary.py'),'--repo',str(execution)]and argv[4]=='--receipt'
 sys.addaudithook(audit)

def main(a):
 os.environ['PYTHONDONTWRITEBYTECODE']='1'
 execution=a.execution_repo.resolve();candidate=a.candidate_repo.resolve();verifier=a.verifier_repo.resolve()
 if a.output is not None:
  assert all(not part.is_symlink()for part in [a.output,*a.output.parents]),'SYMLINK_OUTPUT'
  assert all(not a.output.resolve().is_relative_to(root)for root in (execution,candidate,verifier)),'OUTPUT_INSIDE_SOURCE'
 assert Path(__file__).resolve()==(verifier/PROGRAM).resolve(),'UNPINNED_ENTRYPOINT'
 audited_children(execution)
 if a.mode=='propose':
  value,_,_=propose(execution,candidate,verifier,a.execution_binding);assert not a.output.exists();a.output.write_bytes(encoded(value));return
 assert a.control.is_file()and not a.control.is_symlink()
 control=json.loads(a.control.read_bytes());core=derive(control,execution,candidate,verifier,a.execution_binding,a.archive,a.local_review)
 from dev09_completion_selfcheck import selfcheck
 if a.mode=='complete':
  write_core(a.output,core,verifier,execution);selfcheck(a.output,core,verifier,execution,False);package_check(a.output,core,verifier,execution,False)
 elif a.mode=='seal':
  # Independent recomputation above validates retained semantics again. Staging is
  # rebuilt from trusted derived values; no producer-success rewrite exists.
  package_check(a.input,core,verifier,execution,False)
  assert a.trace.is_file()and not a.trace.is_symlink()
  assert not a.output.exists();scratch=Path(tempfile.mkdtemp(prefix='dev09-completion-stage-',dir=a.output.parent))
  try:
   stage=scratch/'package';write_core(stage,core,verifier,execution);data=a.trace.read_bytes();receipt=trace_check(data,execution);g=guard_for(execution)
   g.persist(stage/'EXECVE.txt',data);g.persist(stage/'TRACE_RECEIPT.json',encoded(receipt));g.persist(stage/'MANIFEST.json',encoded(manifest(stage)))
   selfcheck(stage,core,verifier,execution,True);package_check(stage,core,verifier,execution,True);stage.rename(a.output)
  finally:shutil.rmtree(scratch)
 elif a.mode=='collect':
  selfcheck(a.input,core,verifier,execution,True)
  print(json.dumps(package_check(a.input,core,verifier,execution,True),sort_keys=True))
 clean(execution,EXECUTION['source']);clean(candidate,control['applicable_candidate_source']);clean(verifier,control['verifier_source'])
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('mode',choices=['propose','complete','seal','collect'])
 for n in ('execution-repo','candidate-repo','verifier-repo','execution-binding'):p.add_argument('--'+n,type=Path,required=True)
 for n in ('output','input','control','archive','trace'):p.add_argument('--'+n,type=Path)
 p.add_argument('--local-review',action='store_true');a=p.parse_args()
 try:main(a)
 except Exception as error:
  # Never expose untrusted exception messages, filenames, data or raw traceback.
  print(json.dumps(dict(status='RETAINED_COMPLETION_FAILED',failure_class=type(error).__name__ if type(error).__name__ in {'AssertionError','KeyError','ValueError','FileNotFoundError','PrivateOutputBlocked','PermissionError','BadZipFile'}else'Unknown',ready=False,production_ready=False,achieved_level='NONE')),flush=True);raise SystemExit(1)
