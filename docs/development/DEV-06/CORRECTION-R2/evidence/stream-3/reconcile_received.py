"""Read-only Git byte reconciliation; never executes a test or CI command."""
import hashlib,json,pathlib,re,subprocess
E='15f76fd7a3c750ee21c31fe6a05267f219c1d753';S='5ea7d559705d36c132706d2bafbe35579a091a76';B='docs/development/DEV-06/CORRECTION-R2/evidence/stream-5/focused/';T='crates/runtime/tests/dev06_r2_secret_port.rs'
def git(*args):return subprocess.check_output(['git',*args])
def blob(path):return git('show',E+':'+B+path)
def sha(data):return hashlib.sha256(data).hexdigest()
meta=json.loads(blob('RESULT.json'));assert meta['source_candidate']==S
verified={}
for path,want in meta['artifact_hashes'].items():
 data=blob(path);assert sha(data)==want,path;verified[path]=want
assert git('show',S+':'+T)==git('show','85d315693681385b94de6db99d11f05f4e1d30e3:'+T)
assert not git('diff','--name-only','c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c',S,'--','crates/runtime/src/secret_resolver').strip()
start=meta['execution_start_source'];changes=git('diff','--name-only',start,S).decode().splitlines();assert not git('diff','--name-only',start,S,'--','*.rs','Cargo.toml','Cargo.lock').strip()
assert meta['runtime_driver_and_all_Rust_inputs_equal'] is True
stderr=blob('r2/cases/A202-lifecycle/stderr.txt').decode();stdout=blob('r2/cases/A202-lifecycle/stdout.txt').decode();trace=blob('r2/cases/A202-lifecycle/syscalls.txt').decode()
assert '1 passed; 0 failed; 0 ignored' in stdout
ph={i:int(n) for i,n in re.findall(r'R2_SECRET_PORT_PHASE=(\S+) unix_ns=(\d+)',stderr)}
events=[]
for line in trace.splitlines():
 m=re.match(r'\d+\s+(\d+)\.(\d+)\s+(.*)',line)
 if m:events.append((int(m[1])*10**9+int(m[2].ljust(9,'0')),m[3]))
def span(a,b):
 lines=[l for t,l in events if ph[a]<=t<ph[b]]
 return {'begin':a,'end':b,'events':len(lines),'B_mentions':sum('secrets-b' in l for l in lines),**{name:sum('"'+path+'"' in l for l in lines) for name,path in [('ordinary_v1','R2_ordinary/1'),('ordinary_v2','R2_ordinary/2'),('recovery_v1','profiles/R2_recovery/1'),('recovery_v2','profiles/R2_recovery/2')]}}
pairs=[('T02_B_VALID_BEGIN','T02_B_VALID_END'),('T04_B_MISSING_BEGIN','T04_B_MISSING_END'),('T06_CACHE_HIT_BEGIN','T06_CACHE_HIT_END'),('T06_CACHE_EXPIRED_BEGIN','T06_CACHE_EXPIRED_END'),('T06_ORDINARY_VERSION_2','T07_RECOVERY_VERSION_2'),('T07_RECOVERY_VERSION_2','T07_VERSION_1_CACHE_ISOLATION'),('T07_VERSION_1_CACHE_ISOLATION','T07_E3_REVOKE_RELOAD_BOTH_TYPES'),('T07_E3_REVOKE_RELOAD_BOTH_TYPES','T08_NO_PUBLICATION')]
spans=[span(a,b) for a,b in pairs]
for i in [0,1,2,6]:assert spans[i]['B_mentions']==0 and sum(spans[i][k] for k in ['ordinary_v1','ordinary_v2','recovery_v1','recovery_v2'])==0
for i in [3,7]:assert spans[i]['ordinary_v1']==1 and spans[i]['recovery_v1']==1
assert spans[4]['ordinary_v2']==1 and spans[5]['recovery_v2']==1
r2=json.loads(blob('r2/RESULT.json'));case=next(c for c in r2['cases'] if c['group']=='A202');assert case['status']=='R2_REAL_INSTALLED_CASE_PASS' and not case['ready'] and case['readonly_roots'] and case['secret_file_uid']==10001
r={'status':'S3_RECEIVED_S5_EXECUTION_HANDOFF_COMPLETE','executor':'S5; S3 only reconciled received Git bytes','no_reruns':True,'evidence_commit':E,'combined_source':S,'combined_tree':git('rev-parse',S+'^{tree}').decode().strip(),'execution_start_source':start,'post_execution_source_paths':changes,'Rust_inputs_and_runtime_driver_applicable':True,'S3_test_blob_equal':True,'SecretResolver_and_F01_subtree_unchanged':True,'all_S5_artifact_hashes_verified':len(verified),'case':case,'A202_binary_sha256':r2['binaries']['A202'],'phase_observations':spans,'TTL_initial_to_expired_seconds':(ph['T06_CACHE_EXPIRED_BEGIN']-ph['T06_CACHE_INITIAL'])/1e9,'native_test_result':'1 passed, 0 failed, 0 ignored; 61.58s','relevant_artifacts':{k:v for k,v in verified.items() if 'A202-lifecycle' in k or k in ['r2/RESULT.json']},'scope_limit':'Only A2-02-T01..T08 received execution handoff; no independent audit verdict, global READY, full CI completion or merge authorization','reviewer':'S3 (test author), not independent auditor'}
p=pathlib.Path('docs/development/DEV-06/CORRECTION-R2/evidence/stream-3/RECEIVED_EXECUTION.json');p.write_text(json.dumps(r,indent=2)+'\n');print('Received S5 bytes verified:',len(verified),'hashes; all eight A2-02 cases supported; no tests executed')
