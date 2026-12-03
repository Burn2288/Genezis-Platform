"""Append final DEV08 engineering reports without changing qualified Source or Delivery entries."""
import hashlib,json,os,subprocess,sys
from collections import Counter
from pathlib import Path
sys.dont_write_bytecode=True
repo=Path('.dev08-checkout').resolve();control_repo=Path('.dev08-control').resolve();root=Path('.ci8').resolve();base='docs/development/DEV-08/'
summary=json.loads((root/'SUCCESS_VERIFICATION.json').read_bytes());proof=json.loads((root/'DELIVERY_APPLICABILITY.json').read_bytes());stops=json.loads((root/'STREAM_STOP_STATUS.json').read_bytes());refs=json.loads((root/'MAIN_AND_REFS.json').read_bytes())
assert summary['all_requirements_pass']and summary['CI_collection_manifest_identical']and stops['all_five_idle']and refs['main_unchanged']and refs['frozen_D2_preserved']
source=summary['source'];delivery=proof['delivery'];control=summary['control'];run=summary['run_id'];qualified=root/('validated-'+str(run))/'evidence'
def git(*a,**kw):return subprocess.check_output(['git','-c','safe.directory='+repo.as_posix(),'-C',str(repo),*a],**kw)
def cgit(*a):return subprocess.check_output(['git','-c','safe.directory='+control_repo.as_posix(),'-C',str(control_repo),*a])
sys.path.insert(0,str(Path('.dev08-source/docs/development/DEV-07/qualification').resolve()));from privacy import Guard
guard=Guard();out=root/'handoff-public';assert not out.exists();out.mkdir()
def persist(name,data):guard.persist(out/name,data)
def document(name,value):persist(name,(json.dumps(value,indent=2,ensure_ascii=False)+'\n').encode())
for file in sorted((root/('metadata-'+str(run))).iterdir()):persist('evidence/qualification/'+file.name,file.read_bytes())
for file in sorted((root/'cancelled-47111479585').iterdir()):persist('evidence/qualification/cancelled-47111479585/'+file.name,file.read_bytes())
persist('evidence/qualification/INT03_WINDOWS_METADATA.json',(root/'INT03_WINDOWS_METADATA.json').read_bytes())
for name in ('DELIVERY_APPLICABILITY.json','DELIVERY_OUTPUTS.json','SUCCESS_VERIFICATION.json','READBACK_RECEIPT.json','READBACK.stdout.txt','READBACK.stderr.txt','STREAM_STOP_STATUS.json','MAIN_AND_REFS.json','CONTROL_APPROVAL.json','LAUNCH_RECORD.json'):
 persist('evidence/qualification/'+name,(root/name).read_bytes())
persist('evidence/qualification/CI_REVIEW_MANIFEST.json',(root/('success-'+str(run))/'REVIEW_MANIFEST.json').read_bytes())
persist('evidence/qualification/SOURCE_SCOPE_REVIEW.json',Path('.dev08-review/SOURCE_SCOPE_REVIEW.json').read_bytes())
persist('evidence/qualification/S5_TARGETED_REPRODUCIBILITY.json',Path('.dev08-review/S5_TARGETED_REPRODUCIBILITY.json').read_bytes())
control_inputs=[]
for path in ('docs/development/DEV-08/qualification/control_binding.json','docs/development/DEV-08/control/APPROVAL.json','.github/workflows/dev08-qualification.yml'):
 data=cgit('show',control+':'+path);dest='evidence/control/'+path;persist(dest,data);control_inputs.append(dict(origin_commit=control,origin_path=path,carrier_path=base+dest,sha256=hashlib.sha256(data).hexdigest(),input_role='external_control'))
document('CONTROL_INPUTS.json',control_inputs)
names=('REQUIREMENTS_RESULTS.json','regression/REQUIREMENTS_RESULTS.json','regression/R1_REQUIREMENTS_RESULTS.json','regression/R2_ADMISSION_REQUIREMENTS_RESULTS.json','regression/COLUMN_BUDGET_REQUIREMENTS_RESULTS.json')
rows={name:json.loads((qualified/name).read_bytes())for name in names};assert [len(v)for v in rows.values()]==[16,68,21,8,2]
assert all(row['actual']=='PASS'for group in rows.values()for row in group)
r=json.loads((qualified/'RESULT.json').read_bytes());old=json.loads((qualified/'regression/RESULT.json').read_bytes());native=json.loads((qualified/'NATIVE_RECEIPT.json').read_bytes());selfcheck=json.loads((qualified/'logs/native-selfcheck.stdout.txt').read_bytes())
b=json.loads((control_repo/'docs/development/DEV-08/qualification/control_binding.json').read_bytes());baseline=json.loads(git('show',source+':docs/development/DEV-08/fixtures/REGRESSION_BASELINE.json'))
assert not(Counter(baseline['ordinary'])-Counter(r['ordinary_names']))and sum(r['old_isolated_name_executions'].values())==160 and sum(r['new_isolated_name_executions'].values())==33
assert len(r['ordinary_names'])==310 and len(old['ordinary_names'])==308 and len(b['feature_only_ordinary'])==2
assert len(selfcheck['rejected'])==len(set(selfcheck['rejected']))==37 and set(selfcheck['rejected'])==set(b['native_tamper_controls'])
counts=dict(default_ordinary=308,feature_only_ordinary=2,total_ordinary=310,retained_ordinary_counter=290,historical_isolated_names=11,historical_isolated_calls=160,new_native_calls=33,total_isolated_calls=193,new_A_P_rows=16,retained_rows=[68,21,8,2],read_only_tamper_controls=37,legacy_counts=old['legacy_counts'],old_A_N_rows=old['old_A_N_rows'],old_R2_rows=old['old_R2_rows'])
document('ACCEPTANCE_RESULTS.json',dict(status='EXECUTED_ENGINEERING_ACCEPTANCE_NOT_INDEPENDENT_AUDIT',source=source,tree=summary['tree'],rows=rows,counts=counts,native_receipt=native))
scope=json.loads(Path('.dev08-review/SOURCE_SCOPE_REVIEW.json').read_bytes());assert scope['source']==source and scope['tree']==summary['tree']
document('SOURCE_DIFF_VERIFICATION.json',dict(scope,qualified=True,qualification_evidence=dict(run_id=run,job_id=summary['job_id'],artifact_zip_sha256=summary['artifact_zip_sha256'],exact_source_read_only_collection_verified=True),source_entry_preservation=proof,consumed_input_verification='Exact source collector verified all old/new pins; all source path/mode/type/blob entries preserved in D and H'))
result=dict(status='READY_FOR_DEV_08_AUDIT',engineering_progress=100,source=source,source_tree=summary['tree'],delivery=delivery,delivery_tree=proof['delivery_tree'],control=control,control_tree=cgit('rev-parse',control+'^{tree}').decode().strip(),run_id=run,job_id=summary['job_id'],artifact_id=summary['artifact_id'],artifact_zip_sha256=summary['artifact_zip_sha256'],counts=counts,DEV08_audit_1='PENDING_AUDIT',audit_2='UNASSIGNED',comprehensive_audit_gate='DEV12',all_five_idle=True,main_unchanged=True,frozen_D2_unchanged=True,merge='NOT_PERFORMED',deployment='NOT_PERFORMED',DEV09='NOT_STARTED',achieved_level='NONE',production_ready=False)
document('RESULT.json',result)
document('FINAL_STREAM_REPORTS.json',dict(status='ALL_FIVE_ENGINEERING_COMPLETE_AND_IDLE',streams={s:dict(progress=100,state='IDLE',qualification_source=source)for s in ('S1','S2','S3','S4','S5')},actual_status=stops,no_new_AI_sessions=True,no_subagents=True,not_independent_audit=True))
handoff=f'''# DEV-08 — Transaction Foundation / Unit of Work

READY_FOR_DEV_08_AUDIT. Engineering100%; DEV08.audit_1=PENDING_AUDIT. Это инженерная квалификация и передача Главному аудитору, без самостоятельного независимого PASS.

| Объект | Commit | Tree |
| --- | --- | --- |
| Qualified Source X8 | {source} | {summary['tree']} |
| Raw Delivery D8 | {delivery} | {proof['delivery_tree']} |
| External Control C8 | {control} | {result['control_tree']} |

Reporting carrier H8 — данный отдельный commit; его точные SHA/tree передаются внешним сообщением без self-SHA цикла. Репозиторий Burn2288/Genezis-Platform. Ветки: dev/dev-08-source-c1, dev/dev-08-delivery, dev/dev-08-handoff; control: auditor/dev08-approved-qualification. Применимость по точным объектам, не будущему HEAD ветки. Предварительный b6d4254e и его metadata model сохранены без запуска; квалифицирован только указанный X8.

## Реализация и границы

UoW владеет соединением/фиксированным READ COMMITTED/абсолютным deadline и consuming commit; sealed completion obligations не допускают commit без требуемого audit/result. CAS использует точный логический PositiveInteger и проверяемую проекцию PG bigint, без wrap/lost update. Semantic claim предшествует созданию/изменению; replay требует свежей eligibility и возвращает исходный безопасный receipt/result. Mutation, idempotency result, receipt, audit и event связаны одной транзакцией. Отказ обязательного audit откатывает весь набор. Private infrastructure и синтетические данные не дают product/OP authority.

Отсутствующие production installer/Registry/Identity/OP prerequisites сохранены: активный реальный PG-контур изолирован существующим nondefault debug/Linux feature, product authority остается fail-closed. Это назначенный фундамент, не завершение всего Task2/3 и не Telegram/deployment readiness.

33 фактических native cases включают настоящий COMMIT/rollback/drop, concurrency/CAS/idempotency, numeric boundaries, audit refusal и exact same-TX joins. Durable COMMIT с удержанным TLS ACK дает CommitNotConfirmed/NotConfirmed без safe output; новая авторизованная попытка возвращает исходный receipt без повторной mutation/expiry extension. Отдельный настоящий deferred COMMIT rejection дает CommitRejected/Rejected и unchanged state. Полные шесть таблиц сравниваются до/после обычного и запрещенного replay; timestamps не могут продлеваться незаметно.

Timing измеряет execute_fixture после установления соединения: фиксированные deadline/cancellation paths должны дать ожидаемый отказ и elapsed<2s. Это engineering upper bound, не hard realtime и не отдельное доказательство reached-sleep stage. Backend observer имеет общий5s monotonic budget, каждый query/process ограничен remaining и максимум1s. PG16.8 disposable profile явно подтверждает client_connection_check_interval=100ms, роль/TLS/custody и cleanup; не заявляется мгновенная синхронная отмена сервера при Drop или универсальная production SLA.

## Фактическая квалификация и сохранность

Один завершенный полный locked CI: https://github.com/Burn2288/Genezis-Platform/actions/runs/{run}, job{summary['job_id']}, artifact{summary['artifact_id']}, conclusion success. ZIP SHA256: {summary['artifact_zip_sha256']}. Официальный digest проверен; exact-source collector выполнен read-only и воспроизвел CI manifest. Продуктовые проверки этим readback не повторялись.

Предыдущий незавершенный запуск47111479585/job144271088110 на source e7da725af1834bb63df1e0fa9bf07620dda6418b/control f3e97405c668c2b746da801d5402fdf5c19096ee отменен Chief после обнаружения DEV08-INT-03: collector неверно сравнивал пути разных checkout/машин. Официальные cancelled metadata/logs сохранены отдельно; collection/upload были skipped, полного PASS и подтвержденного cleanup для той попытки не заявляется. Исправлен только переносимый collector boundary с девятью metadata negative controls; текущие исходные объекты/квалификация новые, старые refs/objects не переписаны.

Ordinary:308 default +2 feature-only =310; все прежние290 именных multiplicities сохранены. Старые11 isolated names/160 calls сохранены; новые33 native calls отдельно, суммарно193. Матрицы16 A–P и прежние68+21+8+2 PASS; DEV01–06 counts/35+14 rows/DEV07 256–257 и все старые39 программы сохранены. Точные per-name counters, legacy counts и rows — ACCEPTANCE_RESULTS.json и evidence/final. Все37 обязательных read-only tamper controls отвергаются, без повторного исполнения продукта.

Ранние36 development native invocations, PARTIAL и failed attempts сохранены в S5 evidence с исходными subjects/profiles; они не переатрибутированы финальному X8. Старые child labels — историческая область wrapper, не новое product/audit разрешение. Финальная квалификация выполнена на точном X8/C8 с новым source-bound control.

D8 сохраняет все{proof['qualified_source_entries']} Source entries и добавляет только{proof['raw_output_entries']} фактических allowlisted outputs. H8 сохраняет все D8 entries и добавляет отдельные отчеты. Проверены path/mode/type/blob и consumed hashes; SOURCE_DIFF_VERIFICATION.json и evidence/control отделяют внешние inputs от Source. Main e235e7c64d75cbc8a2023b845ddb889b8168989c и frozen D2 edc8f929ceea476e7a3a269e6417b69d10247f5f неизменны.

Все пять существующих потоков IDLE; их результаты интегрированы. Новые агенты/субагенты/ИИ-сессии/reviewers не создавались. Предметная проверка — существующий Главный аудитор; комплексный audit2 и merge на DEV12 по отдельному допуску. Audit2=UNASSIGNED; achieved_level=NONE; production_ready=false. Main merge, deployment и DEV09 не выполнялись.
'''
persist('HANDOFF.md',handoff.encode())
for name in ('verify-ci.py','create-delivery.py','create-handoff.py','check-source.py','check-hardening.py','check-s5-evidence.py','verify-published.py','save-cancelled.py'):
 persist('evidence/chief-review-tools/'+name,(Path('.dev08-review')/name).read_bytes())
document('REPORT_HASHES.json',{p.relative_to(out).as_posix():hashlib.sha256(p.read_bytes()).hexdigest()for p in out.rglob('*')if p.is_file()})
files=sorted(p for p in out.rglob('*')if p.is_file());paths=[base+p.relative_to(out).as_posix()for p in files]
def entries(ref):return{v.split(b'\t',1)[1].decode():v.split(b'\t',1)[0].decode()for v in git('ls-tree','-r','-z',ref).split(b'\0')if v}
before=entries(delivery);assert not(set(paths)&set(before))
oids=git('hash-object','-w','--no-filters','--stdin-paths',input=('\n'.join(p.as_posix()for p in files)+'\n').encode()).decode().splitlines();assert len(oids)==len(paths)
index=root/'handoff.index';assert not index.exists();env=dict(os.environ,GIT_INDEX_FILE=str(index));git('read-tree',delivery,env=env)
git('update-index','-z','--index-info',input=b''.join(('100644 '+oid+'\t'+p).encode()+b'\0'for p,oid in zip(paths,oids)),env=env)
tree=git('write-tree',env=env).decode().strip();commit=git('commit-tree',tree,'-p',delivery,input=b'handoff(dev08): preserve qualified source and report actual engineering acceptance\n').decode().strip()
after=entries(commit);assert all(after.get(p)==v for p,v in before.items())and set(after)-set(before)==set(paths)
git('update-ref','refs/heads/dev/dev-08-handoff',commit,'0'*40)
receipt=dict(status=result['status'],source=source,source_tree=summary['tree'],delivery=delivery,delivery_tree=proof['delivery_tree'],handoff=commit,handoff_tree=tree,control=control,control_tree=result['control_tree'],run_id=run,report_files=len(paths),delivery_entries_preserved=len(before),independent_audit_decision_granted=False)
(root/'HANDOFF_TUPLE.json').write_text(json.dumps(receipt,indent=2)+'\n',encoding='utf-8');print(json.dumps(receipt))
