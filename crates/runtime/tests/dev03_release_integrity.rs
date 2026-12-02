//! Material synthetic files compiled into a flattened in-memory snapshot.
//! No OS release adapter, CLI verifier or SQL execution.
use genezis_contracts::release_manifest::{
    MigrationPlan, MigrationStep, ReleaseManifest, canonical_plan,
};
use genezis_runtime::release_authorization::{TrustedIssuerRegistry, TrustedTime};
use genezis_runtime::release_integrity::{EntryKind, SnapshotEntry, verify_integrity};
use genezis_runtime::release_verification::{ExpectedSnapshot, verify_release};
use serde_json::Value;

#[path = "../../../docs/development/DEV-03/fixtures/payloads.rs"]
mod payloads;
const CASES: &str = include_str!("../../../docs/development/DEV-03/fixtures/cases.json");
const REGISTRY: &[u8] = include_bytes!("../../../docs/development/DEV-03/fixtures/registry.json");
const TIME: &str = include_str!("../../../docs/development/DEV-03/fixtures/time.txt");
fn expected(v: &Value) -> ExpectedSnapshot<'_> {
    ExpectedSnapshot {
        deployment_id: v["deployment_id"].as_str().unwrap(),
        channel: v["channel"].as_str().unwrap(),
        release_id: v["release_id"].as_str().unwrap(),
        source_commit: v["source_commit"].as_str().unwrap(),
        source_tree: v["source_tree"].as_str().unwrap(),
        from_schema: v["from_schema"].as_u64().unwrap(),
    }
}
fn run(id: &str) {
    let data: Value = serde_json::from_str(CASES).unwrap();
    let case = data
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == id)
        .expect("pinned mandatory case");
    for (index, variant) in case["variants"].as_array().unwrap().iter().enumerate() {
        let entries: Vec<SnapshotEntry<'_>> = variant["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| SnapshotEntry {
                path: e["path"].as_str().unwrap(),
                bytes: payloads::get(e["blob"].as_str().unwrap()),
                kind: match e["kind"].as_str().unwrap() {
                    "File" => EntryKind::File,
                    "Symlink" => EntryKind::Symlink,
                    "Special" => EntryKind::Special,
                    _ => panic!("fixture kind"),
                },
                migration_transactional: e["migration_transactional"].as_bool(),
            })
            .collect();
        let integrity = verify_integrity(&entries, variant["from_schema"].as_u64().unwrap());
        assert_eq!(
            integrity.is_ok(),
            variant["integrity_accept"].as_bool().unwrap(),
            "integrity {id}/{index}"
        );
        if let Ok(facts) = integrity {
            let wanted = &variant["facts"];
            assert_eq!(facts.release_id(), wanted["release_id"].as_str().unwrap());
            assert_eq!(
                facts.source_commit(),
                wanted["source_commit"].as_str().unwrap()
            );
            assert_eq!(facts.source_tree(), wanted["source_tree"].as_str().unwrap());
            assert_eq!(
                facts.release_manifest_sha256(),
                wanted["release_manifest_sha256"].as_str().unwrap()
            );
            assert_eq!(
                facts.migration_plan_sha256(),
                wanted["migration_plan_sha256"].as_str().unwrap()
            );
            assert_eq!(
                facts.phase0_checksum(),
                wanted["phase0_checksum"].as_str().unwrap()
            );
            assert_eq!(
                facts.migration_target(),
                wanted["migration_target"].as_u64().unwrap()
            );
            let plan_raw = payloads::get(variant["canonical_plan_blob"].as_str().unwrap());
            let plan: Value = serde_json::from_slice(plan_raw).unwrap();
            let typed = MigrationPlan {
                version: plan["version"].as_u64().unwrap(),
                from_schema: plan["from_schema"].as_u64().unwrap(),
                migration_target: plan["migration_target"].as_u64().unwrap(),
                migrations: plan["migrations"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| MigrationStep {
                        sequence: s["sequence"].as_u64().unwrap(),
                        path: s["path"].as_str().unwrap().to_owned(),
                        sha256: s["sha256"].as_str().unwrap().to_owned(),
                        transactional: s["transactional"].as_bool().unwrap(),
                    })
                    .collect(),
            };
            match canonical_plan(&typed) {
                Ok(value) => assert_eq!(value, plan_raw),
                Err(_) => panic!("independent canonical plan {id}/{index}"),
            }
            let wire = entries
                .iter()
                .find(|e| e.path == "release.json")
                .unwrap()
                .bytes;
            match ReleaseManifest::parse(wire) {
                Ok(manifest) => assert_eq!(
                    manifest.canonical_bytes(),
                    payloads::get(variant["canonical_manifest_blob"].as_str().unwrap())
                ),
                Err(_) => panic!("selected manifest {id}/{index}"),
            }
        }
        let registry = match TrustedIssuerRegistry::from_trusted_json(REGISTRY) {
            Ok(r) => r,
            Err(_) => panic!("synthetic trusted registry"),
        };
        let context = expected(&variant["expected"]);
        let authorization = payloads::get(variant["authorization_blob"].as_str().unwrap());
        let verified = verify_release(
            &entries,
            authorization,
            Some(&registry),
            Some(&context),
            TrustedTime::KnownUtc(TIME),
        );
        assert_eq!(
            verified.is_ok(),
            variant["release_accept"].as_bool().unwrap(),
            "release {id}/{index}"
        );
    }
}
macro_rules! snapshot_case {
    ($name:ident, $id:literal) => {
        #[test]
        fn $name() {
            run($id);
        }
    };
}
snapshot_case!(dev03_p01_initial, "P01_initial");
snapshot_case!(dev03_p02_upgrade, "P02_upgrade");
snapshot_case!(dev03_p03_noop, "P03_noop");
snapshot_case!(dev03_p04_wire, "P04_wire");
snapshot_case!(dev03_p05_utf8_sort, "P05_UTF8_sort");
snapshot_case!(dev03_p06_integer_spellings, "P06_integer_spellings");
snapshot_case!(dev03_n01_missing, "N01_missing");
snapshot_case!(dev03_n02_missing, "N02_missing");
snapshot_case!(dev03_n03_missing, "N03_missing");
snapshot_case!(dev03_n04_missing, "N04_missing");
snapshot_case!(dev03_n05_missing, "N05_missing");
snapshot_case!(dev03_n06_missing, "N06_missing");
snapshot_case!(dev03_n07_missing, "N07_missing");
snapshot_case!(dev03_n08_missing, "N08_missing");
snapshot_case!(dev03_n09_payload_hash, "N09_payload_hash");
snapshot_case!(dev03_n10_payload_bytes, "N10_payload_bytes");
snapshot_case!(dev03_n11_extra_payload, "N11_extra_payload");
snapshot_case!(dev03_n12_missing_listed, "N12_missing_listed");
snapshot_case!(dev03_n13_vendor_digest, "N13_vendor_digest");
snapshot_case!(dev03_n14_asset_digest, "N14_asset_digest");
snapshot_case!(dev03_n15_phase0_double_binding, "N15_phase0_double_binding");
snapshot_case!(dev03_n16_manifest_closed, "N16_manifest_closed");
snapshot_case!(dev03_n17_schema_order, "N17_schema_order");
snapshot_case!(dev03_n18_unsafe_paths, "N18_unsafe_paths");
snapshot_case!(
    dev03_n19_duplicate_snapshot_path,
    "N19_duplicate_snapshot_path"
);
snapshot_case!(dev03_n20_prefix_collision, "N20_prefix_collision");
snapshot_case!(dev03_n21_symlink, "N21_symlink");
snapshot_case!(dev03_n22_special, "N22_special");
snapshot_case!(dev03_n23_gap, "N23_gap");
snapshot_case!(dev03_n24_duplicate_sequence, "N24_duplicate_sequence");
snapshot_case!(dev03_n25_above_target, "N25_above_target");
snapshot_case!(
    dev03_n26_transactional_metadata,
    "N26_transactional_metadata"
);
snapshot_case!(
    dev03_n27_signed_wrong_order_plan,
    "N27_signed_wrong_order_plan"
);
snapshot_case!(dev03_n28_invalid_from, "N28_invalid_from");
snapshot_case!(dev03_n29_expected_snapshot, "N29_expected_snapshot");
snapshot_case!(
    dev03_n30_selected_first_signed_mismatch,
    "N30_selected_first_signed_mismatch"
);

#[test]
fn dev03_manifest_numeric_contract_is_not_blanket_u64_or_safe_integer() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../docs/development/DEV-03/fixtures/manifest_numbers.json"
    ))
    .unwrap();
    for case in data.as_array().unwrap() {
        let parsed = ReleaseManifest::parse(payloads::get(case["blob"].as_str().unwrap()));
        assert_eq!(
            parsed.is_ok(),
            case["should_parse"].as_bool().unwrap(),
            "manifest numeric {}",
            case["token"]
        );
    }
}
