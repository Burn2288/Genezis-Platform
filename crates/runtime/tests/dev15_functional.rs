//! DEV15 preparation: accepted owner helpers; lifecycle body deliberately NOT_WIRED.
#![allow(dead_code, unused_imports)]
#![cfg(all(
    target_os = "linux",
    feature = "dev07-isolated-harness",
    debug_assertions
))]
use genezis_runtime::byob::{custody::FixtureBot, demo::DemoApp};
use serde_json::{Value, json};
use std::path::Path;
fn ok<T>(r: Result<T, &'static str>) -> T {
    r.unwrap_or_else(|e| panic!("fixture route: {e}"))
}
fn detail(v: Value, observations: &mut Vec<u8>) -> Value {
    observations.extend(serde_json::to_vec(&v).expect("safe response"));
    assert!(
        v["status"] != "DENIED" && v["status"] != "COMMIT_OUTCOME_UNAVAILABLE",
        "actual route refused"
    );
    assert!(v["result"]["detail"].is_object(), "actual result detail");
    v["result"]["detail"].clone()
}
fn text(v: &Value, k: &str) -> String {
    v[k].as_str().expect("actual result selector").into()
}
async fn project(a: &mut DemoApp, s: usize, c: Value, o: &mut Vec<u8>) -> Value {
    detail(ok(a.project(s, c).await), o)
}
async fn call(a: &DemoApp, s: usize, c: Value, o: &mut Vec<u8>) -> Value {
    detail(ok(a.call(s, c).await), o)
}
struct Owner {
    slot: usize,
    project: String,
    factor: String,
    credential: String,
}
async fn owner(a: &mut DemoApp, s: usize, control: &str, o: &mut Vec<u8>) -> Owner {
    let p = project(
        a,
        s,
        json!({"kind":"create","name":format!("DEV15 synthetic project {s}")}),
        o,
    )
    .await;
    assert_eq!(p["state"], "STAGED");
    let id = text(&p, "project_id");
    detail(
        ok(
            a.project_with_peer(3, json!({"kind":"review_first","project_id":id}), Some(s))
                .await,
        ),
        o,
    );
    let start = project(a, s, json!({"kind":"begin_first","project_id":id}), o).await;
    let enrollment = text(&start, "enrollment");
    let credential = format!("dev15-synthetic-owner-{s}");
    let f=project(a,s,json!({"kind":"complete_factor","enrollment":enrollment,"challenge":start["challenge"],"credential":credential}),o).await;
    let factor = text(&f, "factor");
    let prep = project(
        a,
        s,
        json!({"kind":"prepare_owner","project_id":id,"enrollment":enrollment}),
        o,
    )
    .await;
    let proof=project(a,s,json!({"kind":"prove_owner","project_id":id,"enrollment":enrollment,"challenge":prep["challenge"],"factor":factor,"credential":credential}),o).await;
    project(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev15-synthetic-control"}),o).await;
    let raw=ok(a.project(s,json!({"kind":"activate_owner","project_id":id,"enrollment":enrollment,"proof":proof["proof"],"approval":prep["approval"]})).await);
    assert_eq!(raw["private_cookie_rotated"], true);
    let active = detail(raw, o);
    assert_eq!(active["status"], "ACTIVE");
    let status = project(a, s, json!({"kind":"status"}), o).await;
    assert_eq!(status["tenant_id"], id);
    Owner {
        slot: s,
        project: id,
        factor,
        credential,
    }
}
async fn protected(
    a: &DemoApp,
    w: &Owner,
    control: &str,
    command: Value,
    intake: bool,
    o: &mut Vec<u8>,
) -> Value {
    let prep = call(a, w.slot, command, o).await;
    let proof=call(a,w.slot,json!({"kind":"prove","challenge":prep["challenge"],"factor":w.factor,"credential":w.credential}),o).await;
    call(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev15-synthetic-control"}),o).await;
    let c = json!({"kind":if intake{"intake"}else{"commit"},"challenge":prep["challenge"],"proof":proof["proof"],"approval":prep["approval"]});
    detail(
        ok(if intake {
            a.intake(w.slot, c, FixtureBot::One).await
        } else {
            a.call(w.slot, c).await
        }),
        o,
    )
}
async fn stage(a: &DemoApp, w: &Owner, control: &str, resource: &str, o: &mut Vec<u8>) -> Value {
    let receipt = protected(
        a,
        w,
        control,
        json!({"kind":"prepare_intake","project_id":w.project}),
        true,
        o,
    )
    .await;
    assert_eq!(receipt["secret_protected"], true);
    assert_eq!(receipt["custody_receipt"]["bot_id"], "900001");
    protected(a,w,control,json!({"kind":"prepare_binding","mutation":{"kind":"stage","project_id":w.project,"resource_id":resource,"custody_receipt_id":receipt["custody_receipt"]["receipt_id"],"expected_receipt_version":receipt["custody_receipt"]["version"]}}),false,o).await
}

async fn read_binding(a: &DemoApp, w: &Owner, id: &str, o: &mut Vec<u8>) -> Value {
    let list = call(a, w.slot, json!({"kind":"list","project_id":w.project}), o).await;
    list["bindings"]
        .as_array()
        .expect("saved bindings")
        .iter()
        .find(|b| b["id"] == id)
        .expect("saved binding")
        .clone()
}
fn use_command(b: &Value) -> Value {
    json!({"kind":"use_credential","binding_id":b["id"],"expected_binding_epoch":b["epoch"],"expected_credential_epoch":b["credential_epoch"],"expected_receipt_id":b["custody_receipt_id"]})
}
fn lifecycle(b: &Value) -> Value {
    json!({"binding_id":b["id"],"expected_version":b["version"],"expected_binding_epoch":b["epoch"],"expected_credential_epoch":b["credential_epoch"]})
}
async fn denied(a: &DemoApp, slot: usize, c: Value, o: &mut Vec<u8>) {
    let v = ok(a.call(slot, c).await);
    o.extend(serde_json::to_vec(&v).unwrap());
    assert_eq!(v["status"], "DENIED");
}
async fn candidate(
    a: &DemoApp,
    w: &Owner,
    control: &str,
    bot: FixtureBot,
    o: &mut Vec<u8>,
) -> Value {
    let prep = call(
        a,
        w.slot,
        json!({"kind":"prepare_intake","project_id":w.project}),
        o,
    )
    .await;
    let proof=call(a,w.slot,json!({"kind":"prove","challenge":prep["challenge"],"factor":w.factor,"credential":w.credential}),o).await;
    call(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev15-synthetic-control"}),o).await;
    let receipt=detail(ok(a.intake(w.slot,json!({"kind":"intake","challenge":prep["challenge"],"proof":proof["proof"],"approval":prep["approval"]}),bot).await),o);
    assert_eq!(receipt["secret_protected"], true);
    receipt["custody_receipt"].clone()
}
async fn journey() {
    let mut o = Vec::new();
    let mut a = ok(DemoApp::from_environment().await);
    let c = project(
        &mut a,
        3,
        json!({"kind":"control_enroll","credential":"dev15-synthetic-control"}),
        &mut o,
    )
    .await;
    assert_eq!(c["tenant_authority"], false);
    let control = text(&c, "factor");
    let first = owner(&mut a, 0, &control, &mut o).await;
    let second = owner(&mut a, 1, &control, &mut o).await;
    let staged = stage(&a, &first, &control, "dev14.resource.a", &mut o).await;
    let id = text(&staged["binding"], "id");
    let b = read_binding(&a, &first, &id, &mut o).await;
    assert_eq!(b["status"], "STAGED");
    let evidence = call(
        &a,
        0,
        json!({"kind":"control","binding_id":id,"resource_id":"dev14.resource.a"}),
        &mut o,
    )
    .await;
    protected(&a,&first,&control,json!({"kind":"prepare_binding","mutation":{"kind":"activate","binding_id":id,"expected_version":b["version"],"control_evidence_id":evidence["evidence_id"],"expected_control_version":evidence["version"]}}),false,&mut o).await;
    let old = read_binding(&a, &first, &id, &mut o).await;
    assert_eq!(old["status"], "ACTIVE");
    call(&a, 0, use_command(&old), &mut o).await;
    let evidence = call(
        &a,
        0,
        json!({"kind":"control","binding_id":id,"resource_id":"dev14.resource.a"}),
        &mut o,
    )
    .await;
    protected(&a,&first,&control,json!({"kind":"prepare_resource","evidence_id":evidence["evidence_id"],"expected_version":evidence["version"]}),false,&mut o).await;
    let list = call(
        &a,
        0,
        json!({"kind":"list","project_id":first.project}),
        &mut o,
    )
    .await;
    assert_eq!(list["resources"].as_array().unwrap().len(), 1);
    let rights = call(
        &a,
        0,
        json!({"kind":"rights","resource_id":"dev14.resource.a"}),
        &mut o,
    )
    .await;
    assert_eq!(rights["resource"]["rights"]["is_administrator"], true);
    println!("DEV15_CRITERION_10=PASS");
    let replacement = candidate(&a, &first, &control, FixtureBot::OneReplacement, &mut o).await;
    assert_eq!(replacement["bot_id"], old["bot_id"]);
    let before = read_binding(&a, &first, &id, &mut o).await;
    let mut m = lifecycle(&before);
    m["new_custody_receipt_id"] = replacement["receipt_id"].clone();
    denied(&a, 2, json!({"kind":"prepare_rotate","mutation":m}), &mut o).await;
    protected(
        &a,
        &first,
        &control,
        json!({"kind":"prepare_rotate","mutation":m}),
        false,
        &mut o,
    )
    .await;
    let current = read_binding(&a, &first, &id, &mut o).await;
    assert_eq!(current["status"], "ACTIVE");
    assert_eq!(current["bot_id"], old["bot_id"]);
    assert_eq!(current["custody_receipt_id"], replacement["receipt_id"]);
    assert!(
        current["credential_epoch"].as_u64().unwrap() > old["credential_epoch"].as_u64().unwrap()
    );
    call(&a, 0, use_command(&current), &mut o).await;
    println!("DEV15_CRITERION_02=PASS");
    denied(&a, 0, use_command(&old), &mut o).await;
    println!("DEV15_CRITERION_03=PASS");
    let wrong = candidate(&a, &first, &control, FixtureBot::Two, &mut o).await;
    assert_ne!(wrong["bot_id"], current["bot_id"]);
    let mut m = lifecycle(&current);
    m["new_custody_receipt_id"] = wrong["receipt_id"].clone();
    denied(&a, 0, json!({"kind":"prepare_rotate","mutation":m}), &mut o).await;
    assert_eq!(read_binding(&a, &first, &id, &mut o).await, current);
    call(&a, 0, use_command(&current), &mut o).await;
    println!("DEV15_CRITERION_04=PASS");
    let target = stage(&a, &second, &control, "dev14.resource.b", &mut o).await;
    let target_id = text(&target["binding"], "id");
    let target = read_binding(&a, &second, &target_id, &mut o).await;
    assert_eq!(target["status"], "STAGED");
    let evidence = call(
        &a,
        1,
        json!({"kind":"control","binding_id":target_id,"resource_id":"dev14.resource.b"}),
        &mut o,
    )
    .await;
    let release = json!({"kind":"prepare_transfer","mutation":{"kind":"release","source_binding_id":id,"expected_source_version":current["version"],"target_binding_id":target_id,"expected_target_version":target["version"]}});
    denied(&a, 2, release.clone(), &mut o).await;
    let released = protected(&a, &first, &control, release, false, &mut o).await;
    let source = read_binding(&a, &first, &id, &mut o).await;
    assert_eq!(source["status"], "DISABLED");
    assert_eq!(
        read_binding(&a, &second, &target_id, &mut o).await["status"],
        "STAGED"
    );
    denied(&a, 0, use_command(&current), &mut o).await;
    let release_view = &released["transfer"];
    let transfer_id = text(release_view, "id");
    let saved = call(
        &a,
        0,
        json!({"kind":"transfers","project_id":first.project}),
        &mut o,
    )
    .await;
    assert!(
        saved["transfers"]
            .as_array()
            .expect("saved transfers")
            .iter()
            .any(|t| t["id"] == transfer_id && t["status"] == "RELEASED")
    );
    protected(&a,&second,&control,json!({"kind":"prepare_transfer","mutation":{"kind":"accept","transfer_id":transfer_id,"expected_transfer_version":release_view["version"],"control_evidence_id":evidence["evidence_id"],"expected_control_version":evidence["version"]}}),false,&mut o).await;
    let target = read_binding(&a, &second, &target_id, &mut o).await;
    assert_eq!(target["status"], "ACTIVE");
    assert_eq!(
        read_binding(&a, &first, &id, &mut o).await["status"],
        "DISABLED"
    );
    call(&a, 1, use_command(&target), &mut o).await;
    let saved = call(
        &a,
        1,
        json!({"kind":"transfers","project_id":second.project}),
        &mut o,
    )
    .await;
    assert!(
        saved["transfers"]
            .as_array()
            .expect("saved transfers")
            .iter()
            .any(|t| t["id"] == transfer_id && t["status"] == "ACCEPTED")
    );
    println!("DEV15_CRITERION_07=PASS\nDEV15_CRITERION_08=PASS");
    denied(
        &a,
        2,
        json!({"kind":"prepare_disconnect","mutation":lifecycle(&target)}),
        &mut o,
    )
    .await;
    protected(
        &a,
        &second,
        &control,
        json!({"kind":"prepare_disconnect","mutation":lifecycle(&target)}),
        false,
        &mut o,
    )
    .await;
    let disabled = read_binding(&a, &second, &target_id, &mut o).await;
    assert_eq!(disabled["status"], "DISABLED");
    assert!(disabled["epoch"].as_u64().unwrap() > target["epoch"].as_u64().unwrap());
    println!("DEV15_CRITERION_05=PASS");
    denied(&a, 1, use_command(&target), &mut o).await;
    denied(&a, 1, use_command(&disabled), &mut o).await;
    denied(
        &a,
        1,
        json!({"kind":"control","binding_id":target_id,"resource_id":"dev14.resource.b"}),
        &mut o,
    )
    .await;
    denied(
        &a,
        2,
        json!({"kind":"list","project_id":second.project}),
        &mut o,
    )
    .await;
    println!("DEV15_CRITERION_06=PASS");
    // Fixed existing audit readback, diagnostic only; no product mutation or new DB subsystem.
    use sqlx::Connection;
    let credential =
        std::fs::read_to_string("/run/dev10-secrets/database/1").expect("private DB input");
    let options: sqlx::postgres::PgConnectOptions = credential.parse().expect("DB options");
    let mut db = sqlx::PgConnection::connect_with(
        &options
            .ssl_mode(sqlx::postgres::PgSslMode::VerifyFull)
            .ssl_root_cert("/ca.crt"),
    )
    .await
    .expect("audit connection");
    let audit: Vec<(String,)> =
        sqlx::query_as("SELECT row_to_json(a)::text FROM dev11_mfa.audit a")
            .fetch_all(&mut db)
            .await
            .expect("existing audit readback");
    assert!(!audit.is_empty());
    for (row,) in audit {
        o.extend(row.as_bytes());
    }
    let root = std::env::var("DEV14_CUSTODY_ROOT").unwrap_or("/private/byob".into());
    let mut count = 0;
    for entry in std::fs::read_dir(Path::new(&root)).expect("private custody") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|s| s.to_str()) == Some("token") {
            let mut token = std::fs::read(path).expect("private synthetic token observation");
            assert!(!token.is_empty());
            assert!(
                !o.windows(token.len()).any(|w| w == token),
                "secret in ordinary surface"
            );
            token.fill(0);
            count += 1;
        }
    }
    assert!(count >= 4, "actual protected custody files");
    // All public output is fixed nonsecret markers; ordinary responses/audit are never printed.
    println!("DEV15_CRITERION_09=PASS");
}
#[test]
#[ignore = "Chief stable candidate + isolated TLS-PG runner required"]
fn dev15_functional() {
    std::thread::Builder::new()
        .name("dev15-functional".into())
        .stack_size(64 * 1024 * 1024)
        .spawn(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("runtime")
                .block_on(Box::pin(journey()))
        })
        .expect("worker")
        .join()
        .expect("functional body");
}
