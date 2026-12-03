# One physical file — one editor

| Editor | Exclusive paths |
|---|---|
| Chief | Root DEV10 docs except stream-*/qualification/fixtures; AGENTS.md; crates/runtime/src/lib.rs; identity/mod.rs; command_dispatch/mod.rs; Cargo.toml, crates/runtime/Cargo.toml, Cargo.lock |
| S1 | identity/principal.rs; DEV10/stream-1/** |
| S2 | identity/audience.rs; DEV10/stream-2/** |
| S3 | identity/session.rs; DEV10/stream-3/** |
| S4 | identity/store.rs; command_dispatch/identity_session.rs; narrow necessary additive changes to existing command_dispatch/{registry,dispatcher,policy,execution}.rs and postgres/{mod,connection,unit_of_work,transaction_audit,idempotency}.rs; DEV10/stream-4/**; DEV10/migrations/** |
| S5 | DEV10/qualification/**,fixtures/**,stream-5/**; .github/workflows/dev10-qualification.yml; crates/runtime/tests/dev10_identity_real.rs |

Rust paths are under crates/runtime/src/. S4 owns existing integration files in DEV10; S1–3 do not edit their former DEV09 files. Existing changes require the concrete seam and preservation of old semantics/tests; this list is not permission for broad rewrites. Chief alone writes shared module exports/dependency metadata. Request an exact ownership addition before touching an unlisted file. Integrating exact Git blobs is not peer source editing. All transfers through GitHub.
