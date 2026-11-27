# Проверенные первичные выдержки для коррекции D1

Это выборка из предоставленного владельцем оригинала. Она сохраняет точные формулировки, номера строк и SHA-256 каждого файла; не заменяет полный контекст. Документы описывают обязательства проектирования/будущей реализации в своей принятой области, а не уже работающий runtime.

Архив: GENEZIS_Developer_Documentation_Handoff_2026-11-20.zip. SHA-256: e3eefd0db284555846a8c1e907ca26e5d5dcbfc5530d1cfdb9dba6d1b39f644b. Пути ниже относительны GENEZIS_DEV_HANDOFF_2026-11-20/.

## EX-01 — Strong authentication сохраняется

Источник: 90_HISTORICAL_DOCS_FROM_GIT/s0-owner-alignment-v1/PRODUCT_SCOPE_V1.md

SHA-256: ae8bfe08cd357364428882b6e4a4d4e716d277dfcb79875fe6feb8e23d88f1cd

Строка 24:

> Identity по Telegram assertion обеспечивает login, затем сервер определяет tenant capability. Optional independent account/passkey остаётся evolutionary capability и не prerequisite первого feature set; обязательный strong MFA/step-up для служебных и особо чувствительных admin flows сохраняется. Если выбранный Telegram WebView не поддерживает нужный step-up, использовать проверенный dedicated-browser flow; это не второй backend.

## EX-02 — SEC-03

Источник: 90_HISTORICAL_DOCS_FROM_GIT/s0-owner-alignment-v1/SECURITY_BASELINE.md

SHA-256: e6ce4d2b4eb70cc590f10ed1310e377d2b4bcb8d4e9c6bc51c9bb12158d6f058

Строка 11:

> | SEC-03 | Strong admin MFA, separate OP identities, JIT support | Step-up, expiry, revoke и dual approval tests |

## EX-03 — Чувствительные административные действия

Источник: 90_HISTORICAL_DOCS_FROM_GIT/s0-owner-alignment-v1/TENANCY_AND_AUTHORIZATION.md

SHA-256: bd6c976f960435e1ed5b0b5807e5c0f13de07b5cfabe6695370f82e393a7667d

Строка 19:

> | Rules/bot configuration | Нет | Только разрешённые draft rules | Versioned publish + step-up | Нет | Service config, не tenant content |

Строка 20:

> | Assign admin/transfer owner | Нет | Нет | Owner-specific dual/step-up flow | Нет | Не автоматическое присвоение |

Строка 28:

> Предложение: opaque server-side browser sessions; обычная access validity 15 минут, refresh rotation с reuse detection, inactivity/max lifetime 24 часа/7 дней для членов и 15 минут/8 часов для админов. Privileged step-up свежесть ≤5 минут; точные сроки — проектные и пересматриваются по UX/threat evidence. Sensitive mutations проверяют authoritative membership/session epoch, без offline role cache. Обычные reads допускают policy cache ≤30 с с ревокацией по event; при пропуске event TTL ограничивает окно. Worker rechecks и WebSocket reauth/closure обязательны. Cache TTL не гарантия моментального глобального отзыва.

Строка 40:

> SIMPLE/ADVANCED не роли и не отдельные engines; обе presentations вызывают один PEP/PDP. Shared hosting модулей в LEAN_START не снимает RLS/role/queue/cache/object isolation. BYOB proposal имеет separate owner approval PD-P02; possession token не legal ownership proof. Все transfers/rotation/offboarding под G-BOT; runtime proofs not run. Optional account credentials не обязательны всем участникам, strong admin/OP step-up сохраняется.

Редакционное примечание к EX-03: встречающееся здесь историческое BYOB pending позднее закрыто O-01 APPROVED. Оно не восстанавливается этой выдержкой; цитируется сохраняющееся требование strong admin/OP step-up. Проектные числовые сроки не объявлены окончательными.

## EX-04 — O-05: обязательный lifecycle добровольного профиля

Источник: 90_HISTORICAL_DOCS_FROM_GIT/source/GENESIS_G0_OWNER_RESOLUTION_2026-10-14.md

SHA-256: fd9c505b1e9f7f8e84735d6209608c621a70339a0a69ad1b18e0a3c9635265b6

Строка 52:

> 6. **Добровольный Genesis Profile и уникальный Genesis handle:** opt-in, создание, просмотр, изменение, освобождение/закрытие, приватность/удаление; явно описать lifecycle и критерии разрешения коллизий. Не строить скрытый GodGraph или автоматическую межгрупповую репутацию.

## EX-05 — Identity delta: profile, handle и assurance

Источник: 90_HISTORICAL_DOCS_FROM_GIT/s0-owner-alignment-v1/IDENTITY_DELTA_CONTRACTS.md

SHA-256: 22f3931b5bb99ee83e586221e1c58279a86332d22039b9fe54ca8d83cadcd03b

Строка 12:

> | OptionalGenesisProfile | profile_id/owner ref, state PRIVATE/PUBLISHED/DISABLED, purpose/notice version, выбранные fields/visibility, optional handle, revoke/deletion timestamps | Explicit user creation/publish; basic group use без профиля; no implied discovery consent |

Строка 13:

> | HandleReservation | normalized handle, protected owner ref, namespace/version, lifecycle/reservation timestamps | Global uniqueness в одной primary-region authoritative registry; atomic claim, bounded generic availability response, no UID/profile disclosure |

Строка 15:

> Stable означает не меняется при обычном использовании аккаунта, а не вечное хранение при deletion. Deleted identity не восстанавливается из tombstones для скрытого повторного распознавания; позже verified interaction может создать новый UID. Retry в пределах allowed dedup retention возвращает исходный результат. Reissued after deletion handles/aliases требуют documented lifecycle, cooldown/impersonation review. UUIDv4/random opaque candidate; exact format/version выбирается по security/compatibility review, не UUIDv7 для timestamp leakage по умолчанию.

Строка 23:

> Merge/recovery: proof обеих identities/providers, fresh step-up, transactional conflict review, notifications/revoke, no device/IP/username heuristic merge. История alias/binding только для доказанного purpose и срока; public profile не удостоверяет rights. Нельзя использовать global handle как authorization principal. Optional external passkey account recovery остаётся отдельно gated feature; administrative strong authentication сохраняется сейчас как требование.

Строка 29:

> Profile API: create/update/publish/unpublish/delete own profile, claim/release own handle; ownership определяется authenticated context, не user_uid input. Private default; publish выбирает fields/audience; opting profile/handle не включает cross-tenant discovery, badges/reputation inference. Public availability/lookup требует explicit visibility policy, rate limits и enumeration threat review. Profile withdrawal не отзывает необходимую operational identity без отдельного deletion/request flow; отказ optional profile не лишает group features.

Строка 35:

> Verification G-ID: issuance eligibility/duplicate concurrency/anonymous events, no client UID authority, cross-tenant alias/lookup deny, handle uniqueness/enumeration/spoofing, no-profile core use, opt-in/revoke/discovery separation, merge/recovery/deletion/backup restore и purpose/platform compliance. Эти tests и legal basis PENDING. Alternatives: former tenant-local-only product model (owner superseded), expose global UID everywhere (rejected leakage), global distributed handle registry (unneeded first region). Reopen при linkage incompatibility, legal rejection, multi-region namespace need или failed isolation.

## EX-06 — G0 addendum: состав V1 и profile lifecycle

Источник: 90_HISTORICAL_DOCS_FROM_GIT/g0-closure-candidate-v1/OWNER_RESOLUTION_ADDENDUM.md

SHA-256: 142f551b4b7a2d6d1743160805fc0a27dcdfd1633fef1e879213e2c8098fd164

Строка 13:

> | O-05 APPROVED | Минимальный Mini App V1: setup/BYOB/groups, server-side roles, basic moderation/rules, support tickets, internal UID, optional profile/unique handle lifecycle, full diagnostics, freemium без обязательного billing первого synthetic slice | Narrower scope новым решением; v2 SuperApp/graph/AI/games не приняты | Tickets и lifecycle профиля/handle больше не tentative release extras; единые SIMPLE/ADVANCED, RU/EN/adaptive; no hidden discovery/DeviceHash/dossier | STAGE-01; future G-SCOPE/G-UX/G-ID/G-DIAG/G-BOT/G-SEC | Доказанный конфликт или явное изменение subset владельцем |

Строка 19:

> Добровольные профиль/handle: opt-in, create/view/update, release/close, visibility/privacy/delete и collision rules; no-profile core access. Discovery/межтенантное использование данных не следует из opt-in и допускается только при доказанной legal/platform admissibility. Диагностика: scoped correlation от ingress/authorization/rule/job/API к result/retry/UNKNOWN, redacted audit без tokens/raw conversations/fingerprint. Freemium не отменяет базовые security invariants; billing activation не обязательна для первого synthetic slice и требует будущего отдельного допуска.

## EX-07 — Core: Command Registry

Источник: 03_ARCHITECTURE/CORE_ARCHITECTURE_GUIDE.md

SHA-256: b81bcd00eac46319528a5a417cc9535500cb49af155af25e2f6ede65a7169112

Строка 20:

> ## Что ядро должно обеспечивать, но не заявлено реализованным

Строка 24:

> 3. **Command Registry:** uniform versioned interface to register handlers; actor/chat/tenant context; permissions checked server-side before action and at actual external effect; sample addition without changes to core dispatcher.

## EX-08 — MOD-05: границы Rule Engine

Источник: 90_HISTORICAL_DOCS_FROM_GIT/s0-owner-alignment-v1/MODULE_BOUNDARIES.md

SHA-256: b91db5dea60d3dff4eb16fd46591b7cf8078bd88c4ead26acf6648f886ef6726

Строка 11:

> | MOD-05 Rule Engine | Canonical RuleSpec, compiler/validator, dry-run/publish versions, bounded evaluation | Нет arbitrary script/import/network; не bypass MOD-02/03, не recursive fan-out | G-RULE: presets equivalence/budgets/permission tests |

## EX-09 — SEC-06 и automation budgets

Источник: 90_HISTORICAL_DOCS_FROM_GIT/s0-owner-alignment-v1/SECURITY_BASELINE.md

SHA-256: e6ce4d2b4eb70cc590f10ed1310e377d2b4bcb8d4e9c6bc51c9bb12158d6f058

Строка 14:

> | SEC-06 | Bounded schema/frame/file/regex/automation limits | Fuzzing, ReDoS, oversized input и loop tests |

Строка 36:

> Rule publish = explicit capability, validate bounded triggers/actions, quotas и recursion depth; regex engine выбирается с bounded execution. Worker проверяет права инициатора и bot перед effect, содержит preview, kill switch, дедуп и budget. AI output/content не может выдавать capability или запускать privileged tool; untrusted prompt/log data, allowlisted action DTO и human review для consequential moderation. AI training/semantic profiling Telegram data не включать без separate terms/legal review.

## Как применять

Сначала подтвердить статус нормы по G0/owner resolution и хронологии. Открытый механизм или численный параметр не отменяет норму. Если предполагается изменение принятой области, оформить конкретное расхождение и новое решение владельца. Связать каждую восстановленную норму с документами, контрактами и будущими критериями.
