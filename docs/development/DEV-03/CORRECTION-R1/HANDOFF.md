# DEV-03-CORRECTION-R1. Передача на повторную приёмку

**READY_FOR_DEV_03_REAUDIT** · **[██████████] 100% (+25 п.п.)** инженерного выполнения.

Ветка `dev/dev-03-correction-r1`. Аудиторская база `4b8c13de3044baa147929369494bab153ffd1a10`, tree `6836fdec721842f567e01ec880bf8f7da0e40451`. Проверенный X′ `a0443a6546721da9fc9aa16e1f44632ea0210cad`, tree `c85fb08c501321957dc99d5f22d6ea219c5423bb`. D′ и его tree указаны в сообщении аудитору.

| Вес | Результат |
| ---: | --- |
| 10% | Подтверждены точная база, владение и правило исключения layout. Решение принято актором `CHIEF_ENGINEER_UNDER_OWNER_DELEGATION`. |
| 20% | На прежнем X₃ `f1f447e984f7f9d8448360ae78949beefdcf1798`, tree `c0af642f3ae7962820d6e789afdff40ec1d5685a`, оба точных подписанных примера фактически приняты в Rust через integrity и combined verifier. Хеши совпали с опубликованным статическим аудитом. |
| 35% | Оба прежних примера отклоняются как ExcludedPath / InvalidIntegrity. Gate действует на точные Linux-компоненты пути в snapshot и manifest. Четыре категории и положительные контроли похожих имён проверены. |
| 10% | Сохранены manifest schema, canonical bytes, план, signed binding, vendor-lock и ранее принятые ветви. Root pins и lockfile неизменны. |
| 25% | Чистая квалификация X′ на Rust/Cargo 1.85.0 и применимость D′ подтверждены. |

## Фактические проверки

Clean release locked build прошёл. Успешны 134 Rust-тестов, включая 130 прежних, 66 исходных вариантов DEV-03, 151 вектор DEV-02, 12 проб DEV-01/R1, 86 проб DEV-02/R1 и 106 дополнительных UTC-проб. Те же два валидно подписанных входа `AUDIT_R1_ENV` и `AUDIT_R1_NODE_MODULES` отклоняются исправленным компонентом. Близкие допустимые имена принимаются. Help/version вернули 0, прежние unsupported CLI и artifact verify — 64. SHA-256 бинарника `2732744419b182142ea94d7172cc5d35546c138401aef73243fa795d909d9ba2`.

[Итоговые команды, логи и результаты](evidence/final/RESULT.json) · [Прогон прежнего X₃](evidence/baseline/RESULT.json) · [Правило и владение](PREPARATION.md).

D′ добавляет 50 отчётных путей по закреплённому списку и handoff. Все 2681 исходных записей совпадают по path/mode/type/blob. Сверены 24 кода завершения и 48 SHA-256 сырых журналов. Все 35 подписанных path probes совпали с ожиданиями. Frozen D2, прежние отчёты, аудиторский пакет и принятый DEV-01/R1 и DEV-02/R1 сохранены.

## Границы и пять частей

Reserved components проверяются без нормализации регистра или Unicode и без совпадения по подстроке. Точные имена `.env`, `node_modules`, `fixtures`, `credentials` отклоняются. Произвольно названные credentials и DB dumps остаются границей provenance, поскольку в D2 для них нет общего надёжного правила именования или расширения. Данные испытаний синтетические. Полный verifier, OS adapter, provisioning, исполнение SQL, установка и startup остаются за пределами.

S1 подтвердил pins/lock/toolchain, S2 — manifest и canonical plan, S3 выполнил патч и тесты layout, S4 подтвердил неизменную signed binding, S5 воспроизвёл исходные и исправленные результаты и провёл чистую квалификацию. Все пять существующих потоков завершили назначения. Дополнительные ИИ, reviewers и субагенты не использовались.

`DEV-01.audit_1=PASS`, `DEV-02.audit_1=PASS`, `DEV-03.audit_1=PENDING_REAUDIT`, `audit_2=UNASSIGNED`, `achieved_level=NONE`. Main `c40fefe4fd4641304b2aeb902df1263f8fd292a0`. DEV-04 не начат.
