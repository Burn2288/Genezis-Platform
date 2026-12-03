"""Owner-approved Windows half of Linux CLI + independent Windows readback.

Calls exact pinned C3 retained/requirements/native/schema reader functions. The
full unchanged Linux CLI and its FIFO corruption controls run on existing S5.
No source constants, functions, guards or historical bytes are modified.
"""
import sys,os,json,re,ast,hashlib,copy
from pathlib import Path,PurePosixPath
from collections import Counter
sys.dont_write_bytecode=True
from current_roles import roles
from git_evidence import git,entries
from windows_readonly_audit import install
r=roles();base=Path(r['artifact_root']);execution=Path('.dev09-source').resolve();verifier=Path('.dev09-verifier').resolve()
official=json.loads((base/'OFFICIAL_CI_VERIFICATION.json').read_bytes())
assert official['control']==r['control']and official['run_id']==r['run']
package=base/('success-'+str(r['run']));raw=Path('.ci9-c2/failed-47159649900/raw')
binding_path=Path('.ci9-c2/control/control_binding.json').resolve();binding=json.loads(binding_path.read_bytes())
control=json.loads((base/'control/completion_control.json').read_bytes())
allowed=json.loads((base/'REVIEWED_REPORTING_ALLOWLIST.json').read_bytes())
paths=json.loads((base/'CI_PACKAGE_ALLOWLIST.json').read_bytes())
source_entries=entries(r['source']);old_entries=entries(r['execution_source'])
assert {p for p in set(source_entries)|set(old_entries)if source_entries.get(p)!=old_entries.get(p)}==set(allowed)
code={p:git('show',r['source']+':'+p)for p in allowed}
assert all(hashlib.sha256(code[p]).hexdigest()==control['program_sha256'][p]for p in allowed)
assert binding_path.read_bytes()==git('show',r['execution_control']+':docs/development/DEV-09/qualification/control_binding.json')
assert git('show',r['control']+':docs/development/DEV-09/qualification/completion_control.json')==(base/'control/completion_control.json').read_bytes()
os.environ.update(PYTHONDONTWRITEBYTECODE='1',GIT_CONFIG_COUNT='2',GIT_CONFIG_KEY_0='safe.directory',GIT_CONFIG_VALUE_0=execution.as_posix(),GIT_CONFIG_KEY_1='safe.directory',GIT_CONFIG_VALUE_1=verifier.as_posix())
for key in ('PYTHONOPTIMIZE','PYTHONPATH'):os.environ.pop(key,None)
os.environ['PATH']=str(Path('.dev09-review/windows-reader-env/Scripts').resolve())+os.pathsep+os.environ['PATH']
sys.path.insert(0,str(verifier/'docs/development/DEV-09/qualification'))
import dev09_completion as c
from dev09_completion_selfcheck import check_receipt
audit=install(execution)
c.clean(execution,r['execution_source']);c.clean(verifier,r['source'])
guard=c.guard_for(execution)
assert c.file_set(package,set(paths))==set(paths)
before={p:c.sha((package/p).read_bytes())for p in paths}
assert before=={v['path']:v['sha256']for v in official['files']}
for p in paths:guard.inspect((package/p).read_bytes())
c.require_equal(c.read(package,'MANIFEST.json'),c.manifest(package))
c.require_equal(c.read(package,'CONTROL.json'),control)
assert control['status']=='FROZEN_RETAINED_READONLY'
for name,path in [('control','CONTROL.json'),('completion','COMPLETION.json'),('manifest','MANIFEST.json'),('selfcheck','SELF_CHECK_DERIVED.json'),('requirements','REQUIREMENTS_DERIVED.json')]:c.schema(verifier,name,c.read(package,path))
m,producer=c.retained(raw,binding,guard)
assert producer['control_sha256']==c.sha(binding_path.read_bytes())
c.require_equal(sorted(producer['missing_outputs']),['REQUIREMENTS_RESULTS.json','SOURCE_DIFF_VERIFICATION.json'])
rows=c.requirement_rows(execution,raw,binding)
c.check_rows(rows,r['execution_source'])
c.require_equal(c.read(package,'REQUIREMENTS_DERIVED.json'),dict(execution_source=r['execution_source'],applicable_candidate_source=r['source'],rows=rows))
c.require_equal(c.read(raw,'NATIVE_RECEIPT.json'),c.native_validate(execution,raw/'native',binding));c.check_native_receipt(c.read(raw,'NATIVE_SELF_CHECK.json'))
old=c.read(raw,'regression/RESULT.json');module=Counter(n.decode()for n in re.findall(rb'^test (\S+) \.\.\. ok$',(raw/'logs/new-module-tests.stdout.txt').read_bytes(),re.M))
facts=dict(execution_source=r['execution_source'],execution_tree=r['execution_tree'],adapter=c.read(raw,'ADAPTER_RECEIPT.json'),execution_program_pins=dict(old=binding['old_program_sha256'],new=binding['new_program_sha256']),retained_ordinary=dict(Counter(old['ordinary_names'])),retained_isolated=old['isolated_name_executions'],module_counter=dict(module),native_counter=c.read(raw,'NATIVE_RECEIPT.json')['isolated_name_executions'],native_tamper_receipt=c.read(raw,'NATIVE_SELF_CHECK.json'),commands=producer['steps'],cleanup=c.read(raw,'CLEANUP.json'),original_hashes=m['hashes'],original_missing=c.MISSING)
c.require_equal(c.read(package,'FACTS_DERIVED.json'),facts)
context=dict(schema=c.SCHEMA_VERSION,execution=c.EXECUTION,verifier_source=r['source'],verifier_tree=r['tree'],applicable_candidate_source=r['source'],applicable_candidate_tree=r['tree'],original_result_status='PARTIAL',original_result_sha256=m['hashes']['RESULT.json'],original_manifest_sha256=c.sha((raw/'DIAGNOSTIC_MANIFEST.json').read_bytes()),ready=False,production_ready=False,achieved_level='NONE')
c.require_equal(c.read(package,'COMPLETION.json'),dict(**context,status='DERIVED_READONLY_AQ_VERIFIED_R_NOT_RUN',historical_selfcheck='MISSING_NOT_IMPERSONATED',product_tests_reexecuted=False))
check_receipt(c.read(package,'SELF_CHECK_DERIVED.json'))
# Independently derive portable Git/import applicability; the Linux CLI's Path
# constants are intentionally not changed or monkeypatched for Windows.
changed={p:dict(before=old_entries.get(p),after=source_entries[p])for p in allowed}
imports={}
for path,data in code.items():
 if not path.endswith('.py'):continue
 names=[]
 for node in ast.walk(ast.parse(data)):
  if isinstance(node,ast.Import):names.extend(a.name for a in node.names)
  if isinstance(node,ast.ImportFrom):assert node.level==0;names.append(node.module)
  if isinstance(node,ast.Call)and isinstance(node.func,ast.Name):assert node.func.id not in {'eval','exec','compile','__import__'}
 for name in names:
  assert name.split('.')[0]in c.STDLIB or name.startswith('dev09_')or name=='privacy'
  if name.startswith('dev09_'):assert 'docs/development/DEV-09/qualification/'+name+'.py'in source_entries
 imports[path]=sorted(set(names))
role=dict(source=r['source'],tree=r['tree'],changed=changed,report_imports=imports)
app=dict(execution_source=r['execution_source'],execution_tree=r['execution_tree'],reviewed_allowlist=allowed,unchanged_entry_count=len(old_entries)-len(set(old_entries)&set(changed)),all_executed_inputs_byte_equal=True,candidate=role,verifier=role)
c.require_equal(c.read(package,'APPLICABILITY.json'),app)
# Independently inspect every attempted utility execution in the official trace.
calls=[];entry=[];summaries=[];gits=0
program=PurePosixPath('docs/development/DEV-09/qualification/dev09_completion.py');legacy=PurePosixPath('docs/development/DEV-07/qualification/legacy_summary.py')
def historical_path(value):
 q=PurePosixPath(value);assert '..'not in q.parts and '\\'not in value and str(q)==value;return q
for line in (package/'EXECVE.txt').read_text().splitlines():
 if 'execve('not in line and 'execveat('not in line:continue
 assert 'execveat('not in line and '<unfinished ...>'not in line
 match=re.search(r'execve\("([^"\n]+)", (\[.*\]), 0x[^\n]*\) = (.*)$',line);assert match
 argv=json.loads(match[2]);name=PurePosixPath(match[1]).name
 if name in ('python','python3'):
  assert len(argv)>1;script=historical_path(argv[1])
  if script.parts[-len(program.parts):]==program.parts:
   assert argv[2]=='complete';flags={}
   for flag in ('--execution-repo','--candidate-repo','--verifier-repo','--execution-binding','--control','--archive','--output'):
    assert argv.count(flag)==1;flags[flag]=historical_path(argv[argv.index(flag)+1])
   assert script==flags['--verifier-repo']/program
   if match[3]=='0':entry.append(flags)
  else:
   assert script.is_absolute()and script.parts[-len(legacy.parts):]==legacy.parts
   original_root=PurePosixPath(*script.parts[:-len(legacy.parts)])
   assert len(argv)==6 and argv[:4]==['python3',str(script),'--repo',str(original_root)]and argv[4]=='--receipt'
   assert historical_path(argv[5]).is_absolute()and historical_path(argv[5]).name=='RESULT.json'
   if match[3]=='0':summaries.append(original_root)
 elif name=='git':
  words=argv[1:];verb=words[2]if len(words)>2 and words[0]=='-C'else words[0]
  assert verb in {'show','rev-parse','ls-tree','status','diff','ls-files','cat-file','merge-base'}
  if match[3]=='0':gits+=1
 else:raise AssertionError('NON_READONLY_EXECUTION')
 if match[3]=='0':calls.append(argv)
assert len(entry)==1 and summaries and gits
recorded=entry[0]['--execution-repo']
for parent in summaries:
 assert parent==recorded if recorded.is_absolute()else parent.parts[-len(recorded.parts):]==recorded.parts
trace=dict(status='READONLY_EXECVE_VERIFIED',trace_sha256=before['EXECVE.txt'],successful_execve_count=len(calls),completion_entrypoints=1,legacy_summary_calls=len(summaries),git_metadata_calls=gits,recorded_execution_argument=str(recorded),recorded_verifier_argument=str(entry[0]['--verifier-repo']),historical_paths_relabelled=False,product_tests_reexecuted=False)
c.require_equal(c.read(package,'TRACE_RECEIPT.json'),trace)
c.clean(execution,r['execution_source']);c.clean(verifier,r['source'])
assert before=={p:c.sha((package/p).read_bytes())for p in paths}
proof=dict(status='ROOT_WINDOWS_RETAINED_SEMANTICS_AND_PACKAGE_VERIFIED',actual_exit=0,candidate_source=r['source'],candidate_tree=r['tree'],verifier_source=r['source'],execution_source=r['execution_source'],execution_tree=r['execution_tree'],control=r['control'],run_id=r['run'],official_artifact_zip_sha256=official['artifact_zip_sha256'],files_verified=len(paths),files_sha256=before,A_Q=17,R='NOT_RUN',source_reader_functions=['retained','requirement_rows','native_validate','schema','check_rows','check_receipt'],original13_obligations_in_25_receipt=True,full_immutable_CLI_readback='EXISTING_S5_LINUX_SEPARATE_RECEIPT_REQUIRED',owner_authorized_platform_pair=True,source_overrides=False,external_windows_audit=audit,trace=trace,product_bodies_executed=False,independent_audit=False,production_ready=False,achieved_level='NONE')
(base/'ROOT_WINDOWS_COMPONENT_READBACK.json').write_bytes(c.encoded(proof))
print(json.dumps(proof,sort_keys=True))
