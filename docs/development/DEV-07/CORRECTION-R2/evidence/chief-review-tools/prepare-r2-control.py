"""Freeze an already integrated, clean R2 source; never runs qualification itself."""
import argparse,hashlib,json,os,subprocess,sys
from pathlib import Path
sys.dont_write_bytecode=True
p=argparse.ArgumentParser(description=__doc__)
for name in ('repo','control-repo','default-inventory','feature-inventory','proposal'):p.add_argument('--'+name,type=Path,required=True)
for name in ('source','previous-control'):p.add_argument('--'+name,required=True)
p.add_argument('--approved-workflow-change',action='store_true')
a=p.parse_args();repo=a.repo.resolve();control=a.control_repo.resolve()
# Trust only this verified clone in descendant read-only Git queries.
config_count=int(os.environ.get('GIT_CONFIG_COUNT','0'))
os.environ['GIT_CONFIG_KEY_'+str(config_count)]='safe.directory';os.environ['GIT_CONFIG_VALUE_'+str(config_count)]=repo.as_posix();os.environ['GIT_CONFIG_COUNT']=str(config_count+1)
def git(folder,*args):return subprocess.check_output(['git','-c','safe.directory='+str(folder).replace('\\','/'),'-C',str(folder),*args])
def sha(b):return hashlib.sha256(b).hexdigest()
assert not a.proposal.exists(), 'Never overwrite a prior frozen proposal'
assert git(repo,'rev-parse','HEAD').decode().strip()==a.source
tree=git(repo,'rev-parse','HEAD^{tree}').decode().strip()
assert not git(repo,'status','--porcelain') and not git(control,'status','--porcelain')
assert git(control,'rev-parse','HEAD').decode().strip()==a.previous_control
binding_path='docs/development/DEV-07/qualification/control_binding.json'
assert not git(repo,'ls-tree','-r','--name-only',a.source,'--',binding_path)
q=repo/'docs/development/DEV-07/qualification'
subprocess.run([sys.executable,str(q/'freeze_proposal.py'),'--repo',str(repo),'--default-inventory',str(a.default_inventory.resolve()),'--feature-inventory',str(a.feature_inventory.resolve()),'--output',str(a.proposal.resolve())],env=dict(os.environ,PYTHONDONTWRITEBYTECODE='1'),check=True)
b=json.loads(a.proposal.read_bytes());assert b['source']==a.source and b['tree']==tree
assert b['r2_admission_requirements'] and b['r1_requirements'] and len(b['requirements'])==68
assert len(b['historical_dev07_inventory']['ordinary'])==281 and len(b['historical_dev07_inventory']['ignored'])==8
assert len(b['artifact_paths'])==len(set(b['artifact_paths']))
for path,digest in b['program_sha256'].items():assert sha(git(repo,'show',a.source+':'+path))==digest, path
workflow='.github/workflows/dev07-qualification.yml'
assert sha(git(repo,'show',a.source+':'+workflow))==b['workflow_sha256']
source_workflow=git(repo,'show',a.source+':'+workflow)
workflow_changed=git(control,'show',a.previous_control+':'+workflow)!=source_workflow
if workflow_changed:
 assert a.approved_workflow_change and git(repo,'ls-tree','--name-only',a.source,'--','docs/development/DEV-07/CORRECTION-R2/QUALIFICATION_LAUNCH_DISPOSITION.md'),'Workflow change needs a concrete recorded review'
 (control/workflow).write_bytes(source_workflow)
b.update(status='FROZEN_FOR_SINGLE_QUALIFICATION',approval='Chief exact R2 freeze under owner/Main Auditor directive62093/62094 and implementation authorization; full actual qualification required, no independent PASS or merge authority',historical_source='cc43428ff1c55999766e86fcdd38be54cc31920c',historical_control='d3d4ac1adb492ea5fdf1528d1a23d94368427f51')
target=control/binding_path;target.write_bytes((json.dumps(b,indent=2)+'\n').encode())
approval={'status':'CHIEF_APPROVED_DEV07_R2_EXACT_SOURCE_QUALIFICATION','source':a.source,'tree':tree,'previous_control':a.previous_control,'binding_sha256':sha(target.read_bytes()),'workflow_sha256':b['workflow_sha256'],'program_files':len(b['program_sha256']),'artifact_paths':len(b['artifact_paths']),'original_requirements':len(b['requirements']),'R1_rows':len(b['r1_requirements']),'R2_rows':len(b['r2_admission_requirements']),'default_inventory':len(b['default_inventory']),'feature_inventory':len(b['feature_inventory']),'recorded_workflow_trigger_change':workflow_changed,'independent_audit_verdict':False,'merge_authorized':False,'reason':'Addressed production composition and consumed qualification inputs changed; exact source-pinned full replay mandatory'}
(control/'docs/development/DEV-07/CORRECTION-R2').mkdir(parents=True,exist_ok=True)
(control/'docs/development/DEV-07/CORRECTION-R2/CONTROL_APPROVAL.json').write_bytes((json.dumps(approval,indent=2)+'\n').encode())
print(json.dumps(approval))
