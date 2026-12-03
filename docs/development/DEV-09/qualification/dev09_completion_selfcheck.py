"""Derived/read-only completion corruption controls; no historical receipt impersonation."""
import sys;sys.dont_write_bytecode=True
import copy,json,os,shutil,tempfile
from pathlib import Path
NAMES=('wrong-source','wrong-tree','missing-output','extra-output','wrong-adapter','forged-pin','wrong-counter','missing-requirement','duplicate-requirement','forged-exit','wrong-source-row','false-readiness','boolean-exit','hash-corruption','dual-provenance','input-delta','false-partial-as-success','historical-selfcheck-impersonation','symlink-output','nonregular-output','private-output','execution-control-mismatch','unexpected-output-schema','trace-corruption','extra-directory')
def receipt():return dict(status='DERIVED_READONLY_SELF_CHECKED',schema='DEV09_RETAINED_COMPLETION_V1',rejected=list(NAMES),product_tests_reexecuted=False,historical_c2_selfcheck=False)
def check_receipt(value):
 from dev09_completion import require_equal
 require_equal(value,receipt())
def selfcheck(package,core,verifier,execution,trace_required):
 from dev09_completion import encoded,manifest,package_check
 rejected=[]
 with tempfile.TemporaryDirectory(prefix='dev09-derived-corruption-')as tmp:
  stage=Path(tmp)/'copy';shutil.copytree(package,stage)
  def json_edit(path,fn):
   p=stage/path;value=json.loads(p.read_bytes());fn(value);p.write_bytes(encoded(value))
  edits={
   'wrong-source':lambda:json_edit('COMPLETION.json',lambda v:v['execution'].update(source='0'*40)),
   'wrong-tree':lambda:json_edit('COMPLETION.json',lambda v:v['execution'].update(tree='0'*40)),
   'missing-output':lambda:(stage/'FACTS_DERIVED.json').unlink(),
   'extra-directory':lambda:(stage/'unlisted-directory').mkdir(),
   'extra-output':lambda:(stage/'unlisted').write_bytes(b'extra'),
   'wrong-adapter':lambda:json_edit('FACTS_DERIVED.json',lambda v:v['adapter'].update(adapter='unapproved')),
   'forged-pin':lambda:json_edit('CONTROL.json',lambda v:v['program_sha256'].update({next(iter(v['program_sha256'])):'0'*64})),
   'wrong-counter':lambda:json_edit('FACTS_DERIVED.json',lambda v:v['retained_ordinary'].update(forged=1)),
   'missing-requirement':lambda:json_edit('REQUIREMENTS_DERIVED.json',lambda v:v['rows'].pop()),
   'duplicate-requirement':lambda:json_edit('REQUIREMENTS_DERIVED.json',lambda v:v['rows'].append(v['rows'][0])),
   'forged-exit':lambda:json_edit('REQUIREMENTS_DERIVED.json',lambda v:v['rows'][0].update(exit_status=99)),
   'wrong-source-row':lambda:json_edit('REQUIREMENTS_DERIVED.json',lambda v:v['rows'][0].update(source_sha='0'*40)),
   'false-readiness':lambda:json_edit('COMPLETION.json',lambda v:v.update(ready=True)),
   'boolean-exit':lambda:json_edit('REQUIREMENTS_DERIVED.json',lambda v:v['rows'][0].update(exit_status=False)),
   'hash-corruption':lambda:(stage/'FACTS_DERIVED.json').write_bytes(b'{}'),
   'dual-provenance':lambda:json_edit('COMPLETION.json',lambda v:v.update(verifier_source=v['execution']['source'])),
   'input-delta':lambda:json_edit('APPLICABILITY.json',lambda v:v.update(all_executed_inputs_byte_equal=False)),
   'false-partial-as-success':lambda:json_edit('COMPLETION.json',lambda v:v.update(original_result_status='SUCCESS')),
   'historical-selfcheck-impersonation':lambda:json_edit('SELF_CHECK_DERIVED.json',lambda v:v.update(historical_c2_selfcheck=True)),
   'symlink-output':lambda:((stage/'EXECVE.txt').unlink(),(stage/'EXECVE.txt').symlink_to('/etc/passwd')),
   'nonregular-output':lambda:((stage/'EXECVE.txt').unlink(),os.mkfifo(stage/'EXECVE.txt')),
   'private-output':lambda:(stage/'FACTS_DERIVED.json').write_bytes(b'postgresql://synthetic:private@invalid/db'),
   'execution-control-mismatch':lambda:json_edit('CONTROL.json',lambda v:v['execution'].update(control='0'*40)),
   'unexpected-output-schema':lambda:json_edit('COMPLETION.json',lambda v:v.update(unreviewed=True)),
   'trace-corruption':lambda:(stage/'EXECVE.txt').write_bytes(b'1 execve("/usr/bin/cargo", ["cargo", "test"], 0x1 /* 0 vars */) = 0\n'),
  }
  for name in NAMES:
   # Restore the complete finite baseline before every independent mutation.
   shutil.rmtree(stage);shutil.copytree(package,stage);edits[name]()
   if name not in {'missing-output','extra-output','extra-directory','symlink-output','nonregular-output','hash-corruption'}:
    (stage/'MANIFEST.json').write_bytes(encoded(manifest(stage)))
   try:package_check(stage,core,verifier,execution,trace_required)
   except (AssertionError,KeyError,ValueError,FileNotFoundError,PermissionError):rejected.append(name)
   except Exception as error:
    if type(error).__name__=='PrivateOutputBlocked':rejected.append(name)
    else:raise
   else:raise AssertionError('CORRUPTION_ACCEPTED:'+name)
 assert rejected==list(NAMES)
 return receipt()
