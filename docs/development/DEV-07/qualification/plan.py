"""Frozen-source requirement definitions. Control may bind, never weaken these."""
import json
from pathlib import Path
NORMS={
 'B':'BUILD_RUN_CONFIG.md §3/4;DEV07 §6',
 'C':'BUILD_RUN_CONFIG.md §3;DEV07 §6',
 'D':'OPERATIONAL_STORAGE.md Exact installer and maintenance credential inputs;DEV07 §6',
 'E':'OPERATIONAL_STORAGE.md DB source and permission profiles;DEV07 §7',
 'F':'RELEASE_TRUST.md Exact digest and plan;OPERATIONAL_STORAGE.md Blank-DB phase zero',
 'G':'OPERATIONAL_STORAGE.md Design DDL constraints;DEV07 §7',
 'H':'OPERATIONAL_STORAGE.md Design DDL constraints;DEV07 §11H',
 'I':'BUILD_RUN_CONFIG.md §6;DEV07 §8',
 'J':'BUILD_RUN_CONFIG.md §6;operational-records.schema.json SchemaMigration',
 'K':'BUILD_RUN_CONFIG.md §6;DEV07 §8',
 'L':'BUILD_RUN_CONFIG.md §6;DEV07 §8 advisory30s',
 'M':'BUILD_RUN_CONFIG.md §6;OP_SECURITY.md migration UOW;DEV07 §8',
 'N':'BUILD_RUN_CONFIG.md §6;DEV07 §8',
 'O':'BUILD_RUN_CONFIG.md §3/9;DEV07 §9',
 'P':'BUILD_RUN_CONFIG.md §3/6/9;DEV07 §9/13',
 'Q':'BUILD_RUN_CONFIG.md §4;DEV07 §11Q',
}
def definitions(repo):
 rows=json.loads((Path(repo)/'docs/development/DEV-07/fixtures/cases.json').read_bytes());assert len(rows)==len({r['id']for r in rows});result={}
 for c in rows:
  name='expired'if c['kind']=='expired'else'no_tls'if c['kind']=='no_tls'else'postgres'
  result[c['id']]={'group':c['group'],'norm':'docs/d2/v2/'+NORMS[c['group']],'expected':c['expected']or c['kind'],'evidence':[name+'/RESULT.json',name+'/CLEANUP.json']+([]if c['kind'].startswith('operator_')else[name+'/cases/'+c['id']+'/stdout.txt',name+'/cases/'+c['id']+'/syscalls.txt'])}
 result['A-locked-build']={'group':'A','norm':'BUILD_RUN_CONFIG.md §§1/2;DEV07 §12','expected':'exact pins clean locked build and complete actual test inventory','evidence':['logs/clean-locked-release.stdout.txt','logs/workspace-tests.stdout.txt']}
 result['R-full-regression']={'group':'R','norm':'DEV07 §12','expected':'all accepted names/isolated cases/35+14rows/legacy counts preserved','evidence':['legacy/RESULT.json','OLD_35_ROWS.json','OLD_14_ROWS.json','s2-operator/RESULT.json']}
 return result
