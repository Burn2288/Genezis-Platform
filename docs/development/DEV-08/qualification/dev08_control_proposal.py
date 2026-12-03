"""New source-bound control proposal; never authorize or execute qualification."""
import argparse,copy,json,re
from collections import Counter
from pathlib import Path
import sys;sys.dont_write_bytecode=True
from dev08_common import *
def propose(repo,source,default,feature,default_ignored,feature_ignored):
 b=baseline(repo);tree=source_tree(repo,source);old=json.loads((repo/b['control_path']).read_bytes())
 assert Counter(feature_ignored)==Counter(b['isolated_names'])and not(Counter(default_ignored)-Counter(b['isolated_names'])),'OWNER_CFG_ALIGNMENT_REQUIRED_FOR_LEGACY_ISOLATED_NAMES'
 assert not(Counter(b['ordinary'])-(Counter(default)-Counter(default_ignored)))
 extra=sorted(((Counter(feature)-Counter(feature_ignored))-(Counter(default)-Counter(default_ignored))).elements())
 # New real integration target has an explicit separate cfg; old isolated names stay exact.
 child=copy.deepcopy(old);child.update(status='PROPOSED_REQUIRES_CHIEF_FREEZE',source=source,tree=tree,default_inventory=default,feature_inventory=feature,program_sha256=old_pins(repo,source),approval={'kind':'NEW_DEV08_FREEZE_REQUIRED','historical_approval_not_reused':True})
 artifacts=old_module(repo,'dev08_old_inventory','inventory.py').expected(repo);assert artifacts==old['artifact_paths'];child['artifact_paths']=artifacts
 from dev08_native_facts import cases as native_cases
 from dev08_inventory import full_paths,definitions
 criteria=json.loads((repo/DEV08/'fixtures/S5_QUALIFICATION_DESIGN.json').read_bytes())['cases'];assert [c['group']for c in criteria]==list('ABCDEFGHIJKLMNOP')
 native=[c['id']for c in native_cases(repo)]
 outputs=full_paths(repo,artifacts,extra)
 return dict(status='PROPOSED_REQUIRES_CHIEF_FREEZE',source=source,tree=tree,baseline=BASE,regression_binding=child,old_program_sha256=b['program_sha256'],new_program_sha256=new_pins(repo,source),native_case_ids=native,native_tamper_controls=native_tamper_controls(),default_ignored=default_ignored,feature_ignored=feature_ignored,feature_only_ordinary=extra,requirement_ids=[c['id']for c in criteria],artifact_paths=sorted(outputs),native_build_cfg='dev08_real_qualification',native_feature='dev07-isolated-harness',requirements=definitions(repo),qualification_authority='Chief external exact-source freeze required',production_ready=False,achieved_level='NONE')
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','default-inventory','feature-inventory','default-ignored','feature-ignored','output'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--source',required=True);a=p.parse_args();assert not a.output.exists()
 parse=lambda path:re.findall(r'^(\S+): test$',path.read_text(),re.M)
 result=propose(a.repo.resolve(),a.source,parse(a.default_inventory),parse(a.feature_inventory),parse(a.default_ignored),parse(a.feature_ignored));a.output.write_text(json.dumps(result,indent=2)+'\n');print('DEV08_PROPOSAL_ONLY_NO_EXECUTION')
