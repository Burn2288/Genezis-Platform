use super::*;

fn deployment() -> OpaqueId {
    OpaqueId::try_from("s2-fixture-deployment".to_string()).unwrap()
}
fn request(profile: PermissionProfile) -> InspectionRequest {
    InspectionRequest::new(
        "genezis_dev07_s2_disposable",
        &deployment(),
        &"a".repeat(64),
        profile,
        &["public"],
    )
    .unwrap()
}
#[test]
fn inspection_selectors_are_bounded_and_debug_redacted() {
    let r = request(PermissionProfile::Runtime);
    assert_eq!(format!("{r:?}"), "InspectionRequest([REDACTED])");
    for (db, hash, schemas) in [
        ("", "a".repeat(64), vec!["public"]),
        ("d", "A".repeat(64), vec!["public"]),
        ("d", "a".repeat(63), vec!["public"]),
        ("d", "a".repeat(64), vec!["public", "public"]),
        ("d", "a".repeat(64), vec!["pg_catalog"]),
        ("d", "a".repeat(64), vec![]),
    ] {
        assert_eq!(
            InspectionRequest::new(
                db,
                &deployment(),
                &hash,
                PermissionProfile::Runtime,
                &schemas
            )
            .unwrap_err(),
            InspectionError::InvalidRequest
        );
    }
}
#[test]
fn check_comparison_preserves_quoted_content() {
    assert_eq!(
        normalize_check("(status = ANY (ARRAY['ACTIVE'::text, 'RETIRED'::text]))"),
        normalize_check("status = ANY (ARRAY['ACTIVE','RETIRED'])")
    );
    for changed in [
        "status = ANY (ARRAY['AC TIVE','RETIRED'])",
        "status = ANY (ARRAY['ACTIVE::text','RETIRED'])",
        "status = ANY (ARRAY['(ACTIVE)','RETIRED'])",
    ] {
        assert_ne!(
            normalize_check(changed),
            normalize_check("status = ANY (ARRAY['ACTIVE','RETIRED'])")
        );
    }
}
#[test]
fn literal_phase0_is_separate_and_has_no_self_checksum_or_seed() {
    let sql = include_str!("../../../../migrations/phase0.sql");
    let norm = include_str!("../../../../docs/d2/v2/OPERATIONAL_STORAGE.md");
    let literal = norm
        .split("```sql\n")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    assert_eq!(sql, literal);
    assert_eq!(sql.matches("CREATE TABLE ").count(), 8);
    assert!(!sql.contains("INSERT"));
    assert!(!sql.contains("CREATE TRIGGER"));
    assert!(!sql.contains("CREATE FUNCTION"));
    assert_eq!(TABLES.len(), 8);
}

/// Isolated SQL/privilege semantics only. This direct driver fixture does not
/// qualify S1 TLS or descriptor admission. S5 separately exercises public APIs.
#[tokio::test]
#[ignore = "requires explicitly disposable PostgreSQL16.8 on GENEZIS_DEV07_S2_PORT"]
async fn real_postgres_inspection_and_phase0_semantics() {
    use sqlx::postgres::{PgConnectOptions, PgSslMode};
    let port = std::env::var("GENEZIS_DEV07_S2_PORT")
        .expect("disposable fixture port required")
        .parse::<u16>()
        .unwrap();
    let options = PgConnectOptions::new_without_pgpass()
        .host("127.0.0.1")
        .port(port)
        .username("postgres")
        .database("genezis_dev07_s2_disposable")
        .ssl_mode(PgSslMode::Disable);
    let mut conn = PgConnection::connect_with(&options).await.unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT current_setting('server_version')")
            .fetch_one(&mut conn)
            .await
            .unwrap(),
        "16.8 (Debian 16.8-1.pgdg120+1)"
    );
    let r = request(PermissionProfile::Runtime);
    let blank = inspect_connection(&mut conn, &r).await.unwrap();
    assert_eq!(blank.state(), DatabaseState::Blank);
    assert_eq!(
        blank.production_admission(),
        ProductionAdmission::DescriptorAuthorityUnavailable
    );
    assert!(blank.issues().contains(&InspectionIssue::Superuser));
    let mut tx = conn.begin().await.unwrap();
    sqlx::raw_sql(include_str!("../../../../migrations/phase0.sql"))
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let unmarked = inspect_connection(&mut conn, &r).await.unwrap();
    assert_eq!(unmarked.state(), DatabaseState::UnexpectedNonempty);
    assert!(
        unmarked.issues().contains(&InspectionIssue::MissingMarker),
        "{unmarked:?}"
    );
    sqlx::query("INSERT INTO public.bootstrap_metadata VALUES ('s2-fixture-deployment',$1,'PHASE0_READY',1,now())").bind("a".repeat(64)).execute(&mut conn).await.unwrap();
    for (persisted, expected) in [
        ("PHASE0_READY", DatabaseState::Phase0Ready),
        ("INSTALLED", DatabaseState::Installed),
        ("MIGRATING", DatabaseState::Migrating),
        ("READY", DatabaseState::Ready),
        ("RESTORE_LOCKED", DatabaseState::RestoreLocked),
    ] {
        sqlx::query("UPDATE public.bootstrap_metadata SET state=$1")
            .bind(persisted)
            .execute(&mut conn)
            .await
            .unwrap();
        let observed = inspect_connection(&mut conn, &r).await.unwrap();
        assert_eq!(observed.state(), expected, "{observed:?}");
        assert_eq!(
            observed.production_admission(),
            ProductionAdmission::DescriptorAuthorityUnavailable
        );
    }
    let wrong = InspectionRequest::new(
        "wrong-database",
        &OpaqueId::try_from("wrong-deployment".to_string()).unwrap(),
        &"b".repeat(64),
        PermissionProfile::Runtime,
        &["public"],
    )
    .unwrap();
    let mismatch = inspect_connection(&mut conn, &wrong).await.unwrap();
    assert_eq!(mismatch.database_name_match(), ObservationMatch::Mismatch);
    assert_eq!(mismatch.deployment_match(), ObservationMatch::Mismatch);
    assert_eq!(mismatch.phase0_checksum_match(), ObservationMatch::Mismatch);
    assert_eq!(mismatch.state(), DatabaseState::UnexpectedNonempty);
    sqlx::raw_sql(
        "ALTER TABLE public.bootstrap_metadata DROP CONSTRAINT bootstrap_metadata_version_check",
    )
    .execute(&mut conn)
    .await
    .unwrap();
    let drift = inspect_connection(&mut conn, &r).await.unwrap();
    assert!(
        drift
            .issues()
            .contains(&InspectionIssue::InvalidPhase0Shape)
    );
    assert_eq!(drift.state(), DatabaseState::UnexpectedNonempty);
    conn.close().await.unwrap();
}
