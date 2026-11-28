# Передача D1-CORRECTION-R1

**Статус инженера — READY_FOR_REAUDIT_WITH_OPEN_DECISIONS.** Ветка `docs/d1-correction-r1`. Итоговый commit/tree передаются снаружи коммита. Предмет v1 — `a462bcad92f551538bb86642a6b3d879ca7cd730`, tree `9eb39b4a0d0885cf8fc7200d952932b0e4b73c2f`. Аудиторский пакет — `3516eb4c6c9bd5ae500489d87fc3ab6a779dc6fd`. v1 и заключение сохранены.

| ID | Артефакт | Источник | Перекрёстная сверка | Будущая приёмка |
| --- | --- | --- | --- | --- |
| R1-01 | [AUTH-01 §10](10_IDENTITY_AND_PERMISSIONS.md), [CR-14 §08](08_CORE_AND_API_CONTRACTS.md), [UX](05_USER_JOURNEYS.md) | EX-01…03, EX-05, TB-09 | Stream 1/2/4 и интегратор | A-55/A-60 |
| R1-02 | [HANDLE-01 §10](10_IDENTITY_AND_PERMISSIONS.md), [CR-15/16 §08](08_CORE_AND_API_CONTRACTS.md), [Mini App](06_MINI_APP_SPEC.md) | EX-04…06 | Stream 2/4/5 и интегратор | A-33/A-56/A-57 |
| R1-03 | [CR-17 §08](08_CORE_AND_API_CONTRACTS.md), [рубеж C](14_ROADMAP_AND_ACCEPTANCE.md) | EX-07 | Stream 3/5 и интегратор | A-58 |
| R1-04 | [RULE-BOUND-01 §12](12_MODERATION_AND_MARKET.md), [CR-18 §08](08_CORE_AND_API_CONTRACTS.md), [автоматы](09_STATES_AND_RECOVERY.md) | EX-08/09 | Stream 3/4/5 и интегратор | A-59 |
| O-01 | [Итоговые 30 пакетов](FINAL_CLOSURE_MATRIX.csv) и статусы ниже | Аудит §5 | Stream 1/5 и интегратор | Исторический и текущий статус различены |
| O-02 | [CR-12/13 в §06](06_MINI_APP_SPEC.md), [TG-05](07_TELEGRAM_CAPABILITIES.md) | Аудит §5, Bot API | Stream 2/3/5 | Ссылки актуальны, guard сохранён |
| O-03 | [Происхождение дат](evidence/r1/TIMESTAMP_PROVENANCE.md) | Аудит §5, Git metadata | Stream 3/5 и интегратор | Новые даты с UTC/offset |

[Карта v1 → v2](CHANGELOG_R1.md) · [Первичные нормы](evidence/r1/VERIFIED_SOURCE_LEDGER.md) · [Интеграционные ответы](evidence/r1/INTEGRATION_REVIEW.md) · [Трассировка](REQUIREMENTS_TRACEABILITY.csv) · [Алиасы](evidence/r1/stream-5/ALIAS_RESOLUTION.csv) · [Проверки](evidence/VALIDATION.md) · [Манифест](evidence/MANIFEST.json).

## Потоки

| Поток | ID чата | Статус | Поставка | GitHub |
| --- | --- | --- | --- | --- |
| Genezis_Platform_Stream 1 | `6b09de0f-9c64-83ed-b293-91d7b7436047` | Завершён | §02–04, нормы и сверка 30 пакетов | [срез](https://github.com/Burn2288/Genezis-Platform/tree/01ee0efac41cb2579097d6637bc84fdb9b04c036/docs/d1/v2/evidence/r1/stream-1) |
| Genezis_Platform_Stream 2 | `6b09df4a-ced4-83eb-8ee3-346b45201072` | Завершён | §05–06, UX и CR-12/13 | [срез](https://github.com/Burn2288/Genezis-Platform/tree/fe457d21ddde481eb7ba50f2ba3b1ffccf64d84a/docs/d1/v2/evidence/r1/stream-2) |
| Genezis_Platform_Stream 3 | `6b09df8f-bdec-83ed-94b8-b8a858f44078` | Завершён | §07–09, TG-05 и CR-14…18 | [срез](https://github.com/Burn2288/Genezis-Platform/tree/0521ceeec59183d7f634b349c1c56ef322cdd464/docs/d1/v2/evidence/r1/stream-3) |
| Genezis_Platform_Stream 4 | `6b09dfa8-96d0-83eb-bb63-c471c6eae077` | Завершён | §10–13, права, privacy и evaluator | [срез](https://github.com/Burn2288/Genezis-Platform/tree/91711f92509b1cefb2cebb0560c9d0b7a52e71b6/docs/d1/v2/evidence/r1/stream-4) |
| Genezis_Platform_Stream 5 | `6b09dff6-1da8-83ed-924c-d4fe64b7e064` | Завершён | §14, трассировка, aliases и evidence | [срез](https://github.com/Burn2288/Genezis-Platform/tree/bad257c80659856ca5295073c28f6e7430aa9560/docs/d1/v2/evidence/r1/stream-5) |

Завершены 5/5 потоков и их перекрёстные проходы. Дочерних задач в R1 не запускалось. В v1 руководители сообщили о завершении 11 задач: Stream 1 — baseline, product, trace, roadmap; Stream 2 — team_owner, participant_forms; Stream 3 — telegram, core; Stream 4 — 0; Stream 5 — market, acceptance, trace. Эти сведения относятся к v1 и получены от руководителей.

## Границы

Повторно приложенный ZIP размером 640819 байт имеет SHA-256 `e3eefd0db284555846a8c1e907ca26e5d5dcbfc5530d1cfdb9dba6d1b39f644b`. Проверены 211 путей/размеров/хешей и первичные разделы EX-01…EX-09/TB-09. Облачные потоки использовали проверенные производные. Исторический приватный checkout остаётся недоступным. Приёмка A-01…A-60 относится к будущим испытаниям. Q-01…Q-22 сохранены. P-R1-01…P-R1-04 выделяют параметры MFA, handle/reissue, Registry и evaluator. Для реализации нужна новая явная команда владельца. Независимый PASS присваивает аудитор.
