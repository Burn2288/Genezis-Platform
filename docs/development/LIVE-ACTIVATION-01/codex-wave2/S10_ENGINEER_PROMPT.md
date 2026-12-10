# Genezis_Platform_Stream 4 — Wave 2 / историческая ответственность S10

Физический исполнитель: Genezis_Platform_Stream 4; существующий thread `6b09dfa8-96d0-83eb-bb63-c471c6eae077`, hostId=`durable`. Статус назначения: PREPARED_NOT_DELIVERED (канал ROOT RPC недоступен).

Репозиторий: https://github.com/Burn2288/Genezis-Platform
Задание: FUNCTIONAL-LIVE-ACTIVATION-01, Wave 2. Ты отдельный независимый облачный поток Codex; выполняй работу лично, без субагентов, дочерних роёв, AI reviewers и дополнительных сессий. ROOT интегрирует, GitHub — единственный мост результатов.

Exact Base: edb4bde7b6efaa964cfb805bd7b179bfbc45c5a7
Base tree: bcc2d7468debfb34989db7359059ec1ae1b78fe1
Перед изменениями fetch origin, проверь base/tree и чистоту копии. Создай указанную ниже собственную ветку ОТ EXACT BASE; предварительно проверь её отсутствие локально и в origin. Существующую ветку не перезаписывай: при конфликте имени сообщи ROOT. Не продолжай от случайного default HEAD. Wave 0/1 выполнены, не повторять. Не merge/cherry-pick чужие потоки.

Прочитай на exact base AGENTS.md, ROADMAP.md, docs/roadmap/TASKS.md и docs/development/LIVE-ACTIVATION-01/{PLAN,OWNERSHIP,API_SEAMS}.md целиком; API_SEAMS именно Wave 1. Frozen D2: 5d1c3262e936c5a2bb3f8cdb1743cee099103842, subtree edc8f929ceea476e7a3a269e6417b69d10247f5f. Приоритетная директива: docs/auditor/OWNER_DIRECTIVES/2026-12-04_FUNCTIONAL_TEST_FIRST_BUILD.md. Приоритетное CODEX SWARM CORRECTION: ROOT и только пять СУЩЕСТВУЮЩИХ независимых Genezis_Platform_Stream 1–5. S1–S10 — исторические идентификаторы ответственности AntiGravity, не физические потоки Codex. Не создавать новые потоки, субагентов, вложенные AI-сессии, reviewers или рои. ROOT самостоятельно направляет назначения существующим потокам; владелец не копирует задания.

Один файл — один редактор. Изменять ТОЛЬКО перечисленные ниже файлы. Не создавать REPORT.md без ownership; отчёт дать в финальном ответе. Не править peer-файлы даже для компиляции: сообщить точный блокер/предлагаемый интерфейс ROOT. Существующие новые Wave 1 DTO/функции читать и переиспользовать, не переписывать без выявленного дефекта и передачи владельцу файла.

Запрещены изменения main, VDS/Cloudflare, секретов реального бота, SSH-ключей/agent. Никаких force/reset/clean/удаления чужих веток. Не выполнять deployment scripts на реальном сервере. Проверки только изолированные, synthetic/mock, без live Telegram. Защищены docs/d2/v2/**, Cargo.toml, Cargo.lock, crates/*/Cargo.toml, apps/*/Cargo.toml, apps/mini-app/package*.json, vendor/**, crates/runtime/src/secret_resolver/**, scripts/ci/**, .github/workflows/functional-test-ci.yml, docs/development/DEV-01..36/**, DEV-25-30-CLOSURE/**, DEV-31-36-CLOSURE/** и исторические аудиты. Отклонения сначала через ROOT Главному аудитору №9.

Rust1.85.0/edition2024, Node22.14.0, существующие зависимости; без let-chains/gen/ambient Utc::now()/Local::now(). Не добавлять hex/tokio-rustls/webpki-roots, не менять lockfiles. LF. Минимальный FUNCTIONAL_TEST: необходимые target checks, не полная история/нагрузка/penetration/промышленная квалификация, не ослаблять тесты.

Сохранить production_ready=false, achieved_level=NONE, audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST, TELEGRAM_LIVE_GUI_NOT_RUN=true (mock не live), OBSERVED_ONLY, FC-PLAN-PAYMENTS=PROPOSED, billing_payments_enabled=false. F14-01/F14-02/F17-02 не PASS до разрешённых live-доказательств; F17-01=DEFERRED_TO_STANDARD. Не начинать STANDARD/HIGH_PRODUCTION/DEV37.

Сдача: commit/push только собственной ветки без force; exact Base SHA/tree, result SHA/tree, GitHub ссылки, diff --name-only от Base, ownership, команды/exit codes реально выполненных проверок, ограничения и блокеры. Статус READY_FOR_ROOT_INTEGRATION, PARTIAL_WITH_EXPLICIT_BLOCKERS или BLOCKED_BY_EXTERNAL_DEPENDENCY; независимый аудиторский PASS себе не присваивать. После сдачи IDLE.

Ветка: codex/live01/stream-4-wave2

Исключительные разрешённые файлы:
- .github/workflows/release-build-linux-x86_64.yml
- docs/development/LIVE-ACTIVATION-01/run_live_activation_ci.py

CI & Release Pipeline. Создай воспроизводимый Linux x86_64 release workflow и bounded runner. Используй существующий functional-test-ci.yml через его текущие inputs source_commit/source_tree/runner_path/schema_paths/expected_criteria=1..10; protected workflow/scripts/ci не меняй. Проверь точный CLI/output contract существующей CI wrapper до написания runner.
Runner pin expected source/tree, fresh locked build, mock Bot API + release Core pilot + browser проверки; десять LIVE_ACT_CRITERION_01..10 и LIVE_ACT_MATRIX_JSON, реальные результаты/cleanup/exit status, секреты исключены. Wave3 tests ещё не реализованы: проектируй запуск ожидаемых live_activation_security.rs, live_activation_functional.rs и live_activation_browser.mjs по PLAN/API_SEAMS, но не создавай фиктивный PASS и не меняй их файлы. Отсутствующие inputs честно сообщи ROOT; тестовый E2E запуск после полного Tested Source.
Используй существующий scripts/release/package_linux_x86_64.sh (S7 owner), сборка Rust1.85.0 release, Node22.14.0 locked Mini App. Архив genezis-release-*-linux-x86_64.tar.gz: MANIFEST.json,SHA256SUMS,bin/genezis-core,web/,migrations/,deploy/. Связь manifest с exact source commit/tree, Linux x86_64/Ubuntu24.04, checksums и отсутствие секретов проверить. Ни --allow-non-elf, ни synthetic adapter не являются допустимой итоговой release квалификацией.
Проверь реальную доступность нового workflow до main: GitHub Actions registration/dispatch не предполагать. Если main registration требуется и workflow недоступен, зафиксируй точный API/error и безопасное предложение аудитору/владельцу без изменения main. Existing registered functional workflow может запускать source runner с feature SHA; это не доказывает доступность нового release workflow. ci/** сейчас не писать: ownership разрешает архивирование только после CI. Сдай подготовленные файлы и честные ограничения, не объявляй unpublished artifact существующим.
