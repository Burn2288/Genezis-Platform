# DEV09 normative A–R qualification matrix

Supersedes the preliminary letter assignment in the first preparatory cut. Exact group wording follows ENGINEER_PROMPT.txt §6 at Chief commit4ffa93c5. All actuals are NOT_RUN; implementation-specific observations await seams. N citations resolve in NORMATIVE_REVIEW.md. Machine-readable required fields and additive subcases: fixtures/cases.json.

| Requirement | Normative group | Expected / cases | Actual | Exit | Evidence | Source |
| --- | --- | --- | --- | --- | --- | --- |
| DEV09-A | чистая locked-сборка | locked clean build and exact fresh inventories (N1) | NOT_RUN | null | cases/DEV09-A-locked-build/FACTS.json | null until frozen source |
| DEV09-B | успешная регистрация допустимого дескриптора | exact trusted descriptor registered once (N5,N10) | NOT_RUN | null | cases/DEV09-B-register-valid/FACTS.json | null until frozen source |
| DEV09-C | отклонение дубликата идентификатора и версии | whole conflicting candidate rejected, previous registry fingerprint unchanged (N5,N14) | NOT_RUN | null | cases/DEV09-C-duplicate/FACTS.json | null until frozen source |
| DEV09-D | отклонение неизвестной команды | safe denial, no handler calls (N5,N14) | NOT_RUN | null | cases/DEV09-D-unknown-command/FACTS.json | null until frozen source |
| DEV09-E | отклонение неподдерживаемой версии без неявного fallback | safe denial, no fallback or handler calls (N5,N14) | NOT_RUN | null | cases/DEV09-E-unsupported-version/FACTS.json | null until frozen source |
| DEV09-F | отклонение входных данных, не соответствующих контракту | closed schema, type/size/version/Unicode invalid input rejected before handler (N3,N8,N9) | NOT_RUN | null | cases/DEV09-F-invalid-dto/FACTS.json | null until frozen source |
| DEV09-G | вызов правильного обработчика через единый dispatcher | same dispatcher reaches selected exact child/version handler only (N2,N7) | NOT_RUN | null | cases/DEV09-G-selected-handler/FACTS.json | null until frozen source |
| DEV09-H | возврат результата именно выбранного обработчика | exact selected child result codec, not arbitrary producer success (N7,N9) | NOT_RUN | null | cases/DEV09-H-selected-result/FACTS.json | null until frozen source |
| DEV09-I | добавление новой синтетической команды без изменения dispatcher | second synthetic descriptor added without changing dispatcher bytes (N1,N14) | NOT_RUN | null | cases/DEV09-I-extension/FACTS.json | null until frozen source |
| DEV09-J | невозможность обхода обязательного policy path | direct handler/raw SQL/egress/context bypass blocked with attributable evidence (N2,N14) | NOT_RUN | null | cases/DEV09-J-bypass/FACTS.json | null until frozen source |
| DEV09-K | отсутствие исполнения при недоступной authority | unavailable required source denies without handler/effect (N12,N13) | NOT_RUN | null | cases/DEV09-K-authority-unavailable/FACTS.json | null until frozen source |
| DEV09-L | клиентские UID, scope и command selectors не создают полномочия | client UID/scope/command fields cannot grant or alter authority (N3,N13) | NOT_RUN | null | cases/DEV09-L-selector-forgery/FACTS.json | null until frozen source |
| DEV09-M | сохранение разделения product и OP authority | product context cannot enter OP and OP grants no tenant authority (N10,N15) | NOT_RUN | null | cases/DEV09-M-realm-separation/FACTS.json | null until frozen source |
| DEV09-N | сохранение атомарности, обязательного аудита и идемпотентности при проверяемой интеграции с DEV-08 | real PG exact selected child/version attribution and atomic result/audit/receipt (N4,N11); real PG required audit failure rolls back full write set (N4,N11); real PG same scoped key reauthorizes and returns original result without extra write (N4); real PG changed payload and stale CAS deny without partial commit (N4) | NOT_RUN | null | cases/DEV09-N-pg-commit/FACTS.json, cases/DEV09-N-pg-audit-denial/FACTS.json, cases/DEV09-N-pg-replay/FACTS.json, cases/DEV09-N-pg-conflict/FACTS.json | null until frozen source |
| DEV09-O | безопасные типизированные ошибки без утечки чувствительных данных | exact typed failure codec and no sensitive diagnostics (N3,N7) | NOT_RUN | null | cases/DEV09-O-safe-errors/FACTS.json | null until frozen source |
| DEV09-P | сохранение fail-closed startup и release trust | missing installer/authority/readiness/release trust stays fail-closed (N12) | NOT_RUN | null | cases/DEV09-P-startup-closed/FACTS.json | null until frozen source |
| DEV09-Q | сохранение всех ранее принятых DEV-01–08 | exact old named310 Counter,160+33 calls, rows,37 controls,256/257 (H8) | NOT_RUN | null | cases/DEV09-Q-retained-regression/FACTS.json | null until frozen source |
| DEV09-R | доказанная неизменность потреблённых входов между Source и Delivery | all consumed source path/mode/type/blob and external control pins verified (N14) | NOT_RUN | null | cases/DEV09-R-source-delivery/FACTS.json | null until frozen source |

Final implementation coverage and exact runtime evidence are now source-defined
through qualification/dev09_collect.py::requirement_rows and fixtures/native_cases.json
(43 cases), with actual pre-freeze43native/57module results under
stream-5/evidence/final-source-check. This Source matrix remains a specification,
not a replacement for the later exact X9/C9 execution rows. Full inherited A–Q
qualification is NOT_RUN until Chief freeze; R requires an actual Delivery object.
