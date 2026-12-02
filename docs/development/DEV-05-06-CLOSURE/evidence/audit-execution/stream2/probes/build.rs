fn main() {
    let root = std::env::var("CROSS_X6_ROOT").unwrap();
    let source = std::path::Path::new(&root).join("crates/runtime/src/config_snapshot/cell.rs");
    let generated = format!("#[cfg(test)] #[path={:?}] mod cell;\n", source);
    std::fs::write(
        std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("cell_module.rs"),
        generated,
    )
    .unwrap();
    println!("cargo:rerun-if-env-changed=CROSS_X6_ROOT");
}
