"""Runs only in disposable isolated custody. No production path/clock overrides."""
import argparse,json,os,re,subprocess
from datetime import datetime,timedelta,timezone
from pathlib import Path
from privacy import fixture_patterns,inspect,persist_checked
ROOT_A=Path('/run/genezis-r2/secrets-a');ROOT_B=Path('/run/genezis-r2/secrets-b')
A201=('matched','mismatch','invalid_matched','invalid_mismatch','expired_matched','expired_mismatch','exact_whitespace','trim_mismatch','unicode_mismatch')
TESTS={'A201':'dev06_r2_a201_real_installed_release_deployment_binding','A202':'dev06_r2_a2_02_t01_t08_real_mounted_secret_port'}
PRIVATE=b'DEV06_S5_PRIVATE_R2_SYNTHETIC\n'
def provision(group,case):
 from custody import provision as installed_provision,wire,put,CONTEXT
 material=json.loads(Path('/tools/r2-material.json').read_bytes())
 label='whitespace'if case in ('exact_whitespace','trim_mismatch')else'unicode'if case=='unicode_mismatch'else'normal'
 mutation='auth_expired'if case.startswith('expired_')else'auth_signature'if case.startswith('invalid_')else'none'
 installed=installed_provision(material[label],{'mutation':mutation},'/tools/runtime-tests')
 # Current real host clock;120s is within accepted <=300s custody window and
 # accommodates S3's real61s TTL. No clock injected into production verification.
 context=installed['context'];now=datetime.now(timezone.utc).replace(microsecond=0)
 context.update(authoritative_utc=now.strftime('%Y-%m-%dT%H:%M:%SZ'),authoritative_until_utc=(now+timedelta(seconds=180)).strftime('%Y-%m-%dT%H:%M:%SZ'))
 put(CONTEXT,wire(context),0o600)
 config=json.loads(Path('/tools/synthetic.json').read_bytes());protected=context['deployment_id'];configured=protected
 if case in ('mismatch','invalid_mismatch','expired_mismatch'):configured=protected+'-B'
 if case=='trim_mismatch':configured=protected.strip()
 if case=='unicode_mismatch':configured=protected.replace('\u00e9','e\u0301')
 config.update(deployment_id=configured,secrets_root=str(ROOT_A))
 for root in (ROOT_A,ROOT_B):
  root.mkdir(parents=True,exist_ok=True);os.chown(root,10001,10001);root.chmod(0o700)
  refs=[v for k,v in config.items()if k.endswith('_ref')]+['file:///R2_ordinary?version=1','file:///R2_ordinary?version=2','file:///profiles/R2_recovery?version=1','file:///profiles/R2_recovery?version=2']
  for ref in refs:
   key,version=ref.removeprefix('file:///').split('?version=');assert all(p not in ('','.','..')for p in key.split('/'))
   directory=root
   for part in key.split('/'):
    directory/=part;directory.mkdir(exist_ok=True);os.chown(directory,10001,10001);directory.chmod(0o700)
   file=directory/version;file.write_bytes(PRIVATE);os.chown(file,10001,10001);file.chmod(0o600)
 Path('/inputs/config.json').write_text(json.dumps(config))
 Path('/inputs/r2-release-binding.json').write_text(json.dumps({'case':case,'protected_deployment_id':protected,'config_deployment_id':configured,'forbidden_markers':[PRIVATE.decode().strip()]}))
 print(json.dumps({'status':'R2_CUSTODY_PROVISIONED','group':group,'case':case,'root_owner':10001,'directory_mode':'0700','file_mode':'0600','context_real_clock_window_seconds':180,'secret_values_emitted':False}))
def execute(group,case):
 patterns=fixture_patterns(Path('/tools/secret_cases.json'));trace=Path('/evidence/syscalls.txt');loader='/tools/runtime-libs/ld-linux-x86-64.so.2'
 # Timestamped fixed test markers delimit phases; syscall payloads are not traced.
 command=['strace','-f','-qq','-ttt','-s','256','-o',str(trace),'-e','trace=file,process,network',loader,'--library-path','/tools/runtime-libs','/tools/runtime-tests','--ignored','--exact',TESTS[group],'--test-threads=1','--nocapture']
 ran=subprocess.run(command,capture_output=True,timeout=140)
 raw=trace.read_bytes()
 for data in (ran.stdout,ran.stderr,raw):inspect(data,patterns)
 persist_checked(Path('/evidence/stdout.txt'),ran.stdout,patterns);persist_checked(Path('/evidence/stderr.txt'),ran.stderr,patterns)
 assert ran.returncode==0 and b'1 passed; 0 failed; 0 ignored' in ran.stdout,'R2 production acceptance failed'
 text=raw.decode();calls=set(re.findall(r'^(?:\d+\s+)?(?:\d+\.\d+\s+)?([a-zA-Z0-9_]+)\(',text,re.M))
 assert len(re.findall(r'\bexecve(?:at)?\(',text))==1
 assert not calls&{'socket','socketpair','connect','bind','listen','accept','accept4','sendto','sendmsg','recvfrom','recvmsg','fork','vfork','mkdir','mkdirat','unlink','unlinkat','rename','renameat','chmod','chown','truncate','link','symlink'}
 assert not re.search(r'\b(?:open|openat|openat2)\(.*\b(?:O_WRONLY|O_RDWR|O_CREAT|O_TRUNC)\b',text)
 for line in text.splitlines():
  if re.search(r'\bclone(?:3)?\(',line):assert 'CLONE_THREAD'in line
 assert not Path('/tmp/dev05-payload-executed').exists()
 root_a='run/genezis-r2/secrets-a';root_b='run/genezis-r2/secrets-b'
 if group=='A201':
  prepared=case in ('matched','exact_whitespace')
  assert (root_a in text)==prepared
  assert root_b not in text
  jsons=[json.loads(line)for line in ran.stdout.splitlines()if line.startswith(b'{')]
  assert len(jsons)==1 and jsons[0]['case']==case and jsons[0]['prepared']==prepared and jsons[0]['ready']is False
 else:
  # Native marker timestamps and strace -ttt share real host CLOCK_REALTIME.
  # Expand microsecond-rounded trace endpoints conservatively by1us; no child
  # payload buffers and no approximate host-reader timestamps are needed.
  from decimal import Decimal
  markers={name:int(ns)for name,ns in re.findall(r'R2_SECRET_PORT_PHASE=(\w+) unix_ns=(\d+)',ran.stderr.decode())}
  def section(begin,end):
   low=markers[begin]//1000-1;high=(markers[end]+999)//1000+1
   selected=[]
   for line in text.splitlines():
    m=re.match(r'^(?:\d+\s+)?(\d+\.\d+)\s+',line)
    if m and low<=int(Decimal(m[1])*1000000)<=high:selected.append(line)
   return '\n'.join(selected)
  for begin,end in [('T02_B_VALID_BEGIN','T02_B_VALID_END'),('T04_B_MISSING_BEGIN','T04_B_MISSING_END')]:assert root_b not in section(begin,end)
  for begin,end in [('T06_CACHE_HIT_BEGIN','T06_CACHE_HIT_END')]:assert not re.search(r'\bopenat2?\(.*(?:R2_ordinary|R2_recovery)',section(begin,end))
  assert 'R2_ordinary' in section('T06_CACHE_EXPIRED_BEGIN','T06_CACHE_EXPIRED_END')
  assert re.search(r'R2_ordinary/2',section('T06_ORDINARY_VERSION_2','T07_RECOVERY_VERSION_2'))
  assert re.search(r'profiles/R2_recovery/2',section('T07_RECOVERY_VERSION_2','T07_VERSION_1_CACHE_ISOLATION'))
  assert 'COMPLETE_A2_02_T01_T08'in ran.stderr.decode()
 print(json.dumps({'status':'R2_REAL_INSTALLED_CASE_PASS','group':group,'case':case,'exec_calls':1,'network_calls':0,'write_open_attempts':0,'candidate_executed':False,'ready':False,'uid':os.getuid(),'secret_file_uid':10001,'readonly_roots':True}))
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('mode',choices=('provision','execute'));p.add_argument('group',choices=('A201','A202'));p.add_argument('case');a=p.parse_args();assert a.case in (A201 if a.group=='A201'else('lifecycle',));(provision if a.mode=='provision'else execute)(a.group,a.case)
