# Genezis_Platform_Stream 3 — Wave 2 / историческая ответственность S6

Физический исполнитель: Genezis_Platform_Stream 3; существующий thread `6b09df8f-bdec-83ed-94b8-b8a858f44078`, hostId=`durable`. Статус назначения: PREPARED_NOT_DELIVERED (канал ROOT RPC недоступен).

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

Ветка: codex/live01/stream-3-wave2

Исключительные разрешённые файлы:
- apps/mini-app/src/bridge/telegram.ts
- apps/mini-app/src/state/sessionContext.tsx
- apps/mini-app/src/screens/EntryGate.tsx

Telegram Mini App Integration. Заверши запуск из Telegram, обмен window.Telegram.WebApp.initData на штатную серверную сессию и явный Owner Bootstrap.
API_SEAMS разделы6/7: POST /v2/auth/telegram/webapp JSON {initData}, same-origin credentials; ответ authenticated,subject_id,telegram_user_id,role,owner_bootstrap_required,csrf_token. Если bootstrap нужен — явная кнопка POST /v2/auth/telegram/owner-bootstrap с X-CSRF-Token. Не доверяй initDataUnsafe как identity/authority; не сохраняй raw initData/credentials в storage, не логируй их.
Режим/доступность synthetic определяет сервер. В pilot/non-synthetic не показывать persona selector и не вызывать /v2/testing/*; пока серверный режим неизвестен — fail closed, без краткого показа synthetic UI. Вне Telegram показать понятное приглашение открыть @GenezisPlatformBot -> https://genezis.jcmir.ru/app/. Сохрани theme/viewport/back bridge и текущие SessionProvider/useSession consumers, existing CSRF/reload behavior. Не меняй дизайн/прочие экраны/api types/client и не добавляй зависимости. При отсутствующем серверном seam передай ROOT точный запрос.
Выполни Mini App build существующими locked dependencies на Node22.14.0; package*.json не менять. Изолированные mocks не считать реальным Telegram GUI PASS.
