"""Read-only proposal from reviewed source/inventories; Chief alone freezes control."""
import argparse,hashlib,json,re,subprocess
from pathlib import Path
from inventory import expected
p=argparse.ArgumentParser(description=__doc__)
for name in ('repo','default-inventory','feature-inventory','output'):p.add_argument('--'+name,type=Path,required=True)
a=p.parse_args();repo=a.repo.resolve();git=lambda *args:subprocess.check_output(['git','-C',str(repo),*args]).decode().strip()
assert not a.output.exists();requirements=__import__('plan').definitions(repo)
result={'status':'PROPOSED_REQUIRES_CHIEF_FREEZE','baseline':'06dd02ce55f27cd5c202ab285d6942adb286bc2a','source':git('rev-parse','HEAD'),'tree':git('rev-parse','HEAD^{tree}'),'default_inventory':re.findall(r'^(\S+): test$',a.default_inventory.read_text(),re.M),'feature_inventory':re.findall(r'^(\S+): test$',a.feature_inventory.read_text(),re.M),'requirements':requirements,'requirement_ids':sorted(requirements),'artifact_paths':expected(repo)}
from receipts import program_hashes
result['program_sha256']=program_hashes(repo)

import sys
sys.path.insert(0,str(repo/'docs/development/DEV-07/CORRECTION-R1/qualification'))
from r1_inventory import definitions as r1_definitions,historical_inventory
result['r1_requirements']=r1_definitions(repo)
result['historical_dev07_inventory']=historical_inventory(repo)
sys.path.insert(0,str(repo/'docs/development/DEV-07/CORRECTION-R2/qualification'))
from r2_inventory import definitions as r2_definitions,historical_inventory as r2_historical,column_definitions,historical_r2_inventory
result['r2_admission_requirements']=r2_definitions(repo)
result['historical_R1_inventory']=r2_historical(repo)
result['column_budget_requirements']=column_definitions(repo)
result['historical_R2_inventory']=historical_r2_inventory(repo)
result['workflow_sha256']=hashlib.sha256((repo/'.github/workflows/dev07-qualification.yml').read_bytes()).hexdigest()
assert {v['group']for v in requirements.values()}==set('ABCDEFGHIJKLMNOPQR');a.output.write_text(json.dumps(result,indent=2)+'\n');print('PROPOSAL_ONLY_NOT_A_FROZEN_CONTROL')
