# DEV-11 — minimal functional MFA, step-up and recovery

Baseline: `d50824b915e1841bbabf2b3b8ad8e5992c678826`, tree `d30be57697b17e97ab23d7c1bb7e2b0863281670`.
Working branch: `dev/dev-11-mfa-recovery`. Exact assignment: ENGINEER_PROMPT.txt.

## Ownership

Exactly the five existing independent streams; each works personally. No subagents, extra AI sessions, hidden reviewers or sixth stream. GitHub is the results bridge. One editor per physical file:

- S1 (20%): `crates/runtime/src/mfa/factors.rs`: first/additional factor and invitation enrollment.
- S2 (20%): `crates/runtime/src/mfa/step_up.rs`: exact-intent step-up and independent approval, one-use consumption.
- S3 (20%): `crates/runtime/src/mfa/recovery.rs`: two-reviewer recovery and replacement enrollment.
- S4 (25%): other `mfa` module files, browser demo, migration and necessary existing Identity/Session/Registry/Dispatcher/UOW bridges. Publish shared APIs early. Own any affected existing Rust files except lib.rs and Cargo manifests.
- S5 (15%): `crates/runtime/tests/dev11_functional.rs` and minimal necessary run script/results. Build and ONE composed integration run against the integrated revision; no full-history qualification.
- Chief engineer: this document, AGENTS.md, exact assignment, lib.rs/Cargo manifests if needed, integration and final HANDOFF.md. This is coordination of these five streams, not a sixth implementation stream.

S4 coordinates the smallest typed shared seam with S1–3. Initial layout: owner-specific FactorState, StepUpState and RecoveryState, shared verified actor/intent/time/error types. Existing DEV-10 authenticated Identity/Session and existing Registry/Dispatcher/UOW remain the execution boundary. Synthetic factor/reviewer adapters are explicit and isolated, never production authority. No caller-supplied boolean or identifier may grant authority.

First-factor admission needs one independent reviewer; recovery needs two distinct reviewers other than the subject. Factor registration grants no privilege. Fresh proof is tied to exact intent/session and consumed once with the actual mutation. Required missing proof/approval must deny the mutation. Recovery revokes old factors/proofs and actual old sessions before replacement use. S4 owns durable integration and session-revocation changes; S3 returns the recovery plan/state changes.

## Completion

Demonstrate the ten assignment criteria with one necessary composed integration run and a simple usable isolated browser client. Preserve existing tests and implementations. No automatic DEV-12, no main merge. One Chief Auditor, audit2 NOT_REQUIRED at FUNCTIONAL_TEST. Final HANDOFF lists exact commit/tree, actual functions/results, simulations, deferrals and limitations. All five streams IDLE before READY_FOR_DEV_11_AUDIT. production_ready=false; achieved_level=NONE.

Defer industrial provider integration, adversarial/load/concurrency testing, rare failure hardening, production availability and exhaustive historical qualification to STANDARD/HIGH_PRODUCTION. Do not construct layered evidence packages.
