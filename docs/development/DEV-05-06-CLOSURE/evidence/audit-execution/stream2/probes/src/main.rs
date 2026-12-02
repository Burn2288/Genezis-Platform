use genezis_runtime::{
    release_filesystem::read_snapshot,
    secret_resolver::{SecretError, SecretRef, SecretResolver},
};
use std::{
    fs::{self, File},
    os::fd::{AsFd, AsRawFd},
    path::Path,
    time::{Duration, Instant},
};
fn epoch(n: u64) -> genezis_contracts::PositiveInteger {
    n.to_string().parse().unwrap()
}
fn report(id: &str) {
    println!("{{\"id\":\"{id}\",\"observed\":\"MATCH\"}}");
}
fn fd_pin() {
    let caller = File::open("/data/secrets/a").unwrap();
    let number = caller.as_raw_fd();
    let mut resolver = SecretResolver::new(caller.as_fd(), epoch(1)).unwrap();
    drop(caller);
    let substitute = File::open("/data/secrets/b").unwrap();
    assert!(
        number == substitute.as_raw_fd(),
        "FD reuse control unavailable"
    );
    let reference = SecretRef::parse("file:///key?version=1").unwrap();
    let value = resolver.resolve(&reference, &epoch(1)).unwrap();
    let original_only = value.expose(|value| value == "CROSS_S2_PRIVATE_ALPHA");
    assert!(original_only, "FD alias selected wrong root");
    report("R01_caller_fd_close_reuse_keeps_original_root");
    assert!(
        SecretResolver::new(
            File::open("/data/secrets/a/key/1").unwrap().as_fd(),
            epoch(1)
        )
        .is_err(),
        "regular root accepted"
    );
    report("R02_regular_fd_is_not_directory_root");
}
fn epochs() {
    let mut resolver = SecretResolver::open(Path::new("/data/secrets/a"), epoch(1)).unwrap();
    let reference = SecretRef::parse("file:///key?version=1").unwrap();
    let mut current = 1;
    for next in 2..=65 {
        resolver.resolve(&reference, &epoch(current)).unwrap();
        assert!(
            resolver.revoke(&epoch(999), epoch(next)).is_err(),
            "wrong expected epoch accepted"
        );
        assert!(
            resolver.revoke(&epoch(current), epoch(current)).is_err(),
            "same epoch accepted"
        );
        resolver.resolve(&reference, &epoch(current)).unwrap();
        resolver.revoke(&epoch(current), epoch(next)).unwrap();
        for retired in 1..next {
            assert!(
                matches!(
                    resolver.resolve(&reference, &epoch(retired)),
                    Err(SecretError::Authority)
                ),
                "retired resolve accepted"
            );
            assert!(
                matches!(
                    resolver.revoke(&epoch(next), epoch(retired)),
                    Err(SecretError::Authority)
                ),
                "retired reactivation accepted"
            );
        }
        resolver.resolve(&reference, &epoch(next)).unwrap();
        current = next;
    }
    report("R03_64_transitions_all_retired_epochs_and_failed_revoke_atomicity");
}
fn negative_cache() {
    let mut resolver = SecretResolver::open(Path::new("/data/secrets/error"), epoch(1)).unwrap();
    let reference = SecretRef::parse("file:///key?version=1").unwrap();
    assert!(
        matches!(
            resolver.resolve(&reference, &epoch(1)),
            Err(SecretError::InvalidValue)
        ),
        "invalid UTF8 was accepted"
    );
    fs::write("/control/ready", b"ready").unwrap(); // Test-only IPC, not product secret writes.
    let start = Instant::now();
    while !Path::new("/control/go").exists() {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "writer coordination unavailable"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let value = resolver.resolve(&reference, &epoch(1)).unwrap();
    let recovered = value.expose(|value| value == "CROSS_S2_PRIVATE_REPAIRED");
    assert!(recovered, "corrected read remained poisoned");
    report("R04_invalid_utf8_failure_is_not_negatively_cached");
}
fn filesystem() {
    let caller = File::open("/data/payload").unwrap();
    // Deliberately consume the caller's directory file-description offset.
    let mut storage = Vec::<u8>::with_capacity(8192);
    let borrowed = unsafe { rustix::fd::BorrowedFd::borrow_raw(caller.as_raw_fd()) };
    let mut directory = rustix::fs::RawDir::new(borrowed, storage.spare_capacity_mut());
    while let Some(entry) = directory.next() {
        entry.unwrap();
    }
    drop(directory);
    for _ in 0..2 {
        let snapshot = read_snapshot(caller.as_fd(), &[]).unwrap();
        let entries = snapshot.entries();
        assert!(entries.len() == 2, "caller offset contaminated traversal");
        assert!(
            entries.iter().map(|e| e.path).collect::<Vec<_>>() == ["alpha", "nested/beta"],
            "snapshot entries changed"
        );
    }
    report("F01_exhausted_directory_cursor_does_not_contaminate_two_reads");
    let bad = File::open("/data/bad-payload").unwrap();
    let count = || fs::read_dir("/proc/self/fd").unwrap().count();
    let before = count();
    for _ in 0..256 {
        assert!(
            read_snapshot(bad.as_fd(), &[]).is_err(),
            "symlink unexpectedly accepted"
        );
    }
    assert!(count() == before, "failed snapshot leaked descriptors");
    report("F02_256_failed_traversals_do_not_leak_fds");
}
include!(concat!(env!("OUT_DIR"), "/cell_module.rs"));
#[cfg(test)]
mod snapshot_cross;
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("fd") => fd_pin(),
        Some("epochs") => epochs(),
        Some("negative-cache") => negative_cache(),
        Some("filesystem") => filesystem(),
        _ => panic!("fixed probe mode required"),
    }
}
