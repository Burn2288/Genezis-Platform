"""Read-only proposal from reviewed source/inventories; Chief alone freezes control."""
import argparse,json,re,subprocess
from pathlib import Path
from inventory import expected
p=argparse.ArgumentParser(description=__doc__)
for name in ('repo','default-inventory','feature-inventory','output'):p.add_argument('--'+name,type=Path,required=True)
a=p.parse_args();repo=a.repo.resolve();git=lambda *args:subprocess.check_output(['git','-C',str(repo),*args]).decode().strip()
assert not a.output.exists();cases=json.loads((repo/'docs/development/DEV-07/fixtures/cases.json').read_bytes());requirements={}
for c in cases:
 name='expired'if c['kind']=='expired'else'no_tls'if c['kind']=='no_tls'else'postgres'
 requirements[c['id']]={'group':c['group'],'norm':'docs/d2/v2/OPERATIONAL_STORAGE.md;BUILD_RUN_CONFIG.md;DEV07 acceptance '+c['group'],'expected':c['expected']or c['kind'],'evidence':[name+'/RESULT.json',name+'/CLEANUP.json']+([]if c['kind'].startswith('operator_')else[name+'/cases/'+c['id']+'/stdout.txt',name+'/cases/'+c['id']+'/syscalls.txt'])}
requirements['A-locked-build']={'group':'A','norm':'BUILD_RUN_CONFIG.md §§1/2;DEV07 §12','expected':'exact pins clean locked build and complete actual test inventory','evidence':['logs/clean-locked-release.stdout.txt','logs/workspace-tests.stdout.txt']}
requirements['R-full-regression']={'group':'R','norm':'DEV07 §12','expected':'all accepted names/isolated cases/35+14rows/legacy counts preserved','evidence':['legacy/RESULT.json','OLD_35_ROWS.json','OLD_14_ROWS.json','s2-operator/RESULT.json']}
result={'status':'PROPOSED_REQUIRES_CHIEF_FREEZE','baseline':'06dd02ce55f27cd5c202ab285d6942adb286bc2a','source':git('rev-parse','HEAD'),'tree':git('rev-parse','HEAD^{tree}'),'default_inventory':re.findall(r'^(\S+): test$',a.default_inventory.read_text(),re.M),'feature_inventory':re.findall(r'^(\S+): test$',a.feature_inventory.read_text(),re.M),'requirements':requirements,'requirement_ids':sorted(requirements),'artifact_paths':expected(repo)}
assert {v['group']for v in requirements.values()}==set('ABCDEFGHIJKLMNOPQR');a.output.write_text(json.dumps(result,indent=2)+'\n');print('PROPOSAL_ONLY_NOT_A_FROZEN_CONTROL')
