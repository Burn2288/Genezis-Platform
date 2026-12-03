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

const CREATE_RECORD_SQL: &str = "INSERT INTO public.dev08_fixture_record(scope_kind,scope_id,record_id,version,payload_sha256) VALUES ($1,$2,pg_catalog.gen_random_uuid()::text,1,$3) ON CONFLICT(scope_kind,scope_id,record_id) DO NOTHING RETURNING record_id::text,version";
const UPDATE_RECORD_SQL: &str = "UPDATE public.dev08_fixture_record SET payload_sha256=$4,version=version+1,updated_at=pg_catalog.clock_timestamp() WHERE scope_kind=$1 AND scope_id=$2 AND record_id=$3 AND version=$5 AND version<9223372036854775807 RETURNING version";
const LOCK_RECORD_SQL: &str = "SELECT version FROM public.dev08_fixture_record WHERE scope_kind=$1 AND scope_id=$2 AND record_id=$3 FOR UPDATE";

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
    let rows = uow
        .run(move |conn| {
            Box::pin(async move {
                sqlx::query(CREATE_RECORD_SQL)
                    .bind(scope_kind)
                    .bind(scope_id)
                    .bind(payload)
                    .fetch_all(conn)
                    .await
            })
        })
        .await?;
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
    let rows = uow
        .run(move |conn| {
            Box::pin(async move {
                sqlx::query(UPDATE_RECORD_SQL)
                    .bind(scope_kind)
                    .bind(scope_id)
                    .bind(selected_target)
                    .bind(payload)
                    .bind(expected_i64)
                    .fetch_all(conn)
                    .await
            })
        })
        .await?;
    if rows.is_empty() {
        let scope_kind = claim.scope_kind().to_owned();
        let scope_id = claim.scope_id().to_owned();
        let selected_target = target.clone();
        let current = uow
            .run(move |conn| {
                Box::pin(async move {
                    sqlx::query(LOCK_RECORD_SQL)
                        .bind(scope_kind)
                        .bind(scope_id)
                        .bind(selected_target)
                        .fetch_all(conn)
                        .await
                })
            })
            .await?;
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
    /// Real PostgreSQL semantics of the exact fixed statements used above. This
    /// direct-driver fixture does NOT qualify UoW/claim/audit/facade authority.
    #[cfg(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux",
        dev08_real_qualification
    ))]
    #[tokio::test]
    #[ignore = "requires fresh disposable S5 schema in genezis_dev08_s2_disposable"]
    async fn real_postgres_fixed_cas_concurrency_and_bigint_exhaustion() {
        use sqlx::{
            Connection,
            postgres::{PgConnectOptions, PgSslMode},
        };
        let port = std::env::var("GENEZIS_DEV08_S2_PORT")
            .expect("disposable port required")
            .parse::<u16>()
            .unwrap();
        let options = PgConnectOptions::new_without_environment()
            .host("127.0.0.1")
            .port(port)
            .username("postgres")
            .database("genezis_dev08_s2_disposable")
            .ssl_mode(PgSslMode::Disable);
        let mut admin = sqlx::PgConnection::connect_with(&options).await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, String>("SHOW server_version_num")
                .fetch_one(&mut admin)
                .await
                .unwrap(),
            "160008"
        );
        let payload = "a".repeat(64);
        let created = sqlx::query(CREATE_RECORD_SQL)
            .bind("TENANT")
            .bind("fixture-tenant-a")
            .bind(&payload)
            .fetch_all(&mut admin)
            .await
            .unwrap();
        assert_eq!(created.len(), 1);
        assert_eq!(created[0].get::<i64, _>("version"), 1);
        let id: String = created[0].get("record_id");
        assert_eq!(id.len(), 36); // actual PostgreSQL UUID allocation, not supplied target
        let gate = std::sync::Arc::new(tokio::sync::Barrier::new(3));
        let mut jobs = Vec::new();
        for value in ["b".repeat(64), "c".repeat(64)] {
            let options = options.clone();
            let gate = gate.clone();
            let id = id.clone();
            jobs.push(tokio::spawn(async move {
                let mut conn = sqlx::PgConnection::connect_with(&options).await.unwrap();
                let mut tx = conn.begin().await.unwrap();
                sqlx::query("SET TRANSACTION ISOLATION LEVEL READ COMMITTED")
                    .execute(&mut *tx)
                    .await
                    .unwrap();
                gate.wait().await;
                let rows = sqlx::query(UPDATE_RECORD_SQL)
                    .bind("TENANT")
                    .bind("fixture-tenant-a")
                    .bind(&id)
                    .bind(&value)
                    .bind(1i64)
                    .fetch_all(&mut *tx)
                    .await
                    .unwrap();
                if rows.is_empty() {
                    let current = sqlx::query(LOCK_RECORD_SQL)
                        .bind("TENANT")
                        .bind("fixture-tenant-a")
                        .bind(&id)
                        .fetch_all(&mut *tx)
                        .await
                        .unwrap();
                    assert_eq!(
                        classify_zero_rows(&current, 1).unwrap().kind(),
                        TransactionErrorKind::VersionConflict
                    );
                    tx.rollback().await.unwrap();
                } else {
                    assert_eq!(rows.len(), 1);
                    assert_eq!(rows[0].get::<i64, _>("version"), 2);
                    tx.commit().await.unwrap();
                }
                conn.close().await.unwrap();
                rows.len()
            }));
        }
        gate.wait().await;
        let mut wins = 0;
        for job in jobs {
            wins += tokio::time::timeout(std::time::Duration::from_secs(10), job)
                .await
                .unwrap()
                .unwrap();
        }
        assert_eq!(wins, 1);
        let row = sqlx::query(
            "SELECT version,payload_sha256 FROM public.dev08_fixture_record WHERE record_id=$1",
        )
        .bind(&id)
        .fetch_one(&mut admin)
        .await
        .unwrap();
        assert_eq!(row.get::<i64, _>("version"), 2);
        assert!(["b".repeat(64), "c".repeat(64)].contains(&row.get("payload_sha256")));
        // Independent admin preparation at the physical boundary, not a product write.
        sqlx::query("UPDATE public.dev08_fixture_record SET version=$1 WHERE record_id=$2")
            .bind(i64::MAX - 1)
            .bind(&id)
            .execute(&mut admin)
            .await
            .unwrap();
        let max = sqlx::query(UPDATE_RECORD_SQL)
            .bind("TENANT")
            .bind("fixture-tenant-a")
            .bind(&id)
            .bind(&payload)
            .bind(i64::MAX - 1)
            .fetch_all(&mut admin)
            .await
            .unwrap();
        assert_eq!(max[0].get::<i64, _>("version"), i64::MAX);
        let exhausted = sqlx::query(UPDATE_RECORD_SQL)
            .bind("TENANT")
            .bind("fixture-tenant-a")
            .bind(&id)
            .bind("d".repeat(64))
            .bind(i64::MAX)
            .fetch_all(&mut admin)
            .await
            .unwrap();
        assert!(exhausted.is_empty());
        let locked = sqlx::query(LOCK_RECORD_SQL)
            .bind("TENANT")
            .bind("fixture-tenant-a")
            .bind(&id)
            .fetch_all(&mut admin)
            .await
            .unwrap();
        assert_eq!(
            classify_zero_rows(&locked, i64::MAX).unwrap().kind(),
            TransactionErrorKind::PhysicalRepresentationUnavailable
        );
        assert_eq!(
            classify_zero_rows(&locked, 1).unwrap().kind(),
            TransactionErrorKind::VersionConflict
        );
        let outside = sqlx::query(UPDATE_RECORD_SQL)
            .bind("TENANT")
            .bind("fixture-tenant-b")
            .bind(&id)
            .bind(&payload)
            .bind(i64::MAX)
            .fetch_all(&mut admin)
            .await
            .unwrap();
        assert!(outside.is_empty());
        let missing = sqlx::query(LOCK_RECORD_SQL)
            .bind("TENANT")
            .bind("fixture-tenant-b")
            .bind(&id)
            .fetch_all(&mut admin)
            .await
            .unwrap();
        assert_eq!(
            classify_zero_rows(&missing, 1).unwrap().kind(),
            TransactionErrorKind::InvalidState
        );
        // A prior write and failed subsequent guard are rolled back together.
        let mut tx = admin.begin().await.unwrap();
        sqlx::query(CREATE_RECORD_SQL)
            .bind("TENANT")
            .bind("rollback-scope")
            .bind(&payload)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        let failed = sqlx::query(UPDATE_RECORD_SQL)
            .bind("TENANT")
            .bind("fixture-tenant-a")
            .bind(&id)
            .bind(&payload)
            .bind(1i64)
            .fetch_all(&mut *tx)
            .await
            .unwrap();
        assert!(failed.is_empty());
        tx.rollback().await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM public.dev08_fixture_record WHERE scope_id='rollback-scope'"
            )
            .fetch_one(&mut admin)
            .await
            .unwrap(),
            0
        );
        let final_row = sqlx::query(
            "SELECT version,payload_sha256 FROM public.dev08_fixture_record WHERE record_id=$1",
        )
        .bind(&id)
        .fetch_one(&mut admin)
        .await
        .unwrap();
        assert_eq!(final_row.get::<i64, _>("version"), i64::MAX);
        assert_eq!(final_row.get::<String, _>("payload_sha256"), payload);
        admin.close().await.unwrap();
    }
}
