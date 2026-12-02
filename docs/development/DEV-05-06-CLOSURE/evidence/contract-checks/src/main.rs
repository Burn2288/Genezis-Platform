use genezis_contracts::PositiveInteger;
use genezis_runtime::{
    config,
    config_snapshot::{ReleasePort, SecretPort, SnapshotError, prepare_startup},
    effective_config::{self, Field, ProcessMode, Provenance},
    secret_resolver::{RecoveryRef, SecretError, SecretRef, SecretResolver},
};
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    str::FromStr,
    time::{Duration, Instant},
};
fn integer(s: &str) -> PositiveInteger {
    PositiveInteger::from_str(s).unwrap()
}
fn report(id: &str) {
    println!("{{\"id\":\"{id}\",\"result\":\"PASS\"}}");
}
fn base() -> Value {
    serde_json::from_slice(include_bytes!(concat!(
        env!("X6_ROOT"),
        "/crates/runtime/src/config/fixtures/synthetic.json"
    )))
    .unwrap()
}
fn wire(v: &Value) -> Vec<u8> {
    serde_json::to_vec(v).unwrap()
}
fn with_version(token: &str) -> Vec<u8> {
    let mut v = base();
    v["config_version"] = json!("RAW_VERSION");
    String::from_utf8(wire(&v))
        .unwrap()
        .replace("\"RAW_VERSION\"", token)
        .into_bytes()
}
fn public() {
    for (a, b) in [
        ("18446744073709551616", "184467440737095516160e-1"),
        ("1e100000000000000000000000", "10e99999999999999999999999"),
    ] {
        let x = config::from_bytes(&with_version(a)).unwrap();
        let y = config::from_bytes(&with_version(b)).unwrap();
        assert_eq!(x.config_version(), y.config_version());
    }
    assert!(integer("18446744073709551616") > integer("18446744073709551615"));
    for n in ["0", "-1", "1.1", "\"2\"", "true", "null"] {
        assert!(config::from_bytes(&with_version(n)).is_err());
    }
    report("C01_exact_config_version");
    let mut v = base();
    let schema: Value = serde_json::from_slice(include_bytes!(concat!(
        env!("X6_ROOT"),
        "/docs/d2/v2/schemas/deployment-config.schema.json"
    )))
    .unwrap();
    for (k, p) in schema["properties"].as_object().unwrap() {
        if p.get("default").is_some() {
            v.as_object_mut().unwrap().remove(k);
        }
    }
    let c = config::from_bytes(&wire(&v)).unwrap();
    for (k, p) in schema["properties"].as_object().unwrap() {
        if let Some(d) = p.get("default") {
            assert_eq!(c.value(k), Some(d));
            assert_eq!(c.field_provenance(k), Some(config::Provenance::Default));
        }
    }
    let e = effective_config::load_effective(wire(&v).as_slice(), Some(ProcessMode::All)).unwrap();
    assert_eq!(
        e.provenance(Field::ProcessMode),
        Some(Provenance::CliAssertion)
    );
    assert_eq!(
        e.file_provenance(Field::ProcessMode),
        Some(Provenance::File)
    );
    report("C02_schema_defaults_and_provenance");
    let raw = String::from_utf8(wire(&base())).unwrap();
    for bad in [
        raw.replacen('{', "{\"process_mode\":\"all\",", 1),
        raw.replacen('{', "{\"process_\\u006dode\":\"all\",", 1),
        raw.replacen('{', "{\"unexpected\":1,", 1),
        format!("{raw} trailing"),
        format!("//comment\n{raw}"),
    ] {
        assert!(config::from_bytes(bad.as_bytes()).is_err());
    }
    assert!(config::from_bytes(&vec![b' '; 65537]).is_err());
    assert!(config::from_bytes(&[0xff]).is_err());
    let mut bad = base();
    bad["worker_concurrency"] = json!("4");
    assert!(config::from_bytes(&wire(&bad)).is_err());
    report("C03_strict_loader");
    assert!(SecretRef::parse("file:///key?version=18446744073709551616").is_ok());
    assert!(SecretRef::parse("file:///nested/key?version=1").is_err());
    assert!(RecoveryRef::parse("file:///nested/key?version=9999999999999999").is_ok());
    for r in [
        "file:///nested//key?version=1",
        "file:///nested/../key?version=1",
        "file:///nested/key?version=10000000000000000",
        "file:///nested/key?version=01",
    ] {
        assert!(RecoveryRef::parse(r).is_err());
    }
    let mut v = base();
    v["recovery_profile_ref"] = json!("file:///profiles/main?version=1");
    let e = effective_config::load_effective(wire(&v).as_slice(), None).unwrap();
    assert!(
        e.dependency_ref(Field::RecoveryProfileRef)
            .unwrap()
            .as_recovery()
            .is_some()
    );
    assert!(
        e.dependency_ref(Field::DatabaseRef)
            .unwrap()
            .as_secret()
            .is_some()
    );
    report("C04_typed_refs");
    let mut secret = SecretPort::unavailable();
    assert!(matches!(
        prepare_startup(
            b"invalid-synthetic-input",
            None,
            &ReleasePort::Unavailable,
            &mut secret
        ),
        Err(SnapshotError::InvalidConfig)
    ));
    assert!(matches!(
        prepare_startup(&wire(&base()), None, &ReleasePort::Unavailable, &mut secret),
        Err(SnapshotError::ReleaseUnavailable)
    ));
    assert!(matches!(
        prepare_startup(
            &wire(&base()),
            Some("worker"),
            &ReleasePort::Unavailable,
            &mut secret
        ),
        Err(SnapshotError::InvalidConfig)
    ));
    report("C05_production_startup_fail_order");
    let marker = "synthetic_private_marker";
    let r = SecretRef::parse(&format!("file:///{marker}?version=1")).unwrap();
    assert!(!format!("{r:?}").contains(marker));
    let mut invalid = base();
    invalid["database_ref"] = json!(marker);
    let err = effective_config::load_effective(wire(&invalid).as_slice(), None).unwrap_err();
    assert!(!format!("{err:?}").contains(marker));
    report("C06_redaction");
}
#[cfg(target_os = "linux")]
fn real_secrets() {
    use std::os::unix::fs::PermissionsExt;
    let path = Path::new("/secrets");
    let mut r = SecretResolver::open(path, integer("1")).unwrap();
    let ordinary = SecretRef::parse("file:///key?version=1").unwrap();
    let rec = RecoveryRef::parse("file:///profiles/nested?version=1").unwrap();
    assert!(
        r.resolve(&ordinary, &integer("1"))
            .unwrap()
            .expose(|v| v == "synthetic-A")
    );
    assert!(
        r.resolve_recovery(&rec, &integer("1"))
            .unwrap()
            .expose(|v| v == "synthetic-recovery")
    );
    report("C07_actual_uid10001_ordinary_recovery");
    let start = Instant::now();
    fs::write("/secrets/key/1", b"synthetic-B\n").unwrap();
    std::thread::sleep(Duration::from_secs(31));
    assert!(
        r.resolve(&ordinary, &integer("1"))
            .unwrap()
            .expose(|v| v == "synthetic-A")
    );
    println!(
        "{{\"id\":\"TTL_OBSERVATION_BEFORE\",\"elapsed_ms\":{}}}",
        start.elapsed().as_millis()
    );
    report("C08_ttl_before_60_actual");
    std::thread::sleep(Duration::from_secs(31));
    assert!(start.elapsed() >= Duration::from_secs(60));
    assert!(
        r.resolve(&ordinary, &integer("1"))
            .unwrap()
            .expose(|v| v == "synthetic-B")
    );
    println!(
        "{{\"id\":\"TTL_OBSERVATION_AFTER\",\"elapsed_ms\":{}}}",
        start.elapsed().as_millis()
    );
    report("C09_ttl_after_60_actual");
    r.revoke(&integer("1"), integer("2")).unwrap();
    assert_eq!(
        r.resolve(&ordinary, &integer("1")).unwrap_err(),
        SecretError::Authority
    );
    assert_eq!(
        r.resolve_recovery(&rec, &integer("1")).unwrap_err(),
        SecretError::Authority
    );
    fs::set_permissions("/secrets/key/1", fs::Permissions::from_mode(0o644)).unwrap();
    assert!(r.resolve(&ordinary, &integer("2")).is_err());
    fs::set_permissions("/secrets/key/1", fs::Permissions::from_mode(0o600)).unwrap();
    assert!(r.resolve(&ordinary, &integer("2")).is_ok());
    assert!(r.revoke(&integer("2"), integer("1")).is_err());
    report("C10_revoke_evicts_denies_old_epoch");
}
fn value_diagnostics() {
    let mut resolver = SecretResolver::open(Path::new("/secrets"), integer("1")).unwrap();
    let reference = SecretRef::parse("file:///key?version=1").unwrap();
    let value = resolver.resolve(&reference, &integer("1")).unwrap();
    let debug = format!("{value:?} {reference:?} {resolver:?}");
    assert!(debug.contains("REDACTED"));
    for forbidden in ["synthetic-A", "synthetic-recovery", "file:///key"] {
        assert!(!debug.contains(forbidden));
    }
    report("C14_actual_secret_value_debug_redacted");
}
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("real-secrets") => real_secrets(),
        Some("value-diagnostics") => value_diagnostics(),
        _ => public(),
    }
}
pub use genezis_runtime::{installed_release_verifier, secret_resolver};
#[cfg(test)]
mod snapshot_probe {
    include!(concat!(env!("OUT_DIR"), "/snapshot_modules.rs"));
    include!("snapshot_probe.rs");
}
