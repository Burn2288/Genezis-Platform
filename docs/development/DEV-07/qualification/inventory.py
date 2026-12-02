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
  if id=='M-rollback':logs.add('atomic-rollback-proof')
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
 return sorted(paths)
if __name__=='__main__':
 import argparse
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--repo',type=Path,required=True);a=p.parse_args();print(json.dumps({'artifact_paths':expected(a.repo)},indent=2))
