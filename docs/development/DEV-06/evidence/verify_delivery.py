"""Read-only verification of separately published exact-X evidence blobs."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
from privacy import fixture_patterns,inspect

HERE='docs/development/DEV-06/evidence/'
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--repo',type=Path,required=True)
p.add_argument('--output',type=Path,required=True)
p.add_argument('--source-sha',required=True)
p.add_argument('--delivery-sha',required=True)
a=p.parse_args()
def git(*args):return subprocess.check_output(['git','-C',str(a.repo.resolve()),*args])
patterns=fixture_patterns(a.repo.resolve()/'docs/development/DEV-06/fixtures/secret_cases.json')
allow=json.loads(git('show',a.source_sha+':'+HERE+'artifact_paths.json'))['final_paths']
changed=git('diff','--name-only',a.source_sha,a.delivery_sha).decode().splitlines()
assert set(changed)<=set(allow),'non-report source change in evidence delivery'
result=json.loads((a.output/'RESULT.json').read_bytes())
assert result['source_sha']==a.source_sha and result['source_tree']==git('rev-parse',a.source_sha+'^{tree}').decode().strip()
assert result['status']=='S5_DEV06_ENGINEERING_CHECKS_COMPLETE'
for path in allow:
 relative=path.removeprefix(HERE+'final/')
 assert relative!=path
 data=(a.output/relative).read_bytes();inspect(data,patterns)
 assert git('show',a.delivery_sha+':'+path)==data,'published artifact differs'
 if relative!='RESULT.json':assert hashlib.sha256(data).hexdigest()==result['output_hashes'][relative]
print(json.dumps({'status':'PUBLISHED_BLOBS_VERIFIED','source_sha':a.source_sha,'delivery_sha':a.delivery_sha,'artifacts':len(allow)}))
