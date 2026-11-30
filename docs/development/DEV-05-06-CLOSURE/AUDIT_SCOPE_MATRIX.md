# Current DEV-06-CORRECTION-R1 binding

Active X6prime `c190b680ac0df28b59b3bb8a25030bcdb8ca5a6c`, tree `cf917526c19ab5d30511f0b0923b73cab6dfeb69`. Active D6prime `9a4a228a68ade0fac5896c57de201175dd2f12d7`, tree `14c8a35cfc2a7f0b2abecbaa0696d1d1e1a84b06`. Actual CI46539878509/job142275464716 succeeded. `../DEV-06/CORRECTION-R1/SOURCE_DIFF_VERIFICATION.json` and S1/S4 R1 reports establish the sole cfg(test) delta and unchanged production/D2. Historical X6/D6/M entries below retain their original scope; they do not replace the active R1 binding. Final merge identity is published in the exact Git ref/PR and external audit-execution FINAL_HANDOFF.md after candidate freeze.

# Матрица scope второго независимого аудита DEV-01–06

Статус пакета: **PREPARED_FOR_OWNER_APPOINTED_SECOND_AUDITOR**. Это инженерная подготовка, не audit2, не заключение аудитора и не разрешение merge. База пакета — D6 `88bbec838000f2a39eebfb95d84ad554b3348327`, tree `2933bf22ee78f572cae42579d263d5e9de3740a7`. Квалифицированный X6 `ec2534650b3b61b9c6fa7c281153ac7987bee980`, tree `c7b66b4970b93c7e907778cf18e05d4d1dd427c1`. Окончательный merge-кандидат M ещё не закреплён в этом срезе; D6 используется как предварительный предмет сверки.

## Точные принятые и переданные объекты

Таблица использует окончательные исправленные source/delivery, а не первоначальные кандидаты с открытыми findings. Все commit/tree вычислены по Git; проверка воспроизводится `python docs/development/DEV-05-06-CLOSURE/evidence/audit-scope/build_ledger.py`.

| Пакет | Проверяемый source / tree | Delivery / tree | Audit1 в базе D6 |
| --- | --- | --- | --- |
| DEV-01 | `628af18056dfcfc08846f548ce890a5feec5dead` / `e72fe556c601249e9b7776d79383e8e9935d44d6` | `8df0d9d62f708e18dd28e694ce4bded86b760d28` / `76a11e9cdb36629193ddbdb2e11a095a9b5b8865` | [PASS в своём scope](https://github.com/Burn2288/Genezis-Platform/blob/88bbec838000f2a39eebfb95d84ad554b3348327/docs/auditor/DEV-01-REAUDIT-2026-11-29-R1/AUDIT_REPORT.md) |
| DEV-02 | `085a0461b2b6269782da87ffd485e4279bd81c5d` / `e46c1d85ea7f60de7d5a20975b1e6ea2f6214647` | `6bd65536a27f46b499aed826e44293950c301d7b` / `6562a9a404515ec1acc8b7f012a7cb7e5cfed1e6` | [PASS в своём scope](https://github.com/Burn2288/Genezis-Platform/blob/88bbec838000f2a39eebfb95d84ad554b3348327/docs/auditor/DEV-02-REAUDIT-2026-11-30-R1/AUDIT_REPORT.md) |
| DEV-03 | `a0443a6546721da9fc9aa16e1f44632ea0210cad` / `c85fb08c501321957dc99d5f22d6ea219c5423bb` | `8d4a5d8543b98da2df0a1369a0c5542daafb2097` / `c02ee952a42edafd02d7476a6d00e8db01713451` | [PASS в своём scope](https://github.com/Burn2288/Genezis-Platform/blob/88bbec838000f2a39eebfb95d84ad554b3348327/docs/auditor/DEV-03-04-INDEPENDENT-ACCEPTANCE-2026-11-30/AUDIT_REPORT.md) |
| DEV-04 | `25d8bb63224bd7f491de4323865962846bdfaabc` / `73958009a94ae9c6afb14f01fcb13a63af813489` | `d0fc8777511ee9fc2810b6719ab48d0f27bcf12d` / `e21c0249c85ebaf5f893ebf2321fd3294105b3a5` | [PASS в своём scope](https://github.com/Burn2288/Genezis-Platform/blob/88bbec838000f2a39eebfb95d84ad554b3348327/docs/auditor/DEV-03-04-INDEPENDENT-ACCEPTANCE-2026-11-30/AUDIT_REPORT.md) |
| DEV-05 | `5a80dd16efa837bbdf9c073a362a269621fbea07` / `598886ef1082480deccf4d12d28f6a618ec309e7` | `389691da75e27c15cf8dd07607af4fa87228184c` / `15083acc704246c55178cdd431717f327f0c01e1` | [PASS в своём scope](https://github.com/Burn2288/Genezis-Platform/blob/88bbec838000f2a39eebfb95d84ad554b3348327/docs/auditor/DEV-05-REAUDIT-2026-11-30/FINAL_AUDITOR_VERDICT.md) |
| DEV-06 | `ec2534650b3b61b9c6fa7c281153ac7987bee980` / `c7b66b4970b93c7e907778cf18e05d4d1dd427c1` | `88bbec838000f2a39eebfb95d84ad554b3348327` / `2933bf22ee78f572cae42579d263d5e9de3740a7` | PENDING — в D6 нет фактического заключения |

## Предметы и история коррекций

| Пакет | Нормативный предмет audit2 и текущая реализация | Коррекции / доказательства audit1 |
| --- | --- | --- | --- |
| DEV-01 | Собираемый Core scaffold, locked pins/toolchain, OpaqueId, точные positive integer, закрытый config loader, defaults/provenance, process-mode и listener semantics, прежние CLI. Не весь FC-CORE-ARCH. | R1-01: версии без u64/f64 сужения; R1-02: эквивалентные origins. Повторный аудит: 28 Rust + 12 исходных + 170 семантических проб. |
| DEV-02 | Detached Ed25519 verify_strict/JCS, exact signed numbers, external current trust, expected context, scopes/revocation, object guards, canonical base64, UTC/leap/full fraction и half-open bounds. | Раздельная уникальность issuer_id/key_id; DEV02-R1-01/02: недопустимые :60 и elapsed 604800; N1 документация. 66 Rust, 151 vectors, audit86 и UTC106 в последующих regressions. |
| DEV-03 | Closed manifest, schema vs JCS exact-number distinction, normalized paths, required payload/layout, actual hashes, assets encoding, vendor/phase0, contiguous transactional migration plan, selected snapshot binding. | DEV03-R1-01: literal components .env/node_modules/fixtures/credentials; 35 signed path controls. Статический BLOCKED был снят отдельным исполняемым audit1 DEV03/04. |
| DEV-04 | Реальные Linux FD snapshots: openat2 flags, pinned type/identity, procfs reopening, no unsafe special-file reads, mutation/read failures, owned bytes; non-atomic/root-provenance границы. | DEV04-R1-01: пустые запрещённые директории на любой глубине; похожие допустимые имена. 166 Rust и 49 directory scenarios в исполняемом audit1. |
| DEV-05 | Настоящий installed verifier/CLI, fixed root-owned context, external read-only pinned registry, no root/registry alias, bounded authority window, exact normalized CLI 0/64/78 и final key/auth admission. | DEV05-R1-01…04: AUTH_FILE без произвольного cap, unbounded registry revision, object-only context/migrations, key expiry crossing. Legacy Debug восстановлен. 209 Rust, 89 CLI + 9 auditor probes + 31 controls. |
| DEV-06 | Единый loader, Arc EffectiveConfig и полные typed fields, SecretRef/RecoveryRef, mount/file custody/TTL60/revoke, exact Ord, единая classification, snapshot old-reader/reject/atomicity, startup stage order, unavailable CAS/audit/dependencies, no fake READY. | Инженерные 254 ordinary Rust, 3 isolated, 5 startup cases и 35 критериев A–N должны быть независимо воспроизведены и приняты audit1; D6 engineering 100% не равен PASS. |

Для каждого scope точные текущие пути и изменения после принятого source перечислены в [SCOPE_LEDGER.json](evidence/audit-scope/SCOPE_LEDGER.json). Scope пересекаются намеренно: общий loader, типы и обвязка повторно входят в последующие проверки. Это не шесть независимых неизменённых копий кода.

## Нормативные входы

Frozen D2 delivery `5d1c3262e936c5a2bb3f8cdb1743cee099103842`, subtree `edc8f929ceea476e7a3a269e6417b69d10247f5f`. Ledger закрепляет Git blob и SHA256 BUILD_RUN_CONFIG, RELEASE_TRUST, architecture/contracts/data/storage/acceptance, implementation-level matrix и четырёх применимых schemas. Промпты/CRITERIA/README/HANDOFF каждого DEV-пакета, а также CORRECTION-R1, доступны под `docs/development/DEV-0N/` в том же D6. Они уточняют разрешённый объём, не заменяя D2.

## Независимое CI и различие ролей

- DEV-01/R1 и DEV-02/R1 имеют личный локальный replay Главного аудитора по закреплённым отчётам; отсутствие отдельной Actions-ссылки не заполняется вымышленным CI.
- DEV-03/04: [run 46471935568](https://github.com/Burn2288/Genezis-Platform/actions/runs/46471935568), workflow `6ac4f6725bab6b5fe2f8860ab7fdea8bfd177677`. Это завершение audit1 обоих пакетов, не audit2.
- DEV-05/R1: [run 46505787263](https://github.com/Burn2288/Genezis-Platform/actions/runs/46505787263), workflow `1eccdab56590646e5bb60e6fc89fe41ced103682`. Финальный [FINAL_AUDITOR_VERDICT.md](https://github.com/Burn2288/Genezis-Platform/blob/88bbec838000f2a39eebfb95d84ad554b3348327/docs/auditor/DEV-05-REAUDIT-2026-11-30/FINAL_AUDITOR_VERDICT.md) имеет приоритет над сохранённым предварительным RESULT с pending-статусом.
- S4 заново прочитал только metadata этих двух run через GitHub GET: completed/success и точные workflow head SHA сохранены в [CI_OBSERVATIONS.json](evidence/audit-scope/CI_OBSERVATIONS.json). Raw logs, все подписи или воспроизведение Rust в этом задании S4 повторно не проверял. Зелёный workflow не присваивает PASS вне фактического заключения аудитора.
- Workflow DEV-06 для ручного утверждения/запуска Главным аудитором готовит S2 closure, адресные контроли — S3, состав и applicability — S1/S5. Их новые evidence должны быть закреплены в final M; по D6 audit1 DEV06 остаётся PENDING.

## Применимость к merge-кандидату и gates

1. Для всех шести X→D ledger проверил сохранность исходных path/mode/type/blob. Для X6→D6 сохранены 6871/6871 записей; 1437 добавлений. Это Git identity check, не новый исполняемый audit.
2. Старые PASS применяются к указанным exact source/delivery. Для изменённых позднее product paths нужен review дельты и регрессий на M; перенос PASS лишь по ancestry запрещён. Перечень changed_scope_paths_since_accepted_source показывает, где байты уже отличаются от прежнего принятого scope.
3. S1/S5 фиксируют final M commit/tree, main base, итоговый diff/allowlist, toolchain/locks/checkers/fixtures и хеши всех потреблённых evidence. Независимый аудитор проверяет полный включаемый объём DEV01–06 и его композицию именно на M. После изменения входов повторить затронутые проверки и reassess applicability.
4. GATE-03: фактический PASS audit1 DEV06; GATE-04: отдельный audit2 PASS всего DEV01–06; GATE-05: applicability обоих аудитов к M; GATE-06: отдельное разрешение владельца на merge этого M. До них merge запрещён. GATE-01/02/07 оцениваются их владельцами, не S4.

## Открытые организационные блокеры

**AUDIT2_OWNER_APPOINTMENT_REQUIRED.** В доступном основании audit2=UNASSIGNED/DEFERRED. Нет отдельно идентифицированного назначенного владельцем второго независимого аудитора. Ни S4, ни S5, ни Chief, ни аудит1 не назначаются audit2 этим документом. Новая облачная/ИИ-сессия не создавалась. SECOND_AUDIT_VERDICT.md намеренно отсутствует.

**AUDIT1_DEV06_PENDING** и **FINAL_MERGE_CANDIDATE_UNASSIGNED** в этом срезе также удерживают merge закрытым. Инженерный пакет для передачи владельцу готовится без сокращения полного audit2 scope. `achieved_level=NONE`; DEV07 не начинается.
