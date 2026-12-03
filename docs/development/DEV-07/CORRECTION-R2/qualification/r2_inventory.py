"""Finite signed SQL admission requirements and deterministic output policy."""
import json
from pathlib import Path
R2=Path('docs/development/DEV-07/CORRECTION-R2')
CB_IDS=('R2-columns256','R2-columns257')
def cases(repo,subset=None):
 rows=json.loads((Path(repo)/R2/'fixtures/r2_cases.json').read_bytes());ids=[c['id']for c in rows];assert len(ids)==len(set(ids))==10
 if subset is not None:
  assert len(subset)==len(set(subset))==2 and set(subset)==set(CB_IDS),'INVALID_TARGETED_SUBSET'
  rows=[c for c in rows if c['id']in subset]
 return rows
def stages(case):return ['baseline','r2-admission']+(['startup']if case['accept']else[])
def definitions(repo):
 return {c['id']:{'accept':c['accept'],'expected':c['expected'],'table':c['table'],'column':c['column'],'sql':c['sql'],'norm':'62093 acceptance1-6 and supported_effects representability consistency','evidence':['sql-admission-r2/RESULT.json','sql-admission-r2/CLEANUP.json','sql-admission-r2/logs/'+c['id']+'-before-readonly.stdout.txt','sql-admission-r2/logs/'+c['id']+'-after-admission.stdout.txt']+['sql-admission-r2/cases/'+c['id']+'/'+s+'.stdout.txt'for s in stages(c)]}for c in cases(repo)if c['id']not in CB_IDS}
def paths(repo,subset=None):
 output={'RESULT.json','CLEANUP.json','INITIALIZATION.json','SIGNED_PUBLIC_BINDINGS.json'}
 logs={'signed-fixture','r2-signed-fixture','tools-image','migration-role','server-version','psql-version','docker-version','openssl-version','image','network','volume-data','volume-certificates','certificate-custody','start-pg','pg-version','fixture-role','cleanup-container-0','cleanup-network'}
 logs|={'volume-r2-'+k for k in ('release','context','registry','trusted','input','secrets','evidence')};logs|={'cleanup-volume-'+str(i)for i in range(9)}
 for c in cases(repo,subset):
  id=c['id'];logs|={id+'-'+s for s in ('reset','phase0','marker','grants','provision','identity-before','blank-ledger','before-readonly','after-admission','after-readonly','identity-after')}
  if c['id']in CB_IDS:logs.add(id+('-all-columns'if c['accept']else'-explicit-absence'))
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

def column_definitions(repo):
 return {c['id']:{'accept':c['accept'],'expected':c['expected'],'sql':c['sql'],'columns':c['columns'],'norm':'APPROVED_EXECUTION DISPOSITION-256; existing observer per-table256 limit','evidence':['sql-admission-r2/RESULT.json','sql-admission-r2/logs/'+c['id']+('-all-columns'if c['accept']else'-explicit-absence')+'.stdout.txt']}for c in cases(repo)if c['id']in CB_IDS}
def historical_r2_inventory(repo):
 import hashlib
 raw=(Path(repo)/R2/'COLUMN-BUDGET/stream-5/HISTORICAL_R2_ACCEPTED_INVENTORY.json').read_bytes();assert hashlib.sha256(raw).hexdigest()=="199dae4e5cc677c56b2e99d08003d503f2db80a677c129de4744d7fd152733e0"
 r=json.loads(raw);assert len(r['ordinary'])==289 and len(r['isolated_names'])==11 and sum(r['isolated_name_executions'].values())==155
 return r

def source_order(repo,source):
 import hashlib,subprocess
 path='crates/runtime/src/postgres/migration.rs';raw=subprocess.check_output(['git','-C',str(repo),'show',source+':'+path]);s=raw.decode()
 admission=s[s.index('fn validate_fixture_effects('):s.index('///',s.index('fn validate_fixture_effects('))] if '///'in s[s.index('fn validate_fixture_effects('):]else s[s.index('fn validate_fixture_effects('):]
 assert 'if table.columns.len() > 256 {'in admission and 'return Err(MigrationError::UnsupportedSql);'in admission
 parser=s[s.index('fn parse_fixture_sql('):s.index('fn fixture_sql(')];assert 'validate_fixture_effects(&tables)?;'in parser
 assert 'parse_fixture_sql(sql).map(|(_, tables)| tables)'in s[s.index('fn supported_effects('):s.index('fn validate_fixture_effects(')]
 assert 'parse_fixture_sql(sql).map(|(sql, _)| sql)'in s[s.index('fn fixture_sql('):s.index('fn next_plan_sequence(')]
 body=s[s.index('pub async fn apply_next_fixture('):];tokens=['fixture_sql(step.sql_bytes())?;','.connection_mut()','raw.begin().await','acquire(&mut tx','sqlx::raw_sql('];positions=[body.index(t)for t in tokens];assert positions==sorted(positions)
 return {'kind':'static_source_order_not_snapshot_inference','source':source,'path':path,'sha256':hashlib.sha256(raw).hexdigest(),'ordered_tokens':dict(zip(tokens,positions))}
