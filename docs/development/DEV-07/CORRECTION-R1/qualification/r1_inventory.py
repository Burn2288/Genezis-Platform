"""Frozen finite R1 definitions and output inventory, independent of output discovery."""
import json
from pathlib import Path
R1=Path('docs/development/DEV-07/CORRECTION-R1')
def cases(repo):return json.loads((Path(repo)/R1/'fixtures/r1_cases.json').read_bytes())
def populated(case):return case['kind']not in ('blank','unknown-nonempty')
def stages(case):
 result=['baseline','migration']if populated(case)else[]
 result+=['cancel'if case['kind']=='cancel'else'startup']
 if case['kind']=='live-lock':result+=['after-release']
 return result
def definitions(repo):
 return {c['id']:{'requirement':c['requirement'],'expected_blocker':c['expected_blocker'],'expected_prerequisites':c['expected_prerequisites'],'kind':c['kind'],'norm':'CORRECTION-R1 ENGINEER_PROMPT §6 '+c['requirement'],'evidence':['r1/RESULT.json','r1/CLEANUP.json','r1/logs/'+c['id']+'-before-readonly.stdout.txt','r1/logs/'+c['id']+'-after-readonly.stdout.txt']+['r1/cases/'+c['id']+'/'+s+'.stdout.txt'for s in stages(c)]}for c in cases(repo)}
def paths(repo):
 output={'RESULT.json','CLEANUP.json','INITIALIZATION.json','SIGNED_PUBLIC_BINDINGS.json'}
 logs={'signed-fixture','tools-image','migration-role','server-version','psql-version','docker-version','openssl-version','image','network','volume-data','volume-certificates','certificate-custody','start-pg','pg-version','fixture-role','cleanup-container-0','cleanup-network'}
 logs|={'volume-r1-'+name for name in ('release','context','registry','trusted','input','secrets','evidence')};logs|={'cleanup-volume-'+str(i)for i in range(9)}
 for c in cases(repo):
  id=c['id'];kind=c['kind'];logs|={id+'-'+suffix for suffix in ('reset','provision','identity-before','before-readonly','after-readonly','identity-after')}
  if populated(c):logs|={id+'-'+suffix for suffix in ('phase0','marker','grants','blank-ledger','actual-commit','runtime-select')}
  if kind in ('unknown','missing','type','primary-key','missing-column','future','checksum','sequence','unknown-nonempty','phase0','deployment','phase0-checksum','privilege','stale'):logs.add(id+'-mutation')
  if kind=='incompatible':logs.add(id+'-incompatible-provision')
  for stage in stages(c):
   logs|={id+'-'+stage,id+'-'+stage+'-remove'};output|={'cases/'+id+'/'+stage+'.'+stream+'.txt'for stream in ('stdout','stderr','syscalls')}
  if kind in ('live-lock','cancel','deadline'):
   logs.add(id+'-holder');output|={'cases/'+id+'/'+name+'.json'for name in ('holder-observed','backend-and-fence-released')}
   if kind!='live-lock':output.add('cases/'+id+'/scope-fence-and-block-observed.json')
 return sorted(output|{'logs/'+id+'.'+stream+'.txt'for id in logs for stream in ('stdout','stderr')})
