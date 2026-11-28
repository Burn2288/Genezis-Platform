# Ранний интерфейсный срез D2-R1 Stream 1

Основание — делегация главного инженера на ea3167e7b4751532341fb3df81c72e1861ae2130, OWNER_DELEGATION.md. Индивидуальные решения готовятся в 02_DECISIONS и decisions/<ID>.md. Автор CHIEF_ENGINEER_UNDER_OWNER_DELEGATION, статус ACCEPTED_UNDER_OWNER_DELEGATION. Срез предназначен S2/S3/S4/S5 для синхронизации.

- OPS-1: encrypted backup daily 00:00 UTC, rolling30d, RPO24 elapsed hours. Support [07:00,15:00) UTC Monday–Friday. RTO4 накопленных рабочих часа внутри окна от incident declaration; календарные паузы не расходуют бюджет. IANA zone — только отображение. Friday14:00 +4 рабочих часа = Monday10:00 UTC. Нагрузка10tenants/5events/s/25burst60s/p95internal500ms. Потолок3000RUB исходной области, без утверждения реальных цен.
- AUTH: challenge300s, proof120s, approval900s, JIT1800s. First factor допускается через независимо одобренный одноразовый bootstrap permit, ограниченный enrollment; последующий sensitive action требует factor/proof. Local proof binding хранит mutation receipt, не выдуманную external Operation.
- PROFILE: ASCII3–24 first letter/lowercase, cooldown30d, generation-fenced reissue. PRIVATE/EXPLICIT_CONTEXT 1–32 contexts. Delete: немедленный deny → DELETION_PENDING → DELETED после cleanup.
- DATA: receipts7d; draft7d; attribution90d; diagnostic14d; security audit90d; Operation30d; backup30d; watermark>=37d. Scope tenant/global-owner — discriminated authority, без sentinel tenant.
- MOD: stateful anti-flood detector использует durable subject/resource window, source event dedup, отдельное suppression; результат проходит тот же allowlisted intent path. Root cost/event/action budgets имеют независимые счётчики и durable reservation.
- ENTRY: frozen versioned initial_space_ids сохраняется policy writer и читается admission. Migration canonical DRAFT, durable cohort/progress/cursor; UNKNOWN coverage не расширяется до списка всех Telegram members.
- BUILD: backend Rust monolith/PostgreSQL single primary и отдельный Mini App build. S1 описывает artifact ownership; S4 единолично задаёт exact build/start/migrate/health/config interface в14_OPERATIONS и связанном pack. Реальные лица, secret refs, domains/provider — typed deployment inputs с gate, без выдуманных значений.

Указания выбраны в рамках сохранённых норм; индивидуальные записи приведут точные варианты/rationale/impact/authority. Никакой runtime/implementation readiness не присваивается.
