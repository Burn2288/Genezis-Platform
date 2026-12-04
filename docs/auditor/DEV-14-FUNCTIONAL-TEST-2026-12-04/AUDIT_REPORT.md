# DEV-14 — независимая упрощённая FUNCTIONAL_TEST приёмка

**Вердикт: PASS_FOR_DEV_14_FUNCTIONAL_TEST_SCOPE.** Дата: 2026-12-04 UTC. Аудитор: действующий Главный аудитор GENEZIS-Platform. Второй аудит: NOT_REQUIRED_FOR_FUNCTIONAL_TEST. Не является принятием STANDARD/HIGH_PRODUCTION или всего продукта.

- Итоговая поставка: `6c036d07b418a9545b6fc7a6fef0f1e11a7137f1`, tree `123aace4a4881e61efe37fe539d9101e8bcd63c9`.
- Исполненный Source: `8384c05bd283a13dc607e6e28a281be3861a728b`, tree `43833ed8aa7eda8448f5bf4c196c05c06a21b153`.
- Engineer [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/6c036d07b418a9545b6fc7a6fef0f1e11a7137f1/docs/development/DEV-14/HANDOFF.md), [RESULT_SUMMARY](https://github.com/Burn2288/Genezis-Platform/blob/6c036d07b418a9545b6fc7a6fef0f1e11a7137f1/docs/development/DEV-14/stream-5/results/functional-01/RESULT_SUMMARY.json), [stdout](https://github.com/Burn2288/Genezis-Platform/blob/6c036d07b418a9545b6fc7a6fef0f1e11a7137f1/docs/development/DEV-14/stream-5/results/functional-01/functional.stdout.txt).
- [Исполненный тест](https://github.com/Burn2288/Genezis-Platform/blob/8384c05bd283a13dc607e6e28a281be3861a728b/crates/runtime/tests/dev14_functional.rs).

## Проверка

Независимо просмотрены исходный `dev14_functional.rs`, существенные участки `crates/runtime/src/byob/custody.rs` и данные handoff/результата. Тест действительно проверяет два созданных DEV13 проекта, private synthetic token intake, synthetic getMe, безопасную квитанцию, persisted STAGED, отказ без отдельного control evidence, независимое свидетельство ресурса, ACTIVE, конфликт второго tenant с тем же bot, сохранённый resource/rights readback, чужой отказ и отсутствие токенов в наблюдаемых обычных ответах и audit. Один инженерный connected run: locked build 0, test 0, runner 0, 1 passed/0 failed/0 ignored, 3.68 s body, 10/10 criteria, cleanup=true.

GitHub Source→delivery добавляет только `RUN_SUMMARY.md`, `RESULT_SUMMARY.json`, `functional.stdout.txt` и `HANDOFF.md`. Код/test/runner/Cargo не менялись после выполненного Source; main на момент проверки `578a60b25d9b5e857f6d31ac5f2b941e80f85bb3`.

Независимый аудитор изучил GitHub source/evidence, но не повторял сам тест на отдельной PostgreSQL среде; full local trace не опубликован и не объявляется проверенным.

## Границы и технический долг

Custody сохраняет synthetic token как plain bytes в тестовом файле с OS mode 0700 directory / 0600 files и HMAC/integrity; **нет шифрования на диске**. Это допустимо только в заявленном строго изолированном disposable synthetic FUNCTIONAL_TEST контуре, с запретом real tokens/users, production и публичной эксплуатации. Допускаются неприкреплённые private files после rollback; не считать схему промышленным custody. При переходе к STANDARD данное хранение требует отдельного пересмотра/замены до работы с реальными секретами.

GUI_NOT_RUN; real Telegram/WebApp/WebAuthn/BYOB provider integration не подтверждена; rotation/disconnect/transfer относится к DEV-15. Углублённые adversarial/concurrency/load/rare-failure/resilience проверки отложены.

**Диспозиция:** дополнительных исправлений в DEV-14 FUNCTIONAL_TEST scope не требуется, сохранить точную поставку до накопленного merge DEV-18. DEV-15 только по отдельному заданию Главного аудитора; не менять main. `achieved_level=NONE`, `production_ready=false`.
