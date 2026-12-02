# DEV-03-CORRECTION-R1 — повторная статическая приёмка и проверка доказательств, 2026-11-30 UTC

**DEV03-R1-01 = CLOSED_SOURCE_AND_EVIDENCE.**
**DEV-03.audit_1 = BLOCKED_INDEPENDENT_REPLAY.**

Адресное замечание исправлено по результатам независимого чтения кода и сверки фактических опубликованных синтетических входов, подписей и журналов. Новых блокирующих замечаний к назначенной коррекции не выявлено. Новая инженерная коррекция не требуется. Полный PASS DEV-03 не присвоен: независимый исполняемый Rust-прогон по-прежнему недоступен. Это блокер среды аудитора, а не новый дефект продукта. Следующий пакет не назначен. Это продолжение аудита №1, не второй независимый аудит.

## Точные объекты
- Прежний X3: f1f447e984f7f9d8448360ae78949beefdcf1798 / tree c0af642f3ae7962820d6e789afdff40ec1d5685a.
- База первого аудита: 4b8c13de3044baa147929369494bab153ffd1a10 / tree 6836fdec721842f567e01ec880bf8f7da0e40451.
- Проверенный X-prime: a0443a6546721da9fc9aa16e1f44632ea0210cad / tree c85fb08c501321957dc99d5f22d6ea219c5423bb.
- Поставка D-prime: 8d4a5d8543b98da2df0a1369a0c5542daafb2097 / tree c02ee952a42edafd02d7476a6d00e8db01713451.
- Main при чтении: c40fefe4fd4641304b2aeb902df1263f8fd292a0.

GitHub подтвердил HEAD dev/dev-03-correction-r1, оба commit/tree, ancestry от аудиторской базы. Полные списки tree не усечены: 2681 файловая запись X-prime сохранена в D-prime по path/mode/type/blob. Ровно 50 новых путей совпадают с закреплённым final_paths плюс HANDOFF.md. Имена и размеры всех 2681 записей итогового input manifest и 2487 baseline записей сопоставлены с Git tree. Отдельный SHA256 каждого исходного файла не пересчитывался. Frozen D2 subtree edc8f929ceea476e7a3a269e6417b69d10247f5f неизменён. Относительно предыдущего аудиторского предка изменились только release_integrity/{mod.rs,tests.rs,README.md} и docs/roadmap/TASKS.md; исторические материалы, lock, manifest parser, release_verification и release_authorization сохранены.

## Закрытие DEV03-R1-01
Норма: frozen BUILD_RUN_CONFIG §2, явное исключение fixtures, .env, credentials, node_modules, DB dumps. Исправление ограничено однозначным правилом компонентов Linux-пути, как поручено в коррекции.

В crates/runtime/src/release_integrity/mod.rs новый ExcludedPath выдаётся общим check_paths, после сохранённых структурных проверок. Каждый компонент проверяется точным совпадением с .env, node_modules, fixtures, credentials; без подстроки, case-fold или Unicode normalization. Этот общий gate вызывается до преобразования snapshot в map и отдельно для manifest.files, до проверки наличия/байтов. Неизменённый combined verifier вызывает verify_integrity и отображает отказ в InvalidIntegrity. Фиксированные диагностические категории не раскрывают вход. Прочитаны четыре новых компонентных теста и README; прежняя граница snapshot сохранена.

Обе исходные пробы воспроизведены инженером в реальном старом Rust: baseline stdout содержит два ACCEPT в integrity и combined. На X-prime инженерский stdout содержит 22 строки false/false/ExcludedPath/InvalidIntegrity и 13 строк true/true без ошибки, включая близкие имена. Не утверждается, что аудитор сам исполнил Rust. По независимому статическому чтению путь обоих исходных контрпримеров и все 20 дополнительные negative controls обязательно пересекают новый gate; 13 positive controls не совпадают с запрещённым компонентом. Последние проходят по инженерским журналам.

## Независимо выполнено
- Заново прочитаны исходные код, harness, генераторы, requirements, baseline/final runners и результаты на точных SHA.
- SHA256 двух исходных audit JSONL, 33 controls JSONL и probe.rs вычислены из точных base64-декодированных байтов GitHub: 6476464716ddba2e278a7ba1754a5bf07825722718f518bf9f82ee087b26abe0; dda030d41b039fa8f79c989092d60a9596599a173995a766e0e039eb86e2eada; 45447096b97e1d6dca5069eba1e0e7aceca87b15af461a8f6c058142be9ece2e. Исходные входы и harness совпали между зафиксированными baseline/final digest.
- Из всех 35 входов пересчитаны canonical manifest SHA256 и SHA256 авторизации: 35/35 совпали с proof и подписанным manifest digest. Проверены 377 соответствующих пар фактических payload-байтов и manifest rows по длине и SHA256. Четыре намеренные manifest-only отсутствующие записи не засчитывались как проверенные payload. Оба исходных добавленных файла, размеры, manifest и authorization hashes совпали с первым аудиторским отчётом.
- Общие поля всех 35 подписанных документов совпали, кроме authorization_id, manifest digest и signature. В Python cryptography 46.0.4 проверены все 35 Ed25519 signatures по опубликованному синтетическому public key и восстановленным из этих полей canonical payload (sorted ASCII keys, компактный UTF-8 JSON, малые точные целые). 35/35; это проверка именно данных данного набора, не универсальная квалификация JCS или Rust verifier.
- 35/35 ожидаемых решений сравнили с точными компонентами путей и строками final RESULT; расхождений нет.
- 48/48 SHA256 итоговых журналов и 14/14 SHA256 baseline журналов пересчитаны по фактическим base64-декодированным байтам GitHub; 24/24 final и 7/7 baseline recorded exits соответствуют ожидаемым. В raw final stdout найдено 134 успешных Rust-теста, все прежние 130 имён присутствуют, ненулевых failed в summary нет. В прежних probe logs 12 строк, 86 и 106 matched=true. Это верификация сохранённых инженерных результатов, не самостоятельный запуск.
- Исторический baseline-near-names RESULT сообщает 13 положительных контролей на старом X3; отдельный SHA256 двух его stdout/stderr не пересчитывался. Инженерский RESULT указывает 66 вариантов DEV-03, 151 DEV-02 vector, binary SHA256 2732744419b182142ea94d7172cc5d35546c138401aef73243fa795d909d9ba2. Бинарник лично не собирался и не хешировался.

## Границы и состояние
Отсутствуют локальные Rust/Cargo (включая проверку типовых каталогов), git ls-remote не смог разрешить github.com. Запрос к GitHub Actions через доступный read API не дал рабочего пути исполнения. Independent locked release build, самостоятельный запуск всех Rust-тестов и harness — NOT_RUN. Не подменять их предыдущим инженерским прогоном. Для закрытия остаётся один независимый чистый прогон exact X-prime на Rust/Cargo 1.85.0 с доступом к репозиторию и закреплённым зависимостям. Не назначать инженеру повторную коррекцию только по этой причине. Прежняя формально подтверждённая доля DEV-03 (10% при установленной методике первого аудита) не меняется до независимой исполняемой приёмки; это не мера инженерного труда.

Правило literal path не доказывает отсутствие произвольно названных credential material или DB dumps; похожие имена не запрещаются произвольно. Проверка provenance/содержимого реального release остаётся отдельной границей. Не добавлять универсальный scanner или менять frozen D2. Реальные файлы ОС, build provenance, ELF, SQL, permits, startup/readiness, полный artifact verify и main merge вне назначения. Сообщение о пяти потоках и отсутствии дополнительных ИИ — инженерский handoff, не телеметрия сессий. Аудитор не запускал дополнительных ИИ и не изменял продуктовый код.

DEV-01.audit_1=PASS; DEV-02.audit_1=PASS; DEV-03.audit_1=BLOCKED_INDEPENDENT_REPLAY; correction_finding=CLOSED_SOURCE_AND_EVIDENCE; audit_2=UNASSIGNED; achieved_level=NONE; next_package=NOT_ASSIGNED. D2=100% принятого объёма; окончательные функции FUNCTIONAL_TEST=0/105. DEV-04 не начинать.
