# Личный завершающий architecture peer readback D2-R1

Статус: PERSONAL_READBACK_COMPLETE_WITH_EXPLICIT_DEPENDENCIES. Документационная стадия; независимый PASS, freeze и достигнутый implementation level не назначены. Выполнено лично, без создания, запуска, возобновления или делегирования ИИ-исполнителей. Исторические cold/healthy-OP reviews сохраняются и не выдаются за повторный текущий прогон.

## Фактические источники

- S3 `d8cd637367ebb8db611f03a4d026ace0c518b357`: RESOURCE_ADMISSION, OP_INTEGRATION, SEMANTIC_SOURCE_CORRECTIONS, catalog/protocol/schema/record traces и exact source dispositions.
- S4 `34f4a8060bfa491a57ed2070b49f3fbf69972dcb`: только поздний cold delta относительно уже проверенного `b32429d`: genesis, lease issuance snapshot и десять transient codecs. Основной cold review остаётся [COLD_RECOVERY_PEER_REVIEW](COLD_RECOVERY_PEER_REVIEW.md).
- S5 `5acf723624e5aa087a3987da270ae97b48f3dc4a`: все105 строк QUALIFICATION_PERSONAL_FEATURE_NOTES, все15 flows QUALIFICATION_CLEANROOM_CURRENT и current source reconciliation. Исходные notes привязаны к старому c55; их historical findings не объявлены текущими без проверки.
- Chief `ba41de7d46349c9085ca88b7cf31fde76b521a7c`: фактическая интеграция. Catalog/INTERNAL_PROTOCOLS/RESOURCE_ADMISSION/OP_INTEGRATION совпадают байт-в-байт с S3; COLD_RESTORE совпадает с S4 34f. Это смешение provenance явно перечислено, не выдано за новый проверенный единый source.

Точные файлы/байты/SHA256 и воспроизведённые check reports: [FINAL_SOURCE_READBACK](FINAL_SOURCE_READBACK.json). Полный per-feature/per-flow disposition, включая каждый original concrete_gaps, а не только14central cases: [FINAL_FEATURE_DISPOSITIONS](FINAL_FEATURE_DISPOSITIONS.json).

## Первый Resource и R2

Первичный producer достижим без seed: signed nomination/restricted session → project.create создаёт STAGED Tenant/Community и logical PRIMARY Resource v1 STAGED/UNVERIFIED_TELEGRAM с null chat/evidence. FIRST_OWNER требует свой factor, proof и независимое approval, активирует Tenant/первый grant/session атомарно, не требует уже существующего application bot/custody/control. ProviderBinding текущего actor производится независимым verified platform bootstrap. Если его нет, fail closed на этом явно названном prerequisite, а не вывод identity из токена.

Далее control.verify CANDIDATE_TOKEN использует изолированный ephemeral handle. T0 до I/O фиксирует PENDING Attempt, original request locator, MAC/key version, exact actor/provider/session/epochs/proof receipt/deadline30s/fence. MOD03 выполняет четыре bounded reads: getMe/getChat/getChatMember(actor)/getChatMember(bot), по3s/no retry. Доверенный actor — creator либо admin с manage+invite; bot — admin. getMe удостоверяет bot identity, не контроль человека. T1 сверяет текущие authority snapshots/fence/deadline и координату; только положительный результат атомарно создаёт VERIFIED evidence<=300s и ACTIVE Resource/version+1. Candidate не создаёт custody credential или BindingResource; ordinary custody intake получает отдельно поданный token и exact fresh evidence, затем stage/activate сохраняют свои guards. Цикла control↔custody↔binding нет в выбранном source contract.

R2: current TENANT-wide binding.manage + Community CAS + signed current resources_per_tenant entitlement → resource.register в том же Tenant/Community, SECONDARY v1 STAGED, Community old+1, прежний primary/policy pointers сохранены. Все STAGED/ACTIVE/DISABLED строки входят в stock под Tenant lock. FREE/finite limit1 честно запрещает второй slot; положительный R2 требует законного текущего plan/manual grant>=2, не нового owner grant. EXISTING_BINDING exact ACTIVE same-tenant/version/epochs → control T0/four reads/T1 → unique same-tenant BindingResource; BotBinding version не меняется от одного append. Нет нового Tenant, Community, OwnerTransfer, CapabilityGrant или membership. R1-only resource grant не создаёт R2.

Потеря ответа возвращает исходный receipt/own status, без второго proof consume/provider rerun. Потеря процесса уничтожает transient token и закрывает Attempt UNKNOWN, без resurrection из SQL/backup. Missing rights/actor mismatch/chat migration/foreign binding/stale epochs/quota/CAS сохраняют Resource/Evidence/BindingResource неизменными. Evidence expiry закрывает current control, не стирает факт регистрации.

## Namespace, writers и readiness

MOD01 владеет Resource/Attempt/Evidence, MOD03 — только fixed provider observation и BotBinding/custody owner writes, MOD06 — общий UOW, MOD02 — authority, MOD07 — redacted audit. У координатора нет самостоятельного raw SQL/secret/direct send права.

Десять deployment OP children действительно включены в canonical catalog, точные descriptors равны upstream. OP_DEPLOYMENT/OP_AUTH, отдельный origin и `/v2/op/contracts`, external pinned roster/provider/head, op_private principal/factor/session/proof/JIT и private auth-fd сохраняются. Existing четыре tenant-case JIT children используют отдельный OP_CASE adapter: TENANT в body выбирает target, не actor realm; OpPrincipal join и MOD07 case assignment не заменяются tenant Identity/CapabilityGrant. Deployment ConfigMigrate не выдаёт tenant content и наоборот. First login/case не требует заранее seed OP/session/JIT. Product drain не отключает отдельный op serve; DDL и exact proof+execution receipt сохраняются в одном primary UOW. Cold authority хранится отдельно от потерянного primary и local op_private, не является обычным OP token.

Cold S4 34f явно различает genesis NORMAL/fence0/case=NULL/lease=NULL (ещё не было restore) и NORMAL после любого lease/fence>=1 (completed case и current-generation target ACK обязательны). Genesis сохраняет independently provisioned trust/config/schema/current-head gates и не требует несуществующий restore ACK. Lease.case_version — immutable approved issuance snapshot; текущий progress row CAS меняется отдельно. Head/control mirrors меняются в одной custody transaction; история/fence не сбрасываются policy refresh или product backup. REOPEN_PENDING после finalize требует target invalidation/current privacy+sealed consumer+UNKNOWN barriers и exact new-generation ReadyAck до NORMAL. Эта поздняя правка не меняет ранее проверенный lost-reply/marker/UNKNOWN/renewal flow.

**DEP-GENESIS — точная оставшаяся canonical зависимость.** S3 d8 и chief ba41 `08_CONTRACTS.md:290`, `OP_INTEGRATION.md` §1 и `INTERNAL_PROTOCOLS.json#/operational_namespace/readiness` ещё безусловно требуют ACK. При genesis без case невозможно произвести такой ACK; ordinary startup/login блокируются даже при S4-valid initial state. Нужен перенос уже опубликованной нормы S4 34f COLD_RESTORE.md:90 в эти места. S1 архитектура ниже принимает именно её; новый recovery flow не вводится. Дополнительный S3 pass уже назначен главным инженером, здесь не ожидается бесконечно.

**DEP-SECRET-LANE — точная canonical зависимость.** S3/chief `08_CONTRACTS.md:247` утверждает only custody SECRET_INTAKE/129 children и запрещает такой lane другим commands; фактический catalog143 содержит также resource.control.verify SECRET_INTAKE с отдельным EPHEMERAL_HANDLE_ONLY policy. Registry, который буквально проверит старый запрет, отклонит новый descriptor. Требуется согласовать allowlist и policy по двум exact IDs, не расширять lane на произвольные commands и не применять persistent-custody decoding к ephemeral resource verification. Counts являются наблюдениями конкретного source, не требуемым denominator.

## Полный disposition S5

Центральные14 source cases получили конкретные source corrections: Resource producer; preferences create1; Home permitted_actions; Rule priority; protection expiry; notice type/rolling retention; Ticket durable kind/queue/review/outcome/closed/Operation/link fields; reassignment edges; RESOLVED reply prose; Profile null removal/derived handle; no-handle privacy_epoch lookup; GLOBAL_OWNER deletion job status; nullable/nonwindowed entitlements и named signed-config publisher; current E1 const10000. Это source-level исправления с будущим UX/qualification rebind, не14 runtime bugs и не blanket acceptance.

За пределами14 остаются следующие ограниченные зависимости. Каждая привязана к feature rows и исходному тексту в JSON; ни одна не стала N/A:

| Dependency / feature | Точное дальнейшее сопоставление / граница |
| --- | --- |
| DEP-EXCEPTIONS / MOD-RULE, ANTI-SPAM | Input/producer для DetectorPolicy.exceptions IDs; AST not/domain predicate не равен этому owner field. |
| DEP-BOT-OBSERVATION / MOD-SIGNALS | Trusted moderated subject bot flag → fact/read. getMe.is_bot credential bot не является этим producer. Missing остаётся UNKNOWN. |
| DEP-MESSAGE-VISIBILITY / SUPPORT-REPLY | Exact actor/command mapping PUBLIC_TO_REQUESTER/STAFF_ONLY; selector не выдуман. |
| DEP-PROFILE-ABSENCE-LOCK / PROFILE-CREATE | Identity-owner lock+absence check либо active-owner key для concurrent create, не generic CAS absent row. |
| DEP-HANDLE-BOUNDARY / HANDLE-AVAILABILITY | Trim/validation order и actual DTO vs S4 human table. |
| DEP-HANDLE-REVIEW / CLAIM/RELEASE/REISSUE | Независимая reviewer authority, reservation locator, GLOBAL_OWNER target scope и обещанный status; deployment OP login сам их не даёт. |
| DEP-SESSION-ACTIVITY / AUTH-SESSION | Durable activity/refresh rotation+reuse mapping; новый OP graph не закрывает product session вопрос. |
| DEP-EVAL-WITNESS / RULE-ATOMIC-PLAN | Nonnull completed_event_id с registered terminal event vs zero-plan local-only witness; named local mapping/nullability требуется. |
| DEP-PRESTART-RULES / ENTRY-HOME | Rules body до submission/start, не только rules_version. |
| DEP-NESTED-ANSWER / FORM-RESUME | NO_TYPED_INPUT_MATCH в answers writer устарел при существующем INT-ONB-SOURCE-SUBMIT; это correction текста, не отсутствие любого answer producer. |
| DEP-FORM-LOCALIZATION / FORM-CONFIG | label:string/max50 vs UI LocalizedText/2..12. |
| DEP-ATTRIBUTION / CAPTURE/REENTRY | self_report writer text, accepted-time/campaign revision и touch без новой формы. |
| DEP-METRIC-COHORT / ATTR-METRIC | A starts до окна/submits внутри, B starts внутри/unsubmitted даёт0/1 по cohort и numerator1 по submissions: нужен общий population/asOf. |
| DEP-QUEUE-ACTIONS / ACCESS-QUEUE | Per-request role action continuation; Home menu не заменяет её. |
| DEP-DEFAULT-SPACE-PROJECTION / SPACE-STARTER | Owner candidate catalog/eligibility и exact per-resource skip receipt/read. R2 producer исправлен отдельно. |
| DEP-INTEREST-CREATE / SPACE-INTEREST | Missing read1/update min2: выбрать явный create rule, не переносить proven preferences conflict без основания. |
| DEP-EXPORT-REDEMPTION / DATA-EXPORT | Finite artifact TTL, protected receipt producer/redemption/retention/current privacy. |

S2 actual screen prose, S5 current qualification bindings/state-result-event semantics и product/operational/transient dictionary classification требуют отдельного source rebind уже работающими существующими потоками. Настоящие люди/провайдеры/регион/стоимость/legal/trust provisioning, locks/artifacts, visual/a11y, concurrency/SQL/crypto/provider/restore drills остаются future launch/implementation gates, не source bugs и не фиктивно заполненные inputs.

## Проверка и предел

Лично воспроизведены на точных S3 bytes: resource/source checker200cases/0mismatches; all9current R1corpora1573cases/0mismatches/0gaps; current OP checker exact10descriptors,26record fixtures,20public envelopes,32migration snapshots,15login negative и16execution negative models без errors. Скрипты прочитаны до запуска; только local JSON/schema/finite model checks, без product SQL/provider/network/crypto. Некоторые source models фиксируют ожидаемые константы и не доказывают transaction/concurrency implementation. Исторический cold check не повторялся. Все105accepted функций сохранены; ни один открытый concrete gap не закрыт по счётчику схем. Achieved implementation NONE, runtime NOT_RUN, независимая приёмка NOT_ASSIGNED. После будущей полной независимой приёмки — DOCUMENTATION_FROZEN_WAITING_OWNER_DEVELOPMENT_COMMAND; сейчас этот переход не заявлен.
