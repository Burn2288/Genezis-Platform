//! External synthetic probe; no runtime hooks or candidate execution.
use genezis_runtime::release_authorization::{TrustedIssuerRegistry, TrustedTime};
use genezis_runtime::release_filesystem::{MigrationDeclaration, read_snapshot};
use genezis_runtime::release_filesystem_verification::verify_filesystem_release;
use genezis_runtime::release_verification::ExpectedSnapshot;
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{self, BufRead},
    os::fd::AsFd,
    path::PathBuf,
};
struct Tree(PathBuf);
impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn normal(path: &str) -> bool {
    !path.is_empty()
        && path
            .split('/')
            .all(|p| !p.is_empty() && p != "." && p != "..")
        && !path.starts_with('/')
}
fn main() {
    for (index, line) in io::stdin().lock().lines().enumerate() {
        let c: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let t = Tree(
            std::env::temp_dir().join(format!("genezis-dev04-r1-{}-{index}", std::process::id())),
        );
        fs::create_dir(&t.0).unwrap();
        for entry in c["entries"].as_array().unwrap() {
            let p = entry["path"].as_str().unwrap();
            assert!(normal(p));
            let path = t.0.join(p);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let hex = entry["bytes_hex"].as_str().unwrap();
            let bytes: Vec<u8> = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect();
            fs::write(path, bytes).unwrap();
        }
        for path in c["directories"].as_array().unwrap() {
            let path = path.as_str().unwrap();
            assert!(normal(path));
            fs::create_dir_all(t.0.join(path)).unwrap();
        }
        let declarations: Vec<MigrationDeclaration<'_>> = c["entries"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|e| {
                e["migration_transactional"]
                    .as_bool()
                    .map(|transactional| MigrationDeclaration {
                        path: e["path"].as_str().unwrap(),
                        transactional,
                    })
            })
            .collect();
        let e = &c["expected"];
        let context = ExpectedSnapshot {
            deployment_id: e["deployment_id"].as_str().unwrap(),
            channel: e["channel"].as_str().unwrap(),
            release_id: e["release_id"].as_str().unwrap(),
            source_commit: e["source_commit"].as_str().unwrap(),
            source_tree: e["source_tree"].as_str().unwrap(),
            from_schema: e["from_schema"].as_u64().unwrap(),
        };
        let registry =
            TrustedIssuerRegistry::from_trusted_json(c["registry"].as_str().unwrap().as_bytes())
                .unwrap();
        let root = File::open(&t.0).unwrap();
        let snapshot = read_snapshot(root.as_fd(), &declarations);
        let combined = verify_filesystem_release(
            root.as_fd(),
            &declarations,
            c["authorization"].as_str().unwrap().as_bytes(),
            Some(&registry),
            Some(&context),
            TrustedTime::KnownUtc(c["now"].as_str().unwrap()),
        );
        let entries = snapshot.as_ref().ok().map(|s| s.entries().len());
        println!(
            "{}",
            json!({"id":c["id"],"snapshot":snapshot.is_ok(),"combined":combined.is_ok(),"snapshot_error":snapshot.err().map(|e|format!("{e:?}")),"combined_error":combined.err().map(|e|format!("{e:?}")),"snapshot_entries":entries})
        );
    }
}
