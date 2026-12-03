"""Finite actual success output policy from fixed source cases, never result discovery."""
from dev08_native_facts import cases
SCOPES=('fixture-tenant-a','fixture-tenant-b','fixture-owner-a','fixture-owner-b')
def native_paths(repo,subset=None,profile=4):
 specs=cases(repo)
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
  if c['setup']=='ack-loss':
   logs|={'ack-install-barrier','ack-start-proxy','ack-durable-before-drop','ack-remove-proxy'}
   paths|={'cases/'+id+'/'+f for f in ['ack-lock-held.txt','ack-held-before-release.json','ack-holder.stdout.txt','ack-holder.stderr.txt','ack-durable-before-drop.json','ack-held-after-durable.json','ack-barrier-observations.json','ack-proxy-report.json']}
 return sorted(paths|{'logs/'+id+'.'+stream+'.txt'for id in logs for stream in ['stdout','stderr']})
def full_paths(repo,old,feature_only=()):
 paths={'RESULT.json','REQUIREMENTS_RESULTS.json','CLEANUP.json','commands.json','logs/native-build.stdout.txt','logs/native-build.stderr.txt','logs/old-regression.stdout.txt','logs/old-regression.stderr.txt','logs/native-driver.stdout.txt','logs/native-driver.stderr.txt','logs/private-uow.stdout.txt','logs/private-uow.stderr.txt','logs/private-binding.stdout.txt','logs/private-binding.stderr.txt','logs/native-selfcheck.stdout.txt','logs/native-selfcheck.stderr.txt','NATIVE_RECEIPT.json','PRIVATE_API_RECEIPT.json'}
 paths|={'FEATURE_ORDINARY_RECEIPT.json'}|{'logs/feature-unit-'+str(i)+'.'+stream+'.txt'for i in range(len(feature_only))for stream in ['stdout','stderr']}
 return sorted(paths|{'regression/'+p for p in old}|{'native/'+p for p in native_paths(repo)})

def definitions(repo):
 return { 'DEV08-'+group+'01':dict(group=group,normative_source='DEV-08/API_SEAMS.md; docs/d2/v2/03_ARCHITECTURE.md:60-88;10_DELIVERY_STATES.md:7-21;09_DATA.md:2241-2250;15_ACCEPTANCE.md:30-32',expected=expected,evidence=evidence)for group,expected,evidence in [
 ('A','Actual clean locked build and additive ordinary regressions; explicit isolated debug native build',['regression/RESULT.json','logs/native-build.stdout.txt','logs/native-build.stderr.txt','logs/old-regression.stdout.txt','logs/old-regression.stderr.txt']),
 *[(group,'All exact source-defined '+group+' semantic cases pass independent PG joins/refusal/scope/version/cleanup checks',['NATIVE_RECEIPT.json']+['native/cases/'+c['id']+'/FACTS.json'for c in cases(repo)if c['group']==group])for group in 'BCDEFGHIJKLN'],
 ('M','Closed private UoW/Binding compile boundaries, unconditional production authority denial and scoped real fixture cases',['PRIVATE_API_RECEIPT.json','NATIVE_RECEIPT.json']),
 ('O','Retained exact-source installed startup never grants readiness or product authority',['regression/REQUIREMENTS_RESULTS.json','regression/R1_REQUIREMENTS_RESULTS.json']),
 ('P','Retain old290 Counter/11 names/160 calls and68+21+8+2 rows with unchanged39 programs',['regression/RESULT.json'])]}
