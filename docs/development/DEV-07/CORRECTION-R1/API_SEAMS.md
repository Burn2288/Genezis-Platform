# R1 proposed minimal seam — awaiting five readbacks

State: PROPOSED, NOT_APPROVED_FOR_PRODUCTION_EDITS. No API name below is a new public authority or a final implementation mandate. Owners must confirm exact signatures, locations, ownership and cleanup before Chief approves implementation.

## Invariants and flow

Keep the existing release → deployment → one secret resolution → TLS → database prerequisites → unavailable authority sequence. Keep exact phase0 DDL, production apply_next=AuthorityUnavailable and ProductionAdmission=DescriptorAuthorityUnavailable. No READY, listeners, implicit DDL, snapshot publication or new producer contract.

The existing standalone phase0 inspection may remain exact-eight-only. The startup composition must instead distinguish the exact eight mandatory phase0 shapes from additional objects proved by the actually validated applied signed prefix. Unknown, missing, drifted, unsupported or merely future-signed objects must fail closed. An APPLIED row or caller-provided name list is insufficient.

## Owner proposal for readback

S3 should own a small crate-internal observation scope in migration.rs. Prefer ownership of the existing PostgresConnection for the bounded observation lifetime so cancellation cannot return a session with a held fence or transaction to another caller. All physical queries must share one consistent read-only snapshot; normative migration writers must be fenced for the whole catalog/ledger assessment. Establish fencing before selecting the data snapshot: acquiring a transaction lock after a REPEATABLE READ snapshot is already selected must not allow an older snapshot to produce a false positive after a concurrent commit. A bounded session advisory shared fence before BEGIN, with explicit release/close and owned-connection drop cleanup, is one option for owner review. An equivalent smaller solution must establish the same ordering and cleanup. Do not change the executor's deployment/fixed-lane xact lock or real timeout30s.

S2 should provide internal phase0/identity/checksum/restore/privilege observations within that scope, including the complete relevant catalog and additional objects. These facts are not a positive final schema decision. Preserve checks on all observed objects and role closure; do not ignore extra relations or weaken grants/ownership checks.

S3 should validate the actual ledger within the same scope against the same VerifiedInstalledRelease, exact bounds and retained complete SQL inventory. A sealed typed applied-prefix result may expose only the supported additive catalog effects derived from those exact signed bytes. Its constructor and state must be internal; no public constructor from row arrays, bools, hashes or expected-object vectors. Bind its use to the same observation scope/database/release. Reuse the existing restricted lexer/parser as read-only interpretation; do not execute SQL to infer expected schema. Keep actual mutation code behind the existing isolated harness and production authority boundary.

S2 should compare the full observed physical structure with phase0 plus the proved applied effects: required schema/name, relation kind, exact supported columns/types and required constraints. Reject missing or changed objects, unlisted objects, future-step objects and unsupported effects. Do not use a broad `count >= 8`, trusted-name prefix or wildcard exception. Do not add a universal parser, schema manifest or fingerprint subsystem.

S4 should orchestrate these internal steps in the existing startup path and return PrerequisitesVerified only after the combined proof. The final DatabaseAuthorityUnavailable blocker remains. All errors, timeout/cancellation and success paths must release the observation fence and close/rollback cleanly, with no ledger/catalog writes.

S1 reviews the proposed and implemented connection ownership, TLS/credential lifetime, cancellation and lock cleanup. S5 consumes the existing public startup/isolated executor APIs for actual same-database tests; it must not fabricate a verified prefix, authorize DDL or replace the migration result with another seed state.

## Test interface and compatibility

R1-T01 uses exact historical product X7 and a separately pinned new test probe/overlay. Record both source roles and show all original product inputs unchanged. It must use actual signed isolated execution, observe the created relation/APPLIED row and then call the original startup on that same DB. Existing old runners/pins/environment may not be spoofed. Preserve the raw old refusal.

R1-T02 repeats that actual route on corrected code and proves ledger/range/physical agreement before the still-unavailable authority outcome. R1-T03–T10 cover unknown/missing/drift/future objects, invalid ledger and actual concurrency/read-only behavior. Original positive startup fixtures may need physical setup repaired to match their signed applied prefix; preserve old IDs, expected outcomes and assertions, publish exact coverage mapping, and retain every old negative. The new combined positive cannot use fixture seeding in place of the real executor.

No production edit is approved until the exact cross-module signatures and actual historical reproduction have been accepted by Chief. Record disagreements and propose the smallest norm-preserving seam; do not independently invent a parallel architecture.
