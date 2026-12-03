"""Verify exact published source/control/delivery and unchanged main before handoff."""
import datetime,json,subprocess
from pathlib import Path
repo=Path('.dev08-checkout').resolve();root=Path('.ci8');proof=json.loads((root/'DELIVERY_APPLICABILITY.json').read_bytes())
def git(*a):return subprocess.check_output(['git','-c','safe.directory='+repo.as_posix(),'-C',str(repo),*a])
expected={'refs/heads/main':'e235e7c64d75cbc8a2023b845ddb889b8168989c','refs/heads/dev/dev-08-source-c1':proof['source'],'refs/heads/dev/dev-08-delivery':proof['delivery'],'refs/heads/auditor/dev08-approved-qualification':proof['control']}
actual={line.split()[1]:line.split()[0]for line in git('ls-remote','origin',*expected).decode().splitlines()};assert actual==expected,(actual,expected)
d2='edc8f929ceea476e7a3a269e6417b69d10247f5f';trees={}
for name,sha in actual.items():
 assert git('rev-parse',sha+':docs/d2/v2').decode().strip()==d2
 trees[name]=git('rev-parse',sha+'^{tree}').decode().strip()
assert trees['refs/heads/dev/dev-08-source-c1']==proof['source_tree']and trees['refs/heads/dev/dev-08-delivery']==proof['delivery_tree']
receipt=dict(status='EXACT_PUBLIC_SOURCE_CONTROL_DELIVERY_AND_MAIN_VERIFIED',observed_UTC=datetime.datetime.now(datetime.timezone.utc).isoformat(),main_unchanged=True,frozen_D2_preserved=True,frozen_D2=d2,remote_refs=actual,remote_object_trees=trees,verification='Remote refs exact SHA plus local canonical Git object tree/content identity; no main mutation')
(root/'MAIN_AND_REFS.json').write_text(json.dumps(receipt,indent=2)+'\n',encoding='utf-8');print(json.dumps(receipt))
