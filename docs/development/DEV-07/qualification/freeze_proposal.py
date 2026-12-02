"""Read-only proposal from reviewed source/inventories; Chief alone freezes control."""
import argparse,hashlib,json,re,subprocess
from pathlib import Path
from inventory import expected
p=argparse.ArgumentParser(description=__doc__)
for name in ('repo','default-inventory','feature-inventory','output'):p.add_argument('--'+name,type=Path,required=True)
a=p.parse_args();repo=a.repo.resolve();git=lambda *args:subprocess.check_output(['git','-C',str(repo),*args]).decode().strip()
assert not a.output.exists();requirements=__import__('plan').definitions(repo)
result={'status':'PROPOSED_REQUIRES_CHIEF_FREEZE','baseline':'06dd02ce55f27cd5c202ab285d6942adb286bc2a','source':git('rev-parse','HEAD'),'tree':git('rev-parse','HEAD^{tree}'),'default_inventory':re.findall(r'^(\S+): test$',a.default_inventory.read_text(),re.M),'feature_inventory':re.findall(r'^(\S+): test$',a.feature_inventory.read_text(),re.M),'requirements':requirements,'requirement_ids':sorted(requirements),'artifact_paths':expected(repo)}
result['program_sha256']={str(p.relative_to(repo)):hashlib.sha256(p.read_bytes()).hexdigest()for folder in ('qualification','fixtures')for p in sorted((repo/'docs/development/DEV-07'/folder).rglob('*'))if p.is_file()and '__pycache__'not in p.parts}
result['program_sha256']['crates/runtime/tests/dev07_postgres_real.rs']=hashlib.sha256((repo/'crates/runtime/tests/dev07_postgres_real.rs').read_bytes()).hexdigest()
result['workflow_sha256']=hashlib.sha256((repo/'.github/workflows/dev07-qualification.yml').read_bytes()).hexdigest()
assert {v['group']for v in requirements.values()}==set('ABCDEFGHIJKLMNOPQR');a.output.write_text(json.dumps(result,indent=2)+'\n');print('PROPOSAL_ONLY_NOT_A_FROZEN_CONTROL')
