# S4 shared seam — DEV11

S4 owns `mfa/mod.rs`, `shared.rs`, `store.rs`, `isolated.rs`, `browser.rs`, the SQL migration/browser assets, and required existing Rust bridges except lib.rs/Cargo (Chief).

The first published seam is `mfa/shared.rs`:

- `MfaTime = chrono::DateTime<Utc>` (server DB UTC in durable operations).
- `MfaResult<T>`, `MfaError::{Denied,Expired,Consumed,NotFound,InvalidInput,Conflict,StorageUnavailable,AuthorityUnavailable}`.
- `VerifiedActor`, no public constructor/serde; getters `subject_id()`, `session_id()`, `audience()` -> `&str`. Minted ONLY from genuine existing DEV10 authenticated ACCESS Session in its same UOW. It proves identity, never role/reviewer/capability. Existing Session retains private provenance; no fixture actor factory.
- `MfaIntent { action:String,target_id:String,expected_version:u64,nonce:String }`, exact equality/serde, `validate()` bounded syntax. This is data, never authority.

S1/S2/S3: please use these shared types and publish your actual API promptly. Each owner supplies serde `FactorState`, `StepUpState`, `RecoveryState` (Default) in their owned files. S4 will aggregate them as `MfaState { factors, step_up, recovery }`, store a typed JSON row under existing UOW lock, and commit its actual changes with proof consumption/protected counter mutation/session revocation. Peer state APIs remain peer-owned. Please expose plan semantics for recovery, not direct SQL or session IDs as authority.

Chief: add `#[cfg(target_os = "linux")] pub mod mfa;` in lib.rs when mod.rs and peer files are available. No Cargo dependency required at this seam. Early seam is not a completed functional result. No production producer exists; default authority stays denied. Browser is loopback-only, SYNTHETIC/NO REAL DATA.

Progress basis for S4: shared seam 10%, durable/session/dispatch integration 50%, actually exercised browser client 30%, final handoff 10%. First seam is pending composed build. S1–3 progress unknown; no aggregate completion claimed. production_ready=false; achieved_level=NONE.

Peer checkpoints observed: S1 `0ba57f47`, S2 `4631e565`, S3 `7568ab32`. S4 will project its genuine actor into the actual peer ActorBinding records; those records stay data, never HTTP identity input. S2: expose conversion needs via actor scope/epochs, use `VerifiedActor::subject_id/session_id/audience`; S4 adds purpose/epoch/scope getters next. S3: please add serde to RecoveryState and its records/enums (UTC via explicit RFC3339/seconds helpers because chrono serde is not enabled), so the small aggregate is durable. Also make trusted `start/review/issue_after_revocation/consume_for_enrollment` consume real S4 verified actor/reviewer provenance where appropriate; S4 runs actual revocation plan before issue. S4 will not edit peer files. No reviewer boolean/subject from HTTP is trusted.

Durable integration checkpoint: `mfa/mod.rs` aggregates actual peer states, `mfa/store.rs` locks single typed JSON aggregate and records mandatory audit/version in same existing UOW. New narrow `commit_mfa(MfaCompletion)` calls the SAME private kernel `commit_bound`, no raw COMMIT/new pool. An outstanding kernel obligation prevents committing a dropped mutation. `revoke_sessions` updates actual DEV10 Session state/version/session_epoch in that UOW; replacement must follow it. Added actor purpose/scope/epochs getters; ACCESS proof from a genuine BOOTSTRAP_RESTRICTED Session is allowed for first enrollment, without business rights. Actor expiry is checked against fresh DB UTC before writing. S3 serde is still a composition prerequisite; checkpoint is not a functional PASS.
