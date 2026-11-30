use genezis_runtime::release_authorization::{TrustedIssuerRegistry, TrustedTime};
use genezis_runtime::release_integrity::{EntryKind, SnapshotEntry, verify_integrity};
use genezis_runtime::release_verification::{ExpectedSnapshot, verify_release};
use serde_json::{Value, json};
use std::io::{self, BufRead};
fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}
fn main() {
    for line in io::stdin().lock().lines() {
        let c: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let bodies: Vec<Vec<u8>> = c["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| unhex(e["bytes_hex"].as_str().unwrap()))
            .collect();
        let entries: Vec<SnapshotEntry<'_>> = c["entries"]
            .as_array()
            .unwrap()
            .iter()
            .zip(&bodies)
            .map(|(e, b)| SnapshotEntry {
                path: e["path"].as_str().unwrap(),
                bytes: b,
                kind: match e["kind"].as_str().unwrap() {
                    "File" => EntryKind::File,
                    "Symlink" => EntryKind::Symlink,
                    _ => EntryKind::Special,
                },
                migration_transactional: e["migration_transactional"].as_bool(),
            })
            .collect();
        let v = &c["expected"];
        let expected = ExpectedSnapshot {
            deployment_id: v["deployment_id"].as_str().unwrap(),
            channel: v["channel"].as_str().unwrap(),
            release_id: v["release_id"].as_str().unwrap(),
            source_commit: v["source_commit"].as_str().unwrap(),
            source_tree: v["source_tree"].as_str().unwrap(),
            from_schema: v["from_schema"].as_u64().unwrap(),
        };
        let registry =
            TrustedIssuerRegistry::from_trusted_json(c["registry"].as_str().unwrap().as_bytes())
                .unwrap();
        let integrity = verify_integrity(&entries, c["from_schema"].as_u64().unwrap());
        let combined = verify_release(
            &entries,
            c["authorization"].as_str().unwrap().as_bytes(),
            Some(&registry),
            Some(&expected),
            TrustedTime::KnownUtc(c["now"].as_str().unwrap()),
        );
        println!(
            "{}",
            json!({"id":c["id"],"integrity":integrity.is_ok(),"combined":combined.is_ok(),"integrity_error":integrity.err().map(|e|format!("{e:?}")),"combined_error":combined.err().map(|e|format!("{e:?}")),"expected_integrity":c["expected_integrity"],"expected_combined":c["expected_combined"]})
        );
    }
}
