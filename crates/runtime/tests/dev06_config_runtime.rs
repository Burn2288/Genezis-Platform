//! S5 DEV06 integration surface. Static checks use the accepted loader.
//! Runtime interfaces follow Chief API_SEAMS at b68ade3.
//! Never print configuration or resolved secret bytes, including assertion failures.
use genezis_runtime::config::{self, ConfigErrorCode, Provenance};
use serde_json::Value;
use std::{cell::Cell, io::Read, rc::Rc};

const BASE: &[u8] = include_bytes!("../../../docs/development/DEV-06/fixtures/synthetic.json");
const CORPUS: &str = include_str!("../../../docs/development/DEV-06/fixtures/config_cases.json");

#[test]
fn dev06_a_h_independent_static_corpus() {
    let rows: Value = serde_json::from_str(CORPUS).unwrap();
    for row in rows.as_array().unwrap() {
        let hex = row["input_hex"].as_str().unwrap();
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        let accepted = config::from_bytes(&bytes).is_ok();
        // Only fixed case IDs appear on failure, never input or resolved values.
        assert!(
            accepted == row["expected_static_accept"].as_bool().unwrap(),
            "static case {}",
            row["id"]
        );
    }
}

#[test]
fn dev06_b_all_defaults_have_independent_schema_provenance() {
    let loaded = config::from_bytes(BASE).unwrap();
    let schema: Value = serde_json::from_str(include_str!(
        "../../../docs/d2/v2/schemas/deployment-config.schema.json"
    ))
    .unwrap();
    for (field, rule) in schema["properties"].as_object().unwrap() {
        if rule.get("default").is_some() {
            assert!(
                loaded.provenance(field) == Some(Provenance::Default),
                "default provenance {field}"
            );
        } else if schema["required"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == field)
        {
            assert!(
                loaded.provenance(field) == Some(Provenance::File),
                "file provenance {field}"
            );
        }
    }
    assert!(loaded.ingress_bind() == "127.0.0.1:8080");
    assert!(loaded.health_bind() == "127.0.0.1:8081");
    assert!(!loaded.external_effects_enabled());
    assert!(loaded.audit_required());
    assert!(loaded.operations_profile() == "OPS-DAILY-UTC-1");
    assert!(loaded.retry_seconds() == [1, 5, 30, 120, 600]);
    assert!(loaded.provenance("unknown_private_field").is_none());
}

#[test]
fn dev06_d_reader_consumes_at_most_65537_bytes() {
    struct Counted {
        count: Rc<Cell<usize>>,
    }
    impl Read for Counted {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            out.fill(b' ');
            self.count.set(self.count.get() + out.len());
            Ok(out.len())
        }
    }
    let count = Rc::new(Cell::new(0));
    let result = config::from_reader(Counted {
        count: count.clone(),
    });
    assert!(matches!(result,Err(e)if e.code==ConfigErrorCode::TooLarge));
    assert!(count.get() == 65537);
}

#[test]
fn dev06_m_static_debug_and_errors_never_retain_private_markers() {
    let loaded = config::from_bytes(BASE).unwrap();
    let debug = format!("{loaded:?}");
    assert!(!debug.contains("file:///"));
    assert!(!debug.contains("/run/genezis-s5"));
    let bytes = br#"{"DEV06_S5_PRIVATE_UNKNOWN_KEY":"DEV06_S5_PRIVATE_VALUE_ALPHA"}"#;
    let error = config::from_bytes(bytes).err().unwrap();
    let diagnostic = format!("{error:?}{error}");
    assert!(
        !diagnostic.contains("DEV06_S5_PRIVATE"),
        "redaction failed; raw diagnostic intentionally suppressed"
    );
}

fn effective(bytes: &[u8]) -> genezis_runtime::effective_config::EffectiveConfig {
    genezis_runtime::effective_config::load_effective(bytes, None).unwrap()
}

#[test]
fn dev06_b_j_all_effective_field_classes_match_independent_table() {
    use genezis_runtime::effective_config::{EffectiveConfig, Field, FieldClass};
    let table: Value = serde_json::from_str(include_str!(
        "../../../docs/development/DEV-06/fixtures/classification.json"
    ))
    .unwrap();
    assert!(table.as_object().unwrap().len() == 52);
    for (name, class) in table.as_object().unwrap() {
        let field = Field::from_name(name).unwrap();
        let expected = match class.as_str().unwrap() {
            "HOT" => FieldClass::Hot,
            "STATIC" => FieldClass::Static,
            "FIXED" => FieldClass::Fixed,
            "CAS" => FieldClass::Cas,
            _ => panic!("invalid independent classification"),
        };
        assert!(
            EffectiveConfig::classification(field) == expected,
            "field {name}"
        );
    }
    assert!(Field::from_name("unknown").is_none());
}

#[test]
fn dev06_e_modes_are_assertions_and_listener_plans_are_consistent() {
    use genezis_runtime::effective_config::{Field, ProcessMode, Provenance, load_effective};
    for (name, mode, ingress, worker) in [
        ("ingress", ProcessMode::Ingress, true, false),
        ("worker", ProcessMode::Worker, false, true),
        ("all", ProcessMode::All, true, true),
    ] {
        let mut input: Value = serde_json::from_slice(BASE).unwrap();
        input["process_mode"] = name.into();
        let bytes = serde_json::to_vec(&input).unwrap();
        let loaded = load_effective(bytes.as_slice(), Some(mode)).unwrap();
        let plan = loaded.listener_plan();
        assert!(plan.ingress.is_some() == ingress && plan.worker_enabled == worker);
        assert!(plan.health == "127.0.0.1:8081");
        assert!(loaded.provenance(Field::ProcessMode) == Some(Provenance::CliAssertion));
        assert!(loaded.file_provenance(Field::ProcessMode) == Some(Provenance::File));
        let other = if mode == ProcessMode::Worker {
            ProcessMode::All
        } else {
            ProcessMode::Worker
        };
        assert!(load_effective(bytes.as_slice(), Some(other)).is_err());
    }
}

#[test]
fn dev06_g_recovery_refs_keep_their_distinct_grammar() {
    use genezis_runtime::{
        effective_config::{DependencyReference, Field},
        secret_resolver::{RecoveryRef, SecretRef},
    };
    let nested = "file:///recovery/synthetic-profile?version=1234567890123456";
    assert!(RecoveryRef::parse(nested).is_ok());
    assert!(SecretRef::parse(nested).is_err());
    assert!(RecoveryRef::parse("file:///a/../b?version=1").is_err());
    let mut input: Value = serde_json::from_slice(BASE).unwrap();
    input["recovery_profile_ref"] = nested.into();
    let bytes = serde_json::to_vec(&input).unwrap();
    let loaded = effective(&bytes);
    assert!(matches!(
        loaded.dependency_ref(Field::RecoveryProfileRef),
        Some(DependencyReference::Recovery(_))
    ));
    assert!(matches!(
        loaded.dependency_ref(Field::DatabaseRef),
        Some(DependencyReference::Secret(_))
    ));
    assert!(!format!("{:?}", loaded.dependency_refs()).contains("file:///"));
}

#[test]
fn dev06_j_exact_versions_and_complete_hot_static_comparison() {
    use genezis_runtime::config_snapshot::{SnapshotError, classify_changes};
    let previous = effective(BASE);
    let mut input: Value = serde_json::from_slice(BASE).unwrap();
    input["config_version"] = serde_json::from_str("10e-1").unwrap();
    assert!(matches!(
        classify_changes(&previous, &effective(&serde_json::to_vec(&input).unwrap())),
        Err(SnapshotError::VersionNotIncreasing)
    ));
    input["config_version"] = 2.into();
    for (field, value) in [
        ("queue_per_tenant", Value::from(200)),
        ("worker_concurrency", Value::from(3)),
        ("ingress_max_bytes", Value::from(4096)),
        ("log_level", Value::from("WARN")),
    ] {
        let mut candidate = input.clone();
        candidate[field] = value;
        let changed = classify_changes(
            &previous,
            &effective(&serde_json::to_vec(&candidate).unwrap()),
        )
        .unwrap();
        assert!(changed.fields() == [field], "hot field {field}");
    }
    input["assets_dir"] = "/opt/genezis-s5/changed".into();
    assert!(matches!(
        classify_changes(&previous, &effective(&serde_json::to_vec(&input).unwrap())),
        Err(SnapshotError::RestartRequired)
    ));
}

#[test]
fn dev06_k_l_invalid_config_precedes_unavailable_release_and_snapshot_stays_empty() {
    use genezis_runtime::config_snapshot::{
        ReleasePort, SecretPort, SnapshotError, SnapshotManager, prepare_startup,
    };
    let mut secrets = SecretPort::unavailable();
    assert!(matches!(
        prepare_startup(b"{}", None, &ReleasePort::Unavailable, &mut secrets),
        Err(SnapshotError::InvalidConfig)
    ));
    assert!(matches!(
        prepare_startup(BASE, None, &ReleasePort::Unavailable, &mut secrets),
        Err(SnapshotError::ReleaseUnavailable)
    ));
    assert!(matches!(
        prepare_startup(
            BASE,
            Some("INVALID"),
            &ReleasePort::Unavailable,
            &mut secrets
        ),
        Err(SnapshotError::InvalidConfig)
    ));
    let manager = SnapshotManager::new();
    assert!(matches!(
        manager.load(),
        Err(SnapshotError::SnapshotUnavailable)
    ));
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires explicitly provisioned isolated Docker UID10001/0600 real mounts"]
fn dev06_g_h_m_real_uid10001_resolver_filesystem_corpus() {
    use genezis_contracts::PositiveInteger;
    use genezis_runtime::secret_resolver::{SecretRef, SecretResolver};
    use std::{path::Path, str::FromStr};
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let uid = status
        .lines()
        .find(|line| line.starts_with("Uid:"))
        .unwrap();
    assert!(
        uid.split_whitespace().skip(1).all(|part| part == "10001"),
        "real UID10001 required"
    );
    let epoch = PositiveInteger::from_str("1").unwrap();
    let mut resolver =
        SecretResolver::open(Path::new("/run/genezis-s5/secrets"), epoch.clone()).unwrap();
    let cases: Value = serde_json::from_str(include_str!(
        "../../../docs/development/DEV-06/fixtures/secret_cases.json"
    ))
    .unwrap();
    for case in cases.as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let reference = SecretRef::parse(&format!("file:///{id}?version=1")).unwrap();
        let result = resolver.resolve(&reference, &epoch);
        assert!(
            result.is_ok() == case["expected_resolve"].as_bool().unwrap(),
            "filesystem case {id}"
        );
        if let Ok(value) = result {
            let raw = if let Some(text) = case["body_utf8"].as_str() {
                text.to_owned()
            } else {
                String::from_utf8(vec![
                    case["repeat_byte"].as_u64().unwrap() as u8;
                    case["bytes"].as_u64().unwrap() as usize
                ])
                .unwrap()
            };
            let expected = raw.strip_suffix('\n').unwrap_or(&raw);
            assert!(
                value.expose(|actual| actual == expected),
                "normalization case {id}"
            );
            assert!(
                !format!("{value:?}").contains("DEV06_S5_PRIVATE"),
                "opaque value diagnostic"
            );
        }
    }
    let version_two = SecretRef::parse("file:///G_regular_0600?version=2").unwrap();
    assert!(
        resolver
            .resolve(&version_two, &epoch)
            .unwrap()
            .expose(|value| value == "DEV06_S5_PRIVATE_VERSION_TWO"),
        "independent version cache entry"
    );
    let version_one = SecretRef::parse("file:///G_regular_0600?version=1").unwrap();
    assert!(
        resolver
            .resolve(&version_one, &epoch)
            .unwrap()
            .expose(|value| value == "DEV06_S5_PRIVATE_VALUE_ALPHA"),
        "old version cache isolated"
    );
    let recovery =
        genezis_runtime::secret_resolver::RecoveryRef::parse("file:///recovery/profile?version=1")
            .unwrap();
    assert!(
        resolver
            .resolve_recovery(&recovery, &epoch)
            .unwrap()
            .expose(|value| value == "DEV06_S5_PRIVATE_RECOVERY"),
        "real nested recovery resolver"
    );
    let next = PositiveInteger::from_str("2").unwrap();
    resolver.revoke(&epoch, next.clone()).unwrap();
    let reference = SecretRef::parse("file:///G_regular_0600?version=1").unwrap();
    assert!(
        resolver.resolve(&reference, &epoch).is_err(),
        "revoked epoch"
    );
    assert!(resolver.resolve(&reference, &next).is_ok(), "fresh epoch");
    assert!(
        resolver.revoke(&next, epoch).is_err(),
        "retired epoch reuse"
    );
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires real UID10001 mounts and coordinated test-only fixture rotation"]
fn dev06_i_real_cache_expires_without_extending_on_hit() {
    use genezis_contracts::PositiveInteger;
    use genezis_runtime::secret_resolver::{SecretRef, SecretResolver};
    use std::{
        path::Path,
        str::FromStr,
        time::{Duration, Instant},
    };
    let epoch = PositiveInteger::from_str("1").unwrap();
    let mut resolver =
        SecretResolver::open(Path::new("/run/genezis-s5/secrets"), epoch.clone()).unwrap();
    let reference = SecretRef::parse("file:///I_cache_rotation?version=1").unwrap();
    let start = Instant::now();
    let initial = resolver.resolve(&reference, &epoch).unwrap();
    assert!(initial.expose(|value| value == "DEV06_S5_PRIVATE_CACHE_BEFORE"));
    std::thread::sleep(Duration::from_secs(10));
    let cached = resolver.resolve(&reference, &epoch).unwrap();
    assert!(
        cached.expose(|value| value == "DEV06_S5_PRIVATE_CACHE_BEFORE"),
        "cache before TTL"
    );
    // The test-only controller rotates bytes after the first read. A cache hit at
    // ten seconds must not extend the original sixty-second lifetime.
    std::thread::sleep(Duration::from_secs(61).saturating_sub(start.elapsed()));
    let refreshed = resolver.resolve(&reference, &epoch).unwrap();
    assert!(
        refreshed.expose(|value| value == "DEV06_S5_PRIVATE_CACHE_AFTER"),
        "cache after original TTL"
    );
}

#[test]
fn dev06_b_c_effective_provenance_and_paths_are_not_interpolated() {
    use genezis_runtime::effective_config::{Field, Provenance};
    let schema: Value = serde_json::from_str(include_str!(
        "../../../docs/d2/v2/schemas/deployment-config.schema.json"
    ))
    .unwrap();
    let original = effective(BASE);
    for (name, rule) in schema["properties"].as_object().unwrap() {
        let field = Field::from_name(name).unwrap();
        if rule.get("default").is_some() {
            assert!(
                original.provenance(field) == Some(Provenance::Default),
                "effective default {name}"
            );
            assert!(
                original.static_config().value(name) == rule.get("default"),
                "materialized default {name}"
            );
        }
    }
    let mut input: Value = serde_json::from_slice(BASE).unwrap();
    input["assets_dir"] = "/opt/${HOME}/assets".into();
    input["migration_dir"] = "/opt/$HOME/migrations".into();
    let bytes = serde_json::to_vec(&input).unwrap();
    let loaded = effective(&bytes);
    assert!(loaded.assets_dir() == std::path::Path::new("/opt/${HOME}/assets"));
    assert!(loaded.migration_dir() == std::path::Path::new("/opt/$HOME/migrations"));
    assert!(
        !format!("{loaded:?}").contains("${HOME}"),
        "effective Debug redacted"
    );
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires isolated installed custody, signed synthetic release and mounted secrets"]
fn dev06_f_k_l_m_real_installed_startup_never_grants_ready() {
    use genezis_contracts::PositiveInteger;
    use genezis_runtime::config_snapshot::{
        AuthorityPorts, PortState, ReleasePort, SecretPort, SnapshotError, SnapshotManager,
        prepare_startup,
    };
    use std::{path::Path, str::FromStr, sync::Arc};
    // Case selector is test harness input, never a production environment override.
    let case = std::env::var("DEV06_STARTUP_CASE").unwrap();
    let bytes = std::fs::read("/inputs/config.json").unwrap();
    let release = ReleasePort::Installed {
        authorization: Path::new("/inputs/authorization.json"),
        release_trust: Path::new("/etc/genezis/release-trust/registry.json"),
    };
    let mut secrets = SecretPort::mounted(PositiveInteger::from_str("1").unwrap());
    let result = prepare_startup(&bytes, None, &release, &mut secrets);
    let error = match case.as_str() {
        "invalid_config" => Some(SnapshotError::InvalidConfig),
        "invalid_release" => Some(SnapshotError::ReleaseInvalid),
        "missing_secret" => Some(SnapshotError::SecretUnavailable),
        "valid" | "pilot" => None,
        _ => panic!("unknown startup fixture case"),
    };
    if let Some(expected) = error {
        assert!(
            matches!(result,Err(actual)if actual==expected),
            "startup stage classification"
        );
        assert!(matches!(
            SnapshotManager::new().load(),
            Err(SnapshotError::SnapshotUnavailable)
        ));
        return;
    }
    let prepared = result.unwrap();
    assert!(prepared.remaining_ports().len() == 8);
    assert!(
        prepared
            .remaining_ports()
            .iter()
            .all(|(_, state)| *state == PortState::Unavailable)
    );
    assert!(matches!(
        prepared.complete_startup(),
        Err(SnapshotError::DependencyUnavailable)
    ));
    let retained = Arc::clone(prepared.snapshot());
    assert!(format!("{retained:?}") == "ConfigSnapshot([redacted])");
    let manager = SnapshotManager::new();
    assert!(matches!(
        manager.activate_initial(prepared, &AuthorityPorts::unavailable()),
        Err(SnapshotError::AuthorityUnavailable)
    ));
    assert!(matches!(
        manager.load(),
        Err(SnapshotError::SnapshotUnavailable)
    ));
    assert!(retained.config().config_version() == effective(&bytes).config_version());
    // Public production ports never gain synthetic authority. The held immutable
    // preparation remains usable even though activation was refused.
    assert!(!retained.config().external_effects_enabled());
}
