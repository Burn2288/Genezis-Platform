"""Static final owner-byte and cross-program contract review; no test execution."""
import ast,hashlib,json,subprocess
from pathlib import Path
repo=Path('.dev08-checkout').resolve()
def git(*a):return subprocess.check_output(['git','-c','safe.directory='+repo.as_posix(),'-C',str(repo),*a])
head=git('rev-parse','HEAD').decode().strip();prefix='docs/development/DEV-08/qualification/'
paths=git('ls-tree','-r','--name-only',head,'--',prefix).decode().splitlines();trees={Path(p).name:ast.parse(git('show',head+':'+p),filename=p)for p in paths if p.endswith('.py')}
def const(file,name):
 values={t.id:n.value for n in trees[file].body if isinstance(n,ast.Assign)for t in n.targets if isinstance(t,ast.Name)}
 def lit(v):
  if isinstance(v,ast.Name):return lit(values[v.id])
  if isinstance(v,ast.BinOp)and isinstance(v.op,ast.Add):return lit(v.left)+lit(v.right)
  if isinstance(v,ast.Call)and isinstance(v.func,ast.Name)and v.func.id=='frozenset':return lit(v.args[0])
  return ast.literal_eval(v)
 return lit(values[name])
a=const('dev08_selfcheck.py','MANDATORY_FULL_TAMPER_NAMES');b=set(const('dev08_common.py','NATIVE_BASE_TAMPER_CONTROLS'))|set(const('dev08_common.py','NATIVE_HARDENING_TAMPER_CONTROLS'));assert len(a)==len(set(a))==37 and set(a)==b
specs=json.loads(git('show',head+':docs/development/DEV-08/fixtures/native_cases.json'));assert len(specs)==len({s['id']for s in specs})==33
g=next(s for s in specs if s['id']=='G-original-replay');assert g['operator_action']=='observe-only'and g['request']['pause_before_group']==2
owners={'crates/runtime/tests/dev08_transaction_real.rs':'e55828d674da24498217e710f0b14b1fe7d03526',prefix+'dev08_native_facts.py':'2134437bba7262a5752fbcd24a5a03d84d07d665',prefix+'dev08_selfcheck.py':'2134437bba7262a5752fbcd24a5a03d84d07d665',prefix+'dev08_native_driver.py':'4054844ca3b04aa0ccb23e0b76a61279bdfb2bc8',prefix+'dev08_inventory.py':'4054844ca3b04aa0ccb23e0b76a61279bdfb2bc8','docs/development/DEV-08/fixtures/native_cases.json':'4054844ca3b04aa0ccb23e0b76a61279bdfb2bc8'}
owners.update({prefix+file:'189ee0212fdd1b4df398dff27dbbc524057d4da4'for file in('dev08_common.py','dev08_control_proposal.py','dev08_run.py','dev08_collect.py')})
owners[prefix+'dev08_collect.py']='7e4218721eebcb1adc75725bf5c12d977aeecb07'
for path,owner in owners.items():assert git('rev-parse',head+':'+path)==git('rev-parse',owner+':'+path),path
discovery='761fceb9e10185fe0b775f032a87d96691aa08bd';changed=git('diff','--name-only',discovery,head,'--','Cargo.toml','Cargo.lock','rust-toolchain.toml','.cargo','crates','vendor').decode().splitlines();assert changed==['crates/runtime/tests/dev08_transaction_real.rs']
native=git('show',head+':'+changed[0]);assert b'#![cfg(all('in native and b'dev08_real_qualification' in native and b'DEV08_UOW_TIMING'in native
assert not git('ls-tree','-r','--name-only',head,'--','docs/development/DEV-08/qualification/control_binding.json','docs/development/DEV-07/qualification/control_binding.json')
receipt=dict(status='FINAL_OWNER_BYTES_AND_QUALIFICATION_SEAMS_STATICALLY_VERIFIED',inspected_source=head,AST_programs=len(trees),native_cases=33,mandatory_full_tamper_names=sorted(b),exact_owner_inputs=owners,actual_discovery_subject=discovery,discovery_compilation_inputs_unchanged_except_explicit_cfg_native_adapter=True,qualification_executed=False,old_evidence_rewritten=False)
(repo/'docs/development/DEV-08/CHIEF_INT03_REVIEW.json').write_text(json.dumps(receipt,indent=2)+'\n',encoding='utf-8');print(json.dumps({k:v for k,v in receipt.items()if k not in('exact_owner_inputs','mandatory_full_tamper_names')}))
