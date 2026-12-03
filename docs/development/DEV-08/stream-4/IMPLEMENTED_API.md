# S4 implementation checkpoint 1

Implements the approved signatures in transaction_audit.rs: record_required_audit, bind_outcome, prepare_replay, RequiredCompletion::binding. Crate-private fields, no Clone/serde/public-from-IDs constructors. Every local guard calls uow.fail; fixed SQL is executed using S1 run with its deadline/cancellation guard. One data-modifying CTE writes actual receipt/audit/event IDs from pg_catalog.gen_random_uuid, fixed event and closed nonsecret metadata; no generic event or SQL input. Any insert/returned-identity failure poisons the transaction. Consuming mutation resolves its mandatory completion obligation only after exact result/audit/receipt/claim binding. Replay writes no audit and requires S3's sealed fresh validation result.

## Exact read-only accessors for integration

AuditedMutation: binding()->&TransactionBinding; claim_id/aggregate_id/payload_digest/receipt_id/audit_id/event_id()->&str; aggregate_version()->i64. These are pending facts, not commit proof. S3 persists a closed result using these exact references.

RequiredCompletion: binding()->&TransactionBinding; pending_output(&self,&mut UnitOfWork)->Result<PendingOutput,TransactionError>. This checks identity and retains only safe references. Before consuming completion in S1 commit, facade retains PendingOutput; PendingOutput::confirmed_result(self,&CommitReceipt)->Result<(String,String,i64),TransactionError> releases (receipt_id,aggregate_id,aggregate_version) only for the matching actual receipt. No caller-created commit proof or raw pending success output.

Required sibling getters (no constructors): PendingMutation binding()->&TransactionBinding, claim_id/aggregate_id/payload_digest()->&str, aggregate_version()->i64, into_obligation(self)->CompletionObligation. ReplayClaim binding()->&TransactionBinding, claim_id/payload_digest/scope_kind/scope_id/actor_id/command_id()->&str. PendingResult binding()->&TransactionBinding, claim_id/aggregate_id/payload_digest/receipt_id/audit_id/event_id()->&str, aggregate_version()->i64. ReplayResult binding()->&TransactionBinding, receipt_id/aggregate_id()->&str, aggregate_version()->i64. Chief coordinates spelling changes against actual S2/S3 checkpoint; no caller context is fabricated by S4.

## Concrete outstanding consumed inputs

S1 published eb90b921 still uses ClaimObligation/MutationObligation/register_mutation/resolve_mutation; approved API uses CompletionObligation/register_obligation/resolve_obligation. S4 follows approved API. S1 currently has RequiredAuditUnavailable rather than RequiredAuditUnavailable plus the approved supplemental BindingMismatch/InvalidRequest/InvalidReceipt; exact fixed constructor new(kind) and run closure are available. No S1 file is edited by S4.

S5 schema at a551a605 uses dev08_fixture.aggregate/mutation_receipt/audit_event/domain_event/idempotency_record and a custom opaque_id domain. Approved API uses public.dev08_fixture_record/mutation_receipt/audit_event/event/idempotency_record. S4 fixed SQL uses the approved public names with D2 receipt/audit fields and tagged tenant_id/global_owner_id (scope_id is derived, never written). S5 physical schema reconciliation is still needed before an actual SQL run can be claimed. No alternative schema/DDL created by S4. Source is a real implementation checkpoint, NOT a compiled/integrated/final result.

## Checks actually performed

rustfmt (edition2024) and git diff --check pass. Two pure identifier/digest/version validation tests pass via rustc --test on exact source-extracted function/test blocks in /tmp/s4-dev08-targeted; this deliberately does NOT claim compiling the full module or real PostgreSQL. Integrated cargo check and real audit failure/rollback/result joins await matching S1/S2/S3 and fixed S5 schema. No old tests/full qualification repeated, no database resources created. Existing product authority/startup and frozen inputs unchanged. This checkpoint grants no implementation percentage pending Chief acceptance.

## Checkpoint 2 alignment (supersedes resolved checkpoint-1 discrepancies)

Consumed S5 schema e967f476: now the approved six public names, tagged tenant_id/global_owner_id with generated scope_id, and explicit semantic_claim_id in all three written tables. SQL aligned to these exact columns; no schema created/edited in the repository by S4. Consumed S1 57289fe6/090dffde: common CompletionObligation/resolve_obligation and supplemental fixed error kinds now implemented. S3 025cce20 publishes actual getters; S4 uses its payload_sha256/record_id/version/mutation_receipt_id/audit_event_id names for PendingResult/ReplayResult/ReplayClaim, and adds matching aliases on AuditedMutation for S3. Checkpoint1 missing-input statements above are historical, not current blockers. S2 PendingMutation getters still await its actual cas.rs publication; no S2 changes by S4.

## Checkpoint 3 — actual S2 and SQL execution

Consumed S2 44a0ba10: audit obtains actual physical post-version via post_version().to_postgres().bind_value(), poisoning PhysicalRepresentationUnavailable on failure; uses payload_sha256. No S2 source edited. S4 pending result aliases above match actual S3 names; remaining first-checkpoint getter spelling requirements are superseded by these consumed implementations.

Actual standalone SQL checks on disposable postgres:16.8-alpine passed: same-source fixed CTE inserted receipt/audit/event and exact joins after commit; explicit rollback left0 rows; mandatory audit CHECK failure exit3 rolled back tentative record/claim and every receipt/audit/event (fresh independent observer saw0 rows). Container was removed and absence checked. This tests exact SQL plus consumed S5 schema, not Rust facade/poison/commit-status integration. Raw source-bound evidence is published separately. No old/full regression qualification was run.
