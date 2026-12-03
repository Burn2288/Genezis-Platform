# DEV-09 ownership

Exactly five EXISTING streams; each personally performs its assigned work. No subagents, extra AI sessions, hidden reviewers/workers, sixth stream or nested delegation. One physical file, one editor. Changes to another owner's file are proposals through Chief, never competing writes. GitHub is the results bridge.

| Owner | Exclusive paths | Scope |
|---|---|---|
| Chief | AGENTS.md; crates/runtime/src/lib.rs; crates/runtime/src/command_dispatch/mod.rs; DEV-09 root docs and baseline/integration/report evidence | composition, approved seams, integration, exact Source/Control/Delivery/Handoff |
| S1 | crates/runtime/src/command_dispatch/registry.rs; DEV-09/stream-1/** | immutable versioned descriptor Registry, generation validation/lookup |
| S2 | crates/runtime/src/command_dispatch/dispatcher.rs; DEV-09/stream-2/** | one dispatcher, typed safe errors/results, ordering and refusal before invocation |
| S3 | crates/runtime/src/command_dispatch/policy.rs; DEV-09/stream-3/** | sealed context, mandatory policy, product/OP separation, closed isolated authority |
| S4 | crates/runtime/src/command_dispatch/execution.rs; DEV-09/stream-4/** | schema/handler execution contracts, read vs protected mutation, DEV08 integration |
| S5 | DEV-09/qualification/**; DEV-09/fixtures/**; DEV-09/stream-5/**; .github/workflows/dev09-qualification.yml; new DEV09 test targets only | qualification, native driver/collector, external control proposal, fixtures |

Existing DEV01–08 code/tests/workflows/fixtures and frozen D2 are preserved. No Cargo/lock/vendor change without a concrete justified seam decision. Tests private to each source module belong to its owner. No source owner edits another owner's file to resolve compilation; publish exact requested delta through Chief.

All five begin independent normative/API design now; implementation starts on approved seams. Main/frozen objects immutable. Authority is never bool/client UID/scope/selector. No production authorization or raw SQL/direct send port for handlers. Reuse existing nondefault debug/Linux isolated test boundary only.
