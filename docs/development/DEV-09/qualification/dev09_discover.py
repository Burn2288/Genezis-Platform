"""Locked actual inventory discovery, no test bodies or source/control freeze."""
import sys;sys.dont_write_bytecode=True
import argparse,json,os,subprocess,tempfile
from collections import Counter
from pathlib import Path
from dev09_common import git,sha,ROOT
from dev09_inventory import parse_inventory

def discover(repo,out,*,native=False):
 repo=repo.resolve();assert not out.exists();out.mkdir(parents=True)
 source=git(repo,'rev-parse','HEAD').decode().strip();tree=git(repo,'rev-parse','HEAD^{tree}').decode().strip()
 assert not git(repo,'diff','--name-only')and not git(repo,'diff','--cached','--name-only')and not git(repo,'ls-files','--others','--exclude-standard')
 result={'source':source,'tree':tree,'test_bodies_executed':False,'profiles':{}}
 with tempfile.TemporaryDirectory(prefix='dev09-discovery-')as tmp:
  for profile in ['default','feature']+(['module','native']if native else []):
   assert git(repo,'rev-parse','HEAD').decode().strip()==source,'SOURCE_CHANGED_DURING_DISCOVERY'
   assert not git(repo,'diff','--name-only')and not git(repo,'diff','--cached','--name-only')and not git(repo,'ls-files','--others','--exclude-standard'),'DIRTY_DISCOVERY_SOURCE'
   env={k:v for k,v in os.environ.items()if k not in ('RUSTFLAGS','RUSTDOCFLAGS','RUSTC','RUSTC_WRAPPER','RUSTC_WORKSPACE_WRAPPER','PYTHONOPTIMIZE','PYTHONPATH')}
   env.update(CARGO_TARGET_DIR=str(Path(tmp)/profile),PYTHONDONTWRITEBYTECODE='1',CARGO_INCREMENTAL='0')
   argv=['cargo','+1.85.0','test','--locked','--no-run','--message-format=json']
   argv+=['-p','genezis-runtime','--test','dev09_dispatch_real']if profile=='native'else(['-p','genezis-runtime','--lib']if profile=='module'else['--workspace'])
   if profile!='default':argv+=['--features','dev07-isolated-harness']
   if profile in ('module','native'):env['RUSTFLAGS']='--cfg dev09_real_qualification --check-cfg=cfg(dev09_real_qualification)'
   p=subprocess.run(argv,cwd=repo,env=env,capture_output=True,timeout=1800)
   for stream,raw in [('stdout',p.stdout),('stderr',p.stderr)]: (out/(profile+'-build.'+stream+'.txt')).write_bytes(raw)
   assert p.returncode==0,'LOCKED_DISCOVERY_BUILD_FAILED:'+profile
   assert git(repo,'rev-parse','HEAD').decode().strip()==source and not git(repo,'diff','--name-only')and not git(repo,'diff','--cached','--name-only')and not git(repo,'ls-files','--others','--exclude-standard'),'CONSUMED_SOURCE_CHANGED_DURING_BUILD'
   artifacts=[json.loads(line)for line in p.stdout.splitlines()if line.startswith(b'{')]
   binaries=sorted({v['executable']for v in artifacts if v.get('reason')=='compiler-artifact'and v.get('executable')and v.get('profile',{}).get('test')is True})
   assert binaries
   total=Counter();ignored=Counter();records=[]
   for i,binary in enumerate(binaries):
    row={'binary_sha256':sha(Path(binary).read_bytes()),'target':Path(binary).name,'listings':[]}
    for flag in [False,True]:
     command=[binary,'--list','--format','terse']+(['--ignored']if flag else [])
     r=subprocess.run(command,cwd=repo,env=env,capture_output=True,timeout=60)
     for stream,raw in [('stdout',r.stdout),('stderr',r.stderr)]: (out/(profile+'-'+str(i)+('-ignored'if flag else '')+'.'+stream+'.txt')).write_bytes(raw)
     assert r.returncode==0
     # A cfg-empty integration binary truthfully discovers zero tests.
     names=parse_inventory(r.stdout)if r.stdout.strip()else{}
     (ignored if flag else total).update(names)
     row['listings'].append({'ignored_only':flag,'actual_exit':r.returncode,'counter':names,'stdout':r.stdout.decode(),'stderr':r.stderr.decode()})
    records.append(row)
   assert total and not(ignored-total)
   result['profiles'][profile]={'build_argv':argv,'build_exit':p.returncode,'counter':dict(total),'ignored_counter':dict(ignored),'executables':records}
 (out/'INVENTORIES.json').write_text(json.dumps(result,indent=2)+'\n')
 return result
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--repo',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--native',action='store_true');a=p.parse_args();discover(a.repo,a.output,native=a.native)
