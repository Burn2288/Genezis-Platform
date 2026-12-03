"""Read-only remote frozen-ref and external control identity verification."""
import argparse,json,re
from pathlib import Path
from git_evidence import git,entries
from current_roles import roles
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--source',required=True);p.add_argument('--control',required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
assert all(re.fullmatch('[0-9a-f]{40}',x)for x in [a.source,a.control])and not a.output.exists()
expected={'main':'e235e7c64d75cbc8a2023b845ddb889b8168989c','dev/dev-08-source-c1':'e8a22ce080bfe4d1b26ee39d0d0433a7d3e2fbf8','dev/dev-08-delivery':'70a01699765f7bbe3175d11499cdeaba8924389f','dev/dev-08-handoff':'3bc87d5bd23a82f466fd85f2f1be389467006e9e','auditor/dev08-approved-qualification':'b09fdcea2bfed220e4d510d78b06457707618b80','dev/dev-09-source':a.source,'auditor/dev09-approved-qualification':a.control}
role=roles();assert a.source==role['source']and a.control==role['control']
expected['dev/dev-09-source']='163c019e7a5b8f467957d0b7fc6596b963ecab3c'
expected['auditor/dev09-approved-qualification']='56b1fa0332e79e798336cbc7a0f0ddc562e2a5f5'
expected['dev/dev-09-source-c2']='184a89c53557f676407c2e6328dbc9571a63876e'
expected['auditor/dev09-approved-qualification-c2']='c91b277c85c2606f9d9c3035f0b6f8fc70bf79ca'
expected[role['source_ref']]=a.source;expected[role['control_ref']]=a.control
full={'refs/heads/'+k:v for k,v in expected.items()};observed={}
for line in git('ls-remote','--heads','origin',*full).decode().splitlines():
    oid,ref=line.split();observed[ref]=oid
assert observed==full,'REMOTE_REF_BINDING_MISMATCH'
source=entries(a.source);control=entries(a.control)
assert all(control.get(k)==v for k,v in source.items())
allowed={'docs/development/DEV-09/qualification/control_binding.json','docs/development/DEV-09/control/APPROVAL.json'}
if role.get('qualification_mode')=='RETAINED_READONLY':
 allowed={'docs/development/DEV-09/qualification/completion_control.json','docs/development/DEV-09/control/APPROVAL.json'}
assert set(control)-set(source)==allowed
for path in allowed:assert control[path][:2]==('100644','blob')
assert git('rev-parse',a.source+':docs/d2/v2').decode().strip()=='edc8f929ceea476e7a3a269e6417b69d10247f5f'
proof={'status':'REMOTE_MAIN_FROZEN_DEV08_AND_EXACT_DEV09_ROLES_VERIFIED','source':a.source,'source_tree':git('rev-parse',a.source+'^{tree}').decode().strip(),'control':a.control,'control_tree':git('rev-parse',a.control+'^{tree}').decode().strip(),'remote_refs':observed,'main_unchanged':True,'frozen_DEV08_refs_unchanged':True,'frozen_D2_preserved':True,'all_source_entries_preserved_in_control':True,'control_additions':sorted(allowed),'product_tests_reexecuted':False,'independent_audit':False,'production_ready':False,'achieved_level':'NONE'}
a.output.parent.mkdir(exist_ok=True,parents=True);a.output.write_text(json.dumps(proof,indent=2)+'\n');print(json.dumps(proof))
