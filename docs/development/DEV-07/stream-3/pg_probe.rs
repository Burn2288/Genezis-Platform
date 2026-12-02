//! External disposable-DB operator + actual feature API consumer. Never product authority.
use dev07_s3_actual_inputs::{
    postgres::{
        ConnectionParameters, PostgresConnection, PrimaryTarget, TlsPolicy,
        migration::{
            MigrationError, MigrationState,
            isolated::{self, FixtureRelease},
        },
    },
    secret_resolver::{SecretRef, SecretResolver},
};
use genezis_contracts::PositiveInteger;
use sha2::{Digest, Sha256};
use sqlx::Connection;
use std::{path::Path, str::FromStr, time::Instant};
fn pass(id: &str) {
    println!("{{\"id\":\"{id}\",\"result\":\"PASS\",\"scope\":\"isolated_infrastructure_only\"}}");
}
async fn connect() -> PostgresConnection {
    let mut r = SecretResolver::open(
        Path::new("/run/dev07-s3/secrets"),
        PositiveInteger::from_str("1").unwrap(),
    )
    .expect("secret custody");
    let credential = r
        .resolve(
            &SecretRef::parse("file:///database?version=1").unwrap(),
            &PositiveInteger::from_str("1").unwrap(),
        )
        .expect("credential resolution");
    let target = PrimaryTarget::new("localhost", 5432, "dev07_s3").expect("target");
    let tls =
        TlsPolicy::verify_full(&std::fs::read("/tls/ca.pem").expect("public CA")).expect("trust");
    PostgresConnection::connect(
        ConnectionParameters::from_resolved(&credential, &target, &tls).expect("connection policy"),
    )
    .await
    .expect("driver connection")
}
async fn sql(c: &mut sqlx::PgConnection, s: &str) {
    sqlx::raw_sql(s)
        .execute(c)
        .await
        .unwrap_or_else(|_| panic!("fixture operator SQL failed"));
}
async fn reset(c: &mut sqlx::PgConnection) {
    sql(c, "DROP SCHEMA public CASCADE; CREATE SCHEMA public").await;
    let bytes =
        std::fs::read("/opt/genezis/release/migrations/phase0.sql").expect("verified phase0 input");
    sql(c, std::str::from_utf8(&bytes).expect("SQL UTF8")).await;
    sqlx::query("INSERT INTO public.bootstrap_metadata(deployment_id,phase0_checksum,state,version,created_at) VALUES('S5-dev05-synthetic',$1,'PHASE0_READY',1,clock_timestamp())").bind(format!("{:x}",Sha256::digest(bytes))).execute(&mut *c).await.unwrap_or_else(|_|panic!("fixture lineage"));
    sql(c,"GRANT USAGE,CREATE ON SCHEMA public TO fixture_migrate; GRANT SELECT,INSERT,UPDATE ON public.schema_migrations TO fixture_migrate; GRANT SELECT ON public.bootstrap_metadata TO fixture_migrate").await;
}
async fn seed(c: &mut sqlx::PgConnection, version: i64, checksum: &str, status: &str) {
    sqlx::query("INSERT INTO public.schema_migrations(version,checksum,release_id,started_at,finished_at,status) VALUES($1,$2,'prior-synthetic-release',clock_timestamp()-interval '10 seconds'+($1*interval '1 second'),CASE WHEN $3='APPLIED' THEN clock_timestamp()-interval '10 seconds'+($1*interval '1 second')+interval '0.5 second' ELSE NULL END,$3)").bind(version).bind(checksum).bind(status).execute(c).await.unwrap_or_else(|_|panic!("fixture seed"));
}
async fn expect_error(db: &mut PostgresConnection, r: &FixtureRelease, want: MigrationError) {
    assert!(
        matches!(isolated::inspect_fixture(db,r).await,Err(e) if e==want),
        "fixed ledger rejection"
    );
}
#[tokio::main]
async fn main() {
    let admin: serde_json::Value = serde_json::from_slice(
        &std::fs::read("/inputs/admin.json").expect("private operator input"),
    )
    .expect("private JSON");
    let ca = std::fs::read("/tls/ca.pem").expect("public CA");
    let options = sqlx::postgres::PgConnectOptions::new_without_environment()
        .host("localhost")
        .port(5432)
        .database("dev07_s3")
        .username("postgres")
        .password(
            admin["password"]
                .as_str()
                .expect("private operator password"),
        )
        .ssl_mode(sqlx::postgres::PgSslMode::VerifyFull)
        .ssl_root_cert_from_pem(ca);
    let mut oracle = sqlx::PgConnection::connect_with(&options)
        .await
        .unwrap_or_else(|_| panic!("private oracle connection"));
    let verified = isolated::verify_fixture_release(
        Path::new("/inputs/authorization.json"),
        Path::new("/etc/genezis/release-trust/registry.json"),
    )
    .expect("actual installed signed verification");
    let mut db = connect().await;
    if std::env::args().nth(1).as_deref() == Some("blocked") {
        reset(&mut oracle).await;
        assert!(
            matches!(
                isolated::apply_next_fixture(&mut db, &verified).await,
                Err(MigrationError::TransactionControl)
            ),
            "signed SQL cannot escape transaction scope"
        );
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM public.schema_migrations")
            .fetch_one(&mut oracle)
            .await
            .expect("pre-admission ledger observation");
        assert_eq!(count, 0);
        pass("PG-N-signed-transaction-control-denied-with-empty-ledger");
        db.close().await.expect("driver close");
        oracle.close().await.expect("oracle close");
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("range") {
        reset(&mut oracle).await;
        let checksum = format!(
            "{:x}",
            Sha256::digest(
                std::fs::read("/opt/genezis/release/migrations/1_synthetic.sql")
                    .expect("verified SQL fixture")
            )
        );
        seed(&mut oracle, 1, &checksum, "APPLIED").await;
        let observed = isolated::inspect_fixture(&mut db, &verified)
            .await
            .expect("signed minimum range observation");
        assert_eq!(observed.current_version(), 1);
        assert_eq!(
            observed.require_serve_compatible(),
            Err(MigrationError::IncompatibleSchema)
        );
        pass("PG-I-below-independently-signed-schema-minimum");
        db.close().await.expect("driver close");
        oracle.close().await.expect("oracle close");
        return;
    }
    let empty = isolated::inspect_fixture(&mut db, &verified)
        .await
        .expect("empty DB inspection");
    assert_eq!(empty.current_version(), 0);
    assert!(empty.require_serve_compatible().is_err());
    pass("PG-I-empty-zero");
    reset(&mut oracle).await;
    let zero = isolated::inspect_fixture(&mut db, &verified)
        .await
        .expect("phase0 inspection");
    assert_eq!(zero.current_version(), 0);
    assert!(zero.require_serve_compatible().is_err());
    pass("PG-I-phase0-zero");
    assert!(matches!(
        isolated::production_denial_fixture(&mut db, &verified).await,
        Err(MigrationError::AuthorityUnavailable)
    ));
    pass("PG-P-production-write-closed");
    let one = isolated::apply_next_fixture(&mut db, &verified)
        .await
        .expect("fixture one-step transaction");
    assert_eq!(one.current_version(), 1);
    assert!(one.require_serve_compatible().is_ok());
    let count:i64=sqlx::query_scalar("SELECT count(*) FROM public.schema_migrations WHERE version=1 AND status='APPLIED' AND finished_at>=started_at").fetch_one(&mut oracle).await.expect("metadata observation");
    assert_eq!(count, 1);
    let table_committed: bool =
        sqlx::query_scalar("SELECT to_regclass('public.dev07_fixture_committed') IS NOT NULL")
            .fetch_one(&mut oracle)
            .await
            .expect("DDL commit observation");
    assert!(
        table_committed,
        "DDL and success metadata both visible after commit"
    );
    pass("PG-M-atomic-success");
    assert!(
        matches!(
            isolated::apply_next_fixture(&mut db, &verified).await,
            Err(MigrationError::SqlFailed)
        ),
        "intentional duplicate CREATE fails step2"
    );
    let absent: bool =
        sqlx::query_scalar("SELECT to_regclass('public.dev07_fixture_will_rollback') IS NULL")
            .fetch_one(&mut oracle)
            .await
            .expect("rollback observation");
    assert!(absent);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM public.schema_migrations")
        .fetch_one(&mut oracle)
        .await
        .expect("rollback ledger observation");
    assert_eq!(count, 1);
    pass("PG-M-error-rolls-back-step-retains-prefix");
    if std::env::args().nth(1).as_deref() == Some("atomic") {
        db.close().await.expect("driver close");
        oracle.close().await.expect("oracle close");
        return;
    }
    let checksum = format!(
        "{:x}",
        Sha256::digest(
            std::fs::read("/opt/genezis/release/migrations/1_synthetic.sql")
                .expect("verified SQL fixture")
        )
    );
    reset(&mut oracle).await;
    seed(&mut oracle, 1, &"0".repeat(64), "APPLIED").await;
    expect_error(&mut db, &verified, MigrationError::ChecksumDrift).await;
    pass("PG-J-checksum-drift");
    reset(&mut oracle).await;
    seed(&mut oracle, 2, &checksum, "APPLIED").await;
    expect_error(&mut db, &verified, MigrationError::SequenceGap).await;
    pass("PG-J-sequence-gap");
    reset(&mut oracle).await;
    let checksum2 = format!(
        "{:x}",
        Sha256::digest(
            std::fs::read("/opt/genezis/release/migrations/2_synthetic.sql")
                .expect("verified SQL fixture")
        )
    );
    seed(&mut oracle, 1, &checksum, "APPLIED").await;
    seed(&mut oracle, 2, &checksum2, "APPLIED").await;
    seed(&mut oracle, 3, &checksum, "APPLIED").await;
    expect_error(&mut db, &verified, MigrationError::MissingTrustedHistory).await;
    pass("PG-J-unknown-history-inside-schema-range");
    reset(&mut oracle).await;
    sql(
        &mut oracle,
        "ALTER TABLE public.schema_migrations DROP CONSTRAINT schema_migrations_pkey",
    )
    .await;
    seed(&mut oracle, 1, &checksum, "APPLIED").await;
    seed(&mut oracle, 1, &checksum, "APPLIED").await;
    expect_error(&mut db, &verified, MigrationError::InvalidLedger).await;
    pass("PG-J-duplicate-corrupted-fixture");
    reset(&mut oracle).await;
    seed(&mut oracle, 1, &checksum, "IN_PROGRESS").await;
    let stale = isolated::inspect_fixture(&mut db, &verified)
        .await
        .expect("stale observation");
    assert_eq!(stale.state(), MigrationState::StaleNeedsInspection);
    assert!(stale.require_serve_compatible().is_err());
    pass("PG-K-stale-no-age-threshold");
    sql(
        &mut oracle,
        "UPDATE public.schema_migrations SET finished_at='infinity'",
    )
    .await;
    expect_error(&mut db, &verified, MigrationError::InvalidTimestamp).await;
    pass("PG-K-infinite-timestamp");
    reset(&mut oracle).await;
    let guard = isolated::acquire_fixture_lock(&mut db, &verified)
        .await
        .expect("actual lock");
    let mut other = connect().await;
    let in_progress = isolated::inspect_fixture(&mut other, &verified)
        .await
        .expect("live lock inspection");
    assert_eq!(in_progress.state(), MigrationState::InProgress);
    assert!(in_progress.require_serve_compatible().is_err());
    pass("PG-K-uncommitted-state-live-lock");
    let mut hash = Sha256::new();
    hash.update(b"genezis.advisory.v1\0");
    for value in [
        b"another-synthetic-deployment".as_slice(),
        b"schema-migration-v1".as_slice(),
    ] {
        hash.update((value.len() as u64).to_be_bytes());
        hash.update(value);
    }
    let other_key = i64::from_be_bytes(hash.finalize()[..8].try_into().unwrap());
    let mut tx = oracle
        .begin()
        .await
        .expect("operator namespace transaction");
    let independent: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock($1)")
        .bind(other_key)
        .fetch_one(&mut *tx)
        .await
        .expect("independent namespace lock");
    assert!(independent);
    tx.rollback().await.expect("namespace cleanup");
    pass("PG-L-deployment-namespace");
    let start = Instant::now();
    assert!(matches!(
        isolated::acquire_fixture_lock(&mut other, &verified).await,
        Err(MigrationError::LockTimeout)
    ));
    assert!(
        start.elapsed().as_secs() >= 29 && start.elapsed().as_secs() < 40,
        "fixed 30s lock timeout"
    );
    println!(
        "{{\"id\":\"PG-L-timeout\",\"elapsed_ms\":{}}}",
        start.elapsed().as_millis()
    );
    guard.release().await.expect("release transaction lock");
    isolated::acquire_fixture_lock(&mut other, &verified)
        .await
        .expect("released lock reacquired")
        .release()
        .await
        .expect("lock cleanup");
    pass("PG-L-lock-release");
    db.close().await.expect("driver close");
    other.close().await.expect("other close");
    oracle.close().await.expect("oracle close");
    pass("PG-foundation-NOT_READY-no-authorized-installation");
}
