import sys;sys.dont_write_bytecode=True
import json,subprocess,hashlib,shutil,tempfile,traceback,re
from pathlib import Path
from collections import Counter
repo=Path('/workspace/s5-dev09-c2');verifier=Path('/workspace/s5-dev09-report');raw=Path('/tmp/dev09-c2-official-partial');out=Path('/tmp/dev09-report-evidence')
sys.path.insert(0,str(verifier/'docs/development/DEV-09/qualification'))
import dev09_collect
binding=json.loads(Path('/tmp/dev09-c2-official-binding.json').read_bytes())
# Observe and restrict child execution: git and the unchanged legacy receipt-summary validator only.
real_popen=subprocess.Popen;commands=[]
def git_only(argv,*a,**kw):
 assert isinstance(argv,list)
 allowed=argv[0]=='git' or (len(argv)==6 and argv[:4]==['python3',str(repo/'docs/development/DEV-07/qualification/legacy_summary.py'),'--repo',str(repo)] and argv[4]=='--receipt' and Path(argv[5]).name=='RESULT.json')
 assert allowed,('NON_METADATA_CHILD_REJECTED',argv[0])
 commands.append(argv);return real_popen(argv,*a,**kw)
subprocess.Popen=git_only
rows=dev09_collect.requirement_rows(repo,raw,binding)
assert [v['actual']for v in rows]==['PASS']*17+['NOT_RUN']
(out/'REQUIREMENTS_RESULTS.read-only.json').write_text(json.dumps(rows,indent=2)+'\n')
old=json.loads((raw/'regression/RESULT.json').read_bytes());native=json.loads((raw/'NATIVE_RECEIPT.json').read_bytes())
module=Counter(n.decode()for n in re.findall(rb'^test (\S+) \.\.\. ok$',(raw/'logs/new-module-tests.stdout.txt').read_bytes(),re.M))
(out/'ACTUAL_COUNTERS.json').write_text(json.dumps(dict(execution_source=binding['source'],execution_tree=binding['tree'],verified_regression_ordinary=dict(Counter(old['ordinary_names'])),verified_regression_isolated=old['isolated_name_executions'],verified_regression_old_isolated=old['old_isolated_name_executions'],verified_regression_new_isolated=old['new_isolated_name_executions'],dev09_module=dict(module),dev09_native=native['isolated_name_executions']),indent=2)+'\n')
results=[]
with tempfile.TemporaryDirectory(prefix='c2-report-tamper-')as tmp:
 copy=Path(tmp)/'copy';shutil.copytree(raw,copy)
 def reject(name,path,mutate):
  p=copy/path;saved=p.read_bytes();p.write_bytes(mutate(saved))
  try:
   try:dev09_collect.requirement_rows(repo,copy,binding)
   except (AssertionError,KeyError,ValueError)as e:results.append(dict(id=name,rejected=True,error_class=type(e).__name__,traceback=traceback.format_exc()))
   else:raise RuntimeError('TAMPER_ACCEPTED:'+name)
  finally:p.write_bytes(saved)
 def change_json(key,fn):
  def mutate(data):
   v=json.loads(data);v[key]=fn(v[key]);return (json.dumps(v,indent=2)+'\n').encode()
  return mutate
 reject('regression-ordinary-counter-corrupt','regression/RESULT.json',change_json('ordinary_names',lambda v:v[1:]))
 reject('regression-isolated-counter-corrupt','regression/RESULT.json',change_json('isolated_name_executions',lambda v:{**v,next(iter(v)):v[next(iter(v))]+1}))
 reject('regression-false-complete-status','regression/RESULT.json',change_json('status',lambda v:'PASS'))
 reject('module-missing-actual-success','logs/new-module-tests.stdout.txt',lambda data:re.sub(rb'^test (\S+) \.\.\. ok\n',b'',data,count=1,flags=re.M))
 reject('native-facts-semantic-mismatch','native/cases/E-unsupported-version/FACTS.json',change_json('actual_exit',lambda v:1))
 reject('private-boundary-false-exit','PRIVATE_API_RECEIPT.json',lambda data:data.replace(b'"actual_exit": 1',b'"actual_exit": 0'))
 reject('inventory-source-mismatch','INVENTORY.json',change_json('source',lambda v:'0'*40))
 # A PASS-looking root producer is never accepted as success while reporting is incomplete.
 try:dev09_collect.verify_outputs(raw,binding)
 except AssertionError:results.append(dict(id='original-partial-rejected-as-success',rejected=True))
 else:raise AssertionError('PARTIAL_ACCEPTED')
(out/'TAMPER_RESULTS.json').write_text(json.dumps(results,indent=2)+'\n')
(out/'READ_ONLY_COMMANDS.json').write_text(json.dumps(commands,indent=2)+'\n')
print(json.dumps(dict(status='BOUNDED_REPORT_READBACK_COMPLETE',execution_source=binding['source'],execution_tree=binding['tree'],verifier_source='5ca0e847c2363a4f799565dd32a721eee0eba2be',verifier_tree='bcf7b4dd2ef4267fb6345c306e3975ba7658ff24',requirements={'PASS':17,'NOT_RUN':1},actual_counts=dict(regression_ordinary=len(old['ordinary_names']),regression_isolated=sum(old['isolated_name_executions'].values()),module=sum(module.values()),native=sum(native['isolated_name_executions'].values())),negative_probes=len(results),product_test_bodies_executed=False,overall_qualification='NOT_CLAIMED',production_ready=False,achieved_level='NONE'),indent=2))
