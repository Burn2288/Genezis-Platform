use genezis_runtime::{
    release_authorization::{TrustedIssuerRegistry, TrustedTime},
    release_filesystem::{MigrationDeclaration, read_snapshot},
    release_filesystem_verification::verify_filesystem_release,
    release_verification::ExpectedSnapshot,
};
use serde_json::Value;
use std::{env, fs, os::fd::AsFd, path::PathBuf};
fn main() {
    let args: Vec<_> = env::args().collect();
    let mode = &args[1];
    let fixtures = PathBuf::from(&args[2]);
    let data: Value =
        serde_json::from_slice(&fs::read(fixtures.join("cases.json")).unwrap()).unwrap();
    let v = &data[0]["variants"][0];
    assert_eq!(v["id"], "P01_initial");
    let blob = |id: &str| fs::read(fixtures.join(format!("blobs/{id}.bytes"))).unwrap();
    let auth = blob(v["authorization_blob"].as_str().unwrap());
    let reg = TrustedIssuerRegistry::from_trusted_json(
        &fs::read(fixtures.join("registry.json")).unwrap(),
    )
    .unwrap();
    let now = fs::read_to_string(fixtures.join("time.txt")).unwrap();
    let e = &v["expected"];
    let expected = ExpectedSnapshot {
        deployment_id: e["deployment_id"].as_str().unwrap(),
        channel: e["channel"].as_str().unwrap(),
        release_id: e["release_id"].as_str().unwrap(),
        source_commit: e["source_commit"].as_str().unwrap(),
        source_tree: e["source_tree"].as_str().unwrap(),
        from_schema: e["from_schema"].as_u64().unwrap(),
    };
    let declarations: Vec<_> = v["entries"]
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
    let cases = [
        ("positive_initial", None, false),
        ("audit_empty_node_modules", Some("web/node_modules"), true),
        ("empty_env", Some("web/.env"), true),
        ("empty_fixtures", Some("web/fixtures"), true),
        ("empty_credentials", Some("web/credentials"), true),
        (
            "nested_empty_reserved_tree",
            Some("web/deep/node_modules/empty/deeper"),
            true,
        ),
        ("empty_similar", Some("web/node_modules-guide.js"), false),
        ("unrelated_empty", Some("unrelated/empty/deeper"), false),
    ];
    for (i, (id, extra, excluded)) in cases.iter().enumerate() {
        let root =
            env::temp_dir().join(format!("genezis-dev04-r1-probe-{}-{i}", std::process::id()));
        fs::create_dir(&root).unwrap();
        for item in v["entries"].as_array().unwrap() {
            let path = root.join(item["path"].as_str().unwrap());
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, blob(item["blob"].as_str().unwrap())).unwrap();
        }
        if let Some(extra) = extra {
            fs::create_dir_all(root.join(extra)).unwrap();
        }
        let fd = fs::File::open(&root).unwrap();
        let read = read_snapshot(fd.as_fd(), &declarations);
        let result = verify_filesystem_release(
            fd.as_fd(),
            &declarations,
            &auth,
            Some(&reg),
            Some(&expected),
            TrustedTime::KnownUtc(now.trim()),
        );
        println!(
            "{id} read={} combined={}",
            if read.is_ok() { "ACCEPT" } else { "REJECT" },
            if result.is_ok() { "ACCEPT" } else { "REJECT" }
        );
        if mode == "baseline" || !*excluded {
            assert!(read.is_ok() && result.is_ok());
            assert_eq!(
                read.unwrap().entries().len(),
                v["entries"].as_array().unwrap().len()
            );
        } else {
            assert!(read.is_err());
            assert_eq!(format!("{:?}", result.err().unwrap()), "InvalidFilesystem");
        }
        fs::remove_dir_all(root).unwrap();
    }
}
