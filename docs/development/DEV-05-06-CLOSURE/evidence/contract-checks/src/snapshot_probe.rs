use super::{base, integer, wire};
use lifecycle::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
fn prepare(v: &serde_json::Value) -> StartupPreparation {
    prepare_startup(
        &wire(v),
        None,
        &ReleasePort::Synthetic(true),
        &mut SecretPort::synthetic(true),
    )
    .unwrap()
}
#[test]
fn probe_snapshot_failure_preserves_previous_and_no_fake_ready() {
    let v = base();
    let manager = SnapshotManager::new();
    let unavailable = AuthorityPorts::unavailable();
    assert!(matches!(
        manager.activate_initial(prepare(&v), &unavailable),
        Err(SnapshotError::AuthorityUnavailable)
    ));
    assert!(manager.load().is_err());
    let synthetic = AuthorityPorts::synthetic();
    manager.activate_initial(prepare(&v), &synthetic).unwrap();
    let original = manager.load().unwrap();
    let mut next = v.clone();
    next["config_version"] = serde_json::json!(2);
    next["worker_concurrency"] = serde_json::json!(7);
    assert_eq!(
        manager.reload(prepare(&next), &unavailable),
        Err(SnapshotError::AuthorityUnavailable)
    );
    assert!(Arc::ptr_eq(&manager.load().unwrap(), &original));
    let mut bad = next.clone();
    bad["secrets_root"] = serde_json::json!("/changed");
    assert_eq!(
        manager.reload(prepare(&bad), &synthetic),
        Err(SnapshotError::RestartRequired)
    );
    assert!(Arc::ptr_eq(&manager.load().unwrap(), &original));
    assert!(matches!(
        prepare_startup(
            &wire(&next),
            None,
            &ReleasePort::Synthetic(true),
            &mut SecretPort::unavailable()
        ),
        Err(SnapshotError::SecretUnavailable)
    ));
    let p = prepare(&next);
    assert!(
        p.remaining_ports()
            .iter()
            .all(|(_, s)| *s == PortState::Unavailable)
    );
    assert!(
        p.remaining_ports()
            .iter()
            .any(|(d, _)| *d == Dependency::AuthoritativeCas)
    );
    assert!(
        p.remaining_ports()
            .iter()
            .any(|(d, _)| *d == Dependency::MandatoryAudit)
    );
    assert_eq!(
        p.complete_startup(),
        Err(SnapshotError::DependencyUnavailable)
    );
    manager.reload(p, &synthetic).unwrap();
    assert_eq!(manager.load().unwrap().config().worker_concurrency(), 7);
    assert_ne!(original.config().worker_concurrency(), 7);
    assert!(!format!("{:?}", manager.load().unwrap()).contains("file:///"));
}
#[test]
fn probe_exact_increasing_version_and_effective_noop() {
    let a = super::with_version("18446744073709551616");
    let b = super::with_version("18446744073709551617");
    let old = super::effective_config::load_effective(a.as_slice(), None).unwrap();
    let new = super::effective_config::load_effective(b.as_slice(), None).unwrap();
    assert!(classify_changes(&old, &new).unwrap().fields().is_empty());
    assert_eq!(
        classify_changes(&new, &old).unwrap_err(),
        SnapshotError::VersionNotIncreasing
    );
    let eq = super::effective_config::load_effective(
        super::with_version("184467440737095516160e-1").as_slice(),
        None,
    )
    .unwrap();
    assert_eq!(
        classify_changes(&old, &eq).unwrap_err(),
        SnapshotError::VersionNotIncreasing
    );
    assert!(integer("1e100000000000000000001") > integer("9e100000000000000000000"));
}
#[test]
fn probe_atomic_publication_and_stale_writer_rejection() {
    let cell = Arc::new(cell::SnapshotCell::new());
    let original = Arc::new((0usize, 0usize ^ 0x55aa));
    cell.initialize(original.clone(), &AuthorityPorts::synthetic())
        .unwrap();
    let done = Arc::new(AtomicBool::new(false));
    let readers: Vec<_> = (0..4)
        .map(|_| {
            let c = cell.clone();
            let d = done.clone();
            std::thread::spawn(move || {
                let mut n = 0;
                while !d.load(Ordering::Acquire) || n < 2000 {
                    let v = c.load().unwrap();
                    assert_eq!(v.1, v.0 ^ 0x55aa);
                    n += 1;
                }
            })
        })
        .collect();
    for n in 1..=500 {
        let prior = cell.load().unwrap();
        let candidate = Arc::new((n, n ^ 0x55aa));
        cell.replace(&prior, candidate, &AuthorityPorts::synthetic())
            .unwrap();
    }
    done.store(true, Ordering::Release);
    for r in readers {
        r.join().unwrap();
    }
    assert_eq!(*original, (0, 0x55aa));
    assert!(matches!(
        cell.replace(
            &original,
            Arc::new((501, 501 ^ 0x55aa)),
            &AuthorityPorts::synthetic()
        ),
        Err(cell::CellError::Stale)
    ));
}
