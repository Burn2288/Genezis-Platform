use std::{env, fs, path::PathBuf};
fn main() {
    let x = env::var("X6_ROOT").unwrap();
    println!("cargo:rustc-env=X6_ROOT={x}");
    println!("cargo:rerun-if-env-changed=X6_ROOT");
    let mut s = String::from("pub use genezis_runtime::config_snapshot::SnapshotError;\n");
    for name in ["cell", "policy", "change", "lifecycle"] {
        s.push_str(&format!(
            "#[path={:?}] mod {name};\n",
            format!("{x}/crates/runtime/src/config_snapshot/{name}.rs")
        ));
    }
    s.push_str("pub use policy::FieldClass;\npub use cell::AuthorityPorts;\nuse change::classify_changes;\n");
    fs::write(
        PathBuf::from(env::var("OUT_DIR").unwrap()).join("snapshot_modules.rs"),
        s,
    )
    .unwrap();
}
