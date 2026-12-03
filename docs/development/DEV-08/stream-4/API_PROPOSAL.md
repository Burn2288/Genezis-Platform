# DEV-08 S4 typed audit/consistency proposal

PROPOSED, not an approved interface or implementation. Exact base and normative trace are NORMATIVE_REVIEW.md. Chief reconciles these proposed names with S1/S2/S3 before source edits. No caller-supplied authorization bool, arbitrary SQL callback, trait implementation by untrusted callers or generic JSON event writer.

## Proposed types and Rust signatures

S1 owns UnitOfWork, TransactionError and the private transaction identity; S2 owns PendingMutation and exact post-CAS binding; S3 owns PendingResult and semantic request/replay binding. S4 owns the following types/functions in `crates/runtime/src/postgres/transaction_audit.rs`. All are crate-internal; all fields private. The signatures use proposed sibling paths, not claims those files already exist.

```rust
use super::unit_of_work::{UnitOfWork, TransactionError};
use super::record_version::PendingMutation;
use super::idempotency::PendingResult;

pub(crate) struct RequiredAudit { /* closed owner-resolved event + redacted DTO */ }
pub(crate) struct AuditWritten { /* same private TX identity, actual inserted audit ID */ }
pub(crate) struct PreparedOutcome {
    /* exact same-TX mutation/result/receipt/audit references, never public success */
}

// Closed synthetic transition is deliberately NOT a product capability.
#[cfg(feature = "dev08-isolated-harness")]
pub(crate) fn fixture_required_audit(
    mutation: &PendingMutation,
) -> Result<RequiredAudit, TransactionError>;

pub(crate) async fn record_required_audit(
    uow: &mut UnitOfWork,
    mutation: &PendingMutation,
    result: &PendingResult,
    audit: RequiredAudit,
) -> Result<AuditWritten, TransactionError>;

pub(crate) fn bind_outcome(
    uow: &mut UnitOfWork,
    mutation: PendingMutation,
    result: PendingResult,
    audit: AuditWritten,
) -> Result<PreparedOutcome, TransactionError>;
```

S1 integration requested (S4 does not edit S1 files):

```rust
// S1-owned signatures, proposed for agreement:
impl UnitOfWork {
    pub(crate) async fn commit(
        self,
        outcome: PreparedOutcome,
    ) -> Result<CommittedOutcome, TransactionError>;
    pub(crate) async fn rollback(self) -> Result<(), TransactionError>;
}
pub(crate) struct CommittedOutcome { /* private; safe typed getters after ACK only */ }
```

S1's commit consumes the transaction and requires the bound PreparedOutcome. A no-argument product commit or public "audit_optional" switch would bypass mandatory audit and is rejected. Test setup rollback/DDL helpers must remain separate from this protected path. CommittedOutcome is created by S1 only after actual successful COMMIT acknowledgment; no Deserialize/Default/public success constructor, caller ID, Clone of pending tokens or conversion from PreparedOutcome. A raw audit INSERT acknowledgment creates only AuditWritten, never a durable receipt or operation success. S3 replay returns a separate currently-authorized committed result branch; it must not fabricate a new PendingMutation/PreparedOutcome or duplicate the original audit.

### Exact cross-owner data needed, not generic SQL access

- UnitOfWork: private unforgeable identity shared only via crate-private comparison, same primary transaction, poisoned/failed state, fixed internal storage method for the audit insert. SQLx handle is private to storage implementations, never feature handlers. S1 supplies checked audit storage access within the exact transaction; no nested BEGIN or fresh connection. S4 must not use DEV07's read-only SchemaObservation for writes.
- PendingMutation: same TX identity, trusted tagged product scope, actual actor/selected child command/intent, actual changed aggregate ID and post-CAS version, canonical semantic request binding. A failed CAS must not create it. These are provenance from an isolated fixed owner writer or future authoritative product owner, not a public DTO constructor.
- PendingResult: same TX identity and semantic request binding; actual stored MutationReceipt reference, exact declared result target/version, digest and safe result representation. Receipt/result rows must already belong to this transaction; a loose ID string or payload digest alone is insufficient. Result target can differ from changed aggregate under its closed owner contract, so do not impose an invented universal target equality. Fixed fixture uses one target; generic binding uses owner-approved relation.
- RequiredAudit: closed transition/event and closed redacted metadata derived from the exact mutation/result binding. Fixture constructor has no arbitrary event name/actor/scope/JSON input. Production constructor is absent until an actual admitted owner source exists. Metadata schemas/limits follow D2, not a new general arbitrary JSON limit.

Chief must agree concrete sibling names, TransactionError variants, ownership of identity comparison and minimal fixed insert port before implementation. This is a finite seam decision, not a request for new authority or broader scope. New feature/export/Cargo edits, if necessary, are Chief/S1 coordinated; S4 does not edit Cargo or postgres/mod.rs unilaterally. Existing isolated harness may be reused instead of adding a feature if Chief chooses it.

## Integrity state machine and failures

1. S1 begins an owned transaction only through the approved isolated entry; production activation remains unavailable. S2 executes fixed scoped CAS under current owner guards; S3 resolves semantic uniqueness and tentatively persists receipt/result in the same UOW.
2. S4 verifies all private transaction identities and owner-provided bindings before the fixed parameterized audit INSERT. Audit uses actual aggregate ID/version, closed event and safe metadata; not a guessed tenant/actor or an emitted log. No external IO.
3. Any audit/binding error poisons the UOW so catching the returned error cannot allow commit. S1 must refuse commit and consume/rollback the failed transaction. SQL errors already abort PostgreSQL transactions; local validation failure must set the same logical failure state. No savepoint recovery into a successful protected commit.
4. bind_outcome consumes all pending tokens, checks same binding and returns PreparedOutcome. Persisted receipt/result/audit must be atomically visible with mutation, no intermediate success response. Event/outbox writes join that same UOW if the closed operation declares them; this foundation does not invent an Operation for a local mutation.
5. S1 COMMIT acknowledgment produces CommittedOutcome; rollback/drop/cancellation yields no success. Failed/ambiguous commit produces a fixed typed error (proposed `CommitUnconfirmed`), forbids blind rerun and requires a separately authorized semantic-key resolution. An audit row tentatively returned before COMMIT never proves commit.

Proposed shared fixed categories for Chief reconciliation: `AuthorityUnavailable`, `BindingMismatch`, `Conflict`, `AuditUnavailable`, `StorageUnavailable`, `CommitUnconfirmed`. No driver text/SQLSTATE string/row content in public errors. Internal SQLSTATE classification may use a closed allowlist without echoing values. Private tokens/payload holders have redacted Debug or no Debug; no raw request, credentials, personal fields, connection options or SQL parameters in logs. Correlation is a validated bounded opaque ID, not arbitrary request text.

## Product / OP boundary and prerequisites

Product MutationReceipt schema has TENANT/GLOBAL_OWNER discriminator; OP receipt/principal/session/case/config audit remain separate owners/types. Do not accept an enum arm `OP` as a convenient product scope, map OpPrincipal to product actor or store fake tenant IDs. Audit existence never grants capability, proof, JIT or installation authority. OP_CASE special read-audit contract (required commit before response) is documented but excluded from this generic product-mutation foundation; no case/JIT reader or MFA is implemented.

Production startup remains exactly fail-closed. No full ConfigController, dispatcher, registry, installation activation, migrations/phase0 change, listener, external effect or DEV09. Tests exercise authorized synthetic isolated fixtures only. D2 documentary schemas guide minimal fixed test layout, not a full product database migration. Full regression qualification waits for Chief integrated exact-source freeze.

## Planned failure fixtures and ownership

S5: actual PostgreSQL16.8 disposable environment; fixture audit CHECK/permission failure after tentative mutation/result, concurrent CAS and semantic-key contention, rollback observer, late audit mismatch, foreign-TX token attempt, commit socket loss and privacy-marker scans. Each A–P result records requirement IDs from NORMATIVE_REVIEW, source SHA, expected/actual, command/exit/raw evidence and cleanup. S4: focused binding/privacy unit cases once the seam is agreed, inside its owned module if approved; no edits to shared tests. None executed in this documentation-only proposal. Preserve all prior assertions and exact test inventories; no unrelated old test reruns now.
