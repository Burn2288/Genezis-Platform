"""Separate R2 report carrier, never modifying any qualified source/delivery entry."""
import hashlib,json,os,subprocess,sys
from pathlib import Path
sys.dont_write_bytecode=True
repo=Path('.dev07-checkout').resolve();control_repo=Path('.dev07-control').resolve();root=Path('.ci7-r2').resolve();base='docs/development/DEV-07/CORRECTION-R2/'
summary=json.loads((root/'SUCCESS_VERIFICATION.json').read_bytes());proof=json.loads((root/'DELIVERY_APPLICABILITY.json').read_bytes());stops=json.loads((root/'STREAM_STOP_STATUS.json').read_bytes())
assert summary['all_requirements_pass'] and summary['CI_collection_manifest_identical'] and proof['source']==summary['source'] and stops['all_five_idle']
source=summary['source'];delivery=proof['delivery'];control=summary['control'];run=summary['run_id']
def git(*a,**kw):return subprocess.check_output(['git','-c','safe.directory='+repo.as_posix(),'-C',str(repo),*a],**kw)
def cgit(*a):return subprocess.check_output(['git','-c','safe.directory='+control_repo.as_posix(),'-C',str(control_repo),*a])
sys.path.insert(0,str(Path('.dev07-r2-source/docs/development/DEV-07/qualification').resolve()));from privacy import Guard
guard=Guard();out=root/'handoff-public';assert not out.exists();out.mkdir()
def persist(name,data):guard.persist(out/name,data)
def document(name,value):persist(name,(json.dumps(value,indent=2,ensure_ascii=False)+'\n').encode())
for file in sorted((root/('metadata-'+str(run))).iterdir()):persist('evidence/qualification/'+file.name,file.read_bytes())
for name in ('DELIVERY_APPLICABILITY.json','DELIVERY_OUTPUTS.json','SUCCESS_VERIFICATION.json','READBACK_RECEIPT.json','READBACK.stdout.txt','READBACK.stderr.txt','STREAM_STOP_STATUS.json','MAIN_AND_REFS.json','LOCAL_READBACK_NOTE.json'):
 persist('evidence/qualification/'+name,(root/name).read_bytes())
persist('evidence/qualification/CI_REVIEW_MANIFEST.json',(root/('success-'+str(run))/'REVIEW_MANIFEST.json').read_bytes())
roles=[]
for path in ('docs/development/DEV-07/qualification/control_binding.json',base+'CONTROL_APPROVAL.json','.github/workflows/dev07-qualification.yml'):
 data=cgit('show',control+':'+path);dest='evidence/control/'+path;persist(dest,data);roles.append({'origin_commit':control,'origin_path':path,'carrier_path':base+dest,'sha256':hashlib.sha256(data).hexdigest(),'input_role':'external_control'})
document('CONTROL_INPUTS.json',roles)
qualified=root/('validated-'+str(run))/'evidence';rows={name:json.loads((qualified/name).read_bytes())for name in ('REQUIREMENTS_RESULTS.json','R1_REQUIREMENTS_RESULTS.json','R2_ADMISSION_REQUIREMENTS_RESULTS.json')}
assert all(row['actual']=='PASS' for group in rows.values() for row in group)
document('ACCEPTANCE_RESULTS.json',{'status':'EXECUTED_ENGINEERING_ACCEPTANCE_NOT_INDEPENDENT_AUDIT','source':source,'tree':summary['tree'],'rows':rows,'execution':summary})
changes=[]
for line in git('diff','--name-status','--no-renames','cc43428ff1c55999766e86fcdd38be54cc31920c',source).decode().splitlines():
 status,path=line.split('\t',1);changes.append({'status':status,'path':path})
protected=['migrations','Cargo.toml','Cargo.lock','vendor','apps/core','docs/d2/v2','crates/runtime/src/postgres/inspection.rs','crates/runtime/src/postgres/inspection_tests.rs','crates/runtime/src/postgres/startup.rs','crates/runtime/src/postgres/connection.rs']
assert not git('diff','--name-only','cc43428ff1c55999766e86fcdd38be54cc31920c',source,'--',*protected).strip()
document('SOURCE_DIFF_VERIFICATION.json',{'base':'cc43428ff1c55999766e86fcdd38be54cc31920c','source':source,'tree':summary['tree'],'changes':changes,'protected_paths_unchanged':protected,'source_entry_preservation':proof})
result=dict(summary,status='READY_FOR_DEV_07_R2_REAUDIT',engineering_progress=100,delivery=delivery,delivery_tree=proof['delivery_tree'],audit1='CORRECTIONS_REQUIRED',audit2='CORRECTIONS_REQUIRED',all_five_idle=True,main_unchanged=True,frozen_D2_unchanged=True,merge='NOT_PERFORMED',DEV08='NOT_AUTHORIZED',achieved_level='NONE',production_ready=False)
document('RESULT.json',result)
document('FINAL_STREAM_REPORTS.json',{'S3':'100% common admission and unit evidence integrated','S5':'100% native boundaries, preserved regressions and full qualification evidence','Chief':'100% integration and engineering delivery','S1':'idle, not resumed','S2':'idle, not resumed','S4':'owner excluded, not resumed','no_new_AI_sessions':True,'actual_status':stops})
handoff=f'''# DEV-07-CORRECTION-R2 — единый итоговый handoff

READY_FOR_DEV_07_R2_REAUDIT. Engineering100%. Только DEV07-A2-02 по62093/62094. Исторический R1 PASS первого аудитора и CORRECTIONS_REQUIRED второго сохраняются; новый source требует двух фактических самостоятельных решений. Инженерная квалификация не присваивает независимый PASS.

|Объект|Commit|Tree|
|---|---|---|
|X7″|{source}|{summary['tree']}|
|D7″|{delivery}|{proof['delivery_tree']}|
|C7″|{control}|{cgit('rev-parse',control+'^{tree}').decode().strip()}|

H7″ — отдельный reporting carrier; его SHA/tree передаются внешним сообщением без self-SHA цикла. Все source и D entries сохранены. D добавляет только {proof['raw_output_entries']} actual allowlisted outputs к {proof['qualified_source_entries']} qualified entries.

Единственная продуктовая коррекция — existing parser выполняет общую representability admission до возврата как executor, так и supported_effects: 63-byte identifier limit, normalized duplicate tables/columns, single inline PK. Нового parser/API, усечения или расширения grammar нет. Exact before/after исправленного ошибочного R1 unit assertion и нормативное основание находятся в evidence/stream-3; остальные прежние unit bytes сохранены.

Signed PostgreSQL tests проверяют 63/64-byte таблицы и столбцы, фактическое исполнение допустимого SQL и последующий startup той же БД, unchanged catalog/ledger при отказе. Дополнительные representability controls сохранены. Старый M-rollback по согласованному narrow mapping использует distinct first/second и operator-precreated second: ожидаемый SqlFailed и прежние ledger0/first-absent assertions сохранены; полное before/after catalog/ledger равенство и сохранение second проверяются отдельно. Подписанные before/after inputs и фактические bindings опубликованы в stream-5.

Одна полная квалификация исправленного exact source: https://github.com/Burn2288/Genezis-Platform/actions/runs/{run}, job{summary['job_id']}, artifact{summary['artifact_id']}, ZIP SHA256 {summary['artifact_zip_sha256']}. Фактические counts и все прежние original/R1 плюс новые R2 requirement rows — в ACCEPTANCE_RESULTS.json. Официальный digest сверён, исходный collector read-only повторно воспроизвёл CI review manifest; native product tests этим readback не повторялись.

Прежние R1 архитектурные согласования, исторический T01 и неизменённые исследования не повторялись. Полная квалификация сохраняет старые регрессии. Все пять существующих потоков остановлены; возобновлялись только S3/S5, новые AI/session/reviewer не создавались. Main06dd02ce55f27cd5c202ab285d6942adb286bc2a и frozenD2edc8f929ceea476e7a3a269e6417b69d10247f5f сохранены. Merge/deployment/DEV08 не выполнялись; achieved_levelNONE/production_readyfalse.

Следующий gate — два фактических повторных аудита exact X7″/D7″/H7″/C7″. Только оба PASS позволяют сформировать M7 и проверить применимость обоих заключений к нему. READY_FOR_MAIN_MERGE ещё не присвоен; фактический merge требует разрешения владельца на точный кандидат.
'''
persist('FINAL_HANDOFF.md',handoff.encode())
for name in ('check-r2-source.cjs','prepare-r2-control.py','verify-r2-ci.py','create-r2-delivery.py','create-r2-handoff.py','check-r2-programs.py','verify-r2-targeted.py'):
 persist('evidence/chief-review-tools/'+name,(Path('.dev07-review')/name).read_bytes())
for name in ('R2_PROGRAM_REVIEW_DRAFT.json','R2_TARGETED_SOURCE_ROLLBACK_READBACK.json','R2_TARGETED_COLLECTOR_READBACK.json'):
 persist('evidence/chief-readback/'+name,(Path('.dev07-review')/name).read_bytes())
document('REPORT_HASHES.json',{p.relative_to(out).as_posix():hashlib.sha256(p.read_bytes()).hexdigest()for p in out.rglob('*')if p.is_file()})
files=sorted(p for p in out.rglob('*')if p.is_file());paths=[base+p.relative_to(out).as_posix()for p in files]
def entries(ref):return{line.split(b'\t',1)[1].decode():line.split(b'\t',1)[0].decode()for line in git('ls-tree','-r','-z',ref).split(b'\0')if line}
before=entries(delivery);assert not(set(paths)&set(before))
oids=git('hash-object','-w','--no-filters','--stdin-paths',input=('\n'.join(p.as_posix()for p in files)+'\n').encode()).decode().splitlines();assert len(oids)==len(paths)
index=root/'handoff.index';assert not index.exists();env=dict(os.environ,GIT_INDEX_FILE=str(index));git('read-tree',delivery,env=env)
git('update-index','-z','--index-info',input=b''.join(('100644 '+oid+'\t'+p).encode()+b'\0'for p,oid in zip(paths,oids)),env=env)
tree=git('write-tree',env=env).decode().strip();commit=git('commit-tree',tree,'-p',delivery,input=b'handoff(dev07-r2): preserve qualified source and report actual acceptance\n').decode().strip()
after=entries(commit);assert all(after.get(p)==v for p,v in before.items())and set(after)-set(before)==set(paths)
git('update-ref','refs/heads/dev/dev-07-correction-r2-handoff',commit,'0'*40)
receipt={'status':result['status'],'source':source,'source_tree':summary['tree'],'delivery':delivery,'delivery_tree':proof['delivery_tree'],'handoff':commit,'handoff_tree':tree,'control':control,'run_id':run,'report_files':len(paths),'delivery_entries_preserved':len(before),'independent_audit_decision_granted':False}
(root/'HANDOFF_TUPLE.json').write_bytes((json.dumps(receipt,indent=2)+'\n').encode());print(json.dumps(receipt))
