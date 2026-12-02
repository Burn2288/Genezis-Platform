import hashlib,json,os,subprocess,sys
from pathlib import Path
sys.dont_write_bytecode=True
repo=Path('.dev07-control').resolve();source='47b4d2a5f5d2adaad8f8f586b62a15f5de82e567';delivery='a992803db40bfaf3d5b60085b69389079acf885f';control='5c4c6b66041321c535ca8f27e7c4d23684a4b9c9';base='docs/development/DEV-07/'
sys.path.insert(0,str(Path('.dev07-next-source/docs/development/DEV-07/qualification').resolve()))
from privacy import Guard
guard=Guard();git=lambda *args,**kw:subprocess.check_output(['git','-c','safe.directory='+repo.as_posix(),'-C',str(repo),*args],**kw)
out=Path('.ci7/handoff-public').resolve();assert not out.exists();out.mkdir()
def persist(name,data):guard.persist(out/name,data)
summary=json.loads(Path('.ci7/SUCCESS_VERIFICATION.json').read_bytes());proof=json.loads(Path('.ci7/DELIVERY_APPLICABILITY.json').read_bytes());streams=json.loads(Path('.ci7/STREAM_STOP_STATUS.json').read_bytes());assert streams['all_five_idle']and proof['delivery']==delivery
for file in sorted(Path('.ci7/success-metadata').iterdir()):persist('evidence/qualification-run-46917495160/'+file.name,file.read_bytes())
for original,name in [('DELIVERY_APPLICABILITY.json','APPLICABILITY.json'),('DELIVERY_OUTPUTS.json','DELIVERY_OUTPUTS.json'),('SUCCESS_VERIFICATION.json','ENGINEERING_VERIFICATION.json'),('READBACK_RECEIPT.json','READBACK_RECEIPT.json'),('READBACK.stdout.txt','READBACK.stdout.txt'),('READBACK.stderr.txt','READBACK.stderr.txt'),('STREAM_STOP_STATUS.json','STREAM_STOP_STATUS.json'),('MAIN_AND_REFS.json','MAIN_AND_REFS.json')]:persist('evidence/qualification-run-46917495160/'+name,(Path('.ci7')/original).read_bytes())
persist('evidence/qualification-run-46917495160/CI_REVIEW_MANIFEST.json',Path('.ci7/success-46917495160/REVIEW_MANIFEST.json').read_bytes())
controls=[]
for original in ('docs/development/DEV-07/qualification/control_binding.json','docs/development/DEV-07/CONTROL_APPROVAL.json','.github/workflows/dev07-qualification.yml'):
 data=git('show',control+':'+original);dest='evidence/control-5c4c6b66/'+original;persist(dest,data);metadata=git('ls-tree',control,'--',original).decode().split('\t')[0].split()
 controls.append({'input_role':'external_control','origin_commit':control,'origin_path':original,'mode':metadata[0],'type':metadata[1],'git_blob':metadata[2],'sha256':hashlib.sha256(data).hexdigest(),'report_carrier_path':base+dest})
persist('evidence/qualification-run-46917495160/CONTROL_INPUTS.json',(json.dumps(controls,indent=2)+'\n').encode())
result={'status':'READY_FOR_DEV_07_AUDIT','engineering_progress':100,'weights':{'baseline_norms_ownership_seams':10,'connection':15,'identity_privileges_phase0':15,'migration':20,'startup':20,'qualification_regression_delivery':20},'source':source,'source_tree':proof['source_tree'],'delivery':delivery,'delivery_tree':proof['delivery_tree'],'control':control,'run_id':46917495160,'job_id':143589443631,'artifact_id':15627001385,'artifact_zip_sha256':summary['artifact_zip_sha256'],'source_entries_preserved':14873,'actual_allowlisted_outputs':4730,'minimal_delivery_entries':19603,'ordinary_tests_actually_executed':281,'old_ordinary_names_preserved_with_multiplicity':257,'old_isolated_names':5,'old_isolated_executions':17,'all_isolated_name_executions':summary['isolated_name_executions'],'requirements_passed':68,'new_actual_cases':66,'old_A_N_rows':35,'old_R2_rows':14,'legacy_counts':summary['legacy_counts'],'all_five_engineering_streams_stopped':True,'streams':[{'stream':i,'progress':100,'state':'ENGINEERING_COMPLETE_STOPPED'}for i in range(1,6)],'DEV_01_06':'CLOSED_AUDIT1_PASS_AUDIT2_PASS_MERGED_VERIFIED','audit_1':'PENDING','audit_2':'PENDING','merge':'NOT_MERGED','achieved_level':'NONE','production_ready':False,'DEV08':'NOT_AUTHORIZED','independent_audit_decision_granted':False,'qualified_source_snapshots':'Original README/RESULT/HANDOFF/matrices remain exact prequalification input bytes. This added FINAL_RESULT and FINAL_HANDOFF report the completed actual execution.','first_failed_source_preserved':'bd5757b3c60ff042a54d7b6fafef45d80116d77c','first_failed_run_preserved':46912365618,'first_failure_evidence':'c0151f8b20e86c7ce46690cd6647fa02f54b9ab3'}
persist('FINAL_RESULT.json',(json.dumps(result,indent=2)+'\n').encode())
handoff=f'''# DEV-07 — единый инженерный handoff

Статус: **READY_FOR_DEV_07_AUDIT**. Инженерная работа — **100%**. Все пять существующих инженерных потоков остановлены. Независимые AUDIT_1 и AUDIT_2 пока PENDING; инженерные проверки не являются их решениями.

| Объект | Commit | Tree |
| --- | --- | --- |
| Квалифицированный X7 | `{source}` | `{proof['source_tree']}` |
| Минимальная поставка D7 | `{delivery}` | `{proof['delivery_tree']}` |
| Внешний контроль C7 | `{control}` | `3284e49890572ac8f29f75ba4d506443528a1926` |

Репозиторий: https://github.com/Burn2288/Genezis-Platform . Source — `dev/dev-07-qualification-fix`; delivery — `dev/dev-07-delivery`; control — `auditor/dev07-approved-qualification`. Все проверки и решения применять к точным SHA, а не к будущему состоянию ветки.

Фактический CI: https://github.com/Burn2288/Genezis-Platform/actions/runs/46917495160 . Job `143589443631`, attempt 1, conclusion **success**, включая read-only collector. Artifact `15627001385`; ZIP SHA-256 `{summary['artifact_zip_sha256']}`. Официальный digest сверён с полученным ZIP; повторный read-only запуск неизменённого collector воспроизвёл тот же CI review manifest. Локальный readback использует реальный CPython 3.12.16 через стандартный Windows venv launcher; продуктовые тесты им повторно не выполнялись.

D7 содержит **ровно 14 873 неизменённых входа X7 и 4 730 фактических allowlisted outputs**, всего 19 603 Git-записи. Отличие от X7 — исключительно добавление `docs/development/DEV-07/evidence/final/`. Для каждого входа сохранены path/mode/type/blob и SHA-256; для каждого raw output проверены Git blob и SHA-256. Доказательство: `evidence/qualification-run-46917495160/APPLICABILITY.json`, полный output inventory — `DELIVERY_OUTPUTS.json`, полный qualified input inventory — `evidence/final/SOURCE_INPUTS.json`.

Этот отдельный reporting carrier добавляет handoff, API metadata, raw job log, control-role inputs, readback receipts и финальный статус без изменения D7. Его commit указывается во внешнем сообщении передачи, чтобы избежать self-SHA цикла. Все исходные квалифицированные README/RESULT/HANDOFF/matrices сохранены как prequalification snapshots; текущий итог находится в **FINAL_RESULT.json** и данном **FINAL_HANDOFF.md**. Новая отчётность не подменяет квалифицированные входы и не требует повторной дорогой квалификации.

## Фактическое покрытие

- 281 обычный Rust-тест; все прежние 257 имён и их multiplicity сохранены.
- Все восемь обнаруженных isolated-имён выполнены. Старые пять имён имеют ровно 17 требуемых запусков; новый PG matrix — 55 native invocations, S1 real TLS test — 1, S2 operator — 1. Operator test обозначен отдельно и не является TLS admission.
- Все 68 требований A–R прошли: 66 новых фактических DB/native/CLI-сценариев плюс locked build и полная регрессия. `evidence/final/REQUIREMENTS_RESULTS.json` сохраняет нормативное основание, scope, expected/actual, exit, evidence, точные source/tree и imitations.
- Сохранены и фактически проверены прежние 35 A–N и 14 R2-строк; 89 CLI, 9 audit probes, 31 extra controls; 66 DEV03 variants, 35 path controls, 151 DEV02 vectors, 12 findings, 86 audit controls, 106 UTC cases, 49 DEV04 R1 directory controls. Старые программы, pins и ожидаемые результаты не менялись.
- PostgreSQL 16.8 (`server_version_num=160008`) и pinned image; фактические TLS/credential/ambient negatives, privilege/catalog observations, буквальные восемь phase-zero таблиц, schema-zero denial, ledger history/drift/gap/duplicate/status/range checks, реальные advisory locks, атомарность SQL+ledger и rollback, signed-plan suffix, startup ordering/NOT_READY, traces и cleanup. Все runtime/installer/operator ограничения остаются явно обозначенными в исходном задании и raw evidence.

## Границы и сохранность

Production DB source/installation/maintenance authority не создаётся. Production DDL и admission закрыты при отсутствии будущего полномочия; isolated debug harness не является авторизованным Phase0Installer. Приложение не получает READY/listeners/serve admission. Полные ConfigController, durable CAS, UnitOfWork, product/OP/custody/cold migration tables, mandatory audit subsystem и Telegram/Mini App не включены. Пакет не объявляет завершёнными все roadmap tasks №2/№3.

SQLx 0.8.3 имеет явную локальную patch revision: только exclusive configured CA roots и additive options constructor без ambient defaults. Проверены официальные archives и 204 включённых upstream файла; это не unmodified upstream claim. Cargo lock сохраняет прежние координаты кроме обоснованного bitflags 2.13.2→2.9.4 для необходимого SQLx/serde разрешения. Подробности и SHA — в `evidence/CHIEF_OFFICIAL_CRATE_REVIEW.json`, `CHIEF_SQLX_MINIMAL_DIFF.patch`, `CHIEF_LOCK_REVIEW.json`.

Единственная адаптация старого identity-test setup — два обязательных приватных поля через фактическую synthetic installed verification; исходные assertions и имя сохранены. Полное сравнение старого файла и source mapping опубликованы в S4 evidence/CHIEF_S4_REVIEW. Отдельная последняя HELP-коррекция возвращает старую фразу, не меняя тест.

Первый source `bd5757b3c60ff042a54d7b6fafef45d80116d77c`, control `7bd5d9d72f58bc4c3867668b636bcd69c8c91137`, failed CI `46912365618` и оригинальные diagnostics сохранены в `evidence/qualification-attempt-1/`. Причина воспроизведена на том же source: прежний HELP assertion. S4 исправил ровно одну строку; S5 добавил bounded сохранение глубоких failure logs до flattening и доказал его на actual failed child и negative partial selfcheck. Новая полная квалификация проведена вследствие этих материальных изменений, а не ради отчётности или случайной повторной попытки.

Main подтверждён неизменным: `06dd02ce55f27cd5c202ab285d6942adb286bc2a`. Frozen D2 tree: `edc8f929ceea476e7a3a269e6417b69d10247f5f`. Наблюдение remote refs и состояния пяти потоков опубликовано рядом с qualification metadata. Private fixtures, DSN, passwords, private TLS/signing material, source scratch и исполняемые тестовые binaries не включены в outputs. Фактические cleanup receipts и privacy checks сохранены.

## Запрос обоим существующим независимым аудиторам

Получить два самостоятельных заключения по **одним и тем же X7/D7/C7 и всему первоначальному DEV-07 scope**, с проверкой применимости evidence и сохранности старых регрессий. Инженерный статус 100% и CI success не подменяют независимый PASS. Если для самостоятельного решения нужен дополнительный адресный replay, указать точный scope; его организацию владелец разрешил на постоянной основе.

Не создавать дополнительных агентов/сессий/reviewers, не использовать S5 как второго аудитора и не редактировать квалифицированный продукт/тесты. При конкретных замечаниях адресная коррекция выполняется после распоряжения Главного аудитора. После двух положительных заключений Chief сформирует точный merge candidate и докажет применимость обоих аудитов к нему. Фактический merge требует **отдельного разрешения владельца** на конкретный кандидат.

DEV-01–DEV-06 CLOSED/MERGED; DEV-07 merge NOT_MERGED; `achieved_level=NONE`, `production_ready=false`, DEV-08 NOT_AUTHORIZED. Deployment не выполнялся.
'''
persist('FINAL_HANDOFF.md',handoff.encode())
persist('FINAL_STREAM_REPORTS.md',('DEV-07 engineering 100%; fixed weights 10+15+15+20+20+20 earned by actual results and minimal D7.\n\n'+''.join(f'Stream {i}: 100%, ENGINEERING_COMPLETE_STOPPED.\n'for i in range(1,6))+'\nApp metadata confirms all five existing streams idle. No new engineering agent/session. CI and immutable input/output evidence are in FINAL_HANDOFF; independent decisions remain pending.\n').encode())
persist('evidence/qualification-run-46917495160/PUBLICATION_PROCEDURE.py',Path(__file__).read_bytes())
persist('evidence/qualification-run-46917495160/DELIVERY_PROCEDURE.py',Path('.dev07-review/create-delivery.py').read_bytes())
persist('evidence/qualification-run-46917495160/READBACK_PROCEDURE.py',Path('.dev07-review/verify-success.py').read_bytes())
files=sorted(p for p in out.rglob('*')if p.is_file());hashes={p.relative_to(out).as_posix():hashlib.sha256(p.read_bytes()).hexdigest()for p in files};persist('FINAL_REPORT_HASHES.json',(json.dumps(hashes,indent=2)+'\n').encode());files=sorted(p for p in out.rglob('*')if p.is_file())
paths=[base+p.relative_to(out).as_posix()for p in files];oids=git('hash-object','-w','--no-filters','--stdin-paths',input=('\n'.join(p.as_posix()for p in files)+'\n').encode()).decode().splitlines();assert len(oids)==len(paths)
index=Path('.ci7/handoff.index').resolve();assert not index.exists();env=dict(os.environ,GIT_INDEX_FILE=str(index));git('read-tree',delivery,env=env);git('update-index','-z','--index-info',input=b''.join(('100644 '+oid+'\t'+p).encode()+b'\0'for oid,p in zip(oids,paths)),env=env)
tree=git('write-tree',env=env).decode().strip();commit=git('commit-tree',tree,'-p',delivery,input=b'docs(dev07): deliver final engineering handoff and exact applicability for independent audits\n').decode().strip()
def entries(ref):return{row.split(b'\t',1)[1]:row.split(b'\t',1)[0]for row in git('ls-tree','-r','-z',ref).split(b'\0')if row}
before=entries(delivery);after=entries(commit);assert len(after)==len(before)+len(files)and all(after.get(p)==v for p,v in before.items());assert set(after)-set(before)=={p.encode()for p in paths}
git('update-ref','refs/heads/dev/dev-07-audit-handoff',commit,'0'*40)
tuple={'source':source,'source_tree':proof['source_tree'],'delivery':delivery,'delivery_tree':proof['delivery_tree'],'handoff':commit,'handoff_tree':tree,'control':control,'handoff_added_metadata_files':len(files),'all_19603_delivery_entries_preserved':True,'engineering_status':'READY_FOR_DEV_07_AUDIT','engineering_progress':100,'audit_1':'PENDING','audit_2':'PENDING','merge':'NOT_MERGED'}
Path('.ci7/HANDOFF_TUPLE.json').write_bytes((json.dumps(tuple,indent=2)+'\n').encode());print(json.dumps(tuple))
