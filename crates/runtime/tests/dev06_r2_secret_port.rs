//! A2-02 production-API acceptance entry. S5 owns isolated provisioning/strace.
//! No synthetic ports, production clock override, secret output or mutable mount.
#![cfg(target_os = "linux")]
use genezis_contracts::PositiveInteger;
use genezis_runtime::{
    config_snapshot::{
        AuthorityPorts, PortState, ReleasePort, SecretPort, SnapshotError, SnapshotManager,
        StartupPreparation, prepare_startup,
    },
    effective_config::{DependencyReference, Field, load_effective},
};
use serde_json::Value;
use std::{
    path::Path,
    str::FromStr,
    time::{Duration, Instant},
};

const ROOT_A: &str = "/run/genezis-r2/secrets-a";
const ROOT_B: &str = "/run/genezis-r2/secrets-b";
const ORDINARY_1: &str = "file:///R2_ordinary?version=1";
const ORDINARY_2: &str = "file:///R2_ordinary?version=2";
const RECOVERY_1: &str = "file:///profiles/R2_recovery?version=1";
const RECOVERY_2: &str = "file:///profiles/R2_recovery?version=2";
fn epoch(n: &str) -> PositiveInteger {
    PositiveInteger::from_str(n).unwrap()
}
fn phase(id: &str) {
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("trace timestamp")
        .as_nanos();
    eprintln!("R2_SECRET_PORT_PHASE={id} unix_ns={timestamp}");
}
fn wire(v: &Value) -> Vec<u8> {
    serde_json::to_vec(v).expect("fixed fixture serialization")
}
fn prepare(
    v: &Value,
    release: &ReleasePort<'_>,
    port: &mut SecretPort,
) -> Result<StartupPreparation, SnapshotError> {
    prepare_startup(&wire(v), None, release, port)
}
fn no_ready(prepared: &StartupPreparation) {
    assert!(
        prepared
            .remaining_ports()
            .iter()
            .all(|(_, p)| *p == PortState::Unavailable),
        "unavailable dependencies"
    );
    assert!(
        matches!(
            prepared.complete_startup(),
            Err(SnapshotError::DependencyUnavailable)
        ),
        "no READY admission"
    );
    assert!(
        format!("{:?}", prepared.snapshot()) == "ConfigSnapshot([redacted])",
        "snapshot diagnostics redacted"
    );
}
fn root_rejected(v: &Value, release: &ReleasePort<'_>, port: &mut SecretPort) {
    assert!(
        matches!(
            prepare(v, release, port),
            Err(SnapshotError::SecretUnavailable)
        ),
        "root change must fail closed at secret stage"
    );
}
fn reject_retired(port: &mut SecretPort, current: &PositiveInteger, retired: &PositiveInteger) {
    assert!(
        matches!(
            port.revoke(current, retired.clone()),
            Err(SnapshotError::SecretUnavailable)
        ),
        "retired authority cannot reactivate"
    );
}

/// Operator contract (full details in S3 evidence FIXTURE_REQUIREMENTS.md):
/// - /inputs/config.json valid and deployment-bound to actual protected context;
/// - actual installed authorization /inputs/authorization.json, immutable registry
///   /etc/genezis/release-trust/registry.json, full fresh UTC window >90s;
/// - A and B independently mounted readonly; UID10001 exact0600 regular files;
/// - each root supplies every configured dependency plus ordinary versions1/2,
///   nested recovery versions1/2; R2_absent_required/1 absent in B;
/// - S5 phase-delimited syscall checks mandatory: no B selection/open at T02/T04,
///   cache-hit phases no A secret data reopen, expiry phase does reopen, and
///   ordinary/recovery version2 paths selected in corresponding phases.
/// Trace open/openat/openat2/fstat/fstatfs without read/write payload buffers.
#[test]
#[ignore = "requires real installed release custody, readonly A/B UID10001 fixtures and phase-delimited syscall qualification"]
fn dev06_r2_a2_02_t01_t08_real_mounted_secret_port() {
    phase("PREFLIGHT");
    let mut a: Value = serde_json::from_slice(
        &std::fs::read("/inputs/config.json").expect("provisioned config input"),
    )
    .expect("provisioned JSON");
    a["config_version"] = 1.into();
    a["secrets_root"] = ROOT_A.into();
    a["database_ref"] = ORDINARY_1.into();
    a["recovery_profile_ref"] = RECOVERY_1.into();
    a["recovery_policy_ref"] = RECOVERY_1.into();
    let mut b = a.clone();
    b["secrets_root"] = ROOT_B.into();
    let mut b_missing = b.clone();
    b_missing["database_ref"] = "file:///R2_absent_required?version=1".into();
    for input in [&a, &b, &b_missing] {
        let c = load_effective(wire(input).as_slice(), None)
            .expect("individually schema-valid configuration");
        assert!(
            matches!(
                c.dependency_ref(Field::DatabaseRef),
                Some(DependencyReference::Secret(_))
            ),
            "ordinary typed dependency"
        );
        assert!(
            matches!(
                c.dependency_ref(Field::RecoveryProfileRef),
                Some(DependencyReference::Recovery(_))
            ),
            "recovery typed dependency"
        );
    }
    for root in [ROOT_A, ROOT_B] {
        let fs = rustix::fs::statvfs(root).expect("operator-mounted root");
        assert!(
            fs.f_flag.contains(rustix::fs::StatVfsMountFlags::RDONLY),
            "readonly isolated custody required"
        );
    }
    let release = ReleasePort::Installed {
        authorization: Path::new("/inputs/authorization.json"),
        release_trust: Path::new("/etc/genezis/release-trust/registry.json"),
    };
    let e1 = epoch("1");
    let e2 = epoch("2");
    let e3 = epoch("3");
    let mut port = SecretPort::mounted(e1.clone());
    // Independent production preflight proves B is physically valid and the
    // additional missing-key variant really fails. B opens are allowed ONLY in
    // these preflight phases, not the later existing-port T02/T04 phases.
    phase("PREFLIGHT_B_VALID");
    let mut b_control = SecretPort::mounted(e1.clone());
    no_ready(&prepare(&b, &release, &mut b_control).expect("independent B fixture valid"));
    phase("PREFLIGHT_B_MISSING");
    assert!(
        matches!(
            prepare(&b_missing, &release, &mut b_control),
            Err(SnapshotError::SecretUnavailable)
        ),
        "independent missing-key variant verified"
    );
    phase("PREFLIGHT_END");
    let manager = SnapshotManager::new();

    phase("T01_A_E1_RESOLVE");
    let initial = prepare(&a, &release, &mut port).expect("A/E1 production preparation");
    no_ready(&initial);
    phase("T01_REVOKE_1_TO_2");
    assert!(
        port.revoke(&e1, e2.clone()).is_ok(),
        "explicit authority advance"
    );
    reject_retired(&mut port, &e2, &e1);

    phase("T02_B_VALID_BEGIN");
    root_rejected(&b, &release, &mut port);
    phase("T02_B_VALID_END");
    phase("T03_OLD_EPOCH_AFTER_B");
    reject_retired(&mut port, &e2, &e1);
    assert!(
        port.revoke(&e1, e3.clone()).is_err(),
        "current epoch is not retired E1"
    );

    phase("T04_B_MISSING_BEGIN");
    root_rejected(&b_missing, &release, &mut port);
    phase("T04_B_MISSING_END");
    reject_retired(&mut port, &e2, &e1);
    assert!(
        port.revoke(&e1, e3.clone()).is_err(),
        "failed prepare cannot alter epoch"
    );

    phase("T05_A_E2_RESOLVE");
    let retained =
        prepare(&a, &release, &mut port).expect("A/E2 remains usable after both failed B attempts");
    no_ready(&retained);
    phase("T06_CACHE_INITIAL");
    no_ready(&prepare(&a, &release, &mut port).expect("same root reuses resolver"));
    let start = Instant::now();
    std::thread::sleep(Duration::from_secs(31));
    phase("T06_CACHE_HIT_BEGIN");
    no_ready(&prepare(&a, &release, &mut port).expect("cache hit before original TTL"));
    phase("T06_CACHE_HIT_END");
    std::thread::sleep(Duration::from_secs(61).saturating_sub(start.elapsed()));
    assert!(
        start.elapsed() >= Duration::from_secs(60),
        "real monotonic TTL elapsed"
    );
    phase("T06_CACHE_EXPIRED_BEGIN");
    no_ready(&prepare(&a, &release, &mut port).expect("cache reload after original TTL"));
    phase("T06_CACHE_EXPIRED_END");

    let mut v2 = a.clone();
    v2["database_ref"] = ORDINARY_2.into();
    phase("T06_ORDINARY_VERSION_2");
    no_ready(&prepare(&v2, &release, &mut port).expect("ordinary independent immutable version"));
    let mut recovery2 = a.clone();
    recovery2["recovery_profile_ref"] = RECOVERY_2.into();
    recovery2["recovery_policy_ref"] = RECOVERY_2.into();
    phase("T07_RECOVERY_VERSION_2");
    no_ready(
        &prepare(&recovery2, &release, &mut port).expect("recovery independent immutable version"),
    );
    phase("T07_VERSION_1_CACHE_ISOLATION");
    no_ready(&prepare(&a, &release, &mut port).expect("version1 entries remain separate"));
    reject_retired(&mut port, &e2, &e1);
    assert!(
        port.revoke(&e2, e3.clone()).is_ok(),
        "E2 remains current after all failed operations"
    );
    reject_retired(&mut port, &e3, &e1);
    reject_retired(&mut port, &e3, &e2);
    phase("T07_E3_REVOKE_RELOAD_BOTH_TYPES");
    no_ready(
        &prepare(&a, &release, &mut port)
            .expect("current epoch resolves both ordinary and recovery after eviction"),
    );

    phase("T08_NO_PUBLICATION");
    let mut static_b = b.clone();
    static_b["config_version"] = 2.into();
    let static_b = load_effective(wire(&static_b).as_slice(), None)
        .expect("valid higher-version static candidate");
    assert!(
        matches!(
            genezis_runtime::config_snapshot::classify_changes(
                initial.snapshot().config(),
                &static_b
            ),
            Err(SnapshotError::RestartRequired)
        ),
        "STATIC root cannot be hot published"
    );
    assert!(
        matches!(
            manager.activate_initial(retained, &AuthorityPorts::unavailable()),
            Err(SnapshotError::AuthorityUnavailable)
        ),
        "no fake CAS/audit authority"
    );
    assert!(
        matches!(manager.load(), Err(SnapshotError::SnapshotUnavailable)),
        "no snapshot was published"
    );
    phase("COMPLETE_A2_02_T01_T08");
}
