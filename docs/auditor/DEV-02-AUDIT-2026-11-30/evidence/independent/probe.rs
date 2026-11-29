// Independent auditor harness: links the unmodified X2 release rlib.
// All input documents, contexts and keys in this harness are synthetic.
use genezis_runtime::release_authorization::{verify, ExpectedRelease, TrustedIssuerRegistry, TrustedTime};
use serde_json::{json, Value};
use std::io::{self, BufRead};

fn context(v: &Value) -> ExpectedRelease<'_> {
    ExpectedRelease {
        deployment_id: v["deployment_id"].as_str().unwrap(),
        channel: v["channel"].as_str().unwrap(),
        release_id: v["release_id"].as_str().unwrap(),
        source_commit: v["source_commit"].as_str().unwrap(),
        source_tree: v["source_tree"].as_str().unwrap(),
        release_manifest_sha256: v["release_manifest_sha256"].as_str().unwrap(),
        migration_plan_sha256: v["migration_plan_sha256"].as_str().unwrap(),
        phase0_checksum: v["phase0_checksum"].as_str().unwrap(),
        migration_from: v["migration_from"].as_u64().unwrap(),
        migration_target: v["migration_target"].as_u64().unwrap(),
    }
}

fn run(c: &Value) -> String {
    let registry = match c["registry"].as_str() {
        None => None,
        Some(s) => match TrustedIssuerRegistry::from_trusted_json(s.as_bytes()) {
            Ok(r) => Some(r),
            Err(e) => return format!("{e:?}"),
        },
    };
    let expected = if c["expected"].is_null() { None } else { Some(context(&c["expected"])) };
    let now = c["now"].as_str().map_or(TrustedTime::Uncertain, TrustedTime::KnownUtc);
    match verify(c["document"].as_str().unwrap().as_bytes(), registry.as_ref(), expected.as_ref(), now) {
        Ok(value) => {
            assert_eq!(format!("{value:?}"), "VerifiedReleaseAuthorization { _private: () }");
            "ACCEPT".to_owned()
        }
        Err(e) => {
            assert!(!format!("{e:?}{e}").contains("AUDITOR_PRIVATE_SENTINEL"));
            format!("{e:?}")
        }
    }
}

fn main() {
    for line in io::stdin().lock().lines() {
        let c: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let actual = run(&c);
        let expected = c["expect"].as_str().unwrap();
        let matched = if expected == "REJECT" {actual != "ACCEPT"} else {actual == expected};
        println!("{}", json!({"id":c["id"],"group":c["group"],"expected":expected,"actual":actual,"matched":matched}));
    }
}
