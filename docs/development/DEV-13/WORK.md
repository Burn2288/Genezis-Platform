# DEV-13 — first project, owner and team FUNCTIONAL_TEST

Base main `578a60b25d9b5e857f6d31ac5f2b941e80f85bb3`, tree `660f37a68531300e656f1af2bb63559c441b341e`; DEV-01–12 CLOSED_MERGED. Branch `dev/dev-13-project-team`. Exact assignment: ENGINEER_PROMPT.txt. Priority owner regulation: 2026-12-04_FUNCTIONAL_TEST_FIRST_BUILD.md. Main/frozen D2 unchanged in this task.

## Ownership

Exactly the five existing independent streams, personally executing assigned work. No subagents, extra AI sessions/reviewers, sixth stream or delegation. Ordinary tools allowed. GitHub only results bridge. One editor per physical file:

- S1 (25%): `crates/runtime/src/project_team/model.rs` and `project.rs`: early shared durable workflow model and actual STAGED project/first-owner activation plans.
- S2 (25%): `project_team/team.rs`: addressed invitations, acceptance, team read and exclusion; zero-factor admission is enrollment-only until guarded invitation acceptance.
- S3 (20%): `project_team/authority_bridge.rs`: initial/individual authority changes, withdrawal and member removal integration using existing DEV-12 authority model/grants/policy. No second permission engine.
- S4 (15%): other `project_team` files and necessary existing Core/Identity/Session/MFA/authority bridges, optional migration, small demo client. Own existing Rust files except lib.rs and Cargo manifests/lock. Reuse accepted mechanisms, not rebuild Core. Publish the actual callable API early.
- S5 (15%): `crates/runtime/tests/dev13_functional.rs` and minimal DEV-13 runner/results. Reuse Linux/TLS-PG fixture runner and 64 MiB debug stacks. One connected ten-criterion body; no complete DEV-01–12 rerun.
- Chief: this note, exact assignment, AGENTS.md, lib.rs/Cargo/lock if needed, integration and one short final HANDOFF. Coordination is not a sixth implementation stream.

S1 publishes model/API first; S2/S3 use its actual types. S4 wires current genuine Identity/Session actor and existing Registry/Dispatcher/UOW, durable MFA aggregate and exact proof/approval/audit/receipt. No new runtime pool/raw COMMIT or public constructor accepting a trusted role boolean. Project/team must be created by actual scenario operations from empty state: DEV-12 prepared project/team fixture initialization cannot substitute for DEV-13.

## Required boundary and seams

Follow FIRST_CONTROL_BOOTSTRAP_BRIDGE.json: current restricted nominated identity -> actual STAGED project -> independently reviewed first-factor admission/enrollment -> fresh exact FIRST_OWNER proof and independent approval -> actual ACTIVE project, owner membership/root capability and usable current TENANT Session. Enrollment alone grants no role. S4 must persist real Session transition/promotion or state-bound successor credentials through existing Session mechanism; a role label or in-memory actor projection is not a promoted Session. Keep the same actual internal identity and appropriate factor audience. Synthetic identity/control/factor adapters are allowed; industrial provider/BYOB integration is not required.

Invitations persist addressed recipient, project, role, scope, version, expiry and state. First-factor permit for a zero-factor invitee may register a factor only; acceptance consumes the current addressed invitation with required factor/proof/approval and creates actual membership/grants atomically. No role before acceptance. Member exclusion/revocation changes persisted membership epochs/grants and subsequent current authorization denies. Reuse DEV-12 current policy and scoped delegation. Initial root grant is created by the verified first-owner activation, never pre-seeded as an already active project.

S4 coordinates narrow typed seams and actual actor/session changes. Each owner publishes useful code early, preserves results across compaction, reports concrete blockers promptly and stops IDLE when done. Do not leave a stalled stream waiting indefinitely or build evidence transport layers. Prior full-trace/GUI automatic-review restrictions remain: do not retry or bypass them. Minimal bounded summary/stdout via GitHub is sufficient; do not construct bundles/full internal traces.

Current necessary seam: S3 bridge needs crate-private access to existing `authority::policy::{current_grant,authorize_member}` to recheck a stored issuer without inventing a VerifiedActor or pre-persisting recipient membership. S4 owns that existing file: change only these two functions to pub(crate), retaining their checks. They return diagnostic/policy data, never a new authenticated actor or reusable permission. S1/S2/S3 must continue using the same accepted policy implementation.

Activation ordering: S4's sealed ProjectSessionAdmission inspects ACTIVE candidate workflow/authority records and a BOUND proof. S1/S3 updates may therefore be applied to the private transaction-local candidate before deriving that admission and writing the real Session transition. Publish none of those changes until the matching MFA+Session completion commits the same UOW; rollback all on failure. Do not interpret a handoff's step order as permission to persist workflow independently or fabricate a promoted actor.

## Completion

One connected scenario: build; dynamic first project/confirmed activated owner; Admin/Moderator invitations; acceptance including zero-factor registration; team from saved records; owner grant/change; permitted employee action; forbidden delegation/cross-project denial; deny after withdrawal/exclusion; durability and minimum touched regression. Simple isolated demo, no full Mini App. One short HANDOFF with exact candidate/tree/results/simulations/limits; all five IDLE; READY_FOR_DEV_13_AUDIT; one Chief Auditor, audit2 NOT_REQUIRED_FOR_FUNCTIONAL_TEST. Main unchanged; next comprehensive merge boundary DEV-18; no automatic DEV-14. production_ready=false; achieved_level=NONE.

Defer industrial security/provider/BYOB, adversarial/concurrency/load/rare failures/resilience, broad diagnostics, full history requalification and layered evidence to STANDARD/HIGH_PRODUCTION. Preserve prior implementations/tests/records and frozen D2. No live Telegram/Mini App/deployment.
