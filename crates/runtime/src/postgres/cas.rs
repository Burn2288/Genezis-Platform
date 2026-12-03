//! Fixed fixture record writer. Claims, versions and pending rows are not authority.
use super::{
    idempotency::ReplayClaim,
    record_version::{PgRecordVersion, RecordVersion, VersionError},
    unit_of_work::{
        CompletionObligation, TransactionBinding, TransactionError, TransactionErrorKind,
        UnitOfWork,
    },
};
use sqlx::Row;
use std::fmt;

pub(crate) struct PendingMutation {
    binding: TransactionBinding,
    claim_id: String,
    aggregate_id: String,
    post_version: RecordVersion,
    payload_sha256: String,
    obligation: CompletionObligation,
}
impl fmt::Debug for PendingMutation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PendingMutation([REDACTED; UNCOMMITTED])")
    }
}
impl PendingMutation {
    pub(crate) fn binding(&self) -> &TransactionBinding {
        &self.binding
    }
    pub(crate) fn claim_id(&self) -> &str {
        &self.claim_id
    }
    pub(crate) fn aggregate_id(&self) -> &str {
        &self.aggregate_id
    }
    pub(crate) fn post_version(&self) -> &RecordVersion {
        &self.post_version
    }
    pub(crate) fn payload_sha256(&self) -> &str {
        &self.payload_sha256
    }
    pub(crate) fn into_obligation(self) -> CompletionObligation {
        self.obligation
    }
}
fn error(kind: TransactionErrorKind) -> TransactionError {
    TransactionError::new(kind)
}
fn physical(error_kind: VersionError) -> TransactionError {
    error(match error_kind {
        VersionError::PhysicalRepresentationUnavailable => {
            TransactionErrorKind::PhysicalRepresentationUnavailable
        }
        VersionError::InvalidStoredVersion => TransactionErrorKind::InvalidState,
    })
}
fn opaque(s: &str) -> bool {
    !s.is_empty() && s.chars().count() <= 128 && !s.contains('\0')
}
fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn validate(uow: &UnitOfWork, claim: &ReplayClaim) -> Result<(), TransactionError> {
    if !uow.matches_binding(claim.binding()) {
        return Err(error(TransactionErrorKind::ScopeMismatch));
    }
    if !matches!(claim.scope_kind(), "TENANT" | "GLOBAL_OWNER")
        || !opaque(claim.scope_id())
        || !opaque(claim.claim_id())
        || !digest(claim.payload_sha256())
    {
        return Err(error(TransactionErrorKind::InvalidRequest));
    }
    Ok(())
}

pub(crate) async fn create_probe_record(
    uow: &mut UnitOfWork,
    claim: &ReplayClaim,
) -> Result<PendingMutation, TransactionError> {
    let result = create(uow, claim).await;
    if let Err(e) = &result {
        uow.fail(e.kind());
    }
    result
}
async fn create(
    uow: &mut UnitOfWork,
    claim: &ReplayClaim,
) -> Result<PendingMutation, TransactionError> {
    validate(uow, claim)?;
    if claim.target().is_some() || claim.expected_version() != RecordVersion::one().positive() {
        return Err(error(TransactionErrorKind::InvalidRequest));
    }
    // Register before the SQL await: dropping a pending token or cancelling the
    // call cannot erase this mandatory-audit completion requirement.
    let obligation = uow.register_obligation()?;
    let scope_kind = claim.scope_kind().to_owned();
    let scope_id = claim.scope_id().to_owned();
    let payload = claim.payload_sha256().to_owned();
    let rows=uow.run(move |conn|Box::pin(async move {
        sqlx::query("INSERT INTO public.dev08_fixture_record(scope_kind,scope_id,record_id,version,payload_sha256) VALUES ($1,$2,pg_catalog.gen_random_uuid()::text,1,$3) ON CONFLICT(scope_kind,scope_id,record_id) DO NOTHING RETURNING record_id::text,version")
            .bind(scope_kind).bind(scope_id).bind(payload).fetch_all(conn).await
    })).await?;
    if rows.len() != 1 {
        return Err(error(TransactionErrorKind::ConstraintViolation));
    }
    let id: String = rows[0]
        .try_get("record_id")
        .map_err(|_| error(TransactionErrorKind::StorageUnavailable))?;
    let version = PgRecordVersion::from_stored(
        rows[0]
            .try_get("version")
            .map_err(|_| error(TransactionErrorKind::StorageUnavailable))?,
    )
    .map_err(physical)?;
    if !opaque(&id) || version.bind_value() != 1 {
        return Err(error(TransactionErrorKind::InvalidState));
    }
    Ok(PendingMutation {
        binding: uow.binding(),
        claim_id: claim.claim_id().to_owned(),
        aggregate_id: id,
        post_version: version.logical(),
        payload_sha256: claim.payload_sha256().to_owned(),
        obligation,
    })
}
pub(crate) async fn compare_and_swap_probe_record(
    uow: &mut UnitOfWork,
    claim: &ReplayClaim,
) -> Result<PendingMutation, TransactionError> {
    let result = update(uow, claim).await;
    if let Err(e) = &result {
        uow.fail(e.kind());
    }
    result
}
async fn update(
    uow: &mut UnitOfWork,
    claim: &ReplayClaim,
) -> Result<PendingMutation, TransactionError> {
    validate(uow, claim)?;
    let target = claim
        .target()
        .filter(|s| opaque(s))
        .ok_or_else(|| error(TransactionErrorKind::InvalidRequest))?
        .to_owned();
    // Above-bigint is mathematically valid; storage cannot represent it. No SQL
    // mutation is attempted and the calling UoW is poisoned by the outer port.
    let expected = RecordVersion::from_positive(claim.expected_version().clone())
        .to_postgres()
        .map_err(physical)?;
    let expected_i64 = expected.bind_value();
    let obligation = uow.register_obligation()?;
    let scope_kind = claim.scope_kind().to_owned();
    let scope_id = claim.scope_id().to_owned();
    let payload = claim.payload_sha256().to_owned();
    let selected_target = target.clone();
    let rows=uow.run(move |conn|Box::pin(async move {
        sqlx::query("UPDATE public.dev08_fixture_record SET payload_sha256=$4,version=version+1,updated_at=pg_catalog.clock_timestamp() WHERE scope_kind=$1 AND scope_id=$2 AND record_id=$3 AND version=$5 AND version<9223372036854775807 RETURNING version")
            .bind(scope_kind).bind(scope_id).bind(selected_target).bind(payload).bind(expected_i64).fetch_all(conn).await
    })).await?;
    if rows.is_empty() {
        let scope_kind = claim.scope_kind().to_owned();
        let scope_id = claim.scope_id().to_owned();
        let selected_target = target.clone();
        let current=uow.run(move |conn|Box::pin(async move {
            sqlx::query("SELECT version FROM public.dev08_fixture_record WHERE scope_kind=$1 AND scope_id=$2 AND record_id=$3 FOR UPDATE")
                .bind(scope_kind).bind(scope_id).bind(selected_target).fetch_all(conn).await
        })).await?;
        return Err(classify_zero_rows(&current, expected_i64)?);
    }
    if rows.len() != 1 {
        return Err(error(TransactionErrorKind::InvalidState));
    }
    let version = PgRecordVersion::from_stored(
        rows[0]
            .try_get("version")
            .map_err(|_| error(TransactionErrorKind::StorageUnavailable))?,
    )
    .map_err(physical)?;
    if version != expected.successor().map_err(physical)? {
        return Err(error(TransactionErrorKind::InvalidState));
    }
    Ok(PendingMutation {
        binding: uow.binding(),
        claim_id: claim.claim_id().to_owned(),
        aggregate_id: target,
        post_version: version.logical(),
        payload_sha256: claim.payload_sha256().to_owned(),
        obligation,
    })
}
fn classify_zero_rows(
    rows: &[sqlx::postgres::PgRow],
    expected: i64,
) -> Result<TransactionError, TransactionError> {
    if rows.len() > 1 {
        return Err(error(TransactionErrorKind::InvalidState));
    }
    let Some(row) = rows.first() else {
        return Ok(error(TransactionErrorKind::InvalidState));
    };
    let current = PgRecordVersion::from_stored(
        row.try_get("version")
            .map_err(|_| error(TransactionErrorKind::StorageUnavailable))?,
    )
    .map_err(physical)?
    .bind_value();
    Ok(error(zero_kind(Some(current), expected)))
}
fn zero_kind(current: Option<i64>, expected: i64) -> TransactionErrorKind {
    match current {
        Some(value) if value == expected && value == i64::MAX => {
            TransactionErrorKind::PhysicalRepresentationUnavailable
        }
        Some(_) => TransactionErrorKind::VersionConflict,
        None => TransactionErrorKind::InvalidState,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matching_exhaustion_and_stale_max_are_distinct() {
        assert_eq!(
            zero_kind(Some(i64::MAX), i64::MAX),
            TransactionErrorKind::PhysicalRepresentationUnavailable
        );
        assert_eq!(
            zero_kind(Some(7), i64::MAX),
            TransactionErrorKind::VersionConflict
        );
        assert_eq!(
            zero_kind(Some(i64::MAX), 7),
            TransactionErrorKind::VersionConflict
        );
        assert_eq!(zero_kind(Some(7), 7), TransactionErrorKind::VersionConflict); // zero-row race is not success
        assert_eq!(zero_kind(None, 7), TransactionErrorKind::InvalidState);
    }
    #[test]
    fn fixed_bound_values_do_not_accept_raw_identifier_authority() {
        assert!(opaque("opaque:fixture"));
        assert!(!opaque(""));
        assert!(!opaque(&"x".repeat(129)));
        assert!(!opaque("x\0y"));
        assert!(digest(&"a".repeat(64)));
        assert!(!digest(&"A".repeat(64)));
        assert!(!digest("SELECT"));
    }
}
