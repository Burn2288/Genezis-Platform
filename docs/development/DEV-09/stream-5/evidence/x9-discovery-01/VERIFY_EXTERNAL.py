import json,re,hashlib,subprocess
from pathlib import Path
repo=Path('/workspace/s5-dev09-x9');base=Path('/tmp/dev09-x9-discovery-evidence');folder=base/'discovery';source='163c019e7a5b8f467957d0b7fc6596b963ecab3c';tree='9b98f550adaf0b6bba8e07c323ffe0f448cfcf50'
inv=json.loads((folder/'INVENTORIES.json').read_bytes());assert inv['source']==source and inv['tree']==tree and inv['test_bodies_executed']is False
assert set(inv['profiles'])=={'default','feature','module','native'}
trace=(base/'execve.txt').read_text();executions=[]
for line in trace.splitlines():
 m=re.search(r' execve\("([^"\n]+)", (\[.*\]), 0x[^\n]*\) = 0$',line)
 if m:
  try:argv=json.loads(m[2])
  except ValueError:continue
  executions.append({'executable':m[1],'argv':argv})
records=[];all_paths=set()
for profile,data in inv['profiles'].items():
 assert data['build_exit']==0
 assert any(row['argv']==data['build_argv']for row in executions),'MISSING_ACTUAL_CARGO_ARGV:'+profile
 artifacts=[json.loads(line)for line in(folder/(profile+'-build.stdout.txt')).read_bytes().splitlines()if line.startswith(b'{')]
 binaries=sorted({v['executable']for v in artifacts if v.get('reason')=='compiler-artifact'and v.get('executable')and v.get('profile',{}).get('test')is True})
 assert len(binaries)==len(data['executables'])
 for binary,exe in zip(binaries,data['executables']):
  assert Path(binary).name==exe['target']and re.fullmatch('[0-9a-f]{64}',exe['binary_sha256'])
  all_paths.add(binary)
  for listing,ignored in zip(exe['listings'],[False,True]):
   argv=[binary,'--list','--format','terse']+(['--ignored']if ignored else [])
   observed=[row for row in executions if row['executable']==binary and row['argv']==argv]
   assert len(observed)==1,('ACTUAL_ARGV_COUNT',profile,argv,len(observed))
   assert listing['actual_exit']==0 and listing['ignored_only']is ignored
   records.append({'profile':profile,'argv':argv,'actual_exit':listing['actual_exit'],'binary_sha256':exe['binary_sha256'],'counter':listing['counter']})
for row in executions:
 if row['executable']in all_paths:assert row['argv'][1:]==['--list','--format','terse']or row['argv'][1:]==['--list','--format','terse','--ignored']
for name in ['BEFORE.json','AFTER.json']:
 g=json.loads((base/name).read_bytes());assert g['head']==source and g['tree']==tree and not any(g[k]for k in ['status_porcelain','tracked_diff','index_diff','untracked'])
assert subprocess.check_output(['git','-C',str(repo),'status','--porcelain=v1'])==b''
result={'status':'X9_FOUR_PROFILE_DISCOVERY_VERIFIED_NO_TEST_BODIES','source':source,'tree':tree,'actual_successful_libtest_list_commands':records,'build_argv_verified_in_execve':True,'test_bodies_executed':False,'frozen_source_modified':False,'full_ci_executed':False,'control_frozen':False,'profiles':{p:{'listed':sum(v['counter'].values()),'ignored':sum(v['ignored_counter'].values())}for p,v in inv['profiles'].items()}}
(base/'VERIFICATION.json').write_text(json.dumps(result,indent=2)+'\n');print({p:v for p,v in result['profiles'].items()})
