"""Fresh executable test discovery and source-defined finite output paths."""
import sys;sys.dont_write_bytecode=True
import argparse,json,re,subprocess
from collections import Counter
from pathlib import Path
from dev09_common import ROOT,read,baseline,safe_path

def cases(repo):
 d=read(repo,ROOT/'fixtures/cases.json');rows=d['cases']
 assert set(d['groups'])==set('ABCDEFGHIJKLMNOPQR')and {r['group']for r in rows}==set(d['groups'])
 assert len(rows)==len({r['id']for r in rows})
 for r in rows:assert re.fullmatch('DEV09-[A-R]-[a-z-]+',r['id'])
 return rows

SCOPES=('fixture-tenant-a','fixture-tenant-b','fixture-owner-a','fixture-owner-b')
def native_paths(repo,subset=None,profile=4):
 from dev09_native_facts import cases as native_cases
 specs=native_cases(repo)
 if subset is not None:assert len(subset)==len(set(subset))and set(subset)<=set(c['id']for c in specs);specs=[c for c in specs if c['id']in subset]
 paths={'RESULT.json','CLEANUP.json','INITIALIZATION.json'}
 logs={'image','network','volume-data','volume-certificates','certificate-custody','start-pg','server-version','psql-version','docker-version','openssl-version','pg-version','fixture-role','dev08-schema','dev08-runtime-grants','dev08-tools-image','dev08-custody','cleanup-container-0','cleanup-network'}
 logs|={'volume-dev08-'+v for v in ['secrets','inputs','evidence']}|{'cleanup-volume-'+str(i)for i in range(5)}
 if profile>=2:logs.add('dev08-client-check')
 if profile>=3:logs.add('dev08-client-check-confirm')
 if profile>=4:logs.add('dev08-role-boundary')
 for c in specs:
  id=c['id'];paths|={'cases/'+id+'/'+f for f in ['before.json','after.json','stdout.txt','stderr.txt','syscalls.txt','FACTS.json','BACKEND_ABSENCE.json']};logs|={id+'-'+s for s in ['reset','before','after','native','remove']}
  logs|={id+'-authority-'+scope+'-fixture-actor-'+actor+'-'+child for scope in SCOPES for actor in ['a','b']for child in ['create','update']}
  if c['setup']in('audit-denial','authority-denial','deferred-commit-denial'):logs.add(id+'-'+c['setup'])
  if 'operator_action'in c:
   paths|={'cases/'+id+'/operator-'+s+'.json'for s in ['before','after']};logs|={id+'-operator-'+s for s in ['before','after']}
   if c['operator_action']!='observe-only':logs.add(id+'-operator-change')
  if c['setup']in('ack-loss','confirmed-revoke'):
   logs|={'ack-install-barrier','ack-start-proxy','ack-durable-before-drop','ack-remove-proxy'}
   paths|={'cases/'+id+'/'+f for f in ['ack-lock-held.txt','ack-held-before-release.json','ack-holder.stdout.txt','ack-holder.stderr.txt','ack-durable-before-drop.json','ack-held-after-durable.json','ack-barrier-observations.json','ack-proxy-report.json']}
 for c in specs:
  if c['setup']=='confirmed-revoke':
   base='cases/'+c['id']+'/'
   paths.discard(base+'ack-durable-before-drop.json');paths|={base+p for p in ['ack-durable-before-release.json','source-revoked-before-ack.txt','ack-released-after-source-revoke.json']}
   logs|={'confirmed-install-barrier','confirmed-start-proxy','confirmed-durable-before-release','confirmed-remove-proxy'}
 if not any(c['setup']=='ack-loss'for c in specs):logs-={'ack-install-barrier','ack-start-proxy','ack-durable-before-drop','ack-remove-proxy'}
 return sorted(paths|{'logs/'+id+'.'+stream+'.txt'for id in logs for stream in ['stdout','stderr']})

def full_paths(repo,legacy_paths=None):
 b=baseline(repo)
 paths={'RESULT.json','REQUIREMENTS_RESULTS.json','CLEANUP.json','commands.json','SOURCE_DIFF_VERIFICATION.json','INVENTORY.json','SELF_CHECK.json','ADAPTER_RECEIPT.json','NATIVE_RECEIPT.json','PRIVATE_API_RECEIPT.json','NATIVE_SELF_CHECK.json'}
 for name in ['locked-build','dev08-regression','new-module-tests','dev09-native']:
  paths|={'logs/'+name+'.'+stream+'.txt'for stream in ['stdout','stderr']}
 paths|={'regression/'+p for p in (b['dev08_artifact_paths']if legacy_paths is None else legacy_paths)}
 paths|={'native/'+p for p in native_paths(repo)}
 for name in ['private-handler','private-context','scoped-read','direct-send']:
  paths|={'logs/'+name+'.'+stream+'.txt'for stream in ['stdout','stderr']}
 for p in paths:safe_path(p)
 return sorted(paths)

def parse_inventory(raw):
 # libtest --list --format terse: preserve multiplicity, ignore benchmark rows.
 lines=raw.decode('utf-8').splitlines();names=[]
 for line in lines:
  match=re.fullmatch(r'(.+): test',line)
  if match:names.append(match[1])
  else:assert not line or re.fullmatch(r'.+: benchmark',line),'UNRECOGNIZED_INVENTORY_LINE'
 assert names,'EMPTY_DISCOVERY'
 return dict(sorted(Counter(names).items()))

def discover(binary,ignored=False):
 # Runs only libtest discovery, never executes test bodies; caller supplies built binary.
 argv=[str(binary.resolve()),'--list','--format','terse']+(['--ignored']if ignored else [])
 p=subprocess.run(argv,capture_output=True,timeout=60)
 assert p.returncode==0
 return {'binary_sha256':__import__('hashlib').sha256(binary.read_bytes()).hexdigest(),'argv':argv,'actual_exit':p.returncode,'counter':parse_inventory(p.stdout),'stdout':p.stdout.decode(),'stderr':p.stderr.decode()}
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,required=True);p.add_argument('--ignored',action='store_true');a=p.parse_args();print(json.dumps(discover(a.binary,a.ignored),indent=2))
