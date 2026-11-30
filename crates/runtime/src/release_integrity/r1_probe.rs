// External synthetic probe only; not a runtime module or Cargo member.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{Signer, SigningKey};
use genezis_runtime::{
    release_authorization::{TrustedIssuerRegistry, TrustedTime},
    release_integrity::{EntryKind, SnapshotEntry, verify_integrity},
    release_verification::{ExpectedSnapshot, verify_release},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{env, fs};
fn sha(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn main() {
    let mode = env::args().nth(1).unwrap();
    let root = env::args()
        .nth(2)
        .expect("original DEV03 fixture directory");
    let read = |name: &str| fs::read(format!("{root}/{name}")).unwrap();
    let cases: Value = serde_json::from_slice(&read("cases.json")).unwrap();
    let base = &cases[0]["variants"][0];
    assert_eq!(base["id"], "P01_initial");
    let blob = |h: &str| read(&format!("blobs/{h}.bytes"));
    let key = SigningKey::from_bytes(
        &Sha256::digest(b"GENEZIS DEV03 S5 PUBLIC SYNTHETIC SEED NEVER TRUST").into(),
    );
    let registry = TrustedIssuerRegistry::from_trusted_json(&read("registry.json")).unwrap();
    let time = String::from_utf8(read("time.txt")).unwrap();
    let e = &base["expected"];
    let expected = ExpectedSnapshot {
        deployment_id: e["deployment_id"].as_str().unwrap(),
        channel: e["channel"].as_str().unwrap(),
        release_id: e["release_id"].as_str().unwrap(),
        source_commit: e["source_commit"].as_str().unwrap(),
        source_tree: e["source_tree"].as_str().unwrap(),
        from_schema: e["from_schema"].as_u64().unwrap(),
    };
    for (id, path, extra, want_manifest, want_auth) in [
        (
            "AUDIT_R1_ENV",
            "web/.env",
            b"SYNTHETIC_ONLY=1\n".as_slice(),
            "4fefde6baea3cb42541b53aed540ed4a43c1676c0fe574a09b4ad7ff73b0801c",
            "cd0fd22f8742a5479af8bf9f55e2d925387ab8de71b74228ce8e57d7daae7200",
        ),
        (
            "AUDIT_R1_NODE_MODULES",
            "web/node_modules/example.js",
            b"// SYNTHETIC ONLY\n".as_slice(),
            "71d72a95625c6181a2ad2fae9a9be21d279bea7787f22029cd7f9e6a408c950b",
            "deaaeb2287dc4f876277ba3ced35566b31e16686b732cd308b9cda6ae731c430",
        ),
    ] {
        let mut payloads: Vec<(String, Vec<u8>, Option<bool>)> = base["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| {
                (
                    x["path"].as_str().unwrap().to_owned(),
                    blob(x["blob"].as_str().unwrap()),
                    x["migration_transactional"].as_bool(),
                )
            })
            .collect();
        let mi = payloads.iter().position(|x| x.0 == "release.json").unwrap();
        let mut manifest: Value = serde_json::from_slice(&payloads[mi].1).unwrap();
        let rows = manifest["files"].as_array_mut().unwrap();
        rows.push(json!({"path":path,"bytes":extra.len(),"sha256":sha(extra)}));
        rows.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
        let canonical = serde_json_canonicalizer::to_vec(&manifest).unwrap();
        assert_eq!(sha(&canonical), want_manifest);
        payloads[mi].1 = canonical;
        payloads.push((path.into(), extra.to_vec(), None));
        let mut auth: Value =
            serde_json::from_slice(&blob(base["authorization_blob"].as_str().unwrap())).unwrap();
        auth.as_object_mut().unwrap().remove("signature");
        auth["authorization_id"] = json!(id);
        auth["release_manifest_sha256"] = json!(want_manifest);
        let signed = serde_json_canonicalizer::to_vec(&auth).unwrap();
        let sig = key.sign(&signed);
        key.verifying_key().verify_strict(&signed, &sig).unwrap();
        auth["signature"] = json!(URL_SAFE_NO_PAD.encode(sig.to_bytes()));
        let auth = serde_json_canonicalizer::to_vec(&auth).unwrap();
        assert_eq!(sha(&auth), want_auth);
        let entries: Vec<_> = payloads
            .iter()
            .map(|(p, b, t)| SnapshotEntry {
                path: p,
                bytes: b,
                kind: EntryKind::File,
                migration_transactional: *t,
            })
            .collect();
        let integrity = verify_integrity(&entries, 0);
        let combined = verify_release(
            &entries,
            &auth,
            Some(&registry),
            Some(&expected),
            TrustedTime::KnownUtc(time.trim()),
        );
        println!(
            "{id} integrity={} combined={} manifest={want_manifest} authorization={want_auth}",
            if integrity.is_ok() {
                "ACCEPT"
            } else {
                "REJECT"
            },
            if combined.is_ok() { "ACCEPT" } else { "REJECT" }
        );
        if mode == "baseline" {
            assert!(integrity.is_ok() && combined.is_ok());
        } else {
            assert_eq!(format!("{:?}", integrity.err().unwrap()), "ExcludedPath");
            assert_eq!(format!("{:?}", combined.err().unwrap()), "InvalidIntegrity");
        }
    }
}
