# Реализация DEV-01–20

Срез на 2026-12-05. Авторитетная продуктовая база — DEV-20 `7ed9f89ba58b6977d9866da4ae598e49fc7a2326`; экспорт добавляет только документы. Main `77fd56309a22e07ee6363128e3b69d2c8b1195ee` содержит DEV-01–18. DEV-19–20 приняты и не слиты. DEV-21=NOT_STARTED.

## Каталог пройденных пакетов

Ссылки HANDOFF ниже закреплены на принятой накопленной поставке. У ранних пакетов HANDOFF может быть историческим техническим снимком; статус закрытия определяется поздними аудиторскими материалами и подтверждённым владельцем main, а не строкой PENDING в старом файле.

| DEV | Реализованный компонент | Точный инженерный узел / документы |
|---|---|---|
| 01 | Workspace/Core CLI, статический config loader, bounded OpaqueId | [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/7ed9f89ba58b6977d9866da4ae598e49fc7a2326/docs/development/DEV-01/HANDOFF.md); исторический проверенный Source `a32fd788b43bff19634e12fd5e50f46c78a7f331` |
| 02 | ReleaseAuthorization, Ed25519/current issuer/context/time, canonical JSON | [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/7ed9f89ba58b6977d9866da4ae598e49fc7a2326/docs/development/DEV-02/HANDOFF.md); Source `26e8928fe4932e0106ac1d029ed48d13c5ab0e4e` |
| 03 | Manifest/file digests, migration plan, release integrity composition | [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/7ed9f89ba58b6977d9866da4ae598e49fc7a2326/docs/development/DEV-03/HANDOFF.md); Source `f1f447e984f7f9d8448360ae78949beefdcf1798` |
| 04 | Linux FD-anchored/openat2 filesystem snapshot и verifier | [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/7ed9f89ba58b6977d9866da4ae598e49fc7a2326/docs/development/DEV-04/HANDOFF.md); Source `b59637172fe87cd5d60de4ed0901c64b9a19a09f` |
| 05 | Installed release verifier, CLI→provisioned context→snapshot→signature | [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/7ed9f89ba58b6977d9866da4ae598e49fc7a2326/docs/development/DEV-05/HANDOFF.md); Source `a790e34b7f94ac4a960c3fb37c931472193f4d54` |
| 06 | Secret resolver/effective config/snapshot lifecycle, pinned identity/root/epochs; R1/R2 corrections | [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/7ed9f89ba58b6977d9866da4ae598e49fc7a2326/docs/development/DEV-06/HANDOFF.md); X6″ `5ea7d559705d36c132706d2bafbe35579a091a76`, D6″ `79dbc24efb5321bbffeb9e4b58e61fab88e53a82` |
| 07 | PostgreSQL/TLS/identity/privilege/migration/startup prerequisites; column-budget correction | [final Audit1](https://github.com/Burn2288/Genezis-Platform/blob/7ed9f89ba58b6977d9866da4ae598e49fc7a2326/docs/auditor/DEV-07-COLUMN-BUDGET-AUDIT-1/FINAL_AUDITOR_VERDICT.md); qualified Source `083a7bf08b01f37f74dd3c6ec0cf0f215856ab69`, raw delivery `1c690db9d1c9cf7ba795167351a268b48de39545`, reporting `13d5c994b8a2b65de951254e1e64cfbd53be1fb6` |
| 08 | Owned UOW, CAS, semantic idempotency, mandatory audit/result/event binding | [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/7ed9f89ba58b6977d9866da4ae598e49fc7a2326/docs/development/DEV-08/HANDOFF.md); X8 `e8a22ce080bfe4d1b26ee39d0d0433a7d3e2fbf8`, D8 `70a01699765f7bbe3175d11499cdeaba8924389f` |
| 09 | Registry/Dispatcher foundation, current policy/transaction contracts | [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/7ed9f89ba58b6977d9866da4ae598e49fc7a2326/docs/development/DEV-09/HANDOFF.md); C2 `184a89c53557f676407c2e6328dbc9571a63876e`, readonly C3 `4c2d6210c4f6e6ad2e6f208fa4bf4f6a6f19a5b0`, D9 `44f55577b6ab719c95a8bc6704651a1d391bd5d8` |
| 10 | Internal identity, verified binding/audience, bootstrap/member Session, refresh/revoke/reuse | [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/7ed9f89ba58b6977d9866da4ae598e49fc7a2326/docs/development/DEV-10/HANDOFF.md); accepted `f139df9d9a69d74f03fd3c727585a935fe562b14`, [AUDIT_ACCEPTANCE](../../development/DEV-10/AUDIT_ACCEPTANCE.md) |
| 11 | MFA enrollment, step-up, independent approvals, recovery, limited browser test client | accepted `24f4e7f8bfa7e31826a338e337ca8709a9a5e735`; [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/24f4e7f8bfa7e31826a338e337ca8709a9a5e735/docs/development/DEV-11/HANDOFF.md) |
| 12 | Current server authority, scoped capabilities/delegation/revocation | accepted `d399bb2378a3778f778c2964fc1791b37e1ba9d2`; [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/d399bb2378a3778f778c2964fc1791b37e1ba9d2/docs/development/DEV-12/HANDOFF.md) |
| 13 | First project, independent owner activation, invitations/team/individual grants | accepted `c8d92f94f37ff2f22f5363da26bd10e142ccfe26`; [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/c8d92f94f37ff2f22f5363da26bd10e142ccfe26/docs/development/DEV-13/HANDOFF.md) |
| 14 | BYOB custody/binding and synthetic resource control/rights | accepted `6c036d07b418a9545b6fc7a6fef0f1e11a7137f1`; [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/6c036d07b418a9545b6fc7a6fef0f1e11a7137f1/docs/development/DEV-14/HANDOFF.md) |
| 15 | BYOB rotate/disconnect/transfer, current binding/credential epochs | accepted `3ba077aec3901087c56caa52ba696523ecdad4bd`; [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/3ba077aec3901087c56caa52ba696523ecdad4bd/docs/development/DEV-15/HANDOFF.md) |
| 16 | Bounded Inbox/dedup/quarantine, per-consumer partial fan-out and observable facts | accepted `146b15958c2037d6a8a8c31d4caf20764bfd634a`; [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/146b15958c2037d6a8a8c31d4caf20764bfd634a/docs/development/DEV-16/HANDOFF.md) |
| 17 | Atomic local action+Outbox, Operation/Attempt, split executor, confirmed/retry/UNKNOWN | accepted `18112735c31d672d501e9eeacc8ffcefad12fa36`; [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/18112735c31d672d501e9eeacc8ffcefad12fa36/docs/development/DEV-17/HANDOFF.md) |
| 18 | Closed RuleSpec, typed evaluator, bounded regex/local budgets, readonly PREVIEW | accepted `14e3ac186c7ae7f3eac0e349aafb36c7dad84441`; [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/14e3ac186c7ae7f3eac0e349aafb36c7dad84441/docs/development/DEV-18/HANDOFF.md) |
| 19 | Durable original-event causal root, compute reserve, whole-plan+Outbox, kill epoch | accepted `78eb9f3a59715ea2e70fea8df79f61d66830c009`; [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/78eb9f3a59715ea2e70fea8df79f61d66830c009/docs/development/DEV-19/HANDOFF.md) |
| 20 | Support HELP/COMPLAINT/APPEAL, OWN/QUEUE/messages/staff/lifecycle/reopen/hours | accepted `7ed9f89ba58b6977d9866da4ae598e49fc7a2326`; [HANDOFF](https://github.com/Burn2288/Genezis-Platform/blob/7ed9f89ba58b6977d9866da4ae598e49fc7a2326/docs/development/DEV-20/HANDOFF.md) |

## Аудиты и merge-узлы

Ранние аудиты закреплены в принятом дереве: [DEV01 R1](../../auditor/DEV-01-REAUDIT-2026-11-29-R1/AUDIT_REPORT.md), [DEV02 R1](../../auditor/DEV-02-REAUDIT-2026-11-30-R1/AUDIT_REPORT.md), [DEV03–04](../../auditor/DEV-03-04-INDEPENDENT-ACCEPTANCE-2026-11-30/AUDIT_REPORT.md), [DEV01–06 Audit2 readiness](../../auditor/DEV-01-06-AUDIT-2-2026-12-02/FINAL_MERGE_READINESS.md), [DEV07 Audit2](../../auditor/DEV-07-COLUMN-BUDGET-AUDIT-2/COLUMN_BUDGET_VERDICT.md). Наличие исторических Audit2 не требует нового второго аудита FUNCTIONAL_TEST после приоритетной политики 04.12.

[DEV11–12 actual AUDIT_RECORD](../../auditor/DEV-11-12_FINAL_MERGE/AUDIT_RECORD.md) хранит исходные scoped PASS. Их разрешённый merge — commit `578a60b25d9b5e857f6d31ac5f2b941e80f85bb3`, tree `660f37a68531300e656f1af2bb63559c441b341e`. Предшествующий DEV08–10 merge — `d50824b915e1841bbabf2b3b8ad8e5992c678826`.

| DEV | Точное независимое заключение |
|---|---|
| 13 | [513a8034](https://github.com/Burn2288/Genezis-Platform/blob/513a803498ac3451460bb2dbab174967a5323a40/docs/auditor/DEV-13-FUNCTIONAL-TEST-2026-12-04/AUDIT_REPORT.md) |
| 14 | [66e74381](https://github.com/Burn2288/Genezis-Platform/blob/66e74381e63647a656c1097973d0a6e6207ee19f/docs/auditor/DEV-14-FUNCTIONAL-TEST-2026-12-04/AUDIT_REPORT.md) |
| 15 | [f1aa6b06](https://github.com/Burn2288/Genezis-Platform/blob/f1aa6b060a09ee9d5e8cb9e966c132faffc91669/docs/auditor/DEV-15-FUNCTIONAL-TEST-2026-12-04/AUDIT_REPORT.md) |
| 16 | [6e6daa2f](https://github.com/Burn2288/Genezis-Platform/blob/6e6daa2f7666609b962463b83549e37b63b7b8b2/docs/auditor/DEV-16-FUNCTIONAL-TEST-2026-12-04/AUDIT_REPORT.md) |
| 17 | [af2cede3](https://github.com/Burn2288/Genezis-Platform/blob/af2cede31de27e7bffa5b90779e19a028900905c/docs/auditor/DEV-17-FUNCTIONAL-TEST-2026-12-04/AUDIT_REPORT.md) |
| 18 | [a7ecb34b](https://github.com/Burn2288/Genezis-Platform/blob/a7ecb34bd0462df2b6bbfd89143eb0fca4e630f6/docs/auditor/DEV-18-FUNCTIONAL-TEST-2026-12-04/AUDIT_REPORT.md), точный verdict `PASS_FOR_DEV_18_BOUNDED_FUNCTIONAL_TEST_SCOPE` |
| 19 | [e3d10ac4](https://github.com/Burn2288/Genezis-Platform/blob/e3d10ac49d6af3b46c93f00e121cea269816425e/docs/auditor/DEV-19-FUNCTIONAL-TEST-2026-12-05/AUDIT_REPORT.md) |
| 20 | [ffd0f1f8](https://github.com/Burn2288/Genezis-Platform/blob/ffd0f1f8921a3d02820355ebb29256e0cdbd3f99/docs/auditor/DEV-20-FUNCTIONAL-TEST-2026-12-05/AUDIT_REPORT.md) |

Шесть original reports13–18 скопированы без изменения blobs в текущую цепочку. Reports19–20 находятся в отдельных аудиторских ветках и даны точными внешними ссылками; не считать отсутствие их файлов в engineering checkout отсутствием PASS.

DEV13–18 документарный carrier `23a390bf92c5f266f045bd38282d38871e32e130` сначала фиксировал четыре OPEN. [Корректировка68adc551](https://github.com/Burn2288/Genezis-Platform/blob/68adc551e541c7928b0df2a7d5f19f6d629368c9/docs/auditor/DEV-13-18_FINAL_MERGE/GATE_CORRECTION_2026-12-04.md) отменила только дополнительный merge blocker. Владелец разрешил fast-forward на `77fd5630`; удалённые HEAD/tree были подтверждены. Исходные verdict и остаток не переписаны.

## Текущие runtime-результаты, не новая квалификация

| DEV | Выполненный Source | Результат |
|---|---|---|
| 18 | `c1e26a16dc719e63270ff26789232301aef841b2` | functional03 PASS10/10, body7.55s, runner67.756s; два прежних FAIL сохранены |
| 19 | `18fec88d3be788d16a849ba83e012a2023ac2aac` | functional02 PASS10/10, body7.47s, runner64.348s; прежний FAIL сохранён |
| 20 | `7cba6652e12bef46c501d23a1a0e4afce9a57a45` | functional02 PASS10/10, body5.97s, runner64.127s; прежний FAIL сохранён |

Для всех последних подтверждений build/test/runner0/0/0 и cleanup=true. См. соответствующие `stream-5/results/functional-0N/RESULT_SUMMARY.json`, actual `functional.stdout.txt` и короткий RUN summary. Не складывать разные старые профили/isolated invocations в выдуманное число уникальных тестов. DEV09 C2 CI остаётся FAILURE reporting-stage при exit0 четырёх команд; C3 — derived readonly reports, не повторное product execution и не переписанный C2.

## Реальные границы компонентов

- BYOB: synthetic token/provider/custody/resources. OS-protected private files, не промышленное encryption-at-rest/ledger; rollback может оставить unreferenced private file. Rotate/disable меняют epochs; реальный Telegram revoke не квалифицирован.
- Inbox: MembershipSnapshot и finite server observations; bot/update dedup, конфликт quarantine, per-consumer progress. Snapshot не превращается в verified JOIN/newcomer/flood evidence, не создаёт identity/grant.
- Outbox: immutable intent/current initiating grant и source, actual attempt/fence, kernel receipt release, executor вне SQL. Adapter170001 confirmed/170002 definite temporary then confirmed/170003 possible application. Counts process-local, records durable; synthetic CONFIRMED не real delivery.
- Rules: strict schema/typed operands/missing leaf=false, finite RE2-compatible token-NFA subset (без groups/alternation/counted repetition/lookaround/backrefs/flags/property escapes), no I/O/secret/code-execution ports. PREVIEW readonly, без quotas/effects. Schema16 actions отличается от active whole-plan8.
- Causal route: original-event root100000units/8intents/32events/depth4/24h; E1 durable10000 upper/30s before evaluator; local original-minute windows; proven measured refund only; terminal replay не refresh budget. Whole E2 candidate+Outbox-or-zero. Process-local commit-released admission cache; потеря work conservatively STOPPED/burned, не recompute; no HA/distributed recovery/GC qualification.
- Kill: persisted current resource epoch, E1/E2 и pre-SEND_STARTED including old Outbox facade; unsent CANCELLED/calls0, UNKNOWN/sent truth сохранена. Re-enable не оживляет old-epoch pending intent.
- Support: HELP/COMPLAINT/APPEAL, actual messages/history/CAS/receipts, OWN/QUEUE and current eligible staff; no is_staff shortcut. Pages bounded. Fresh FIRST_OWNER explicit ticket actions; old grants не растут. Fixed community/queues, own synthetic measure basis/externalUNKNOWN и display-hours provider; не live sanctions/staffing/SLA. Reopen≤7days DBclosed_at с историей. Решение case не исполняет меру.

## Остаток и технический долг

| ID | Статус | Будущая проверка |
|---|---|---|
| F14-01 | DEFERRED_TO_LATER_FUNCTIONAL_TEST | distinct group+channel, оба сохранены/типизированы/видимы |
| F14-02 | DEFERRED_TO_LATER_FUNCTIONAL_TEST | inaccessible resource / insufficient bot rights denial |
| F17-01 | DEFERRED_TO_STANDARD | stale lease/fence без дополнительного adapter invocation |
| F17-02 | DEFERRED_TO_LATER_FUNCTIONAL_TEST | durable synthetic reconciliation UNKNOWN только с подтверждённым наблюдением |

Ни один из четырёх не PASS; не включать автоматически в DEV21. Полный самостоятельный OP identity/OP_CASE/scoped diagnostics — следующий отдельный пакет, не реализован DEV20. Также впереди full Mini App, stateful detectors/feedback, live external providers, production provisioning/installer authority, industrial schemas/migrations/retention, distributed quotas/recovery/reconciliation, расширенные concurrency/security/load/rare-failure и полная qualification всего продукта. Согласованный roadmap не сокращён.

`achieved_level=NONE`; `production_ready=false`. Экспорт не выполнял ни одной новой сборки или runtime-проверки.
