"""Read exact qualified D and actual CI evidence; no tests/builds/CI execution."""
import argparse,hashlib,importlib.util,json,re,subprocess,sys,tempfile
from collections import Counter
from pathlib import Path
sys.dont_write_bytecode=True
X='5ea7d559705d36c132706d2bafbe35579a091a76';XT='b6c88b29f7a08f45c95902fd7b4b1ef78d8c1bc6'
D='79dbc24efb5321bbffeb9e4b58e61fab88e53a82';DT='443af156a49496721852a3edc6d7d2bdb525c640'
CONTROL='e915438dedcf5c5becef1385a6839e55740990c1';HERE='docs/development/DEV-06/';FINAL=HERE+'evidence/final/'
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--repo',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args();repo=a.repo.resolve();out=a.output.resolve()
def git(*args):return subprocess.check_output(['git','-C',str(repo),*args])
def tree(ref):
 entries={}
 for raw in git('ls-tree','-r','-z',ref).split(b'\0'):
  if raw:
   m,path=raw.split(b'\t');mode,kind,oid=m.decode().split();entries[path.decode()]={'mode':mode,'type':kind,'git_blob':oid}
 return entries
cache={}
def load(entries,names):
 ids=sorted({entries[name]['git_blob']for name in names}-cache.keys())
 for start in range(0,len(ids),128):
  part=ids[start:start+128];raw=subprocess.check_output(['git','-C',str(repo),'cat-file','--batch'],input=('\n'.join(part)+'\n').encode());pos=0
  for expected in part:
   end=raw.index(b'\n',pos);oid,kind,size=raw[pos:end].decode().split();size=int(size)
   assert oid==expected and kind=='blob';cache[oid]=raw[end+1:end+1+size];assert raw[end+1+size:end+2+size]==b'\n';pos=end+2+size
  assert pos==len(raw)
def read(entries,name):load(entries,[name]);return cache[entries[name]['git_blob']]
def module(name,path):
 spec=importlib.util.spec_from_file_location(name,path);obj=importlib.util.module_from_spec(spec);spec.loader.exec_module(obj);return obj
source=tree(X);delivery=tree(D);control=tree(CONTROL)
assert git('rev-parse',X+'^{tree}').decode().strip()==XT and git('rev-parse',D+'^{tree}').decode().strip()==DT
assert len(source)==6878 and len(delivery)==8615
assert all(delivery.get(path)==entry for path,entry in source.items())
allow=json.loads(read(source,HERE+'evidence/artifact_paths.json'))['final_paths'];assert len(allow)==len(set(allow))==1737
assert set(delivery)==set(source)|set(allow)and not set(source)&set(allow)
assert set(git('diff','--name-only',X,D).decode().splitlines())==set(allow)
assert delivery['AGENTS.md']==source['AGENTS.md']
for path in json.loads(read(source,HERE+'evidence/program_paths.json')):
 assert (repo/path).read_bytes()==read(source,path),'local qualification input differs from exact source'
sys.path.insert(0,str(repo/HERE/'evidence'));privacy=module('D_privacy',repo/HERE/'evidence/privacy.py');patterns=privacy.fixture_patterns(repo/HERE/'fixtures/secret_cases.json')
def persist(path,data):privacy.persist_checked(out/path,data,patterns)
metadata_jobs=json.loads((out/'ACTUAL_CI_JOBS.json').read_bytes())['jobs'];assert len(metadata_jobs)==1
job=metadata_jobs[0];assert job['id']==143431501317 and job['run_id']==46872915014 and(job['status'],job['conclusion'])==('completed','success')
for step in job['steps']:
 assert step['status']=='completed'
 assert step['conclusion']==('skipped'if step['number']in(9,10)else'success')
artifacts=json.loads((out/'ACTUAL_CI_ARTIFACTS.json').read_bytes())['artifacts'];assert len(artifacts)==1
artifact=artifacts[0];assert artifact['id']==15598732532 and artifact['digest']=='sha256:73adc2452977d7b163419e7bd5bb35ae90c83bb2b1421c843f194c6618c0b7da' and artifact['expired']is False
assert artifact['workflow_run']['id']==46872915014 and artifact['workflow_run']['head_sha']==CONTROL
console=(out/'ACTUAL_CI_CONSOLE.txt').read_bytes();privacy.inspect(console,patterns)
assert all(value.encode()in console for value in (X,XT,CONTROL,'REPLAY_CHECKS_COMPLETE_AUDITOR_VERDICT_PENDING','S5_DEV06_ENGINEERING_CHECKS_COMPLETE','Artifact ID 15598732532'))
load(source,source);load(delivery,allow)
matrix=[]
for path in sorted(source):matrix.append({'path':path,'role':'qualified_source',**source[path],'sha256':hashlib.sha256(read(source,path)).hexdigest(),'preserved_in_D':True})
with tempfile.TemporaryDirectory(prefix='r2-D-readonly-review-')as tmp:
 temp=Path(tmp);stage=temp/'outputs';stage.mkdir()
 for path in allow:
  assert delivery[path]['type']=='blob'and delivery[path]['mode']=='100644'
  data=read(delivery,path);privacy.inspect(data,patterns)
  privacy.persist_checked(stage/path.removeprefix(FINAL),data,patterns)
  matrix.append({'path':path,'role':'actual_qualification_output',**delivery[path],'sha256':hashlib.sha256(data).hexdigest()})
 result=json.loads((stage/'RESULT.json').read_bytes());assert len(result['output_hashes'])==1736
 assert set(result['output_hashes'])=={path.removeprefix(FINAL)for path in allow if path!=FINAL+'RESULT.json'}
 for path,digest in result['output_hashes'].items():assert hashlib.sha256((stage/path).read_bytes()).hexdigest()==digest
 inputs=json.loads((stage/'SOURCE_INPUTS.json').read_bytes());assert len(inputs)==6878 and {r['path']for r in inputs}==set(source)
 for row in inputs:
  entry=source[row['path']];assert all(row[key]==entry[key]for key in ('mode','type','git_blob'))
  assert row['sha256']==hashlib.sha256(read(source,row['path'])).hexdigest()
 # Original source's delivery verifier only reads blobs/hash contracts. No tests.
 verified=subprocess.run([sys.executable,str(repo/HERE/'evidence/verify_delivery.py'),'--repo',str(repo),'--output',str(stage),'--source-sha',X,'--delivery-sha',D],capture_output=True,check=True)
 persist('ORIGINAL_VERIFY_DELIVERY.stdout',verified.stdout);persist('ORIGINAL_VERIFY_DELIVERY.stderr',verified.stderr)
 # Import exactly the actual CI control's read-only collector and binding.
 prefix='docs/development/DEV-05-06-CLOSURE/evidence/qualification/'
 for name in ('collect_outputs.py','r2_source_binding.json'):(temp/name).write_bytes(read(control,prefix+name))
 collector=module('pinned_actual_R2_collector',temp/'collect_outputs.py')
 collector.verify_source_graph(tree('c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c'),tree('9a4a228a68ade0fac5896c57de201175dd2f12d7'),source)
 checked=collector.validate_results(repo,stage,source)
 # Independently inspect all nested legacy raw references and actual exits.
 legacy=json.loads((stage/'legacy/RESULT.json').read_bytes());levels=hashes=steps=0
 def nested(record,folder):
  global levels,hashes,steps
  levels+=1;assert record['source_sha']==X and record['source_tree']==XT
  for path,digest in record.get('output_hashes',{}).items():
   assert not Path(path).is_absolute()and '..'not in Path(path).parts
   assert hashlib.sha256((stage/folder/path).read_bytes()).hexdigest()==digest;hashes+=1
  for step in record.get('steps',[]):
   assert step['actual_exit']==step['expected_exit']
   if 'matched'in step:assert step['matched']
   steps+=1
  if'clean_regression'in record:nested(record['clean_regression'],folder+'/regression')
 nested(legacy,'legacy')
 runner=module('pinned_run_checks_review',repo/HERE/'evidence/run_checks.py');assert runner.verify_legacy(legacy)==checked['legacy_counts']
 traces=0
 for folder,rows,n in [('legacy/regression/custody/cases',legacy['clean_regression']['installed_CLI']['cases'],89),('legacy/audit/out/cases',legacy['audit9']['rows'],9),('legacy/extra/out/cases',legacy['extra_controls']['rows'],31)]:
  assert len(rows)==n
  for row in rows:
   assert row['actual_exit']==row['expected_exit']and row['observed_exec_calls']==1 and row['observed_network_syscalls']==0 and row['payload_marker_absent']
   assert re.fullmatch('[A-Za-z0-9_.-]+',row['id'])
   trace=(stage/folder/row['id']/'syscalls.txt').read_text();assert len(re.findall(r'\bexecve(?:at)?\(',trace))==1
   assert not re.search(r'\b(?:socket|socketpair|connect|bind|listen|accept4?|sendto|sendmsg|recvfrom|recvmsg)\(',trace);traces+=1
 startup=json.loads((stage/'startup/RESULT.json').read_bytes())
 for row in startup['cases']:
  trace=(stage/'startup/cases'/row['case']/'syscalls.txt').read_text();assert len(re.findall(r'\bexecve(?:at)?\(',trace))==1
  assert not re.search(r'\b(?:socket|socketpair|connect|bind|listen|accept4?|sendto|sendmsg|recvfrom|recvmsg|fork|vfork)\(',trace)
  assert not re.search(r'\b(?:open|openat|openat2)\(.*\b(?:O_WRONLY|O_RDWR|O_CREAT|O_TRUNC)\b',trace)
 r2=json.loads((stage/'r2/RESULT.json').read_bytes());rows=json.loads((stage/'R2_ACCEPTANCE_RESULTS.json').read_bytes())
 t06=next(row for row in rows if row['id']=='A2-01-T06');assert t06['actual']=='PASS'and t06['executed_bindings']==['legacy:89CLI+9audit+31extra']
 assert len(startup['cases'])==5 and len(r2['cases'])==10
 assert delivery['crates/runtime/src/secret_resolver/linux/tests.rs']['git_blob']=='1cb33fdd673f93fdf90ac1aa921851f942ce72f5'
 assert git('rev-parse',D+':docs/d2/v2').decode().strip()=='edc8f929ceea476e7a3a269e6417b69d10247f5f'
 persist('QUALIFIED_D_MATRIX.json',(json.dumps(sorted(matrix,key=lambda row:row['path']),indent=2)+'\n').encode())
 report={'status':'QUALIFIED_D_BYTES_AND_ACTUAL_CI_RESULTS_VERIFIED_AUDITOR_VERDICT_PENDING','role':'S5 engineering participant validation, not independent audit','source':X,'source_tree':XT,'delivery':D,'delivery_tree':DT,'control':CONTROL,'run':46872915014,'job':143431501317,'artifact':15598732532,'archive_digest_reported_by_GitHub':artifact['digest'],'archive_rehashed_by_S5':False,'D_entries_verified':8615,'source_entries_preserved_with_blob_mode_type':6878,'source_SHA256_verified':6878,'actual_output_files_verified':1737,'raw_output_hashes_verified':1736,'privacy_hits':0,'missing_outputs':[],'actual_ordinary_tests':257,'actual_discovered_tests':262,'actual_isolated_names':5,'historical254_multiplicity_preserved':True,'accepted209_multiplicity_preserved':True,'actual_isolated_executions':17,'historical_startup_cases':5,'new_R2_native_invocations':10,'A_N_rows':35,'R2_rows':14,'A2_01_T06':'ACTUAL_FULL_CI_PASS','legacy_counts':checked['legacy_counts'],'nested_legacy_levels':levels,'nested_legacy_hashes':hashes,'nested_legacy_step_exits':steps,'legacy_raw_traces_verified':traces,'startup_raw_traces_verified':5,'R2_raw_traces_verified_by_pinned_collector':10,'original_verify_delivery_passed':True,'actual_control_collector_contracts_passed':True,'qualified_AGENTS_blob_preserved':source['AGENTS.md']['git_blob'],'F01_fix_preserved':True,'frozen_D2_preserved':True,'product_or_tests_executed_by_S5':False,'full_CI_started_by_S5':False,'source_qual_or_D_modified':False,'Mdoubleprime':'AWAITING_CHIEF_EXACT_SUBJECT_FOR_PRESERVATION_ONLY','independent_verdict_granted':False,'merge_authorized':False}
 persist('RESULT.json',(json.dumps(report,indent=2)+'\n').encode());print(json.dumps({key:report[key]for key in ['status','delivery','D_entries_verified','source_SHA256_verified','actual_output_files_verified','raw_output_hashes_verified','A2_01_T06']}))
