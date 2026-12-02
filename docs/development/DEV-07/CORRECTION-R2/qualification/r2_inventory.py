"""Finite signed SQL admission requirements and deterministic output policy."""
import json
from pathlib import Path
R2=Path('docs/development/DEV-07/CORRECTION-R2')
def cases(repo):return json.loads((Path(repo)/R2/'fixtures/r2_cases.json').read_bytes())
def stages(case):return ['baseline','r2-admission']+(['startup']if case['accept']else[])
def definitions(repo):
 return {c['id']:{'accept':c['accept'],'expected':c['expected'],'table':c['table'],'column':c['column'],'sql':c['sql'],'norm':'62093 acceptance1-6 and supported_effects representability consistency','evidence':['sql-admission-r2/RESULT.json','sql-admission-r2/CLEANUP.json','sql-admission-r2/logs/'+c['id']+'-before-readonly.stdout.txt','sql-admission-r2/logs/'+c['id']+'-after-admission.stdout.txt']+['sql-admission-r2/cases/'+c['id']+'/'+s+'.stdout.txt'for s in stages(c)]}for c in cases(repo)}
def paths(repo):
 output={'RESULT.json','CLEANUP.json','INITIALIZATION.json','SIGNED_PUBLIC_BINDINGS.json'}
 logs={'signed-fixture','r2-signed-fixture','tools-image','migration-role','server-version','psql-version','docker-version','openssl-version','image','network','volume-data','volume-certificates','certificate-custody','start-pg','pg-version','fixture-role','cleanup-container-0','cleanup-network'}
 logs|={'volume-r2-'+k for k in ('release','context','registry','trusted','input','secrets','evidence')};logs|={'cleanup-volume-'+str(i)for i in range(9)}
 for c in cases(repo):
  id=c['id'];logs|={id+'-'+s for s in ('reset','phase0','marker','grants','provision','identity-before','blank-ledger','before-readonly','after-admission','after-readonly','identity-after')}
  if c['accept']:logs|={id+'-'+s for s in ('actual-commit','runtime-select','before-startup','after-startup')}
  for stage in stages(c):
   logs|={id+'-'+stage,id+'-'+stage+'-remove'};output|={'cases/'+id+'/'+stage+'.'+stream+'.txt'for stream in ('stdout','stderr','syscalls')}
 return sorted(output|{'logs/'+id+'.'+stream+'.txt'for id in logs for stream in ('stdout','stderr')})

def historical_inventory(repo):
 import hashlib
 raw=(Path(repo)/R2/'stream-5/HISTORICAL_R1_ACCEPTED_INVENTORY.json').read_bytes();assert hashlib.sha256(raw).hexdigest()=="3cb3244619d1bc37c1b1f88617d26bfdd61f2c03ab7e3345b303c1ca362d8c6d"
 r=json.loads(raw);assert len(r['ordinary'])==286 and len(r['isolated_names'])==11 and sum(r['isolated_name_executions'].values())==136
 return r

def rollback_sql(repo):
 import ast
 tree=ast.parse((Path(repo)/'docs/development/DEV-07/fixtures/release.py').read_text());found=[]
 for node in ast.walk(tree):
  if isinstance(node,ast.If)and isinstance(node.test,ast.Compare)and any(isinstance(c,ast.Constant)and c.value=='rollback'for c in node.test.comparators):
   for stmt in node.body:
    if isinstance(stmt,ast.Assign)and isinstance(stmt.value,ast.Constant)and isinstance(stmt.value.value,bytes):found.append(stmt.value.value)
 assert len(found)==1
 return found[0]
