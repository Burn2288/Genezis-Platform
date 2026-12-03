"""Separate R2 report carrier, never modifying any qualified source/delivery entry."""
import hashlib,json,os,subprocess,sys
from pathlib import Path
sys.dont_write_bytecode=True
repo=Path('.dev07-checkout').resolve();control_repo=Path('.dev07-control').resolve();root=Path('.ci7-cb').resolve();base='docs/development/DEV-07/CORRECTION-R2/COLUMN-BUDGET/'
summary=json.loads((root/'SUCCESS_VERIFICATION.json').read_bytes());proof=json.loads((root/'DELIVERY_APPLICABILITY.json').read_bytes());stops=json.loads((root/'STREAM_STOP_STATUS.json').read_bytes())
assert summary['all_requirements_pass'] and summary['CI_collection_manifest_identical'] and proof['source']==summary['source'] and stops['all_five_idle']
source=summary['source'];delivery=proof['delivery'];control=summary['control'];run=summary['run_id']
def git(*a,**kw):return subprocess.check_output(['git','-c','safe.directory='+repo.as_posix(),'-C',str(repo),*a],**kw)
def cgit(*a):return subprocess.check_output(['git','-c','safe.directory='+control_repo.as_posix(),'-C',str(control_repo),*a])
sys.path.insert(0,str(Path('.dev07-cb-source/docs/development/DEV-07/qualification').resolve()));from privacy import Guard
guard=Guard();out=root/'handoff-public';assert not out.exists();out.mkdir()
def persist(name,data):guard.persist(out/name,data)
def document(name,value):persist(name,(json.dumps(value,indent=2,ensure_ascii=False)+'\n').encode())
for file in sorted((root/('metadata-'+str(run))).iterdir()):persist('evidence/qualification/'+file.name,file.read_bytes())
for name in ('DELIVERY_APPLICABILITY.json','DELIVERY_OUTPUTS.json','SUCCESS_VERIFICATION.json','READBACK_RECEIPT.json','READBACK.stdout.txt','READBACK.stderr.txt','STREAM_STOP_STATUS.json','MAIN_AND_REFS.json','S3_CHIEF_ACCEPTANCE.json','SOURCE_SCOPE_REVIEW.json','AUDITOR_CONTINUITY.json'):
 persist('evidence/qualification/'+name,(root/name).read_bytes())
persist('evidence/qualification/CI_REVIEW_MANIFEST.json',(root/('success-'+str(run))/'REVIEW_MANIFEST.json').read_bytes())
roles=[]
for path in ('docs/development/DEV-07/qualification/control_binding.json',base+'CONTROL_APPROVAL.json','.github/workflows/dev07-qualification.yml'):
 data=cgit('show',control+':'+path);dest='evidence/control/'+path;persist(dest,data);roles.append({'origin_commit':control,'origin_path':path,'carrier_path':base+dest,'sha256':hashlib.sha256(data).hexdigest(),'input_role':'external_control'})
document('CONTROL_INPUTS.json',roles)
qualified=root/('validated-'+str(run))/'evidence';rows={name:json.loads((qualified/name).read_bytes())for name in ('REQUIREMENTS_RESULTS.json','R1_REQUIREMENTS_RESULTS.json','R2_ADMISSION_REQUIREMENTS_RESULTS.json','COLUMN_BUDGET_REQUIREMENTS_RESULTS.json')}
assert all(row['actual']=='PASS' for group in rows.values() for row in group)
document('ACCEPTANCE_RESULTS.json',{'status':'EXECUTED_ENGINEERING_ACCEPTANCE_NOT_INDEPENDENT_AUDIT','source':source,'tree':summary['tree'],'rows':rows,'execution':summary})
changes=[]
for line in git('diff','--name-status','--no-renames','813d076e37b9b51ade8d54b5d6ab25a479af830e',source).decode().splitlines():
 status,path=line.split('\t',1);changes.append({'status':status,'path':path})
protected=['migrations','Cargo.toml','Cargo.lock','vendor','apps/core','docs/d2/v2','crates/runtime/src/postgres/inspection.rs','crates/runtime/src/postgres/inspection_tests.rs','crates/runtime/src/postgres/startup.rs','crates/runtime/src/postgres/connection.rs']
assert not git('diff','--name-only','813d076e37b9b51ade8d54b5d6ab25a479af830e',source,'--',*protected).strip()
document('SOURCE_DIFF_VERIFICATION.json',{'base':'813d076e37b9b51ade8d54b5d6ab25a479af830e','source':source,'tree':summary['tree'],'changes':changes,'protected_paths_unchanged':protected,'source_entry_preservation':proof})
result=dict(summary,status='READY_FOR_DEV_07_COLUMN_BUDGET_REAUDIT',engineering_progress=100,delivery=delivery,delivery_tree=proof['delivery_tree'],audit1='CORRECTIONS_REQUIRED',audit2='CORRECTIONS_REQUIRED',all_five_idle=True,main_unchanged=True,frozen_D2_unchanged=True,merge='NOT_PERFORMED',DEV08='NOT_AUTHORIZED',achieved_level='NONE',production_ready=False)
document('RESULT.json',result)
document('FINAL_STREAM_REPORTS.json',{'S3':'100% common admission and unit evidence integrated','S5':'100% native boundaries, preserved regressions and full qualification evidence','Chief':'100% integration and engineering delivery','S1':'idle, not resumed','S2':'idle, not resumed','S4':'owner excluded, not resumed','no_new_AI_sessions':True,'actual_status':stops})
handoff=f'''# DEV-07 — DISPOSITION-256 итоговый handoff

READY_FOR_DEV_07_COLUMN_BUDGET_REAUDIT. Engineering100%. Единственный дефект DEV07-A1-03/DEV07-A2-03 — existing256column observer budget отсутствовал в общей SQL admission. Пользователь передал DISPOSITION_APPROVED_FOR_IMPLEMENTATION; Gate62096 закрыт actual approval73182. Оба независимых аудита остаются CORRECTIONS_REQUIRED до фактической повторной приёмки.

|Объект|Commit|Tree|
|---|---|---|
|Qualified source|{source}|{summary['tree']}|
|Minimal raw delivery|{delivery}|{proof['delivery_tree']}|
|External control|{control}|{cgit('rev-parse',control+'^{tree}').decode().strip()}|

Reporting carrier — данный отдельный commit; его SHA/tree передаются внешним сообщением без self-SHA цикла. Все GitHub objects доступны в Burn2288/Genezis-Platform. Ветки: dev/dev-07-r2-column-budget, dev/dev-07-r2-column-budget-delivery, dev/dev-07-r2-column-budget-handoff. Внешний control — auditor/dev07-approved-qualification. Применимость по точнымSHA, не будущим веткам.

## Минимальное исправление и факты

Existing validate_fixture_effects теперь возвращает существующий UnsupportedSql для tables.columns.len()>256. Новый parser/publicAPI/authority не вводились, observer/startup/connection/budgets сохранены. Оба существующих parser wrappers используют одну admission; порядок исходника подтверждает отказ до connection_mut/BEGIN/lock/SQL. Единственный appended unit256/257 сохраняет все прежние assertions и имена.

S5 targeted subset содержит строго2новыхsignedcase,5nativeinvocations. Positive: actual256упорядоченных имён и nullableINTEGERтипов, APPLIEDchecksum, sameDBidentity, read-onlystartup доPrerequisitesVerified/DatabaseAuthorityUnavailable. Negative257: UnsupportedSql, tableabsent/APPLIEDabsent и unchanged catalog/constraints/ledger/marker. Сравнение снимков означает отсутствие сохранённых изменений; порядок доTX доказан отдельным source review, не выводом из snapshot equality. Count/truncation/type/refusal/collector controls и реальныйSqlFailedrollback сохранены.

Одна полная locked квалификация НОВОГО точногоsource: https://github.com/Burn2288/Genezis-Platform/actions/runs/{run}, job{summary['job_id']}, artifact{summary['artifact_id']}, ZIP SHA256{summary['artifact_zip_sha256']}. Официальныйdigest проверен; неизменённыйsource collector read-only воспроизвёл CI review manifest. Продуктовые тесты этимreadbackнеповторялись. Фактическиеordinary={summary['ordinary_executions']}; rawisolatedcounters={json.dumps(summary['isolated_name_executions'])}. Предыдущие289ordinary с кратностью,11names/155oldcalls сохранены, новые результаты считаются отдельно. Acceptance rows68+21+8+2; complete rows иactualcounts в ACCEPTANCE_RESULTS.json/ENGINEERING_VERIFICATION.

HistoricalX813d076e/D b91be467/H14be55c9/C62d48798 остаются неизменными и не переатрибутируются этомуsource. ИсторическиеR1T01/APIсогласования и старые63/64targetedcases радиожидания не повторялись; обязательный полный новый прогон включает все8old+2new admissioncases и прежние регрессии. Actual targeted execution subjects и последующие helper/collector modifications указаны в S5 evidence, не подменены финальнымsource.

## Целостность и организация

D содержит{proof['qualified_source_entries']} unchangedsourceentries +{proof['raw_output_entries']}actualallowlistedoutputs ={proof['total_delivery_entries']}entries. Единственные добавления кX — COLUMN-BUDGET/evidence/final. H сохраняет всеDentries и добавляет отдельные отчёты. Mode/type/path/blob/SHA256 inventories сохранены, полный changedfilelist — SOURCE_DIFF_VERIFICATION.json. Фактическийcontrolbinding публикуется только как внешнийroleinput в отдельномreportingprefix, не сливается вqualifiedsource.

Все5существующих инженерных потоковidle: возобновлялисьтолькоS3/S5, S1/S2/S4оставалисьостановленными. Ни новойИИсессии, ни субагента/reviewer не создавалось. Главныйаудиторпродолжает в уже существующемownerprovidedчатеАудиторGenezis_Platform6; стараясессия5сmaxlength — толькоистория. Main06dd02ce55f27cd5c202ab285d6942adb286bc2a и frozenD2edc8f929ceea476e7a3a269e6417b69d10247f5f сохранены. Merge/deployment/DEV08не выполнялись, achieved_levelNONE/production_readyfalse.

Оба существующих независимых аудитора получают новую точнуюпоставку; согласованиеplanнеявляетсяPASSреализации. M7/READY_FOR_MAIN_MERGE до двухPASSне создаются. ПослеPASSнеобходима применимость обоих заключений к точномукандидату, фактическийmerge требуетownerразрешения.
'''
persist('FINAL_HANDOFF.md',handoff.encode())
for name in ('check-cb-source.cjs','prepare-cb-control.py','verify-cb-ci.py','create-cb-delivery.py','create-cb-handoff.py','check-cb-programs.py','verify-cb-targeted.py'):
 persist('evidence/chief-review-tools/'+name,(Path('.dev07-review')/name).read_bytes())
for name in ('CB_PROGRAM_REVIEW_DRAFT.json','CB_TARGETED_READBACK.json'):
 persist('evidence/chief-readback/'+name,(Path('.dev07-review')/name).read_bytes())
document('REPORT_HASHES.json',{p.relative_to(out).as_posix():hashlib.sha256(p.read_bytes()).hexdigest()for p in out.rglob('*')if p.is_file()})
files=sorted(p for p in out.rglob('*')if p.is_file());paths=[base+p.relative_to(out).as_posix()for p in files]
def entries(ref):return{line.split(b'\t',1)[1].decode():line.split(b'\t',1)[0].decode()for line in git('ls-tree','-r','-z',ref).split(b'\0')if line}
before=entries(delivery);assert not(set(paths)&set(before))
oids=git('hash-object','-w','--no-filters','--stdin-paths',input=('\n'.join(p.as_posix()for p in files)+'\n').encode()).decode().splitlines();assert len(oids)==len(paths)
index=root/'handoff.index';assert not index.exists();env=dict(os.environ,GIT_INDEX_FILE=str(index));git('read-tree',delivery,env=env)
git('update-index','-z','--index-info',input=b''.join(('100644 '+oid+'\t'+p).encode()+b'\0'for p,oid in zip(paths,oids)),env=env)
tree=git('write-tree',env=env).decode().strip();commit=git('commit-tree',tree,'-p',delivery,input=b'handoff(dev07-column-budget): preserve qualified source and report actual acceptance\n').decode().strip()
after=entries(commit);assert all(after.get(p)==v for p,v in before.items())and set(after)-set(before)==set(paths)
git('update-ref','refs/heads/dev/dev-07-r2-column-budget-handoff',commit,'0'*40)
receipt={'status':result['status'],'source':source,'source_tree':summary['tree'],'delivery':delivery,'delivery_tree':proof['delivery_tree'],'handoff':commit,'handoff_tree':tree,'control':control,'run_id':run,'report_files':len(paths),'delivery_entries_preserved':len(before),'independent_audit_decision_granted':False}
(root/'HANDOFF_TUPLE.json').write_bytes((json.dumps(receipt,indent=2)+'\n').encode());print(json.dumps(receipt))
