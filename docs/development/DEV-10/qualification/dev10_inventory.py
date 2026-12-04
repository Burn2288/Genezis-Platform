"""Fresh actual locked builds and libtest listing only; no test bodies."""
import sys;sys.dont_write_bytecode=True
import argparse,json,os,subprocess,tempfile
from collections import Counter
from pathlib import Path
from reporting import require,digest,encoded
from dev10_source import scope,head,git

def discover(repo,out):
 source=head(repo);proof=scope(repo,source);require(not out.exists(),'EXISTS');out.mkdir(parents=True)
 sys.path.insert(0,str(repo/'docs/development/DEV-09/qualification'))
 from dev09_discover import discover as old_discover
 from dev09_inventory import parse_inventory
 old=old_discover(repo,out/'dev09',native=True);profiles=old['profiles']
 with tempfile.TemporaryDirectory(prefix='dev10-list-')as tmp:
  for name,target in [('dev10-module','--lib'),('dev10-native','--test')]:
   env=dict(os.environ,PYTHONDONTWRITEBYTECODE='1',CARGO_TARGET_DIR=str(Path(tmp)/name),CARGO_INCREMENTAL='0',RUSTFLAGS='--cfg dev10_real_qualification --check-cfg=cfg(dev10_real_qualification)')
   for key in ('PYTHONOPTIMIZE','PYTHONPATH','RUSTC_WRAPPER','RUSTC_WORKSPACE_WRAPPER'):env.pop(key,None)
   argv=['cargo','+1.85.0','test','-p','genezis-runtime',target]+(['dev10_identity_real']if target=='--test'else[])+['--features','dev07-isolated-harness','--locked','--no-run','--message-format=json']
   p=subprocess.run(argv,cwd=repo,env=env,capture_output=True,timeout=1800)
   (out/(name+'-build.stdout.txt')).write_bytes(p.stdout);(out/(name+'-build.stderr.txt')).write_bytes(p.stderr);require(p.returncode==0,'BUILD_FAILED')
   artifacts=[json.loads(line)for line in p.stdout.splitlines()if line.startswith(b'{')];binaries=sorted({v['executable']for v in artifacts if v.get('reason')=='compiler-artifact'and v.get('executable')and v.get('profile',{}).get('test')is True});require(binaries,'NO_BINARY')
   total=Counter();ignored=Counter();exes=[]
   for i,binary in enumerate(binaries):
    row=dict(target=Path(binary).name,binary_sha256=digest(Path(binary).read_bytes()),listings=[])
    for flag in [False,True]:
     command=[binary,'--list','--format','terse']+(['--ignored']if flag else[]);p=subprocess.run(command,cwd=repo,env=env,capture_output=True,timeout=60);require(p.returncode==0,'LIST_FAILED')
     names=parse_inventory(p.stdout)if p.stdout.strip()else{};(ignored if flag else total).update(names)
     row['listings'].append(dict(ignored_only=flag,actual_exit=p.returncode,counter=names,stdout=p.stdout.decode(),stderr=p.stderr.decode()))
    exes.append(row)
   profiles[name]=dict(build_argv=argv,build_exit=0,counter=dict(total),ignored_counter=dict(ignored),executables=exes)
 scope(repo,source,proof['reviewed_delta'])
 result=dict(source=source,tree=proof['tree'],test_bodies_executed=False,profiles=profiles);(out/'INVENTORIES.json').write_bytes(encoded(result));return result
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','output'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--discovery-authorized',action='store_true');a=p.parse_args();require(a.discovery_authorized,'NOT_AUTHORIZED');discover(a.repo.resolve(),a.output)
