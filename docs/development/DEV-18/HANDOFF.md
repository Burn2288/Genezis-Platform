# DEV-18 — READY_FOR_DEV_18_AUDIT

Tested Source: `c1e26a16dc719e63270ff26789232301aef841b2`; tree `2194eb331592eab241f32cb18063206cc6221713`, published before execution. Product/results delivery: `284a790940d86acf772a510b9efeedb5c45c73b5`; tree `15ae1e46e92e425541741bbf6c6c2952d3fd6c8a`. Only three result documents follow Source. This HANDOFF is a subsequent documentation-only commit; its exact final HEAD/tree are supplied in the Chief Auditor message.

Continues accepted DEV-17 `18112735c31d672d501e9eeacc8ffcefad12fa36` / tree `e73945d642f22ba29404beeeab5a347d1334d7e4`; [actual DEV-17 PASS](https://github.com/Burn2288/Genezis-Platform/blob/af2cede31de27e7bffa5b90779e19a028900905c/docs/auditor/DEV-17-FUNCTIONAL-TEST-2026-12-04/AUDIT_REPORT.md). Existing Registry/Dispatcher/UOW/Identity/Session/Authority/BYOB/Inbox and same PostgreSQL aggregate reused.

One connected scenario, three actual attempts: functional-01 FAIL without a caller label; functional-02 diagnostic FAIL localized `rules read`; functional-03 PASS after the concrete raw-JSON decode fix. Both failures remain unchanged. Internally tagged request buffering could not deserialize exact RawValue versions; closed raw-preserving wire structs now decode read and nested preview without numeric conversion. One focused parser check PASS (large exact versions, invalid/unknown/duplicate rejection). No expectations weakened, extra scenarios or historical suites added.

Confirming run: locked build=0, test=0, runner=0; 1 passed/0 failed/0 ignored, all ten criteria PASS; body7.55s, runner67.756s, cleanup successful. No further run after PASS. [Safe summary](stream-5/results/functional-03/RESULT_SUMMARY.json), [actual stdout](stream-5/results/functional-03/functional.stdout.txt), [brief execution report](stream-5/RUN_03_SUMMARY.md); retained [first failure](stream-5/RUN_SUMMARY.md) and [diagnostic failure](stream-5/RUN_02_SUMMARY.md).

| Criterion | Actual result |
| --- | --- |
| 1 | PASS — locked integration target build; CLI/default-library checks passed during implementation. |
| 2 | PASS — closed canonical RuleSpec validated, saved immutably, read/listed with exact positive version. |
| 3 | PASS — invalid structure/operator/field/type/extra fields rejected. |
| 4 | PASS — saved rule and trusted synthetic input produce actual MATCH. |
| 5 | PASS — other/missing inputs produce NO_MATCH and empty actions; missing leaf=false. |
| 6 | PASS — all/any/not, case-sensitive text and exact count/boolean conditions. |
| 7 | PASS — supported bounded regex matches; lookaround/backreference and unsupported syntax rejected. |
| 8 | PASS — warn/review/restrict allowlist and restrict parameters; no arbitrary action. |
| 9 | PASS — oversized ingress/RuleSpec, AST129/depth9, actions17/in33/pattern258UTF8/batch17 rejected; schema16 accepted but whole matched plan over8 rejected; real metered contains workload exhausts10000 units. |
| 10 | PASS — actual owner/MFA/BYOB/resource/Inbox and confirmed synthetic Outbox baseline; saved facts, operations, attempts and invocation counts unchanged by PREVIEW; effects_created=0. |

Implementation: structural validation → typed safe IR → pure evaluation → bounded readonly plan DATA. Current server Session/Authority/BYOB/resource and immutable saved-source coordinates select scope/subject; client JSON cannot create authority or trusted facts. Save/observe commit through existing aggregate/audit/receipt; read/list/input/PREVIEW roll back read UOW. Evaluator has no network/filesystem/secret/code-execution ports. PREVIEW neither admits delivery nor invokes the executor.

RULES-2: ingress65536 and RuleSpec32768 UTF8 bytes before parse; text4096; AST128/depth8; schema actions16, batch16, active whole plan8; pattern256UTF8 bytes, in-list32 unique strings of128 scalars; limitsVersion2; restrict1..2592000 seconds/sendMessages. Actual shared per-rule compile/evaluate/plan Budget:10000 units,10ms monotonic deadline,1MiB conservatively charged evaluator-owned IR/regex/plan allocation, sticky failure/no prefix. This is not a whole-process memory sandbox or distributed causal quota. Batch aggregate actions also capped8.

Regex is a dependency-free metered token-NFA RE2-compatible SUBSET: Unicode literals, dot, anchors, classes/ranges, limited escapes and ?/*/+. Groups/alternation/counted repetition/flags/property escapes/lookaround/backreferences unsupported and rejected. No full RE2 claim or fallback engine/cache. Cargo inputs match accepted DEV-17.

Demo: [actual API](stream-4/INTERFACE.md); `cargo run -p genezis-runtime --example dev18_rules --features dev07-isolated-harness --locked`. Save/read/list/observe/input/preview plus accepted setup routes; same trusted DEV13_* / DEV14_CUSTODY_ROOT configuration. Finite MESSAGE and MODERATION_FACT observations are explicit synthetic server fixtures linked to actual Inbox provenance, not verified joins or real newcomer/anti-flood detectors. Synthetic identities/factors/bots/credentials/provider events/effects only; isolated disposable debug/Linux TLS-PG, UID10001, inherited private custody without industrial encryption/ledger. No real Telegram/users/secrets, production deployment or GUI. GUI_NOT_RUN. Full local trace/bundle not published.

Deferred: industrial performance, distributed/causal quotas, stateful detectors, automation/send integration, full editor, concurrency/recovery, expanded security/load/adversarial/rare-failure and full-history qualification. Frozen D2, accepted historical tests/results/examples, Cargo and migrations preserved; only necessary additive integration bridges changed.

engineering_progress=100; S1=100 IDLE; S2=100 IDLE; S3=100 IDLE; S4=100 IDLE; S5=100 IDLE. Independent Chief Auditor acceptance=PENDING; audit_2=NOT_REQUIRED_FOR_FUNCTIONAL_TEST. After actual DEV-18 PASS, prepare document-only accumulated DEV-13–18 candidate with accepted audit reports and present READY_FOR_MAIN_MERGE; fast-forward only after owner approves that exact candidate. Main remains `578a60b25d9b5e857f6d31ac5f2b941e80f85bb3`, tree `660f37a68531300e656f1af2bb63559c441b341e`. No automatic DEV-19.

production_ready=false; achieved_level=NONE.
