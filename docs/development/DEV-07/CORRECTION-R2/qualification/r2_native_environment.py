"""Private custody provisioning and native tracing for finite R2 admission cases."""
import argparse,json,re,shutil,subprocess,sys
from pathlib import Path
sys.dont_write_bytecode=True
p=argparse.ArgumentParser(description=__doc__);p.add_argument('mode',choices=('provision','execute'));p.add_argument('--stage');a=p.parse_args()
if a.mode=='provision':
 sys.path.insert(0,'/tools')
 import native_environment
 # Own disposable input volume: the unchanged old helper expects this staging directory absent.
 shutil.rmtree('/inputs/untrusted-home',ignore_errors=True)
 native_environment.provision()
else:
 stage=a.stage
 argv=['strace','-f','-qq','-ttt','-s','256','-o','/evidence/'+stage+'.syscalls.txt','-e','trace=socket,connect,bind,listen,accept,accept4,execve,execveat,open,openat,openat2,statx,newfstatat,clone,clone3','/tools/runtime-libs/ld-linux-x86-64.so.2','--library-path','/tools/runtime-libs','/tools/native-tests','--ignored','--exact','dev07_r1_composition','--test-threads=1','--nocapture']
 r=subprocess.run(argv,capture_output=True,timeout=90)
 for stream,data in [('stdout',r.stdout),('stderr',r.stderr)]:Path('/evidence/'+stage+'.'+stream+'.txt').write_bytes(data)
 trace=Path('/evidence/'+stage+'.syscalls.txt').read_text()
 assert r.returncode==0 and b'1 passed; 0 failed; 0 ignored;'in r.stdout,'R1_NATIVE_PREDICATE_FAILED'
 assert ('R1_STAGE_PASS '+stage).encode()in r.stdout
 assert len(re.findall(r'\bexecve(?:at)?\(',trace))==1 and not re.search(r'\b(?:bind|listen|accept4?)\(',trace)
 print(json.dumps({'stage':stage,'actual_exit':r.returncode,'ready':False,'predicates':'PASS'}))
