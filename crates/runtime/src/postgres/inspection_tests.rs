use super::*;

fn deployment() -> OpaqueId {
    OpaqueId::try_from("s2-fixture-deployment".to_string()).unwrap()
}
fn request(profile: PermissionProfile) -> InspectionRequest {
    InspectionRequest::new(
        "genezis_dev07_s2_disposable",
        &deployment(),
        &phase0_sha256(),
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
        normalize_check("( status = ANY ( ARRAY['ACTIVE'::text,'RETIRED'::text] ) )")
    );
    assert_ne!(
        normalize_check("(a AND b) OR c"),
        normalize_check("a AND (b OR c)")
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
        sqlx::query_scalar::<_, String>("SELECT current_setting('server_version_num')")
            .fetch_one(&mut conn)
            .await
            .unwrap(),
        "160008"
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
    sqlx::query("INSERT INTO public.bootstrap_metadata VALUES ('s2-fixture-deployment',$1,'PHASE0_READY',1,now())").bind(phase0_sha256()).execute(&mut conn).await.unwrap();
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
    sqlx::query("UPDATE public.bootstrap_metadata SET phase0_checksum=$1")
        .bind("b".repeat(64))
        .execute(&mut conn)
        .await
        .unwrap();
    let self_claimed = InspectionRequest::new(
        "genezis_dev07_s2_disposable",
        &deployment(),
        &"b".repeat(64),
        PermissionProfile::Runtime,
        &["public"],
    )
    .unwrap();
    let forged = inspect_connection(&mut conn, &self_claimed).await.unwrap();
    assert_eq!(forged.phase0_checksum_match(), ObservationMatch::Mismatch);
    assert_eq!(forged.state(), DatabaseState::UnexpectedNonempty);
    sqlx::query("UPDATE public.bootstrap_metadata SET phase0_checksum=$1")
        .bind(phase0_sha256())
        .execute(&mut conn)
        .await
        .unwrap();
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
    sqlx::raw_sql("ALTER TABLE public.bootstrap_metadata ADD CHECK (version>0); CREATE ROLE s2_reader NOINHERIT; CREATE ROLE s2_writer; GRANT SELECT ON public.bootstrap_metadata TO s2_reader")
        .execute(&mut conn).await.unwrap();
    let least = as_reader(&mut conn, &r).await;
    assert_eq!(least.state(), DatabaseState::RestoreLocked);
    assert_eq!(
        least.privileges(),
        PrivilegeAssessment::WithinObservedProfile,
        "{least:?}"
    );
    assert!(least.temporary_objects_allowed()); // PostgreSQL default PUBLIC TEMP; not a denial.
    for (setup, cleanup, issue) in [
        (
            "GRANT CREATE ON SCHEMA public TO s2_reader",
            "REVOKE CREATE ON SCHEMA public FROM s2_reader",
            InspectionIssue::RuntimeSchemaCreate,
        ),
        (
            "GRANT CREATE ON SCHEMA public TO PUBLIC",
            "REVOKE CREATE ON SCHEMA public FROM PUBLIC",
            InspectionIssue::PublicCreate,
        ),
        (
            "GRANT CREATE ON DATABASE genezis_dev07_s2_disposable TO s2_reader",
            "REVOKE CREATE ON DATABASE genezis_dev07_s2_disposable FROM s2_reader",
            InspectionIssue::DatabaseCreate,
        ),
        (
            "GRANT UPDATE ON public.schema_migrations TO s2_writer; GRANT s2_writer TO s2_reader",
            "REVOKE s2_writer FROM s2_reader; REVOKE UPDATE ON public.schema_migrations FROM s2_writer",
            InspectionIssue::ExcessObjectPrivilege,
        ),
        (
            "GRANT UPDATE (checksum) ON public.schema_migrations TO s2_reader",
            "REVOKE UPDATE (checksum) ON public.schema_migrations FROM s2_reader",
            InspectionIssue::ExcessObjectPrivilege,
        ),
        (
            "ALTER TABLE public.config_revision OWNER TO s2_writer; GRANT s2_writer TO s2_reader",
            "REVOKE s2_writer FROM s2_reader; ALTER TABLE public.config_revision OWNER TO postgres",
            InspectionIssue::RuntimeRelationOwnership,
        ),
        (
            "GRANT pg_write_all_data TO s2_reader",
            "REVOKE pg_write_all_data FROM s2_reader",
            InspectionIssue::DangerousMembership,
        ),
        (
            "ALTER ROLE s2_reader BYPASSRLS",
            "ALTER ROLE s2_reader NOBYPASSRLS",
            InspectionIssue::BypassRls,
        ),
        (
            "ALTER ROLE s2_reader CREATEDB",
            "ALTER ROLE s2_reader NOCREATEDB",
            InspectionIssue::CreateDatabase,
        ),
        (
            "ALTER ROLE s2_reader CREATEROLE",
            "ALTER ROLE s2_reader NOCREATEROLE",
            InspectionIssue::CreateRole,
        ),
        (
            "ALTER ROLE s2_reader REPLICATION",
            "ALTER ROLE s2_reader NOREPLICATION",
            InspectionIssue::Replication,
        ),
    ] {
        sqlx::raw_sql(setup).execute(&mut conn).await.unwrap();
        let observed = as_reader(&mut conn, &r).await;
        sqlx::raw_sql(cleanup).execute(&mut conn).await.unwrap();
        assert_eq!(
            observed.privileges(),
            PrivilegeAssessment::Denied,
            "{observed:?}"
        );
        assert!(observed.issues().contains(&issue), "{observed:?}");
    }
    sqlx::raw_sql("GRANT CREATE ON SCHEMA public TO s2_reader")
        .execute(&mut conn)
        .await
        .unwrap();
    for profile in [
        PermissionProfile::InstallPhase0,
        PermissionProfile::MaintenanceMigrate,
    ] {
        let observed = as_reader(&mut conn, &request(profile)).await;
        assert_eq!(
            observed.privileges(),
            PrivilegeAssessment::WithinObservedProfile,
            "{observed:?}"
        );
        assert_eq!(
            observed.production_admission(),
            ProductionAdmission::DescriptorAuthorityUnavailable
        );
    }
    sqlx::raw_sql("REVOKE CREATE ON SCHEMA public FROM s2_reader; CREATE SCHEMA op_private AUTHORIZATION s2_reader").execute(&mut conn).await.unwrap();
    let op = as_reader(&mut conn, &request(PermissionProfile::MaintenanceMigrate)).await;
    assert!(
        op.issues()
            .contains(&InspectionIssue::MaintenanceOpPrivateDdl)
    );
    assert_eq!(op.state(), DatabaseState::UnexpectedNonempty);
    sqlx::raw_sql("DROP SCHEMA op_private; CREATE SCHEMA unexpected_empty")
        .execute(&mut conn)
        .await
        .unwrap();
    assert_eq!(
        as_reader(&mut conn, &r).await.state(),
        DatabaseState::UnexpectedNonempty
    );
    sqlx::raw_sql("DROP SCHEMA unexpected_empty; CREATE FUNCTION public.s2_unknown() RETURNS integer LANGUAGE sql SECURITY DEFINER AS 'SELECT 1'").execute(&mut conn).await.unwrap();
    let routine = as_reader(&mut conn, &r).await;
    assert_eq!(routine.privileges(), PrivilegeAssessment::Incomplete);
    assert_eq!(routine.state(), DatabaseState::UnexpectedNonempty);
    sqlx::raw_sql("DROP FUNCTION public.s2_unknown(); REVOKE SELECT ON public.bootstrap_metadata FROM s2_reader; DROP ROLE s2_reader; DROP ROLE s2_writer").execute(&mut conn).await.unwrap();
    // Inspection changed no application row and left no persistent TX settings.
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT state FROM public.bootstrap_metadata")
            .fetch_one(&mut conn)
            .await
            .unwrap(),
        "RESTORE_LOCKED"
    );
    assert_eq!(
        sqlx::query_scalar::<_, String>("SHOW transaction_read_only")
            .fetch_one(&mut conn)
            .await
            .unwrap(),
        "off"
    );
    conn.close().await.unwrap();
}

async fn as_reader(conn: &mut PgConnection, request: &InspectionRequest) -> DatabaseInspection {
    sqlx::query("SET SESSION AUTHORIZATION s2_reader")
        .execute(&mut *conn)
        .await
        .unwrap();
    let result = inspect_connection(conn, request).await;
    sqlx::query("RESET SESSION AUTHORIZATION")
        .execute(&mut *conn)
        .await
        .unwrap();
    result.unwrap()
}
