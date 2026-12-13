use super::*;
const CA: &[u8] = br#"-----BEGIN CERTIFICATE-----
MIIDKzCCAhOgAwIBAgIUf7hP7PBEqzXrGLDXIoazIgUKFH0wDQYJKoZIhvcNAQEL
BQAwJTEjMCEGA1UEAwwaREVWMDcgUzEgU1lOVEhFVElDIFRFU1QgQ0EwHhcNMjYx
MjAyMTMxNDAwWhcNMjYxMjA0MTMxNDAwWjAlMSMwIQYDVQQDDBpERVYwNyBTMSBT
WU5USEVUSUMgVEVTVCBDQTCCASIwDQYJKoZIhvcNAQEBBQADggEPADCCAQoCggEB
AMoEccKitorc31I52hms2m133hrTGFL0PSfgkZhoGxKt7CLLtBH4UAYpzQNgeHzk
eQzzjpNcriDp0CiG+ob7kIO0rUgTP82ieCbspHntZSmEmhHocfwSsqNknnSdN9kT
Cu4LBFXovwVgvsvh5iP29eZWwDY5rbdPppyUVCNFBV+KpHHWLn8B7rQca9qw9hDn
OgBI+Mwmn6bbMND5yrotDa5IEXueo6ru4twLhuOI3djjsnk1MXphRE6qWJ6IAaV/
dIUNqYsmDPOmKsm0Zho7WNYGPiETgZ0yHiBbqOApA0LJwJXrfRE/wiVb+rpRK2dq
cZtoW7g9JDBr/lS/t+qwbjMCAwEAAaNTMFEwHQYDVR0OBBYEFKXzOId4/9h7W1nh
bv4FALmq67EsMB8GA1UdIwQYMBaAFKXzOId4/9h7W1nhbv4FALmq67EsMA8GA1Ud
EwEB/wQFMAMBAf8wDQYJKoZIhvcNAQELBQADggEBAFGILKPN3a2+jyosbrAoddt5
CskxsIkybdMieMmFInDfmzI+fquwEsNG4eIV/xWbciRAYyAjcv7QRYwYeuSof5yK
k/xDAX0uFVCpQBOBazZaM3RAjA7joW2rs9eXE2u5hbsSakeW0eIew2oEDMfCfNgb
8BJ0zNDWU2VxrEfh/hbZZSnB2b3KJBNPAkexL+JyFpb2Bq1on+sqxxuXVoOLCo5N
xefqvgHPIHO/WSnNlx/9NfKV+UffLvv0df9SBzkispnBnbiimQ/uSpSvZovUkzxi
D4RJyBugAAtbsD68BYoY8Ylds+CxY8L8u7dvgBySUUBrFbDfcudAxLCuaTyXFF0=
-----END CERTIFICATE-----
"#;

fn target() -> PrimaryTarget { PrimaryTarget::new("db.example.invalid", 5432, "synthetic").unwrap() }
fn policy() -> TlsPolicy { TlsPolicy::verify_full(CA).unwrap() }
#[test]
fn strict_credential_target_and_query_policy() {
    let t = target(); let p = policy();
    let valid = "postgresql://test:synthetic%20password@db.example.invalid:5432/synthetic";
    assert!(ConnectionParameters::parse(valid, &t, &p).is_ok());
    for invalid in [
        "postgresql://test:pass@db.example.invalid:5432/synthetic?sslmode=disable",
        "postgresql://test:pass@db.example.invalid:5432/synthetic?sslrootcert=/tmp/a",
        "postgresql://test:pass@db.example.invalid:5432/synthetic?sslkey=/tmp/a",
        "postgresql://test:pass@db.example.invalid:5432/synthetic?options=unsafe",
        "postgresql://test:pass@db.example.invalid:5432/synthetic#fragment",
        "postgresql://test:pass@db.example.invalid:5432/wrong",
        "postgresql://test:pass@other.example.invalid:5432/synthetic",
        "postgresql://test:pass@db.example.invalid:5433/synthetic",
        "postgresql://test:pass@db.example.invalid/synthetic",
        "postgresql://test:pass@%2Ftmp:5432/synthetic",
        "postgresql://test:pass@db.example.invalid,other:5432/synthetic",
        "postgresql:///synthetic", "postgresql://test@db.example.invalid:5432/synthetic",
        "postgresql://test:pass@db.example.invalid:5432/synthetic%2Fother",
        "postgresql://test:pass@db.example.invalid:5432/synthetic%00",
        "postgresql://test:bad%ZZ@db.example.invalid:5432/synthetic",
        "postgresql://test:bad%FF@db.example.invalid:5432/synthetic",
        "postgresql://test:pass@db.example.invalid:5432/synthetic\n",
        "mysql://test:pass@db.example.invalid:5432/synthetic",
    ] { assert!(ConnectionParameters::parse(invalid, &t, &p).is_err(), "invalid fixture accepted"); }
}
#[test]
fn trust_target_and_diagnostics_are_closed() {
    for ca in [b"".as_slice(), b"invalid PEM", b"-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----"] {
        assert!(TlsPolicy::verify_full(ca).is_err());
    }
    for h in ["", "/tmp/socket", "%2Ftmp", "host,other", "a b", "-host", "host..invalid"] {
        assert!(PrimaryTarget::new(h, 5432, "synthetic").is_err());
    }
    assert!(PrimaryTarget::new("::1",5432,"synthetic").is_ok());
    let t=target();let p=policy();
    let c=ConnectionParameters::parse("postgres://test:PRIVATE_VALUE@db.example.invalid:5432/synthetic",&t,&p).unwrap();
    for output in [format!("{t:?}"),format!("{p:#?}"),format!("{c:?}"),format!("{}",DbError::InvalidCredential)] {
        assert!(!output.contains("PRIVATE_VALUE") && !output.contains("db.example.invalid") && !output.contains("CERTIFICATE"));
    }
}
#[test]
fn environment_child() {
    if std::env::var_os("DEV07_S1_ENV_CHILD").is_none() { return; }
    let o=PgConnectOptions::new_without_environment();
    assert!(o.get_host().is_empty() && o.get_username().is_empty());
    assert!(o.get_database().is_none() && o.get_socket().is_none() && o.get_options().is_none());
    assert!(matches!(o.get_ssl_mode(),PgSslMode::VerifyFull));
    let c=ConnectionParameters::parse("postgres://test:explicit@db.example.invalid:5432/synthetic",&target(),&policy()).unwrap();
    assert!(c.options.get_host()=="db.example.invalid" && c.options.get_username()=="test");
    assert!(c.options.get_database()==Some("synthetic") && c.options.get_options().is_none());
    assert!(c.options.get_application_name()==Some("genezis-core"));
    assert!(matches!(c.options.get_ssl_mode(),PgSslMode::VerifyFull));
}
#[test]
fn ambient_environment_cannot_supply_credentials_options_or_trust() {
    let dir=std::env::temp_dir().join(format!("dev07-s1-env-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join(".pgpass"),b"*:*:*:*:UNRELATED_SYNTHETIC_VALUE\n").unwrap();
    let mut command=std::process::Command::new(std::env::current_exe().unwrap());
    command.args(["--exact","postgres::connection::tests::environment_child","--nocapture"])
        .env("DEV07_S1_ENV_CHILD","1").env("HOME",&dir).env("PGPASSFILE",dir.join(".pgpass"));
    for key in ["PGHOST","PGPORT","PGUSER","PGPASSWORD","PGDATABASE","PGSSLROOTCERT","PGSSLCERT","PGSSLKEY","PGSSLMODE","PGAPPNAME","PGOPTIONS","PGSERVICE","PGSERVICEFILE"] {
        command.env(key,"UNRELATED_SYNTHETIC_VALUE");
    }
    let result=command.output().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(result.status.success(),"environment child failed; raw diagnostics suppressed");
    assert!(result.stdout.windows(b"1 passed; 0 failed".len()).any(|x|x==b"1 passed; 0 failed"));
}
#[test]
fn custom_ca_patch_excludes_builtin_roots_structurally() {
    let source=include_str!("../../../../vendor/sqlx-core/src/net/tls/tls_rustls.rs");
    assert!(source.matches("if tls_config.root_cert_path.is_some() {\n            RootCertStore::empty()").count()==2);
    // Real certificate acceptance/refusal is separately exercised on PostgreSQL by S5.
}
#[tokio::test]
async fn unavailable_database_is_safe_and_does_not_need_compile_time_db() {
    let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port=listener.local_addr().unwrap().port();drop(listener);
    let t=PrimaryTarget::new("127.0.0.1",port,"synthetic").unwrap();
    let raw=format!("postgres://test:PRIVATE_VALUE@127.0.0.1:{port}/synthetic");
    let params=ConnectionParameters::parse(&raw,&t,&policy()).unwrap();
    assert!(matches!(PostgresConnection::connect(params).await,Err(DbError::ConnectionFailed)));
}

#[tokio::test]
#[ignore = "requires S1 isolated PostgreSQL16.8 TLS and UID10001 secret fixtures"]
async fn real_postgres_tls_resolved_credential_and_identity_negatives() {
    use crate::secret_resolver::{SecretRef, SecretResolver};
    use genezis_contracts::PositiveInteger;
    use std::{path::Path, str::FromStr};
    let epoch=PositiveInteger::from_str("1").unwrap();
    let mut resolver=SecretResolver::open(Path::new("/run/dev07-s1-secrets"),epoch.clone()).unwrap();
    let credential=resolver.resolve(&SecretRef::parse("file:///database?version=1").unwrap(),&epoch).unwrap();
    let ca=std::fs::read("/inputs/ca.pem").unwrap();
    let tls=TlsPolicy::verify_full(&ca).unwrap();
    let t=PrimaryTarget::new("dev07-s1-db",5432,"synthetic").unwrap();
    let parameters=ConnectionParameters::from_resolved(&credential,&t,&tls).unwrap();
    let mut connected=PostgresConnection::connect(parameters).await.expect("isolated TLS connection failed");
    let version:String=sqlx::query_scalar("SHOW server_version_num").fetch_one(connected.connection_mut().unwrap()).await.expect("version query failed");
    assert!(version=="160008", "unexpected PostgreSQL version");
    let encrypted:bool=sqlx::query_scalar("SELECT ssl FROM pg_stat_ssl WHERE pid = pg_backend_pid()")
        .fetch_one(connected.connection_mut().unwrap()).await.expect("TLS observation failed");
    assert!(encrypted,"connection is not TLS");
    connected.close().await.expect("close failed");
    let wrong=TlsPolicy::verify_full(&std::fs::read("/inputs/wrong-ca.pem").unwrap()).unwrap();
    assert!(matches!(PostgresConnection::connect(ConnectionParameters::from_resolved(&credential,&t,&wrong).unwrap()).await,Err(DbError::ConnectionFailed)));
    let wrong_name=PrimaryTarget::new("wrong-name",5432,"synthetic").unwrap();
    let params=credential.expose(|value| ConnectionParameters::parse(&value.replace("dev07-s1-db","wrong-name"),&wrong_name,&tls)).unwrap();
    assert!(matches!(PostgresConnection::connect(params).await,Err(DbError::ConnectionFailed)));
    let invalid=credential.expose(|value| {
        let parsed=url::Url::parse(value).unwrap();
        let password=parsed.password().unwrap();
        ConnectionParameters::parse(&value.replace(password,"WRONG_SYNTHETIC_CREDENTIAL"),&t,&tls)
    }).unwrap();
    assert!(matches!(PostgresConnection::connect(invalid).await,Err(DbError::ConnectionFailed)));
    println!("S1_REAL_PG16_8_TLS_POSITIVE_CLOSE_WRONG_CA_NAME_CREDENTIAL_VERIFIED");
}

// Run only against the disposable loopback PostgreSQL created by the FT memory job.
#[cfg(target_os = "linux")]
#[tokio::test]
#[ignore = "requires a disposable PostgreSQL 16 cluster with a test CA"]
async fn ft_statement_memory_bounded() {
    use crate::postgres::STATEMENT_CACHE_CAPACITY;
    use sqlx::Executor;

    async fn snapshot(db: &mut PgConnection) -> (i64, i64, i32) {
        sqlx::query_as(
            "SELECT (SELECT count(*) FROM pg_prepared_statements), \
             sum(total_bytes)::bigint, pg_backend_pid() FROM pg_backend_memory_contexts",
        )
        .fetch_one(db)
        .await
        .unwrap()
    }

    let ca = std::path::PathBuf::from(std::env::var_os("FT_TEST_CA").unwrap());
    let dsn = "postgresql://postgres:disposable@127.0.0.1:55439/ft_memory";
    let target = PrimaryTarget::new("127.0.0.1", 55439, "ft_memory").unwrap();
    let tls = TlsPolicy::verify_full(&std::fs::read(&ca).unwrap()).unwrap();
    let core = crate::core_ops::install::build_pg_connect_options(dsn, Some(&ca)).unwrap();
    let worker = ConnectionParameters::parse(dsn, &target, &tls).unwrap().options;

    // Small control on the same driver. Close it before the long-lived test.
    let mut old = PgConnection::connect_with(&core.clone().statement_cache_capacity(0)).await.unwrap();
    let before = snapshot(&mut old).await;
    for _ in 0..256 {
        sqlx::query("SELECT 1").execute(&mut old).await.unwrap();
    }
    let after = snapshot(&mut old).await;
    println!("control: {before:?} -> {after:?}");
    old.close().await.unwrap();

    for (name, options) in [("core", core), ("worker", worker)] {
        let mut db = PgConnection::connect_with(&options).await.unwrap();
        db.execute("CREATE TEMP TABLE schema_migrations (version bigint)").await.unwrap();
        let sql = "SELECT count(*) FROM schema_migrations WHERE version > $1";
        for i in 0..256_i64 {
            sqlx::query(sql).bind(i).execute(&mut db).await.unwrap();
        }
        let warm = snapshot(&mut db).await;
        assert!(warm.0 <= 4, "repeated query accumulated plans: {warm:?}");
        for i in 0..20_000_i64 {
            sqlx::query(sql).bind(i).execute(&mut db).await.unwrap();
        }
        let repeated = snapshot(&mut db).await;
        assert_eq!((warm.0, warm.2), (repeated.0, repeated.2));
        assert!(repeated.1 <= warm.1 + 1024 * 1024);
        for i in 0..1024 {
            let distinct = format!("SELECT {i}::bigint");
            sqlx::query(&distinct).execute(&mut db).await.unwrap();
        }
        let churn = snapshot(&mut db).await;
        println!("{name}: warm={warm:?} repeated={repeated:?} churn={churn:?}");
        assert_eq!(warm.2, churn.2);
        assert!(churn.0 <= STATEMENT_CACHE_CAPACITY as i64);
        assert!(churn.1 <= warm.1 + 4 * 1024 * 1024);
        db.close().await.unwrap();
    }
}
