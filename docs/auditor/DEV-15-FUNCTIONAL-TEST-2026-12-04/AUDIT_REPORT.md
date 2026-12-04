# DEV-15 — независимая упрощённая FUNCTIONAL_TEST приёмка

**Вердикт: PASS_FOR_DEV_15_FUNCTIONAL_TEST_SCOPE.** Дата: 2026-12-04 UTC. Аудитор: действующий Главный аудитор GENEZIS-Platform. Второй аудит: NOT_REQUIRED_FOR_FUNCTIONAL_TEST. Scope только DEV-15, не весь проект и не STANDARD/HIGH_PRODUCTION.

- Итоговая поставка: `3ba077aec3901087c56caa52ba696523ecdad4bd`, tree `18913c1306f18e47c340cd2ac996630894a1b5da`.
- Исполненный Source: `d8db83a05d62186219f7684c256a66ba35cfdef0`, tree `3513d145eeefa0da846069bdf288c26b2ad2b3f5`.
- [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/3ba077aec3901087c56caa52ba696523ecdad4bd/docs/development/DEV-15/HANDOFF.md), [RESULT_SUMMARY](https://github.com/Burn2288/Genezis-Platform/blob/3ba077aec3901087c56caa52ba696523ecdad4bd/docs/development/DEV-15/stream-5/results/functional-01/RESULT_SUMMARY.json), [stdout](https://github.com/Burn2288/Genezis-Platform/blob/3ba077aec3901087c56caa52ba696523ecdad4bd/docs/development/DEV-15/stream-5/results/functional-01/functional.stdout.txt).
- [Исполненный тест](https://github.com/Burn2288/Genezis-Platform/blob/d8db83a05d62186219f7684c256a66ba35cfdef0/crates/runtime/tests/dev15_functional.rs).

## Выполненная независимая проверка

Просмотрены источник теста `dev15_functional.rs`, handoff, результат и журнал. Тест содержит действительные проверки ротации same-bot credential, изменения epochs, успешного current resolver и отказа старому, отклонения wrong-bot с неизменностью привязки, отключения DISABLED с отказом новых операций, двухфазной передачи с зафиксированными RELEASED и ACCEPTED и отсутствием одновременного ACTIVE, отказа outsider, чтения сохранённых изменений и отсутствия секретов в наблюдаемых обычных outputs/audit. Предыдущий DEV13–14 маршрут затронут в том же сценарии.

Инженерный actual run: locked build 0, test 0, runner 0, 1 passed/0 failed/0 ignored, 6.52 s body, 10/10 критериев PASS, cleanup=true. Проверенные в GitHub диффы `d8db83a… → 638de3f… → 3ba077a…` содержат только `RUN_SUMMARY.md`, `RESULT_SUMMARY.json`, `functional.stdout.txt` и `HANDOFF.md`. Код/test/runner/Cargo не менялись после исполнения. Main на момент проверки `578a60b25d9b5e857f6d31ac5f2b941e80f85bb3`.

Независимый аудитор изучил GitHub source/evidence, но не повторял runtime тест на своей PostgreSQL среде; полный trace не опубликован и не объявляется проверенным.

## Границы и технический долг

Только synthetic identity/provider/bot/token/resource, disposable isolated Linux/TLS PostgreSQL. Custody хранит synthetic token без шифрования на диске (OS permissions/HMAC), запрещены real tokens/users и публичный/production deployment. Исторический старый локальный token/ref отсекается при использовании, но **реальная Telegram-инвалидация токена НЕ подтверждается**. Transfer локальный, не заявление о реальной передаче собственности Telegram-бота. Не реализована промышленная внешняя сверка delivery; исторические внешние результаты не следует переписывать. GUI_NOT_RUN; industrial custody/provider, adversarial/concurrency/load/rare-failure/resilience/full-history qualification отложены STANDARD/HIGH_PRODUCTION.

**Диспозиция:** коррекции DEV-15 для FUNCTIONAL_TEST scope не требуются; сохранить принятую поставку для накопленного слияния на DEV-18. DEV-16 только по отдельному заданию Главного аудитора, main не менять. `achieved_level=NONE`, `production_ready=false`.
