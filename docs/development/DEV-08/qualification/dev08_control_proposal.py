"""New source-bound control proposal; never authorize or execute qualification."""
import argparse,copy,json,re
from collections import Counter
from pathlib import Path
from dev08_common import *
def propose(repo,source,default,feature):
 b=baseline(repo);tree=source_tree(repo,source);old=json.loads((repo/b['control_path']).read_bytes())
 assert not(Counter(b['ordinary'])-Counter(default))
 # New real integration target has an explicit separate cfg; old isolated names stay exact.
 child=copy.deepcopy(old);child.update(status='PROPOSED_REQUIRES_CHIEF_FREEZE',source=source,tree=tree,default_inventory=default,feature_inventory=feature,program_sha256=old_pins(repo,source),approval={'kind':'NEW_DEV08_FREEZE_REQUIRED','historical_approval_not_reused':True})
 artifacts=old_module(repo,'dev08_old_inventory','inventory.py').expected(repo);assert artifacts==old['artifact_paths'];child['artifact_paths']=artifacts
 cases=json.loads((repo/DEV08/'fixtures/S5_QUALIFICATION_DESIGN.json').read_bytes())['cases'];assert [c['group']for c in cases]==list('ABCDEFGHIJKLMNOP')
 native=[c['id']for c in cases if c['group']not in ('A','P')]
 outputs=['RESULT.json','REQUIREMENTS_RESULTS.json','CLEANUP.json','commands.json','logs/native-build.stdout.txt','logs/native-build.stderr.txt']
 outputs+=['regression/'+p for p in artifacts]
 outputs+=['native/'+id+'/'+file for id in native for file in ('stdout.txt','stderr.txt','syscalls.txt','before.json','after.json','FACTS.json')]
 return dict(status='PROPOSED_REQUIRES_CHIEF_FREEZE',source=source,tree=tree,baseline=BASE,regression_binding=child,old_program_sha256=b['program_sha256'],new_program_sha256=new_pins(repo,source),native_case_ids=native,requirement_ids=[c['id']for c in cases],artifact_paths=sorted(outputs),native_build_cfg='dev08_real_qualification',native_feature='dev07-isolated-harness',qualification_authority='Chief external exact-source freeze required',production_ready=False,achieved_level='NONE')
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','default-inventory','feature-inventory','output'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--source',required=True);a=p.parse_args();assert not a.output.exists()
 parse=lambda path:re.findall(r'^(\S+): test$',path.read_text(),re.M)
 result=propose(a.repo.resolve(),a.source,parse(a.default_inventory),parse(a.feature_inventory));a.output.write_text(json.dumps(result,indent=2)+'\n');print('DEV08_PROPOSAL_ONLY_NO_EXECUTION')
