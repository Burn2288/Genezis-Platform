# DEV-09 criteria A–R

Full authorized scope; no runtime qualification claimed by this document. Detailed independent cases/fixtures and source bindings are owned by S5. Every result requires actual evidence/exit/source. All initial execution states NOT_RUN.

| ID | Criterion | Normative source | Expected |
|---|---|---|---|
| DEV09-A | Locked build | docs/d2/v2/03_ARCHITECTURE.md §1;14_OPERATIONS.md | Clean cargo1.85 --locked build; unchanged dependency inputs; no missing prerequisites interpreted as READY |
| DEV09-B | Register valid descriptor | docs/d2/v2/08_CONTRACTS.md §8;15_ACCEPTANCE.md A-58/A-63 | Complete exact manifest/child/version + schema/policy/handler/owner/port descriptor registers |
| DEV09-C | Reject duplicate | docs/d2/v2/08_CONTRACTS.md §8;15_ACCEPTANCE.md A-63 | Duplicate exact tuple rejects whole candidate; active count/fingerprint/generation unchanged |
| DEV09-D | Unknown child | docs/d2/v2/08_CONTRACTS.md §8;15_ACCEPTANCE.md A-63 | Unknown child denies before handler; public existence-safe mapping, authorized internal diagnostic exact |
| DEV09-E | Exact version | docs/d2/v2/08_CONTRACTS.md §1/8;COMMAND_CATALOG.json | Unsupported explicit version denies without fallback; manifest separate from child version |
| DEV09-F | Exact input schema | docs/d2/v2/08_CONTRACTS.md §1/8;COMMAND_CATALOG.json;schemas/common.schema.json | Malformed/duplicate/unknown/null/type/range/Unicode/size/ref/unsupported-schema inputs reject before handler |
| DEV09-G | Selected handler | docs/d2/v2/03_ARCHITECTURE.md §5/6;08_CONTRACTS.md §8 | One dispatcher invokes selected bound handler after schema and policy only |
| DEV09-H | Selected output | docs/d2/v2/08_CONTRACTS.md §1/8;COMMAND_CATALOG.json | Return actual selected handler result checked with same immutable result schema; no arbitrary body escape |
| DEV09-I | Synthetic extension | docs/d2/v2/15_ACCEPTANCE.md A-58;08_CONTRACTS.md §8 | Register distinct new compiled read schema/callback/descriptor and execute with dispatcher blob unchanged |
| DEV09-J | Mandatory policy | docs/d2/v2/03_ARCHITECTURE.md §5;15_ACCEPTANCE.md A-58/A-63 | All successful invocations have schema/admission order; denied/forged/private direct bypass has0handler/foreignread/effect; negative API probes attributable |
| DEV09-K | Unavailable authority | docs/d2/v2/08_CONTRACTS.md §1/8;12_AUTH_PRIVACY.md | No mandatory source -> typed denial before handler/DB; no fallback authority |
| DEV09-L | Selectors not authority | docs/d2/v2/08_CONTRACTS.md §1/8;INTERNAL_PROTOCOLS.json | Client actor/UID/scope/command/parent selector cannot mint authority; exact server source and child binding |
| DEV09-M | Product OP separation | docs/d2/v2/12_AUTH_PRIVACY.md;COMMAND_CATALOG.json;CAPABILITY_MATRIX.csv | Product/OP/private/source lanes remain distinct; reserved IDs cannot downgrade to normal synthetic registry |
| DEV09-N | DEV08 integration | docs/d2/v2/08_CONTRACTS.md §2/4/8;09_DATA.md;10_DELIVERY_STATES.md | Real PostgreSQL: selectedchild/version equal claim/receipt/audit; atomic commit, audit failure rollback, original replay/noextra mutation, currentvisibility denial, commit rejected/uncertain no normal success |
| DEV09-O | Safe typed errors | docs/d2/v2/08_CONTRACTS.md §1;schemas/common.schema.json | Exact safe internal/wire classification and commit knowledge; no sensitive body/context/SQL/driver text |
| DEV09-P | Startup release trust | docs/d2/v2/RELEASE_TRUST.md;14_OPERATIONS.md;03_ARCHITECTURE.md | Inherited failclosed startup/release qualification preserved; Registry creates no production readiness/installer authority |
| DEV09-Q | Preserve DEV01–08 | docs/d2/v2/15_ACCEPTANCE.md;DEV08 accepted exact source and evidence | 310ordinaryCounter subset, old160+33native=193calls,37tamper,DEV08A-P,68+21+8+2,allDEV01–07incl256/257 retain meaning and inputs |
| DEV09-R | Source Delivery identity | docs/d2/v2/15_ACCEPTANCE.md evidence rules;DEV09 ENGINEER_PROMPT.txt §10 | Exact consumed source paths/mode/type/blob/hash preserved in append-only Delivery; separate Control and Handoff; actual CI/artifact digest/readback |
