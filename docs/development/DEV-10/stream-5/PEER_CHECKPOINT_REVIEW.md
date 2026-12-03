# Exact peer readback after reporting checkpoint

Personally read via GitHub (no peer source editing):
- S1 b25129183bb38fdf8bd6889e600f8be11989aac4, stream-1/INTERFACE.md.
- S2 70ec0ece5d8fd3f24f37453470c94e049f66047b, stream-2/INTERFACE.md.
- S3 5940277e172ab593a195ca0eccc0ce9345364766, stream-3/INTERFACE.md.
- S4 6f71c2fa31793248531aa81de5cd4f969bc1b810, stream-4/INTERFACE.md, identity/store.rs and migrations/001_isolated_identity_session.sql.

S4 now publishes actual UowBinding/DbUtc/LockedSessionRows/CurrentSources/CookieConfiguration views and isolated dev10_identity schema. S1 current same-UOW plans and S2 sealed signed fixture proofs are real named interfaces; S3 codec/record APIs exist. These are consumed as review inputs only, not imported as stubs or claimed compiled here. S4 explicitly has no callable successful fixed writer/isolated Registry facade yet. Exact descriptor/schema/operation request/response/native observation API still pending. S5 will not create dev10_identity_real.rs around guessed success entrypoints.

## Addressed Chief/owner coordination before integration assertions

1. **Authentication privacy fence semantics.** At S4 6f71c2fa INTERFACE configuration section, owner says privacy_epoch is independent from identity_epoch and requests S3 remove equality. Migration has a separate current_epochs.privacy_epoch. Frozen INTERNAL_PROTOCOLS.json IP-session.write.v1 assignment for privacy_epoch says authentication privacy fence is the alias InternalIdentity.identity_epoch, not Profile.privacy_epoch or an invented universal watermark; 12_AUTH_PRIVACY/restore require current checks. Chief API_SEAMS V1 says canonical current fields and different external auth_generation, but does not explicitly supersede D2 alias. Please resolve this exact semantic interpretation before positive unequal-epoch fixtures/assertions. S5 does not edit S3/S4 or encode a guessed expected outcome. Per-target privacy watermarks remain independently checked by their own commands.
2. **Consumed refresh hash uniqueness.** Frozen IP-session-refresh-use.write.v1 guard requires BOTH unique(session_id,generation) and unique(hash_key_version,token_hash). The observed 6f71c2fa migration currently declares the former but not the latter. Before PG qualification, S4 must publish the actual constraint/index or Chief document the precise accepted physical enforcement. No test expectation is weakened; no schema edit by S5.
3. **Callable facade and real observer.** S4's enum/SCHEMA_PROFILE alone is not an execute API. Need actual same-Registry/policy/UOW handler, its safe request/result shape and snapshot/current-source/key-output controls. Actual bootstrap producer remains unavailable unless the sealed final source plus current admission rows and same-UOW consume exist. Missing producer tests may pass as denial, but cannot be used as a positive bootstrap test.

These are addressed integration dependencies, not a request to stop independent reporting work or rerun all prior product tests. S1–S4 ongoing checkpoints may resolve them in later commits; consume the exact new GitHub commit then update this pin record. No Root ownership/signature changed by S5.

## PG observation requirements tied to published schema

Use actual dev10_identity tables from the pinned owner migration; no parallel guessed schema. Safe observer must query committed DB state and real joins of identity/provider/session/current_epochs/session_refresh_use/session_receipt/session_audit. Do not expose provider_subject, access_token_hash, refresh_token_hash, token_hash, MAC key, raw frame or receipt preimage in evidence. Verify protected equality/tuple-currentness within typed owner/SQL observation and emit bounded nonsecret facts plus exact receipt/session/version/generation joins. A body boolean or producer-returned success is not an observer.

Establish: identity/provider/session/receipt/audit counts and exact actor/version links commit together. Reuse preserves existing identity/provider IDs, version, verified_at and epoch. Conflict/revoked/orphan/current-source failure leaves all authoritative tables unchanged. Audit denial rolls back all tables.

Refresh: old generation consumed row exactly once, next generation/version/receipt/audit same transaction; original hard bound unchanged. Same semantic replay no new row/generation/cookie. Changed consumed-token reuse revokes lineage; concurrent loser and revoke/refresh interleaving may not leave successful orphan audit/receipt or usable stale credential. Lost ACK must remain NotConfirmed, no cookie delivery, safe receipt read only.

Bootstrap: restricted stored BOOTSTRAP/scope XOR/nomination/provider/current source and absence of tenant/capability grant. Public ACTIVE projection does not mutate stored state. Unsupported bootstrap refresh denied per Chief V1. Full owner activation/MFA/limited reauth/recovery/OP/BYOB are outside.

All cases DESIGNED_NOT_RUN; actual native driver bound only after published callable S4 API and resolved normative guards. Source checkpoint 2ff4b53a reporting checks58 remain metadata only, not native/PG/cargo or evidence of these peer implementations.

## Chief V3 disposition

Read exact c5e9008615b7cb9d5829a46e0721d9c2d3e5ce1c API_SEAMS/INTEGRATION_FINDINGS. Session.privacy_epoch aliases identity_epoch; initial independent-epoch interpretation rejected. Latest reviewed S4 fc6a82fd4b29d99ba58ee24c0ee02aa201461775 reports the alias and both refresh uniqueness fixes; this is peer attribution, not S5 current product execution. Key preflight remains before locks, actual same-UOW commit/output guards required. Positive Registry facade and precise consumed-refresh/commit guard remain prerequisites. D10INT03 credential/verifier publication is OPEN; no O-PASS or copied bad traces. D10INT04 full path boundary needs explicit colon/ADS/alias rejection; ba2d checkpoint is pre-correction.
