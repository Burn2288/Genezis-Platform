"""Separate R1 reporting carrier; never overwrite any qualified/delivery input."""
import hashlib,json,os,subprocess,sys
from pathlib import Path
sys.dont_write_bytecode=True
repo=Path('.dev07-checkout').resolve();control_repo=Path('.dev07-control').resolve();root=Path('.ci7-r1').resolve();base='docs/development/DEV-07/CORRECTION-R1/'
summary=json.loads((root/'SUCCESS_VERIFICATION.json').read_bytes());proof=json.loads((root/'DELIVERY_APPLICABILITY.json').read_bytes());stops=json.loads((root/'STREAM_STOP_STATUS.json').read_bytes())
assert summary['all_requirements_pass']and proof['source']==summary['source']and stops['all_five_idle']
source=summary['source'];delivery=proof['delivery'];control=summary['control'];run=summary['run_id']
git=lambda *args,**kw:subprocess.check_output(['git','-c','safe.directory='+repo.as_posix(),'-C',str(repo),*args],**kw)
cgit=lambda *args:subprocess.check_output(['git','-c','safe.directory='+control_repo.as_posix(),'-C',str(control_repo),*args])
sys.path.insert(0,str(Path('.dev07-r1-source/docs/development/DEV-07/qualification').resolve()));from privacy import Guard
guard=Guard();out=root/'handoff-public';assert not out.exists();out.mkdir()
def persist(name,data):guard.persist(out/name,data)
def document(name,value):persist(name,(json.dumps(value,indent=2,ensure_ascii=False)+'\n').encode())
for file in sorted((root/('metadata-'+str(run))).iterdir()):persist('evidence/qualification-run-'+str(run)+'/'+file.name,file.read_bytes())
for original,name in [('DELIVERY_APPLICABILITY.json','APPLICABILITY.json'),('DELIVERY_OUTPUTS.json','DELIVERY_OUTPUTS.json'),('SUCCESS_VERIFICATION.json','ENGINEERING_VERIFICATION.json'),('READBACK_RECEIPT.json','READBACK_RECEIPT.json'),('READBACK.stdout.txt','READBACK.stdout.txt'),('READBACK.stderr.txt','READBACK.stderr.txt'),('STREAM_STOP_STATUS.json','STREAM_STOP_STATUS.json'),('MAIN_AND_REFS.json','MAIN_AND_REFS.json')]:persist('evidence/qualification-run-'+str(run)+'/'+name,(root/original).read_bytes())
first_readback=json.loads((root/'readback-attempt-1/READBACK_RECEIPT.json').read_bytes())
document('evidence/local-readback-attempt-1/ENVIRONMENT_NOTE.json',{'kind':'LOCAL_READ_ONLY_ENVIRONMENT_FAILURE_NOT_CI_FAILURE','actual_exit':first_readback['actual_exit'],'source':first_readback['source'],'collector_sha256':first_readback['collector_sha256'],'raw_local_stderr_sha256':first_readback['stderr_sha256'],'error_class':'Git dubious ownership: managed sandbox clone owner differs from elevated readback process user','resolution':'Process-scoped safe.directory for this exact already verified clone, no global config/source/index/version/pin changes','private_environment_fields':'Local workstation account/SID details omitted from public note; full raw error retained locally','product_tests_reexecuted':False,'successful_readback':'evidence/qualification-run-'+str(run)+'/READBACK_RECEIPT.json'})
persist('evidence/qualification-run-'+str(run)+'/CI_REVIEW_MANIFEST.json',(root/('success-'+str(run))/'REVIEW_MANIFEST.json').read_bytes())
roles=[]
for p in ('docs/development/DEV-07/qualification/control_binding.json','docs/development/DEV-07/CORRECTION-R1/CONTROL_APPROVAL.json','.github/workflows/dev07-qualification.yml'):
 data=cgit('show',control+':'+p);dest='evidence/control-'+control[:8]+'/'+p;persist(dest,data);mode,kind,oid=cgit('ls-tree',control,'--',p).split(b'\t')[0].decode().split();roles.append({'input_role':'external_control','origin_commit':control,'origin_path':p,'mode':mode,'type':kind,'git_blob':oid,'sha256':hashlib.sha256(data).hexdigest(),'carrier_path':base+dest})
document('evidence/qualification-run-'+str(run)+'/CONTROL_INPUTS.json',roles)
qualified=root/('validated-'+str(run))/'evidence';oldrows=json.loads((qualified/'REQUIREMENTS_RESULTS.json').read_bytes());r1rows=json.loads((qualified/'R1_REQUIREMENTS_RESULTS.json').read_bytes())
document('ACCEPTANCE_RESULTS.json',{'status':'ACTUAL_FROZEN_SOURCE_REQUIREMENTS_PASS_NOT_AUDIT','source':source,'tree':summary['tree'],'run':run,'original_A_R_rows':oldrows,'R1_rows':r1rows,'actual_execution':summary,'audit1':'CORRECTIONS_REQUIRED','audit2':'CORRECTIONS_REQUIRED'})
changes=[]
for line in git('diff','--name-status','--no-renames','47b4d2a5f5d2adaad8f8f586b62a15f5de82e567',source).decode().splitlines():
 status,p=line.split('\t',1);changes.append({'status':status,'path':p})
document('SOURCE_DIFF_VERIFICATION.json',{'status':'EXACT_R1_SOURCE_DIFF_AND_DELIVERY_APPLICABILITY','historical_X7':'47b4d2a5f5d2adaad8f8f586b62a15f5de82e567','corrected_source':source,'corrected_tree':summary['tree'],'changes':changes,'qualified_source_preservation':proof,'phase0_Cargo_vendor_CLI_unchanged':not bool(git('diff','--name-only','47b4d2a5f5d2adaad8f8f586b62a15f5de82e567',source,'--','migrations','Cargo.toml','Cargo.lock','vendor','apps/core').strip()),'workflow_exception':'Recorded supported dispatch after no observed push run; exact branch/source/control/hash/readonly checks retained','source_roles':'Temporary targeted subjects remain historical; final qualification executes exact published corrected source'})
result={'status':'READY_FOR_DEV_07_R1_REAUDIT','engineering_progress':100,'source':source,'source_tree':summary['tree'],'delivery':delivery,'delivery_tree':proof['delivery_tree'],'control':control,'run_id':run,'job_id':summary['job_id'],'artifact_id':summary['artifact_id'],'artifact_zip_sha256':summary['artifact_zip_sha256'],'qualified_source_entries':proof['qualified_source_entries'],'actual_allowlisted_outputs':proof['raw_output_entries'],'delivery_entries':proof['total_delivery_entries'],'ordinary_tests_executed':summary['ordinary_executions'],'isolated_name_executions':summary['isolated_name_executions'],'historical_isolated_invocations':summary['historical_isolated_invocations'],'original_requirements':len(oldrows),'R1_rows':len(r1rows),'old_A_N_rows':summary['old_A_N_rows'],'old_R2_rows':summary['old_R2_rows'],'legacy_counts':summary['legacy_counts'],'privacy_and_cleanup_verified':summary['cleanup_complete']and not summary['privacy_blocked'],'all_five_sessions_idle':True,'S4':'Owner excluded session after retained source; Chief personally completed remaining startup integration/review/qualification without replacement AI','five_original_component_parts_complete':True,'audit1':'CORRECTIONS_REQUIRED','audit2':'CORRECTIONS_REQUIRED','independent_reaudit_required':True,'main_and_frozen_D2':'UNCHANGED','merge':'NOT_MERGED','deployment':'NOT_PERFORMED','DEV08':'NOT_AUTHORIZED','achieved_level':'NONE','production_ready':False,'snapshot_policy':'Qualified progress/readback docs are immutable prequalification snapshots; this separate RESULT/FINAL_HANDOFF states actual completed engineering. No source entry is overwritten.'}
document('RESULT.json',result)
document('FINAL_STREAM_REPORTS.json',{'engineering_progress':100,'sessions':stops,'components':[{'part':'S1 connection/lifecycle review','progress':100},{'part':'S2 physical catalog/privileges','progress':100},{'part':'S3 migration/prefix/fencing','progress':100},{'part':'S4 startup component','progress':100,'author_source':'56883883','completion_owner':'Chief after explicit owner exclusion of S4 session','S4_session_historical_floor':10},{'part':'S5 qualification/delivery evidence','progress':100}],'no_new_AI_sessions':True,'no_tests_repeated_for_waiting':True})
handoff=f'''# DEV-07-CORRECTION-R1 — единый итоговый handoff

Статус **READY_FOR_DEV_07_R1_REAUDIT**, engineering **100%**. Исправление ограничено DEV07-A2-01. Оба независимых аудита сохраняют **CORRECTIONS_REQUIRED** до фактической повторной приёмки; инженерная квалификация не является аудиторским PASS.

| Объект | Commit | Tree |
| --- | --- | --- |
| X7′ — квалифицированный source | `{source}` | `{summary['tree']}` |
| D7′ — минимальная поставка | `{delivery}` | `{proof['delivery_tree']}` |
| C7′ — внешний контроль | `{control}` | `{cgit('rev-parse',control+'^{tree}').decode().strip()}` |

H7′ — данный отдельный reporting carrier. Его SHA/tree передаются внешним сообщением, без self-SHA цикла. Все артефакты опубликованы в Burn2288/Genezis-Platform. Ветки: dev/dev-07-correction-r1, dev/dev-07-correction-r1-delivery, dev/dev-07-correction-r1-handoff; контроль auditor/dev07-approved-qualification. Применимость определяется точными SHA, не будущим состоянием веток.

Фактический CI: https://github.com/Burn2288/Genezis-Platform/actions/runs/{run}, job `{summary['job_id']}`, success включая исходный collector и upload. Artifact `{summary['artifact_id']}`, ZIP SHA-256 `{summary['artifact_zip_sha256']}`. Официальный digest сверён с полученным ZIP; повторный read-only collector неизменённого source воспроизвёл CI review manifest. Продуктовые тесты этим readback не выполнялись.

## Исправление и фактическая приёмка

Один owned read-only observation scope связывает каталог, реальный ledger и проверенный signed applied prefix. Shared session fence на прежнем deployment/lane приобретается до BEGIN/snapshot. Сохраняются абсолютный deadline и rollback/checked unlock/consuming close до PrerequisitesVerified. Ожидаемые физические эффекты выводятся существующим ограниченным parser из фактически APPLIED подписанных SQL bytes; нет SQL replay во время startup, caller-supplied expected list или доверия к одной APPLIED строке. Exact phase0 и запреты неизвестных, отсутствующих, изменённых и future-only объектов сохранены.

T01 сохранён на историческом X7, не повторялся и не включён в corrected discovery как ожидаемый отказ. T02–T10 покрыты21 фактическим R1 case/60 native invocations в полном прогоне; исходный collector проверяет individual physical/ledger/readonly/role/source facts и отрицательные tamper controls. Реальные lock/cancellation/deadline и cleanup подтверждены журналами. Backend release после Drop описан как bounded eventual disconnect observation, не синхронное исчезновение. Begin/close cancellation отдельно не инъецировались; их ownership проверен исходниками. Positive cleanup ordering подтверждён control flow, без отдельной server acknowledgement timeline. Эти пределы сохранены, production readiness не присваивается.

Все {summary['ordinary_executions']} ordinary tests исполнены, прежние281 имени сохранены с кратностью. Все обнаруженные isolated names исполнены по raw counters: {json.dumps(summary['isolated_name_executions'],ensure_ascii=False)}. Исторические17 isolated invocations, исходные66 DEV07 cases/68 A–R rows,35+14 прежних rows и legacy counts {json.dumps(summary['legacy_counts'],ensure_ascii=False)} сохранены. HELP и DEV06 F01/A2-01/A2-02 не ослаблены. Новые два S2 operator tests — отдельное direct-driver/operator coverage, не TLS admission.

## Целостность и контрольные роли

D7′ содержит ровно {proof['qualified_source_entries']} неизменённых qualified source entries и {proof['raw_output_entries']} фактических allowlisted raw outputs, всего {proof['total_delivery_entries']}. Единственная добавка к X7′ — CORRECTION-R1/evidence/final/. Path/mode/type/blob/SHA256 сохранены. Source inventory находится в evidence/final/SOURCE_INPUTS.json; полный output inventory и applicability — evidence/qualification-run-{run}/. H7′ добавляет только отдельную отчётность, сохраняя D7′. Квалифицированные snapshots не переписываются.

31 source program/fixture/Rust input, workflow bytes и5809 output paths закреплены внешним binding; все прежние4730 output paths сохранены. Исходный R1 candidate3ebf30c8/control8de90be6 сохранились как pre-execution history: push принят, run не наблюдался. Поздняя owner correction0955e700 усилила operator exit/image проверки. Последний source и control перезакреплены; фактический запуск использует штатный workflow_dispatch с прежними exact branch/source/tree/hash/readonly условиями. Main не изменялся.

Платформенное прерывание конкретного S5 turn и отдельные preflight/harness failures сохранены в EXECUTION_OBSTACLES_2026-12-02.md и исходном targeted package. Отказы не объявлены PASS и не отнесены без доказательств к продуктовым дефектам. Старые X7/D7/H7/C7 остаются неизменными историческими объектами.

## Организация и ограничения

Все пять исходных частей завершены. Сессии остановлены. По прямому распоряжению владельца S4 исключён после публикации source56883883; его код сохранён, остаток startup лично довёл Chief. Нового агента/сессии/шестого потока нет. FINAL_STREAM_REPORTS.json различает завершение компонента и исторический floor остановленной сессии S4.

Main06dd02ce55f27cd5c202ab285d6942adb286bc2a и frozen D2edc8f929ceea476e7a3a269e6417b69d10247f5f сохранены. Production apply/admission остаются AuthorityUnavailable/DescriptorAuthorityUnavailable; исправленный startup останавливается на DatabaseAuthorityUnavailable. Нет READY, listeners, snapshot activation, deployment или merge. DEV-08 не начат, achieved_level=NONE, production_ready=false.

Двум существующим независимым аудиторам передаются exact X7′/D7′/H7′/C7′ и фактические доказательства для повторной приёмки полного ранее назначенного scope. Исправление одного замечания не подменяет остальные требования. Новые замечания направляются Главному аудитору; самостоятельного расширения объёма нет.
'''
persist('FINAL_HANDOFF.md',handoff.encode())
helpers=out/'evidence/chief-review-tools';helpers.mkdir(parents=True,exist_ok=True)
for name in ('check-r1-source.cjs','verify-r1-targeted.py','check-r1-programs.py','prepare-r1-control.py','verify-r1-ci.py','create-r1-delivery.py','create-r1-handoff.py'):
 persist('evidence/chief-review-tools/'+name,(Path('.dev07-review')/name).read_bytes())
records={p.relative_to(out).as_posix():hashlib.sha256(p.read_bytes()).hexdigest()for p in out.rglob('*')if p.is_file()};document('REPORT_HASHES.json',records)
files=sorted(p for p in out.rglob('*')if p.is_file());paths=[base+p.relative_to(out).as_posix()for p in files]
before={line.split(b'\t',1)[1].decode():line.split(b'\t',1)[0].decode()for line in git('ls-tree','-r','-z',delivery).split(b'\0')if line}
assert not(set(paths)&set(before))
oids=git('hash-object','-w','--no-filters','--stdin-paths',input=('\n'.join(p.as_posix()for p in files)+'\n').encode()).decode().splitlines();assert len(oids)==len(paths)
index=root/'handoff.index';assert not index.exists();env=dict(os.environ,GIT_INDEX_FILE=str(index));git('read-tree',delivery,env=env)
git('update-index','-z','--index-info',input=b''.join(('100644 '+oid+'\t'+p).encode()+b'\0'for p,oid in zip(paths,oids)),env=env)
tree=git('write-tree',env=env).decode().strip();commit=git('commit-tree',tree,'-p',delivery,input=b'handoff(dev07-r1): report verified full qualification and preserve exact delivery\n').decode().strip()
after={line.split(b'\t',1)[1].decode():line.split(b'\t',1)[0].decode()for line in git('ls-tree','-r','-z',commit).split(b'\0')if line};assert all(after.get(p)==v for p,v in before.items())and set(after)-set(before)==set(paths)
git('update-ref','refs/heads/dev/dev-07-correction-r1-handoff',commit,'0'*40)
handoff_tuple={'status':result['status'],'source':source,'source_tree':summary['tree'],'delivery':delivery,'delivery_tree':proof['delivery_tree'],'handoff':commit,'handoff_tree':tree,'control':control,'run_id':run,'report_files':len(paths),'delivery_entries_preserved':len(before),'independent_audit_decision_granted':False}
(root/'HANDOFF_TUPLE.json').write_bytes((json.dumps(handoff_tuple,indent=2)+'\n').encode());print(json.dumps(handoff_tuple))
