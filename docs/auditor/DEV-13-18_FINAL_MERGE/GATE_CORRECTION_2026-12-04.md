# DEV-13–18 — корректировка накопленного merge gate

Дата: 2026-12-04. Автор: действующий Главный аудитор GENEZIS-Platform. Это **самостоятельная корректировка дополнительного условия Главного аудитора**, а НЕ новое распоряжение владельца, НЕ второй аудит и НЕ изменение исходных verdict.

## Проверенная исходная точка

- Engineering DEV-18 10/10 PASS; audit1 `PASS_FOR_DEV_18_BOUNDED_FUNCTIONAL_TEST_SCOPE`.
- Product delivery DEV-18 `14e3ac186c7ae7f3eac0e349aafb36c7dad84441` tree `2ce90287671c3461f71529370b5539779f5bb8a1`.
- Accumulated documentation HEAD before correction `23a390bf92c5f266f045bd38282d38871e32e130` tree `6b4b4d93c3a4b63f7fe05e43c330047d90e72ee7`.
- [Historical AUDIT_RECORD](AUDIT_RECORD.md) and [DEV-18 audit](../DEV-18-FUNCTIONAL-TEST-2026-12-04/AUDIT_REPORT.md) remain unchanged, including their original OPEN wording. This addendum is the later, explicitly controlling disposition for the *merge gate*, not a retroactive PASS.
- Main at review: `578a60b25d9b5e857f6d31ac5f2b941e80f85bb3`.

## Why the extra gate is withdrawn

The four F14/F17 demands appeared only in Chief Auditor's accumulated-merge audit, not the ten acceptance criteria of any approved DEV-18 ENGINEER_PROMPT. Owner's priority directive [2026-12-04_FUNCTIONAL_TEST_FIRST_BUILD.md](../OWNER_DIRECTIVES/2026-12-04_FUNCTIONAL_TEST_FIRST_BUILD.md) requires bounded functional stages, one independent audit, explicit deferral of deeper/future work, and no new qualification introduced merely for merge. Requiring these four additional cases *retroactively* before merge would violate that policy. I therefore withdraw **only** the added merge-blocking requirement. This is a Chief Auditor correction within previously delegated scoping responsibility; do **not** misrepresent it as an explicit new owner directive.

## Explicit disposition of F14-01/02 and F17-01/02

| ID | Status now | Destination | What remains to prove |
| --- | --- | --- | --- |
| F14-01 | `DEFERRED_TO_LATER_FUNCTIONAL_TEST` | Future Telegram resources/channel functionality | Distinct group and channel connected, typed, persisted and visible |
| F14-02 | `DEFERRED_TO_LATER_FUNCTIONAL_TEST` | Future resource admission and UX flow | Denial of inaccessible resource / insufficient bot rights |
| F17-01 | `DEFERRED_TO_STANDARD` | STANDARD operational hardening | Stale lease/fence rejected without extra adapter invocation |
| F17-02 | `DEFERRED_TO_LATER_FUNCTIONAL_TEST` | Future external observation / reconciliation functional route | UNKNOWN remains UNKNOWN unless an actual confirmed synthetic observation supports a durable reconciliation result |

None of these four cases is PASS. None is deleted from scope. Future task author must explicitly include due cases and associated functional demonstration as appropriate. Do not silently use synthetic proof as evidence of live Telegram behavior. `UNKNOWN` continues to be preserved honestly in the currently accepted DEV-17 behavior.

## Revised accumulated disposition

- All six scoped Chief audit verdicts DEV13–18 **remain accepted**; audit2 `NOT_REQUIRED_FOR_FUNCTIONAL_TEST`.
- `accumulated_merge_gate=OPEN_TO_PREPARE_EXACT_CANDIDATE`.
- `F14_01/F14_02/F17_01/F17_02=DEFERRED_NOT_PASSED`.
- `READY_FOR_MAIN_MERGE` may be assigned **after** confirming the document-only final candidate retains all accepted product inputs, frozen D2 and the six original auditor reports, plus this addendum. No additional product execution, new security qualification or repeated audits are required merely for merge.
- Prepare the exact candidate from the accumulated chain; do not merge on this addendum alone. **Fast-forward main only after separate permission of the owner for the exact final commit/tree**, and then verify resulting main HEAD/tree.
- No DEV-19 automatically; no production deployment; `production_ready=false`, `achieved_level=NONE`.
