# DEV-12 — server authority FUNCTIONAL_TEST

Exact scope: ENGINEER_PROMPT.txt. DEV-11 accepted by Chief Auditor: PASS_FOR_DEV_11_FUNCTIONAL_TEST_SCOPE, audit1 PASS, audit2 NOT_REQUIRED_FOR_FUNCTIONAL_TEST (owner's supplied assignment).
Base accepted delivery `24f4e7f8bfa7e31826a338e337ca8709a9a5e735`, tree `5f99cbf117f4bd852196d067aa577b822197b9ce`. Preserve its complete implementation. Main remains `d50824b915e1841bbabf2b3b8ad8e5992c678826`. Working branch `dev/dev-12-authority`.

## Ownership and seams

Exactly five existing independent streams, personally executing their work. No subagents, extra AI sessions/reviewers, sixth stream or delegation. Ordinary tools allowed. GitHub only results bridge. One editor per physical file:

- S1 (20%): `crates/runtime/src/authority/model.rs`: typed persistent model, four roles, explicit scoped individual grants, projects/resources/memberships, version/revocation/parent data. Publish model API early.
- S2 (25%): `authority/grants.rs`: actual grant/change/revoke/delegation transitions using S1 state and S3's single policy implementation.
- S3 (25%): `authority/policy.rs`: single current action/project/resource authorization and delegation subset/ancestry/revocation checks; no client-supplied role authority.
- S4 (15%): other `authority` files, existing Core/MFA/Identity/Session/Registry/Dispatcher/UOW bridges, minimal migration if necessary and simple CLI/HTTP demonstration. Existing Rust files except lib.rs and Cargo manifests/lock. Reuse real DEV-11 confirmation mechanisms where matrix requires.
- S5 (15%): `crates/runtime/tests/dev12_functional.rs` and minimal DEV-12 runner/results. Reuse working DEV-11 TLS-PG fixtures and 64 MiB debug worker stack; one connected ten-criterion scenario after the callable integration is ready.
- Chief: AGENTS, exact assignment, this coordination note, lib.rs/Cargo/lock if needed, integration and one final HANDOFF. Coordination is not a sixth implementation stream.

S1 publishes the compact shared data model; S2/S3 use its actual API. S4 derives a current authenticated actor from existing DEV-10 Session, loads durable current authority in the same existing UOW and calls S3 for each operation. Typed records/role labels/identifiers are data, not authority. Grant scope and delegation must stay within the issuer's current rights; revoked parents cannot continue granting descendants. S2 performs the same S3 issuer/subset checks. Freshness changes affect subsequent operations, not only login.

Matrix distinction: exercising a SESSION-only action such as access.manage may be ordinary; issuing/changing/revoking its capability is still capability.delegate. CR-12.capability.invite/revoke are STEP_UP_AND_APPLICABLE_APPROVAL. The minimal fixture may consistently require independent approval for these authority mutations rather than inventing a SESSION-only grant bypass. Do not confuse the granted action's assurance with assurance for changing the grant. Scope must also match the genuine Session tenant (project A dev10.fixture.tenant.a); project/resource IDs from JSON remain selectors.

Prepared synthetic projects, users, roles and resources are permitted. They are explicitly isolated fixture provisioning, not first-project/team creation or production authority. Prefer extending the existing isolated typed MFA aggregate with a serde-default authority field and existing lock/write/completion/audit; no alternate runtime pool/raw COMMIT. Protected grant/change/revoke uses actual DEV-11 exact-intent proof and applicable independent approval, consumed atomically with the actual grant mutation and its receipt. Keep the existing DEV-11 flows working.

## Finite completion

One connected run: build; owner grants permitted authority; administrator allowed; moderator limited; missing right denied; foreign project denied; self-escalation denied; revoked right denied on the next action; durable changes; minimum touched Identity/Session/Registry/Dispatcher/UOW/MFA regression. Include resource scope and limited delegation within this same flow, not hundreds of extra scenarios. Simple management demo, no additional GUI MFA click-through (prior auto-review blocker remains separate).

Preserve old tests and frozen D2. Defer adversarial/load/concurrency/rare failures/industrial resilience/advanced diagnostics/full DEV-01–11 requalification to STANDARD/HIGH_PRODUCTION. External-effect authority checks connect at their later roadmap task; do not remove existing protections.

Final: one short HANDOFF with exact candidate/tree, actual results, simulations and limitations; all five IDLE; READY_FOR_DEV_12_AUDIT; engineering100 is not independent PASS. One Chief Auditor, audit2 NOT_REQUIRED_FOR_FUNCTIONAL_TEST. After positive acceptance prepare DEV-11–12 integration; no main change before acceptance, no automatic DEV-13, no production deployment. production_ready=false; achieved_level=NONE.
