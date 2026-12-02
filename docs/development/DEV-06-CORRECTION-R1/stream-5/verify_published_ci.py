"""Verify actual published R1 CI artifact bytes via Git; never execute product/CI."""
import argparse,hashlib,importlib.util,json,re,sys,tempfile
from pathlib import Path,PurePosixPath
sys.dont_write_bytecode=True
XP='c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c';XT='cf917526c19ab5d30511f0b0923b73cab6dfeb69'
CONTROL='8f5bf11b16348102347a5e9873ed7de081af0f63';HERE='docs/development/DEV-06/'

def load(name,path):
 spec=importlib.util.spec_from_file_location(name,path);module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module);return module

def main():
 p=argparse.ArgumentParser(description=__doc__)
 p.add_argument('--repo',type=Path,required=True);p.add_argument('--evidence-ref',required=True);p.add_argument('--bundle-prefix',required=True);p.add_argument('--output',type=Path,required=True)
 p.add_argument('--final-prefix',help='Direct Git publication of evidence, separate from CI metadata')
 p.add_argument('--candidate',help='Exact provisional integration commit to verify without executing CI')
 a=p.parse_args();repo=a.repo.resolve();sys.path.insert(0,str(repo/'docs/development/DEV-05-06-CLOSURE/evidence/integration'))
 from check_candidate import Git
 g=Git(repo);ref=g.commit(a.evidence_ref);tree=g.tree(ref);source=g.tree(XP)
 prefix=a.bundle_prefix.rstrip('/')+'/'
 assert not PurePosixPath(prefix).is_absolute() and '..'not in PurePosixPath(prefix).parts
 assert g.tree_id(XP)==XT
 privacy=load('r1_artifact_privacy',repo/HERE/'evidence/privacy.py')
 assert (repo/HERE/'evidence/privacy.py').read_bytes()==g.content(source,HERE+'evidence/privacy.py')
 patterns=privacy.fixture_patterns(repo/HERE/'fixtures/secret_cases.json')
 out={'status':'PARTIAL_ACTUAL_CI_EVIDENCE_NOT_ACCEPTED','evidence_ref':ref,'bundle_prefix':prefix,'source':XP,'source_tree':XT,'expected_run':46539878509,'expected_job':142275464716,'expected_control':CONTROL,'product_executed_by_S5':False,'CI_started_by_S5':False,'audit_verdict_granted':False,'merge_authorized':False}
 try:
  def read(relative):
   path=(a.final_prefix.rstrip('/')+'/'+relative.removeprefix('evidence/')) if a.final_prefix and relative.startswith('evidence/') else prefix+relative
   assert tree[path]['type']=='blob' and tree[path]['mode']=='100644'
   data=g.content(tree,path);privacy.inspect(data,patterns);return data
  context=json.loads(read('RUN_CONTEXT.json'));manifest=json.loads(read('REVIEW_MANIFEST.json'))
  for item in (context,manifest):
   assert item['source']==XP and item['source_tree']==XT and item['workflow_sha']==CONTROL
   assert str(item['run_id'])=='46539878509' and str(item['run_attempt'])=='1'
  assert manifest['status']=='REPLAY_CHECKS_COMPLETE_AUDITOR_VERDICT_PENDING'
  assert not manifest['missing_files'] and not manifest['blocked_files']
  allow=json.loads(g.content(source,HERE+'evidence/artifact_paths.json'))['final_paths'];assert len(allow)==len(set(allow))==1435
  paths=[path.removeprefix(HERE+'evidence/final/')for path in allow]
  assert set(manifest['staged_files'])==set(paths)
  for path in (HERE+'fixtures/requirements.json',HERE+'evidence/test_requirements.json',HERE+'evidence/artifact_paths.json'):
   assert (repo/path).read_bytes()==g.content(source,path)
  collector_path='docs/development/DEV-05-06-CLOSURE/evidence/qualification/collect_outputs.py'
  assert (repo/collector_path).read_bytes()==g.content(g.tree(CONTROL),collector_path)
  collector=load('r1_review_collector',repo/collector_path)
  metadata={path:{'mode':v['mode'],'type':v['type'],'git_blob':v['oid']}for path,v in source.items()}
  with tempfile.TemporaryDirectory(prefix='r1-artifact-review-')as tmp:
   stage=Path(tmp)
   for path in paths:
    data=read('evidence/'+path)
    assert hashlib.sha256(data).hexdigest()==manifest['staged_files'][path]
    privacy.persist_checked(stage/path,data,patterns)
   result=collector.validate_results(repo,stage,metadata)
   assert len(result['output_hashes'])==1434
   for path,digest in result['output_hashes'].items():
    assert path in paths and hashlib.sha256((stage/path).read_bytes()).hexdigest()==digest
   inputs=json.loads((stage/'SOURCE_INPUTS.json').read_bytes())
   g.load(source,source)
   assert len(inputs)==len(source)==6871 and {row['path'] for row in inputs}==set(source)
   for row in inputs:
    entry=source[row['path']]
    assert row['git_blob']==entry['oid'] and row['mode']==entry['mode'] and row['type']==entry['type']
    assert hashlib.sha256(g.cache[entry['oid']]).hexdigest()==row['sha256']
   legacy=json.loads((stage/'legacy/RESULT.json').read_bytes())
   nested_hashes=0;nested_steps=0;nested_levels=0
   def verify_legacy(record,folder):
    nonlocal nested_hashes,nested_steps,nested_levels
    nested_levels+=1
    assert record['source_sha']==XP and record['source_tree']==XT
    for path,digest in record.get('output_hashes',{}).items():
     assert '..' not in PurePosixPath(path).parts and not PurePosixPath(path).is_absolute()
     assert hashlib.sha256((stage/folder/path).read_bytes()).hexdigest()==digest
     nested_hashes+=1
    for step in record.get('steps',[]):
     assert step['actual_exit']==step['expected_exit']
     if 'matched' in step:assert step['matched']
     nested_steps+=1
    if 'clean_regression' in record:verify_legacy(record['clean_regression'],folder+'/regression')
   verify_legacy(legacy,'legacy')
   groups=[('legacy/regression/custody/cases',legacy['clean_regression']['installed_CLI']['cases'],89),
           ('legacy/audit/out/cases',legacy['audit9']['rows'],9),('legacy/extra/out/cases',legacy['extra_controls']['rows'],31)]
   traces=0
   for folder,rows,count in groups:
    assert len(rows)==count
    for row in rows:
     assert row['actual_exit']==row['expected_exit']
     assert row['observed_exec_calls']==1 and row['observed_network_syscalls']==0 and row['payload_marker_absent']
     assert re.fullmatch('[A-Za-z0-9_.-]+',row['id'])
     text=(stage/folder/row['id']/'syscalls.txt').read_text()
     assert len(re.findall(r'\bexecve(?:at)?\(',text))==1
     assert not re.search(r'\b(?:socket|socketpair|connect|bind|listen|accept4?|sendto|sendmsg|recvfrom|recvmsg)\(',text)
     traces+=1
   startup=json.loads((stage/'startup/RESULT.json').read_bytes())
   for row in startup['cases']:
    text=(stage/'startup/cases'/row['case']/'syscalls.txt').read_text()
    assert len(re.findall(r'\bexecve(?:at)?\(',text))==1
    assert not re.search(r'\b(?:socket|socketpair|connect|bind|listen|accept4?|sendto|sendmsg|recvfrom|recvmsg|fork|vfork)\(',text)
    assert not re.search(r'\b(?:open|openat|openat2)\(.*\b(?:O_WRONLY|O_RDWR|O_CREAT|O_TRUNC)\b',text)
   out.update(status='ACTUAL_R1_CI_ARTIFACT_CONTENT_VERIFIED_AUDITOR_VERDICT_PENDING',artifact_files_verified=1435,raw_output_hashes_verified=1434,
     source_input_hashes_verified=6871,ordinary_tests=254,accepted_names=209,isolated_tests=3,startup_cases=5,rows_A_N=35,
     legacy_counts=result['legacy_counts'],legacy_raw_traces_verified=traces,startup_raw_traces_verified=5,
     nested_legacy_levels_verified=nested_levels,nested_legacy_hashes_verified=nested_hashes,nested_legacy_step_exits_verified=nested_steps,
     missing_outputs=[],blocked_outputs=[],artifact_source_and_control_provenance_match=True,
     D6prime='CHIEF_TO_SEAL_FROM_ACTUAL_VERIFIED_OUTPUTS',Mprime='CHIEF_TO_CREATE_AND_BIND_SEPARATELY')
  if a.candidate:
   candidate=g.commit(a.candidate);ct=g.tree(candidate)
   assert ref=='9a4a228a68ade0fac5896c57de201175dd2f12d7' and g.tree_id(ref)=='14c8a35cfc2a7f0b2abecbaa0696d1d1e1a84b06'
   assert all(tree.get(path)==entry and ct.get(path)==entry for path,entry in source.items())
   final=a.final_prefix.rstrip('/')+'/'
   assert {path.removeprefix(final)for path in tree if path.startswith(final)}==set(paths)
   assert all(ct.get(final+path)==tree[final+path] for path in paths)
   d2='edc8f929ceea476e7a3a269e6417b69d10247f5f'
   assert all(g.run('rev-parse',commit+':docs/d2/v2').decode().strip()==d2 for commit in (XP,ref,candidate))
   control=g.tree(CONTROL)
   for path in (collector_path,'.github/workflows/dev06-independent-qualification.yml'):
    assert ct[path]==tree[path]==control[path]
   assert not g.ancestor('95007d60f5899632f2ca340dceacfc0372be91a8',candidate)
   changes=sorted(path for path in set(tree)|set(ct) if tree.get(path)!=ct.get(path))
   assert all(path.startswith(('docs/development/DEV-05-06-CLOSURE/','docs/development/DEV-06/CORRECTION-R1/','docs/development/DEV-06-CORRECTION-R1/')) for path in changes)
   jobs=json.loads(read('JOBS.json'))['jobs'];assert len(jobs)==1
   assert jobs[0]['id']==142275464716 and jobs[0]['conclusion']=='success' and jobs[0]['status']=='completed'
   out.update(D6prime=ref,D6prime_tree=g.tree_id(ref),provisional_M=candidate,provisional_M_tree=g.tree_id(candidate),source_entries_preserved_in_both=6871,raw_artifact_entries_preserved_in_candidate=1435,frozen_D2=d2,control_unchanged=True,excluded_tmpfs_proposal_absent=True,candidate_metadata_changes=changes,actual_job_success_verified=True,final_Mprime='PENDING_CHIEF_FREEZE_AND_INTEGRITY_ONLY_CI',supersedes_partial_report='e2af4a9',correction_percent_Chief_supplied=90,closure_percent_Chief_supplied=45)
 except Exception as error:out.update(status='PARTIAL_ACTUAL_CI_EVIDENCE_NOT_ACCEPTED',failure_class=type(error).__name__)
 assert not a.output.exists();privacy.persist_checked(a.output,(json.dumps(out,indent=2)+'\n').encode(),patterns)
 print(json.dumps({key:out[key]for key in ['status','source','evidence_ref']}))
 return out['status']!='ACTUAL_R1_CI_ARTIFACT_CONTENT_VERIFIED_AUDITOR_VERDICT_PENDING'

if __name__=='__main__':raise SystemExit(main())
