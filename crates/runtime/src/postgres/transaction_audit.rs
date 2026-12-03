//! Mandatory audit integrity path. Pending rows are never commit acknowledgments.
//! All constructors are storage-private; product authority is not created here.
use super::{
    cas::PendingMutation,
    idempotency::{PendingResult, ReplayClaim, ReplayResult},
    unit_of_work::{TransactionBinding, TransactionError, TransactionErrorKind, UnitOfWork},
};

/// Closed safe result shared with the idempotency writer, not arbitrary JSON.
/// No Clone/Deserialize/Debug: pending material is not a transferable receipt.
pub(crate) struct AuditedMutation {
    binding: TransactionBinding,
    claim_id: String,
    aggregate_id: String,
    aggregate_version: i64,
    payload_digest: String,
    receipt_id: String,
    audit_id: String,
    event_id: String,
}
impl AuditedMutation {
    pub(crate) fn binding(&self) -> &TransactionBinding {
        &self.binding
    }
    pub(crate) fn record_id(&self) -> &str {
        &self.aggregate_id
    }
    pub(crate) fn version(&self) -> i64 {
        self.aggregate_version
    }
    pub(crate) fn payload_sha256(&self) -> &str {
        &self.payload_digest
    }
    pub(crate) fn mutation_receipt_id(&self) -> &str {
        &self.receipt_id
    }
    pub(crate) fn audit_event_id(&self) -> &str {
        &self.audit_id
    }

    pub(crate) fn claim_id(&self) -> &str {
        &self.claim_id
    }
    pub(crate) fn aggregate_id(&self) -> &str {
        &self.aggregate_id
    }
    pub(crate) fn aggregate_version(&self) -> i64 {
        self.aggregate_version
    }
    pub(crate) fn payload_digest(&self) -> &str {
        &self.payload_digest
    }
    pub(crate) fn receipt_id(&self) -> &str {
        &self.receipt_id
    }
    pub(crate) fn audit_id(&self) -> &str {
        &self.audit_id
    }
    pub(crate) fn event_id(&self) -> &str {
        &self.event_id
    }
}

/// Only a matched terminal commit receipt may release these safe references.
pub(crate) struct RequiredCompletion {
    binding: TransactionBinding,
    receipt_id: String,
    aggregate_id: String,
    aggregate_version: i64,
}
impl RequiredCompletion {
    pub(crate) fn binding(&self) -> &TransactionBinding {
        &self.binding
    }
    pub(crate) fn pending_output(
        &self,
        uow: &mut UnitOfWork,
    ) -> Result<PendingOutput, TransactionError> {
        if !uow.matches_binding(&self.binding) {
            return reject(uow, TransactionErrorKind::BindingMismatch);
        }
        Ok(PendingOutput {
            binding: uow.binding(),
            receipt_id: self.receipt_id.clone(),
            aggregate_id: self.aggregate_id.clone(),
            aggregate_version: self.aggregate_version,
        })
    }
}

pub(crate) struct PendingOutput {
    binding: TransactionBinding,
    receipt_id: String,
    aggregate_id: String,
    aggregate_version: i64,
}
impl PendingOutput {
    pub(crate) fn confirmed_result(
        self,
        receipt: &super::unit_of_work::CommitReceipt,
    ) -> Result<(String, String, i64), TransactionError> {
        if !receipt.matches_binding(&self.binding) {
            return Err(TransactionError::new(TransactionErrorKind::BindingMismatch));
        }
        Ok((self.receipt_id, self.aggregate_id, self.aggregate_version))
    }
}

fn reject<T>(uow: &mut UnitOfWork, kind: TransactionErrorKind) -> Result<T, TransactionError> {
    uow.fail(kind);
    Err(TransactionError::new(kind))
}

fn mutation_version(
    uow: &mut UnitOfWork,
    mutation: &PendingMutation,
) -> Result<i64, TransactionError> {
    match mutation.post_version().to_postgres() {
        Ok(value) => Ok(value.bind_value()),
        Err(_) => reject(uow, TransactionErrorKind::PhysicalRepresentationUnavailable),
    }
}

/// Validate only nonsecret structural fields. Provenance comes from sealed tokens,
/// never this predicate or caller-supplied values.
fn valid_link(claim: &str, aggregate: &str, version: i64, digest: &str) -> bool {
    opaque(claim)
        && opaque(aggregate)
        && version > 0
        && digest.len() == 64
        && digest
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn opaque(value: &str) -> bool {
    let n = value.chars().count();
    (1..=128).contains(&n) && !value.contains('\0')
}

/// Fixed same-transaction write. Every SQL await is run by the owning UOW under
/// its original deadline and cancellation guard. No external I/O or new session.
pub(crate) async fn record_required_audit(
    uow: &mut UnitOfWork,
    mutation: &PendingMutation,
    claim: &ReplayClaim,
) -> Result<AuditedMutation, TransactionError> {
    let version = mutation_version(uow, mutation)?;
    if !uow.matches_binding(mutation.binding())
        || !uow.matches_binding(claim.binding())
        || mutation.claim_id() != claim.claim_id()
        || mutation.payload_sha256() != claim.payload_sha256()
        || !valid_link(
            mutation.claim_id(),
            mutation.aggregate_id(),
            version,
            mutation.payload_sha256(),
        )
    {
        return reject(uow, TransactionErrorKind::BindingMismatch);
    }
    // Scope/actor/child are resolved only by S3's finite trusted context. There
    // is deliberately no OP discriminator, event name or metadata argument.
    let scope_kind = claim.scope_kind().to_owned();
    let scope_id = claim.scope_id().to_owned();
    if !matches!(scope_kind.as_str(), "TENANT" | "GLOBAL_OWNER") || !opaque(&scope_id) {
        return reject(uow, TransactionErrorKind::InvalidRequest);
    }
    let actor = claim.actor_id().to_owned();
    let child = claim.command_id().to_owned();
    let claim_id = mutation.claim_id().to_owned();
    let aggregate = mutation.aggregate_id().to_owned();
    let digest = mutation.payload_sha256().to_owned();
    if !opaque(&actor) || child.is_empty() {
        return reject(uow, TransactionErrorKind::InvalidRequest);
    }
    let ids = uow
        .run(move |conn| {
            Box::pin(async move {
                use sqlx::Row;
                let row = sqlx::query(AUDIT_SQL)
                    .bind(scope_kind)
                    .bind(scope_id)
                    .bind(actor)
                    .bind(child)
                    .bind(claim_id)
                    .bind(aggregate)
                    .bind(version)
                    .bind(digest)
                    .fetch_one(conn)
                    .await?;
                Ok((
                    row.try_get::<String, _>("receipt_id")?,
                    row.try_get::<String, _>("audit_id")?,
                    row.try_get::<String, _>("event_id")?,
                ))
            })
        })
        .await;
    let (receipt_id, audit_id, event_id) = match ids {
        Ok(ids) => ids,
        Err(_) => return reject(uow, TransactionErrorKind::RequiredAuditUnavailable),
    };
    if !opaque(&receipt_id)
        || !opaque(&audit_id)
        || !opaque(&event_id)
        || receipt_id == audit_id
        || audit_id == event_id
        || receipt_id == event_id
    {
        return reject(uow, TransactionErrorKind::InvalidReceipt);
    }
    Ok(AuditedMutation {
        binding: uow.binding(),
        claim_id: mutation.claim_id().to_owned(),
        aggregate_id: mutation.aggregate_id().to_owned(),
        aggregate_version: version,
        payload_digest: mutation.payload_sha256().to_owned(),
        receipt_id,
        audit_id,
        event_id,
    })
}

pub(crate) fn bind_outcome(
    uow: &mut UnitOfWork,
    mutation: PendingMutation,
    audited: AuditedMutation,
    result: PendingResult,
) -> Result<RequiredCompletion, TransactionError> {
    let version = mutation_version(uow, &mutation)?;
    if !uow.matches_binding(mutation.binding())
        || !uow.matches_binding(audited.binding())
        || !uow.matches_binding(result.binding())
        || mutation.claim_id() != audited.claim_id()
        || result.claim_id() != audited.claim_id()
        || mutation.aggregate_id() != audited.aggregate_id()
        || result.record_id() != audited.aggregate_id()
        || version != audited.aggregate_version()
        || result.version() != audited.aggregate_version()
        || mutation.payload_sha256() != audited.payload_digest()
        || result.payload_sha256() != audited.payload_digest()
        || result.mutation_receipt_id() != audited.receipt_id()
        || result.audit_event_id() != audited.audit_id()
        || result.event_id() != audited.event_id()
    {
        return reject(uow, TransactionErrorKind::BindingMismatch);
    }
    uow.resolve_obligation(mutation.into_obligation())?;
    Ok(RequiredCompletion {
        binding: uow.binding(),
        receipt_id: audited.receipt_id,
        aggregate_id: audited.aggregate_id,
        aggregate_version: audited.aggregate_version,
    })
}

/// Only S3's fresh, locked revalidation may construct ReplayResult. This branch
/// performs no mutation/audit insert and never interprets a saved row as authority.
pub(crate) fn prepare_replay(
    uow: &mut UnitOfWork,
    replay: ReplayResult,
) -> Result<RequiredCompletion, TransactionError> {
    if !uow.matches_binding(replay.binding())
        || !opaque(replay.mutation_receipt_id())
        || !opaque(replay.record_id())
        || replay.version() <= 0
    {
        return reject(uow, TransactionErrorKind::BindingMismatch);
    }
    Ok(RequiredCompletion {
        binding: uow.binding(),
        receipt_id: replay.mutation_receipt_id().to_owned(),
        aggregate_id: replay.record_id().to_owned(),
        aggregate_version: replay.version(),
    })
}

// Fixed columns consumed from S5 e967f476 schema.sql; technical semantic_claim_id
// binds the exact pending semantic claim, with deferred same-scope FKs.
// A single statement guarantees no ignored INSERT result or partial local success.
const AUDIT_SQL: &str = r#"
WITH ids AS (
 SELECT pg_catalog.gen_random_uuid()::text AS receipt_id,
        pg_catalog.gen_random_uuid()::text AS audit_id,
        pg_catalog.gen_random_uuid()::text AS event_id,
        pg_catalog.transaction_timestamp() AS ts
), receipt AS (
 INSERT INTO public.dev08_fixture_mutation_receipt
 (id,version,created_at,updated_at,scope_kind,tenant_id,global_owner_id,actor_id,command_id,intent_id,payload_digest,aggregate_id,aggregate_version,committed_at,semantic_claim_id)
 SELECT receipt_id,1,ts,ts,$1,CASE WHEN $1='TENANT' THEN $2 END,CASE WHEN $1='GLOBAL_OWNER' THEN $2 END,$3,$4,$5,$8,$6,$7,ts,$5
 FROM ids
 JOIN public.dev08_fixture_idempotency_record c ON c.id=$5 AND c.scope_kind=$1
  AND c.scope_id=$2 AND c.actor_id=$3 AND c.command_id=$4 AND c.payload_digest=$8
  AND c.state='CLAIMED' AND c.result IS NULL AND c.mutation_receipt_id IS NULL
  AND c.expires_at>pg_catalog.clock_timestamp()
 JOIN public.dev08_fixture_record r ON r.scope_kind=$1 AND r.scope_id=$2
  AND r.record_id=$6 AND r.version=$7 AND r.payload_sha256=$8
 WHERE NOT EXISTS (SELECT 1 FROM public.dev08_fixture_mutation_receipt prior
  WHERE prior.scope_kind=$1 AND prior.scope_id=$2 AND prior.semantic_claim_id=$5)
 RETURNING id
), audit AS (
 INSERT INTO public.dev08_fixture_audit_event
 (id,version,created_at,updated_at,scope_kind,tenant_id,global_owner_id,actor_id,event_type,aggregate_id,aggregate_version,correlation_id,mutation_receipt_id,safe_metadata,semantic_claim_id)
 SELECT ids.audit_id,1,ts,ts,$1,CASE WHEN $1='TENANT' THEN $2 END,CASE WHEN $1='GLOBAL_OWNER' THEN $2 END,$3,'dev08.fixture.mutated.v1',$6,$7,$5,receipt.id,
        '{"fixture":"dev08","result":"APPLIED"}'::jsonb,$5
 FROM ids CROSS JOIN receipt RETURNING id
), event AS (
 INSERT INTO public.dev08_fixture_event
 (id,version,created_at,updated_at,scope_kind,tenant_id,global_owner_id,actor_id,event_type,aggregate_id,aggregate_version,mutation_receipt_id,semantic_claim_id)
 SELECT ids.event_id,1,ts,ts,$1,CASE WHEN $1='TENANT' THEN $2 END,CASE WHEN $1='GLOBAL_OWNER' THEN $2 END,$3,'dev08.fixture.mutated.v1',$6,$7,receipt.id,$5
 FROM ids CROSS JOIN receipt CROSS JOIN audit RETURNING id
)
SELECT receipt.id AS receipt_id,audit.id AS audit_id,event.id AS event_id
FROM receipt CROSS JOIN audit CROSS JOIN event
"#;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audit_link_rejects_invalid_physical_versions_and_digest() {
        let digest = "a".repeat(64);
        assert!(valid_link("claim", "record", 1, &digest));
        assert!(valid_link("claim", "record", i64::MAX, &digest));
        assert!(!valid_link("claim", "record", 0, &digest));
        assert!(!valid_link("claim", "record", -1, &digest));
        assert!(!valid_link("claim", "record", 1, &"A".repeat(64)));
        assert!(!valid_link("claim", "record", 1, &"a".repeat(63)));
        assert!(!valid_link("claim", "record", 1, &"g".repeat(64)));
    }
    #[test]
    fn audit_opaque_ids_count_characters_and_reject_nul() {
        assert!(opaque(&"я".repeat(128)));
        assert!(!opaque(&"я".repeat(129)));
        assert!(!opaque(""));
        assert!(!opaque("claim\0other"));
    }
}
