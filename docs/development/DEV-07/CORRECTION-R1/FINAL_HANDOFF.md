# DEV-07-CORRECTION-R1 — единый итоговый handoff

Статус **READY_FOR_DEV_07_R1_REAUDIT**, engineering **100%**. Исправление ограничено DEV07-A2-01. Оба независимых аудита сохраняют **CORRECTIONS_REQUIRED** до фактической повторной приёмки; инженерная квалификация не является аудиторским PASS.

| Объект | Commit | Tree |
| --- | --- | --- |
| X7′ — квалифицированный source | `cc43428ff1c55999766e86fcdd38be54cc31920c` | `c3ae0979714e15fb866f028d056f9d6b27ca97bf` |
| D7′ — минимальная поставка | `37475a897ad9530fb14b7baf5d0c22b39a9f347e` | `10636c3788bd918309dbcf68e9ce2928fc9d72b7` |
| C7′ — внешний контроль | `d3d4ac1adb492ea5fdf1528d1a23d94368427f51` | `91482318aec74d001ec0828ff5b68243ed733659` |

H7′ — данный отдельный reporting carrier. Его SHA/tree передаются внешним сообщением, без self-SHA цикла. Все артефакты опубликованы в Burn2288/Genezis-Platform. Ветки: dev/dev-07-correction-r1, dev/dev-07-correction-r1-delivery, dev/dev-07-correction-r1-handoff; контроль auditor/dev07-approved-qualification. Применимость определяется точными SHA, не будущим состоянием веток.

Фактический CI: https://github.com/Burn2288/Genezis-Platform/actions/runs/46945405177, job `143692135200`, success включая исходный collector и upload. Artifact `15642918055`, ZIP SHA-256 `a8dc37f78df56941fba288a7c98e11bc61ecba907145a53203fae7e5e975f16e`. Официальный digest сверён с полученным ZIP; повторный read-only collector неизменённого source воспроизвёл CI review manifest. Продуктовые тесты этим readback не выполнялись.

## Исправление и фактическая приёмка

Один owned read-only observation scope связывает каталог, реальный ledger и проверенный signed applied prefix. Shared session fence на прежнем deployment/lane приобретается до BEGIN/snapshot. Сохраняются абсолютный deadline и rollback/checked unlock/consuming close до PrerequisitesVerified. Ожидаемые физические эффекты выводятся существующим ограниченным parser из фактически APPLIED подписанных SQL bytes; нет SQL replay во время startup, caller-supplied expected list или доверия к одной APPLIED строке. Exact phase0 и запреты неизвестных, отсутствующих, изменённых и future-only объектов сохранены.

T01 сохранён на историческом X7, не повторялся и не включён в corrected discovery как ожидаемый отказ. T02–T10 покрыты21 фактическим R1 case/60 native invocations в полном прогоне; исходный collector проверяет individual physical/ledger/readonly/role/source facts и отрицательные tamper controls. Реальные lock/cancellation/deadline и cleanup подтверждены журналами. Backend release после Drop описан как bounded eventual disconnect observation, не синхронное исчезновение. Begin/close cancellation отдельно не инъецировались; их ownership проверен исходниками. Positive cleanup ordering подтверждён control flow, без отдельной server acknowledgement timeline. Эти пределы сохранены, production readiness не присваивается.

Все 286 ordinary tests исполнены, прежние281 имени сохранены с кратностью. Все обнаруженные isolated names исполнены по raw counters: {"dev06_g_h_m_real_uid10001_resolver_filesystem_corpus": 1, "dev06_i_real_cache_expires_without_extending_on_hit": 1, "dev06_f_k_l_m_real_installed_startup_never_grants_ready": 5, "dev06_r2_a201_real_installed_release_deployment_binding": 9, "dev06_r2_a2_02_t01_t08_real_mounted_secret_port": 1, "postgres::connection::tests::real_postgres_tls_resolved_credential_and_identity_negatives": 1, "dev07_real_postgresql_matrix": 55, "postgres::inspection::tests::real_postgres_inspection_and_phase0_semantics": 1, "dev07_r1_composition": 60, "postgres::inspection::tests::real_postgres_r1_catalog_capture_and_additive_structure_drift": 1, "postgres::inspection::tests::real_postgres_r1_declared_empty_schema_contract": 1}. Исторические17 isolated invocations, исходные66 DEV07 cases/68 A–R rows,35+14 прежних rows и legacy counts {"accepted_rust": 209, "audit": 9, "audit86": 86, "cli": 89, "dev02_vectors": 151, "dev03_variants": 66, "directory": 49, "extra": 31, "findings": 12, "path": 35, "utc": 106} сохранены. HELP и DEV06 F01/A2-01/A2-02 не ослаблены. Новые два S2 operator tests — отдельное direct-driver/operator coverage, не TLS admission.

## Целостность и контрольные роли

D7′ содержит ровно 17725 неизменённых qualified source entries и 5809 фактических allowlisted raw outputs, всего 23534. Единственная добавка к X7′ — CORRECTION-R1/evidence/final/. Path/mode/type/blob/SHA256 сохранены. Source inventory находится в evidence/final/SOURCE_INPUTS.json; полный output inventory и applicability — evidence/qualification-run-46945405177/. H7′ добавляет только отдельную отчётность, сохраняя D7′. Квалифицированные snapshots не переписываются.

31 source program/fixture/Rust input, workflow bytes и5809 output paths закреплены внешним binding; все прежние4730 output paths сохранены. Исходный R1 candidate3ebf30c8/control8de90be6 сохранились как pre-execution history: push принят, run не наблюдался. Поздняя owner correction0955e700 усилила operator exit/image проверки. Последний source и control перезакреплены; фактический запуск использует штатный workflow_dispatch с прежними exact branch/source/tree/hash/readonly условиями. Main не изменялся.

Платформенное прерывание конкретного S5 turn и отдельные preflight/harness failures сохранены в EXECUTION_OBSTACLES_2026-12-02.md и исходном targeted package. Отказы не объявлены PASS и не отнесены без доказательств к продуктовым дефектам. Старые X7/D7/H7/C7 остаются неизменными историческими объектами.

## Организация и ограничения

Все пять исходных частей завершены. Сессии остановлены. По прямому распоряжению владельца S4 исключён после публикации source56883883; его код сохранён, остаток startup лично довёл Chief. Нового агента/сессии/шестого потока нет. FINAL_STREAM_REPORTS.json различает завершение компонента и исторический floor остановленной сессии S4.

Main06dd02ce55f27cd5c202ab285d6942adb286bc2a и frozen D2edc8f929ceea476e7a3a269e6417b69d10247f5f сохранены. Production apply/admission остаются AuthorityUnavailable/DescriptorAuthorityUnavailable; исправленный startup останавливается на DatabaseAuthorityUnavailable. Нет READY, listeners, snapshot activation, deployment или merge. DEV-08 не начат, achieved_level=NONE, production_ready=false.

Двум существующим независимым аудиторам передаются exact X7′/D7′/H7′/C7′ и фактические доказательства для повторной приёмки полного ранее назначенного scope. Исправление одного замечания не подменяет остальные требования. Новые замечания направляются Главному аудитору; самостоятельного расширения объёма нет.
