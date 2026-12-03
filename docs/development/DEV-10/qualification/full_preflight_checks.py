"""Full reporting API negative/failure tests, synthetic inputs only; no product bodies."""
import sys;sys.dont_write_bytecode=True
import copy,json,os,subprocess,tempfile
from pathlib import Path
from unittest.mock import patch
from reporting import require,encoded,digest,Guard,finite_files
import dev10_source as source
import dev10_control as control
import dev10_run as runner
from dev10_collect import metadata
from dev10_diagnostics import publish,failure
from dev10_dev09_adapter import load as adapter_load

def main():
 repo=Path(__file__).resolve().parents[4];sha=source.head(repo);proof=source.scope(repo,sha);checks=[]
 def reject(name,fn):
  try:fn()
  except (ValueError,KeyError,OSError,TypeError):checks.append(name)
  else:raise ValueError('ACCEPTED:'+name)
 require(proof['entries'],'EMPTY_FULL_INVENTORY');checks.append('actual-full-H9-inventory')
 from portable_path_checks import check as actual_portable_paths
 from private_snapshot_checks import check as actual_private_snapshot
 private_proof=actual_private_snapshot();require(private_proof['body_processes_executed']==0,'PRIVATE_PRODUCT_EXECUTION');checks.append('actual-private-in-process-snapshot-utility-8-checks')
 paths_proof=actual_portable_paths();require(paths_proof['body_processes_executed']==0,'PATH_PRODUCT_EXECUTION');checks.append('actual-portable-new-path-boundary-'+str(len(paths_proof['checks']))+'-checks')
 before=source.entries(repo,source.H9);after=copy.deepcopy(proof['entries'])
 for name,p in [('old-program','docs/development/DEV-09/qualification/dev09_run.py'),('old-fixture','docs/development/DEV-09/fixtures/cases.json'),('frozen-D2','docs/d2/v2/12_AUTH_PRIVACY.md')]:
  bad=copy.deepcopy(after);bad[p][2]='0'*40;review={p:dict(before=before.get(p),after=bad[p])for p in bad if before.get(p)!=bad[p]};reject('protected-'+name,lambda bad=bad,review=review:source.preserve(before,bad,review))
 bad=copy.deepcopy(after);bad.pop(next(iter(before)));reject('missing-H9-entry',lambda:source.preserve(before,bad,proof['reviewed_delta']))
 reject('stale-reviewed-delta',lambda:source.preserve(before,after,{}))
 deps=source.imports(repo,sha);require(deps,'IMPORTS');checks.append('actual-import-closure')
 binding_meta=dict(source=sha,tree=proof['tree'],input_inventory=proof['entries'],reviewed_delta=proof['reviewed_delta'],program_sha256=source.pins(repo,sha),import_inventory=deps,workflow_sha256=digest(source.git(repo,'show',sha+':'+source.WORKFLOW)))
 control.validate_source_binding(repo,binding_meta);checks.append('actual-full-source-control-byte-inventory-api')
 for field in ('source','tree','program_sha256','import_inventory','workflow_sha256'):
  bad=copy.deepcopy(binding_meta);bad[field]={}if field in ('program_sha256','import_inventory')else'0'*(64 if field=='workflow_sha256'else 40)
  reject('full-stale-or-empty-'+field,lambda bad=bad:control.validate_source_binding(repo,bad))
 fake={'docs/development/DEV-10/qualification/empty.py':['100644','blob','0'*40]}
 with patch.object(source,'entries',return_value=fake),patch.object(source,'git',return_value=b'pass\n'):reject('empty-imports',lambda:source.imports(repo,sha))
 with patch.object(source,'entries',return_value=fake),patch.object(source,'git',return_value=b'import missing_owner_module\n'):reject('missing-imports',lambda:source.imports(repo,sha))
 # Actual unchanged old module imports and metadata-only hook receipt; no body APIs called.
 modules,receipt=adapter_load(repo,sha,proof['reviewed_delta']);require(receipt['execution_semantics_unchanged']and receipt['replaced_callable']=='source_tree','ADAPTER');checks.append('actual-dev09-metadata-adapter-imports')
 require(modules['dev09_common'].source_tree(repo,sha)==proof['tree'],'SCOPE_HOOK');checks.append('actual-new-scope-old-metadata-hook')
 reject('stale-source-hook',lambda:modules['dev09_common'].source_tree(repo,'0'*40))
 with tempfile.TemporaryDirectory(prefix='dev10-full-api-')as tmp:
  root=Path(tmp);out=root/'synthetic';out.mkdir();ids=['DEV10-'+g for g in 'ABCDEFGHIJKLMNOPQRS'];paths=['RESULT.json','REQUIREMENTS_RESULTS.json','commands.json','nested/RAW.json','nested/MANIFEST.json']
  b=dict(schema=control.SCHEMA,status='SYNTHETIC_UTILITY_INPUT_NOT_A_CONTROL',source=sha,tree=proof['tree'],artifact_paths=paths,criteria=ids)
  steps=[dict(id=id,actual_exit=0,argv=['synthetic-no-exec'])for id in ['dev09-body','locked-build','identity-module','dev10-native']]
  (out/'nested').mkdir();(out/'nested/RAW.json').write_bytes(encoded(dict(kind='raw',ordinary_names=['synthetic'])));(out/'nested/MANIFEST.json').write_bytes(encoded(dict(kind='compact',status='SYNTHETIC_ONLY')))
  (out/'commands.json').write_bytes(encoded(steps));(out/'REQUIREMENTS_RESULTS.json').write_bytes(encoded([dict(id=id,status='NOT_RUN',actual_exit=None,execution_source=None)for id in ids]))
  result=dict(schema='DEV10_FULL_RESULT_V1',status='SYNTHETIC_FULL_IO_NOT_PRODUCT',source=sha,tree=proof['tree'],binding_sha256=digest(encoded(b)),steps=steps,ready=False,production_ready=False,achieved_level='NONE',missing=[],hashes={p:digest((out/p).read_bytes())for p in paths if p!='RESULT.json'})
  (out/'RESULT.json').write_bytes(encoded(result));metadata(out,b,synthetic=True);checks.append('actual-full-collector-metadata-api')
  from dev10_selfcheck import check as actual_package_selfcheck,NAMES
  r=actual_package_selfcheck(out,b,synthetic=True);require(r['rejected']==list(NAMES),'FULL_SELF_CHECK_API');checks.append('actual-full-package-selfcheck-12-controls')
  from dev10_reader import read_artifact
  # Same actual reader API on an explicitly synthetic full IO package. It does
  # not claim legacy/native semantic validation or product execution.
  from unittest.mock import patch as reader_patch
  with reader_patch('dev10_reader.validate_source_binding',return_value=proof):
   info=read_artifact(repo,out,b,synthetic=True)
  require(info['semantic_qualification']=='NOT_PERFORMED_BY_THIS_READER','READER_FALSE_PASS');checks.append('actual-portable-reader-api-no-semantic-pass')
  reject('synthetic-cannot-pass-product-collector',lambda:metadata(out,b))
  reject('synthetic-control-cannot-freeze',lambda:control.validate(repo,b))
  baseline=(out/'RESULT.json').read_bytes()
  for field in ['source','tree','binding_sha256']:
   v=json.loads(baseline);v[field]='0'*(64 if field=='binding_sha256'else 40);(out/'RESULT.json').write_bytes(encoded(v));reject('full-'+field,lambda:metadata(out,b,True));(out/'RESULT.json').write_bytes(baseline)
  v=json.loads(baseline);v['ready']=True;(out/'RESULT.json').write_bytes(encoded(v));reject('full-false-ready',lambda:metadata(out,b,True));(out/'RESULT.json').write_bytes(baseline)
  # New full root metadata uses duplicate-key-rejecting codec; unchanged giant
  # legacy JSON remains with its original consumer, never this metadata bound.
  raw=baseline.rstrip();(out/'RESULT.json').write_bytes(raw[:-1]+b',"source":"'+sha.encode()+b'"}')
  reject('full-duplicate-result-field',lambda:metadata(out,b,True));(out/'RESULT.json').write_bytes(baseline)
  missing=out/'commands.json';saved=missing.read_bytes();missing.unlink();reject('full-missing-file',lambda:metadata(out,b,True));missing.write_bytes(saved)
  extra=out/'extra';extra.write_bytes(b'extra');reject('full-extra-file',lambda:metadata(out,b,True));extra.unlink()
  for kind in ['private','symlink','fifo','false-ready','unlisted','malformed-result']:
   leaf=out/'nested/RAW.json';saved=leaf.read_bytes();original=(out/'RESULT.json').read_bytes()
   try:
    if kind=='private':leaf.write_bytes(b'postgresql://synthetic:private@invalid/db')
    elif kind=='symlink':leaf.unlink();leaf.symlink_to('/etc/passwd')
    elif kind=='fifo':leaf.unlink();os.mkfifo(leaf)
    elif kind=='false-ready':v=json.loads(original);v['ready']=True;(out/'RESULT.json').write_bytes(encoded(v))
    elif kind=='unlisted':extra.write_bytes(b'extra')
    elif kind=='malformed-result':(out/'RESULT.json').write_bytes(b'{')
    m=publish(out,root/('diag-'+kind),paths,dict(source=sha,tree=proof['tree']),failure('postprocess',1,ValueError('not public')),Guard());require(not m['hashes']and m['reason']=='PAYLOAD_REJECTED_SAFE_METADATA_ONLY','DIAGNOSTIC_LEAK');checks.append('full-partial-'+kind)
   finally:
    if leaf.is_symlink()or leaf.exists()and not leaf.is_file():leaf.unlink()
    leaf.write_bytes(saved);(out/'RESULT.json').write_bytes(original)
    if extra.exists():extra.unlink()
  # Actual full runner error flow stops on FIRST fake child. Only subprocess
  # boundary/control metadata substituted; no old/new test executable invoked.
  runner_control=dict(b,regression_binding={},reviewed_delta={},adapter_receipt={})
  cp=root/'runner-control.json';cp.write_bytes(encoded(runner_control))
  with patch.object(runner,'validate_binding',return_value=runner_control),patch.object(runner.subprocess,'run',return_value=subprocess.CompletedProcess(['synthetic'],7,b'safe metadata output',b''))as child:
   code=runner.run(repo,cp,root/'runner-failure')
  require(code==1 and child.call_count==1,'RUNNER_DID_NOT_STOP');checks.append('actual-full-runner-first-child-exit7')
  raw=json.loads((root/'runner-failure/RESULT.json').read_bytes());require(raw['status']=='PARTIAL'and raw['failure']['step']=='dev09-body'and raw['failure']['actual_exit']==7,'RUNNER_FAILURE_ATTRIBUTION')
  checks.append('actual-full-runner-primary-failure-retained')
  # A real temporary-directory cleanup error must not replace the first child
  # failure. Fault injection is utility-only; no body process executes.
  real_temp=tempfile.TemporaryDirectory
  class BrokenCleanup:
   def __init__(self,*args,**kwargs):self.inner=real_temp(*args,**kwargs)
   def __enter__(self):return self.inner.name
   def __exit__(self,*args):self.inner.cleanup();raise OSError('private cleanup text')
  with patch.object(runner,'validate_binding',return_value=runner_control),patch.object(runner.subprocess,'run',return_value=subprocess.CompletedProcess(['synthetic'],9,b'safe',b'')),patch.object(runner.tempfile,'TemporaryDirectory',BrokenCleanup):
   code=runner.run(repo,cp,root/'runner-cleanup-failure')
  v=json.loads((root/'runner-cleanup-failure/RESULT.json').read_bytes());require(code==1 and v['failure']['actual_exit']==9 and v['failure']['error_class']=='ValueError','SECONDARY_REPLACED_PRIMARY');checks.append('actual-full-runner-cleanup-keeps-primary')
  # Actual full CLI boundary rejects invalid control before any product work.
  for module in ['dev10_run.py','dev10_collect.py']:
   argv=[sys.executable,str(Path(__file__).with_name(module)),'--repo',str(repo),'--binding',str(cp),'--output',str(root/'absent')]
   p=subprocess.run(argv,capture_output=True,env=dict(os.environ,PYTHONDONTWRITEBYTECODE='1'));require(p.returncode==1 and not p.stderr,'FULL_CLI_ERROR');json.loads(p.stdout);checks.append('actual-full-cli-'+module)
 workflow=json.loads((repo/source.WORKFLOW).read_bytes());require(workflow['on']['push']['branches']==['auditor/dev10-approved-qualification'],'WORKFLOW_BRANCH');text=json.dumps(workflow)
 require('GITHUB_WORKFLOW_SHA'in text and 'workflow_sha256'in text and 'dev10_run.py'in text and 'dev10_collect.py'in text and 'dev10_diagnostics.py'in text,'WORKFLOW_IO')
 require('PRE_RUN_OR_DIAGNOSTIC_FAILURE_NO_VERIFIED_PAYLOAD'in text,'EARLY_FAILURE_ARTIFACT');checks.append('actual-workflow-mode-byte-pins-and-fallback')
 # Full control rejects fabricated/absent actual inventories even with implemented native interfaces.
 reject('no-invented-inventory-or-control-freeze-gate',lambda:control.propose(repo,sha,{}))
 return dict(status='DEV10_FULL_REPORT_INTERFACES_SYNTHETIC_PREFLIGHT_VERIFIED',source=sha,tree=proof['tree'],checks=checks,input_entry_count=len(proof['entries']),reviewed_delta_sha256=digest(encoded(proof['reviewed_delta'])),adapter_receipt=receipt,criteria={id:'NOT_RUN'for id in ids},product_execution='NOT_RUN',body_processes_executed=0,full_native_gate='CLOSED_PENDING_EXACT_S4_FACADE_AND_S5_CONTRACT_OBSERVER',ready=False,production_ready=False,achieved_level='NONE')
if __name__=='__main__':print(json.dumps(main(),indent=2))
