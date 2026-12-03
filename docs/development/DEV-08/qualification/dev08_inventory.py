"""Finite actual success output policy from fixed source cases, never result discovery."""
from dev08_native_facts import cases
SCOPES=('fixture-tenant-a','fixture-tenant-b','fixture-owner-a','fixture-owner-b')
def native_paths(repo,subset=None,profile=2):
 specs=cases(repo)
 if subset is not None:assert len(subset)==len(set(subset))and set(subset)<=set(c['id']for c in specs);specs=[c for c in specs if c['id']in subset]
 paths={'RESULT.json','CLEANUP.json','INITIALIZATION.json'}
 logs={'image','network','volume-data','volume-certificates','certificate-custody','start-pg','server-version','psql-version','docker-version','openssl-version','pg-version','fixture-role','dev08-schema','dev08-runtime-grants','dev08-tools-image','dev08-custody','cleanup-container-0','cleanup-network'}
 logs|={'volume-dev08-'+v for v in ['secrets','inputs','evidence']}|{'cleanup-volume-'+str(i)for i in range(5)}
 if profile==2:logs.add('dev08-client-check')
 for c in specs:
  id=c['id'];paths|={'cases/'+id+'/'+f for f in ['before.json','after.json','stdout.txt','stderr.txt','syscalls.txt','FACTS.json','BACKEND_ABSENCE.json']};logs|={id+'-'+s for s in ['reset','before','after','native','remove']}
  logs|={id+'-authority-'+scope+'-fixture-actor-'+actor+'-'+child for scope in SCOPES for actor in ['a','b']for child in ['create','update']}
  if c['setup']in('audit-denial','authority-denial'):logs.add(id+'-'+c['setup'])
  if 'operator_action'in c:paths|={'cases/'+id+'/operator-'+s+'.json'for s in ['before','after']};logs|={id+'-operator-'+s for s in ['before','change','after']}
  if c['setup']=='ack-loss':
   logs|={'ack-install-barrier','ack-start-proxy','ack-durable-before-drop','ack-remove-proxy'}
   paths|={'cases/'+id+'/'+f for f in ['ack-lock-held.txt','ack-held-before-release.json','ack-holder.stdout.txt','ack-holder.stderr.txt','ack-durable-before-drop.json','ack-held-after-durable.json','ack-barrier-observations.json','ack-proxy-report.json']}
 return sorted(paths|{'logs/'+id+'.'+stream+'.txt'for id in logs for stream in ['stdout','stderr']})
def full_paths(repo,old):
 paths={'RESULT.json','REQUIREMENTS_RESULTS.json','CLEANUP.json','commands.json','logs/native-build.stdout.txt','logs/native-build.stderr.txt','logs/native-driver.stdout.txt','logs/native-driver.stderr.txt','logs/private-uow.stdout.txt','logs/private-uow.stderr.txt','logs/private-binding.stdout.txt','logs/private-binding.stderr.txt','logs/native-selfcheck.stdout.txt','logs/native-selfcheck.stderr.txt','NATIVE_RECEIPT.json','PRIVATE_API_RECEIPT.json'}
 return sorted(paths|{'regression/'+p for p in old}|{'native/'+p for p in native_paths(repo)})
