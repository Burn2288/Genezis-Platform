//! DEV14 single connected journey. Pending actual callable BYOB seam.
//! Scaffold is deliberately fail-closed; source alone claims no criterion PASS.
#![cfg(all(target_os = "linux", feature = "dev07-isolated-harness", debug_assertions))]

#[test]
#[ignore = "isolated TLS-PG runner; Chief stable candidate required"]
fn dev14_functional() {
    // Keep the accepted debug harness stack allowance when the async route is wired.
    std::thread::Builder::new()
        .name("dev14-functional".into())
        .stack_size(64 * 1024 * 1024)
        .spawn(|| {
            panic!("DEV14_NOT_WIRED: awaiting actual custody/resource/owner callable seam");
        })
        .expect("functional worker")
        .join()
        .expect("functional body");
}
