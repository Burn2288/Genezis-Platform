"""Success artifact allowlist derived from finite source plans, not output discovery."""
import json
from pathlib import Path
from environment import Environment
from suite import MOUNTS

def suite_paths(cases,expired=False):
 paths={'RESULT.json','CLEANUP.json','INITIALIZATION.json'}
 logs={'server-version','psql-version','docker-version','openssl-version','signed-fixture','image','network','volume-data','volume-certificates','certificate-custody','start-pg','pg-version','fixture-role','tools-image','cleanup-container-0','cleanup-volume-0','cleanup-volume-1','cleanup-network'}
 for c in cases:
  id=c['id'];kind=c['kind'];logs|={id+'-reset',id+'-grants'}
  if c['seed']!='blank':logs|={id+'-phase0',id+'-marker'}
  if c['seed']not in ('blank','phase0'):logs.add(id+'-ledger')
  if kind.startswith(('startup','cli'))or kind=='production_denial':logs|={id+'-before-readonly',id+'-after-readonly'}
  if c.get('role_mutation'):logs.add(id+'-role')
  if id in ('O-compatible','P-no-implicit','O-incompatible'):logs.add(id+'-physical-prefix')
  if kind.startswith('operator_'):
   suffix={'operator_namespace':['hold','two-sessions'],'operator_inventory':['catalog','constraints'],'operator_pk':['reject'],'operator_fk':['reject'],'operator_unique':['insert','reject'],'operator_check':['reject'],'operator_rollback':['drop','failed-tx','proof']}[kind]
   logs|={id+'-'+s for s in suffix}
   if kind=='operator_namespace':paths.add(id+'-poll.json')
   continue
  logs|={'volume-'+id+'-'+key for key in MOUNTS};logs|={id+'-provision',id+'-execute',id+'-remove'};logs|={id+'-volume-remove-'+str(i)for i in range(len(MOUNTS))}
  paths|={'cases/'+id+'/'+s for s in ('stdout.txt','stderr.txt','syscalls.txt')}
  if id=='M-commit':logs.add('atomic-commit-proof')
  if id=='M-resume':logs.add('atomic-resume-proof')
  if id=='M-wrong-prefix':logs.add('suffix-prefix-denial-proof')
  if id=='M-rollback':paths.add('M-rollback-signed-bindings.json')
  if id=='M-rollback':logs|={'atomic-rollback-proof','M-rollback-before-catalog-ledger','M-rollback-after-catalog-ledger','M-rollback-second-preserved','M-rollback-preexisting-second','M-rollback-postgresql-error-log'}
 return sorted(paths|{'logs/'+id+'.'+s+'.txt'for id in logs for s in ('stdout','stderr')})
def expected(repo):
 repo=Path(repo);base=repo/'docs/development/DEV-07';cases=json.loads((base/'fixtures/cases.json').read_bytes())
 # Reuse exact accepted legacy allowlist; never scan arbitrary staging content.
 old=json.loads((repo/'docs/development/DEV-05/CORRECTION-R1/evidence/artifact_paths.json').read_bytes())['final_paths'];prefix='docs/development/DEV-05/CORRECTION-R1/evidence/final/'
 paths={'legacy/'+p.removeprefix(prefix)for p in old}
 paths|={'RESULT.json','SOURCE_INPUTS.json','OLD_35_ROWS.json','OLD_14_ROWS.json','REQUIREMENTS_RESULTS.json'}
 logs=['legacy-import-preflight','legacy-summary','feature-release-denial','rustup','signing-venv','signing-dependencies','image-pull','legacy','clean-locked-release','workspace-tests','default-inventory','default-ignored','feature-inventory','feature-ignored','integration-binary','real-secrets','clock','material','startup','r2-binary-release','r2-binary-secret','r2-material','r2-native','old-privacy-guard','dev07-binary','s1-native-binary','postgres','expired','no_tls','s2-operator']
 paths|={'logs/'+id+'.'+s+'.txt'for id in logs for s in ('stdout','stderr')}
 old7=json.loads((repo/'docs/development/DEV-06/evidence/artifact_paths.json').read_bytes())['final_paths'];oldprefix='docs/development/DEV-06/evidence/final/'
 paths|={p.removeprefix(oldprefix)for p in old7 if p.removeprefix(oldprefix).startswith(('secrets/','startup/','r2/'))}
 for name,rows in [('postgres',[c for c in cases if c['kind']not in ('expired','no_tls')]),('expired',[c for c in cases if c['kind']=='expired']),('no_tls',[c for c in cases if c['kind']=='no_tls'])]:paths|={name+'/'+p for p in suite_paths(rows)}
 s2logs=['server-version','psql-version','docker-version','openssl-version','image','network','volume-data','volume-certificates','certificate-custody','start-pg','pg-version','fixture-role','operator-database','loopback-operator-hba','reload-operator-hba','private-operator-copy','actual-S2-ignored','cleanup-container-0','cleanup-volume-0','cleanup-volume-1','cleanup-network']
 paths|={'s2-operator/'+p for p in ('RESULT.json','CLEANUP.json','INITIALIZATION.json')};paths|={'s2-operator/logs/'+id+'.'+s+'.txt'for id in s2logs for s in ('stdout','stderr')}
 import sys
 sys.path.insert(0,str(repo/'docs/development/DEV-07/CORRECTION-R1/qualification'))
 from r1_inventory import paths as r1_paths,operator_paths
 paths|={'r1/'+p for p in r1_paths(repo)}
 sys.path.insert(0,str(repo/'docs/development/DEV-07/CORRECTION-R2/qualification'))
 from r2_inventory import paths as r2_paths
 paths|={'sql-admission-r2/'+p for p in r2_paths(repo)}
 paths|={'COLUMN_BUDGET_REQUIREMENTS_RESULTS.json','R2_ADMISSION_REQUIREMENTS_RESULTS.json','logs/r2-admission.stdout.txt','logs/r2-admission.stderr.txt','logs/r2-admission-selfcheck.stdout.txt','logs/r2-admission-selfcheck.stderr.txt'}
 paths|={'r1-operator/'+p for p in operator_paths()}
 paths|={'logs/r1-operator.stdout.txt','logs/r1-operator.stderr.txt'}
 paths|={'R1_REQUIREMENTS_RESULTS.json','logs/r1.stdout.txt','logs/r1.stderr.txt','logs/r1-binary.stdout.txt','logs/r1-binary.stderr.txt','logs/r1-selfcheck.stdout.txt','logs/r1-selfcheck.stderr.txt'}
 return sorted(paths)
if __name__=='__main__':
 import argparse
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--repo',type=Path,required=True);a=p.parse_args();print(json.dumps({'artifact_paths':expected(a.repo)},indent=2))

def legacy_failure_inventory(repo):
 """Finite diagnostics from unchanged accepted runners, before success flattening.

 No output traversal: follow literal PARENT and regression wiring in source,
 then admit only each runner's exact accepted final RESULT and root logs.
 """
 import ast,hashlib,re
 repo=Path(repo);program='docs/development/DEV-05/CORRECTION-R1/evidence/run_checks.py'
 prefix=Path('legacy');result={};visited=set()
 for depth in range(8):
  assert program not in visited;visited.add(program)
  file=repo/program;raw=file.read_bytes();tree=ast.parse(raw)
  constants={node.targets[0].id:node.value.value for node in tree.body if isinstance(node,ast.Assign)and len(node.targets)==1 and isinstance(node.targets[0],ast.Name)and isinstance(node.value,ast.Constant)and isinstance(node.value.value,str)}
  allowfile=file.with_name('artifact_paths.json');allowraw=allowfile.read_bytes();allowed=json.loads(allowraw)['final_paths'];base=allowfile.parent.relative_to(repo).as_posix()+'/final/'
  diagnostics=[]
  for path in allowed:
   assert path.startswith(base)
   relative=path.removeprefix(base)
   if relative=='RESULT.json'or re.fullmatch(r'logs/[A-Za-z0-9_.-]+\.(?:stdout|stderr)\.txt',relative):
    target=(prefix/relative).as_posix();diagnostics.append(relative)
    assert target not in result
    result[target]={'program':program,'program_sha256':hashlib.sha256(raw).hexdigest(),'allowlist':allowfile.relative_to(repo).as_posix(),'allowlist_sha256':hashlib.sha256(allowraw).hexdigest(),'depth':depth}
  assert 'RESULT.json'in diagnostics and any(path.startswith('logs/')for path in diagnostics)
  if 'PARENT'not in constants:
   assert program=='docs/development/DEV-02/evidence/run_checks.py'
   return result
  assert any(isinstance(node,ast.BinOp)and isinstance(node.op,ast.Div)and isinstance(node.right,ast.Constant)and node.right.value=='regression'for node in ast.walk(tree))
  program=constants['PARENT'];assert program.startswith('docs/development/')and program.endswith('/evidence/run_checks.py')and '..'not in Path(program).parts
  prefix/='regression'
 raise AssertionError('UNREVIEWED_LEGACY_DEPTH')

def failure_paths(repo):
 return sorted(legacy_failure_inventory(repo))
