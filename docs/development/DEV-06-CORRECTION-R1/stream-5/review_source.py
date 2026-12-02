"""Engineering integration review; no product execution, CI dispatch or audit verdict."""
import argparse,hashlib,importlib.util,json,re,subprocess,sys
from pathlib import Path
sys.dont_write_bytecode=True
X='ec2534650b3b61b9c6fa7c281153ac7987bee980'
XP='c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c'
XT='cf917526c19ab5d30511f0b0923b73cab6dfeb69'
CONTROL='8f5bf11b16348102347a5e9873ed7de081af0f63'
TEST='crates/runtime/src/secret_resolver/linux/tests.rs'
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--repo',type=Path,required=True);p.add_argument('--integration',required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
repo=a.repo.resolve();sys.path.insert(0,str(repo/'docs/development/DEV-05-06-CLOSURE/evidence/integration'))
from check_candidate import Git
g=Git(repo);ref=g.commit(a.integration);before=g.tree(X);after=g.tree(XP);tree=g.tree(ref)
assert g.tree_id(XP)==XT and set(before)==set(after) and len(after)==6871
changed=[path for path in before if before[path]!=after[path]];assert changed==[TEST]
assert before[TEST]['oid']=='b88766045d4232c8eaf79beb99513ca66068f317' and after[TEST]['oid']=='1cb33fdd673f93fdf90ac1aa921851f942ce72f5'
assert after[TEST]['mode']==before[TEST]['mode']=='100644'
assert all(tree.get(path)==entry for path,entry in after.items())
assert g.content(before,'crates/runtime/src/secret_resolver/linux.rs')==g.content(after,'crates/runtime/src/secret_resolver/linux.rs')
D2='edc8f929ceea476e7a3a269e6417b69d10247f5f';assert g.run('rev-parse',XP+':docs/d2/v2').decode().strip()==D2
for old,expected in [(X,'c7b66b4970b93c7e907778cf18e05d4d1dd427c1'),('88bbec838000f2a39eebfb95d84ad554b3348327','2933bf22ee78f572cae42579d263d5e9de3740a7'),('4c3f0cfe2bc5d3f4eca2a25d5696fc051088b96d','6e463651be01d19db030affff3b3eef8b977489a')]:assert g.tree_id(old)==expected
workflow='.github/workflows/dev06-independent-qualification.yml';collector='docs/development/DEV-05-06-CLOSURE/evidence/qualification/collect_outputs.py'
control=g.tree(CONTROL);assert tree[workflow]==control[workflow] and tree[collector]==control[collector]
wf=g.content(control,workflow).decode();assert XP in wf and XT in wf and 'TMPDIR'not in wf and '/dev/shm'not in wf
assert not g.ancestor('95007d60f5899632f2ca340dceacfc0372be91a8',ref)
assert not any('tmpdir-preflight/'in path for path in tree)
guard=repo/'docs/development/DEV-06/evidence/privacy.py';assert guard.read_bytes()==g.content(after,'docs/development/DEV-06/evidence/privacy.py')
spec=importlib.util.spec_from_file_location('r1_privacy',guard);privacy=importlib.util.module_from_spec(spec);spec.loader.exec_module(privacy)
patterns=privacy.fixture_patterns(repo/'docs/development/DEV-06/fixtures/secret_cases.json')
prefix='docs/development/DEV-06-CORRECTION-R1/stream-3/'
s3=json.loads(g.content(tree,prefix+'HANDOFF.json'))
assert s3['source']==XP and s3['source_tree']==XT and s3['targeted_runs']==30 and s3['targeted_failed']==0 and s3['resolver_tests_passed']==12
for path,digest in s3['artifact_sha256'].items():
 data=g.content(tree,prefix+path)
 if path.endswith(('.stdout','.stderr')):privacy.inspect(data,patterns)
 assert hashlib.sha256(data).hexdigest()==digest
name=b'test secret_resolver::linux::tests::exact_service_custody_and_metadata_policy ... ok'
for i in range(1,31):assert name in g.content(tree,prefix+f'results/target-{i:02}.stdout')
assert b'12 passed; 0 failed' in g.content(tree,prefix+'results/resolver-component.stdout')
s2=json.loads(g.content(tree,'docs/development/DEV-06-CORRECTION-R1/stream-2/CONTROL_CHECKS.json'))
assert s2['control_source']['commit']==CONTROL and all(row['exit']==0 for row in s2['checks'])
for path,digest in s2['artifact_sha256'].items():assert hashlib.sha256(g.content(tree,'docs/development/DEV-06-CORRECTION-R1/stream-2/'+path)).hexdigest()==digest
out={'status':'SOURCE_AND_TARGETED_EVIDENCE_VERIFIED_FULL_CI_PENDING','engineering_role':'S5 participant review, not independent auditor or audit2','integration_commit':ref,'integration_tree':g.tree_id(ref),'source':XP,'source_tree':XT,'historical_X6':X,'source_entries':6871,'unchanged_entries':6870,'only_changed_path':TEST,'changed_before_blob':before[TEST]['oid'],'changed_after_blob':after[TEST]['oid'],'production_and_all_other_inputs_equal':True,'frozen_D2':D2,'source_legacy_runners_fixtures_locks_unchanged':True,'source_control':CONTROL,'control_workflow_collector_match':True,'targeted_runs_verified':30,'resolver_tests_verified':12,'S3_artifact_hashes_verified':len(s3['artifact_sha256']),'S2_evidence_hashes_verified':len(s2['artifact_sha256']),'excluded_proposal':{'commit':'95007d60f5899632f2ca340dceacfc0372be91a8','status':'EXCLUDED_BY_AUDITOR_INSTRUCTION_DEV06-AUD-F01','workflow_not_merged':True,'TMPDIR_or_tmpfs_workaround_absent':True},'actual_CI':{'run':46539878509,'job':142275464716,'status':'AWAITING_ACTUAL_RESULT','new_attempt_started_by_S5':False},'progress_Chief_supplied':{'DEV06_CORRECTION_R1':55,'closure':25},'D6prime':'PENDING_CHIEF_AFTER_SUCCESS','Mprime':'PENDING_CHIEF_AFTER_SUCCESS','audit_1_verdict_granted':False,'audit2_verdict_granted':False,'main_changed':False,'merge_authorized':False}
assert not a.output.exists();privacy.persist_checked(a.output,(json.dumps(out,indent=2)+'\n').encode(),patterns)
print(json.dumps({key:out[key]for key in ['status','source','source_tree','source_entries','unchanged_entries','S3_artifact_hashes_verified']}))
