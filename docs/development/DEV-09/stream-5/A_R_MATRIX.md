# Preparatory A–R qualification crosswalk

All cells NOT_RUN. Group labels below are S5 proposals pending the full auditor
ENGINEER_PROMPT; they do not assign undisclosed normative names. N references
resolve in NORMATIVE_REVIEW.md. Every row must be mapped to final criteria before
freeze, preserving its acceptance obligations.

| Cell | Proposed area / positive and negative cases | Required raw proof | Basis |
| --- | --- | --- | --- |
| A | Trusted valid descriptor/generation build | Exact tuples, fingerprint, handler count | N2,N5,N10 |
| B | Duplicate key and conflicting schema/handler/module candidate | Whole candidate rejected; prior fingerprint/count unchanged | N5,N14 |
| C | Manifest/command/version routing; unknown key/version | Authorized safe error; zero handler calls on denial | N3,N5,N14 |
| D | Closed DTO/types/size/positive version/Unicode boundaries | Boundary request bytes and selected-schema error; no execution | N3,N8,N9 |
| E | Server context vs forged actor/tenant/chat/resource | Same safe hidden/absent outcome; no foreign reads or effects | N2,N3,N13 |
| F | Capability allow/deny and unavailable authority source | Ordered common admission trace; denied path zero handler calls | N12,N13 |
| G | Session/proof/approval/JIT current/expired/revoked/wrong intent | Recheck trace, isolated positive provenance, no fabricated grants | N3,N13,N15 |
| H | NORMAL vs SECRET_INTAKE/OP_AUTH/OP_CASE/bootstrap | Wrong lane/realm denied; exact selected codec, no bypass exception | N10,N15 |
| I | Validated request reference vs unknown/foreign/rebound reference | Concrete child-schema binding; no caller-owned handler selection | N7,N9 |
| J | Synthetic extension without dispatcher edit | Dispatcher blob unchanged; new registered command obeys common gates | N1,N14 |
| K | Scoped port isolation and direct SQL/egress/handler bypass | Attributable compile/access failure plus runtime foreign-read/effect denial | N2,N14 |
| L | Real transactional register/target handler and required audit refusal | PG atomic join, exact write set, rollback/no partial publish | N4,N6,N11 |
| M | CAS races, semantic idempotency/replay/payload conflict | Real PG concurrent observations; original receipt/no second write | N4,N6,N7 |
| N | Atomic activation/draining/current-revoke change | Old/new generations never partial; in-flight schema pinned, revoke current | N5 |
| O | ADMITTED vs child outcome and safe typed failures | Separate admission/child evidence, no invented completion/version | N7,N9 |
| P | Redacted diagnostics and unavailable readiness prerequisites | No secret material in outputs; deny missing installer/authority barriers | N3,N12,N15 |
| Q | Collector/source/control tampering and portability | Exact source/pins, reject missing/extra/forged evidence; INT03 readback | N14; S5 API proposal |
| R | Accepted regression and immutable frozen objects | Exact named310 Counter;160+33; A–P;68+21+8+2;37;256/257; old39 hashes | H8 HANDOFF; Chief assignment |

Case design uses only synthetic IDs. Transactional semantics require real isolated
PostgreSQL, not a model substitute. Schema-only negative vectors are not runtime
bypass evidence. No live Telegram, product authority, production data or credentials.
