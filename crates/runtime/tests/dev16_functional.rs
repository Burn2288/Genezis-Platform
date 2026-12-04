//! DEV16 preparation: accepted owner/BYOB helpers; Inbox route awaits actual API.
#![allow(dead_code, unused_imports)]
#![cfg(all(
    target_os = "linux",
    feature = "dev07-isolated-harness",
    debug_assertions
))]
use genezis_runtime::{byob::custody::FixtureBot, event_inbox::demo::DemoApp};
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
    detail(ok(a.byob(s, c).await), o)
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
    let credential = format!("dev16-synthetic-owner-{s}");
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
    project(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev16-synthetic-control"}),o).await;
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
    call(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev16-synthetic-control"}),o).await;
    let c = json!({"kind":if intake{"intake"}else{"commit"},"challenge":prep["challenge"],"proof":proof["proof"],"approval":prep["approval"]});
    detail(
        ok(if intake {
            a.intake(w.slot, c, FixtureBot::One).await
        } else {
            a.byob(w.slot, c).await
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
    let v = ok(a.byob(slot, c).await);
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
    call(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev16-synthetic-control"}),o).await;
    let receipt=detail(ok(a.intake(w.slot,json!({"kind":"intake","challenge":prep["challenge"],"proof":proof["proof"],"approval":prep["approval"]}),bot).await),o);
    assert_eq!(receipt["secret_protected"], true);
    receipt["custody_receipt"].clone()
}
async fn event(a: &DemoApp, slot: usize, c: Value, o: &mut Vec<u8>) -> Value {
    detail(ok(a.call(slot, c).await), o)
}
fn expected(b: &Value) -> Value {
    json!({"binding_id":b["id"],"custody_receipt_id":b["custody_receipt_id"],"binding_epoch":b["epoch"],"credential_epoch":b["credential_epoch"]})
}
fn receive(b: &Value, id: u64, membership: &str) -> Value {
    json!({"kind":"receive","expected":expected(b),"update":{"kind":"MEMBERSHIP_SNAPSHOT","update_id":id,"provider_chat_id":"-140001","provider_user_id":"160001","membership":membership}})
}
async fn event_denied(a: &DemoApp, slot: usize, c: Value, o: &mut Vec<u8>) {
    let v = ok(a.call(slot, c).await);
    o.extend(serde_json::to_vec(&v).unwrap());
    assert_eq!(v["status"], "DENIED");
}
async fn journey() {
    let mut o = Vec::new();
    let mut a = ok(DemoApp::from_environment().await);
    let c = project(
        &mut a,
        3,
        json!({"kind":"control_enroll","credential":"dev16-synthetic-control"}),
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
    println!("DEV16_CRITERION_10=PASS");

    let received = event(&a, 0, receive(&old, 16001, "PRESENT"), &mut o).await;
    assert_eq!(received["receive"]["disposition"], "RECEIVED");
    assert_eq!(received["receive"]["quarantined"], false);
    let event_id = text(&received["receive"], "event_id");
    println!("DEV16_CRITERION_02=PASS");
    let saved = event(&a, 0, json!({"kind":"read","event_id":event_id}), &mut o).await;
    assert_eq!(saved["event"]["event_id"], event_id);
    assert_eq!(saved["event"]["coordinates"]["project_id"], first.project);
    assert_eq!(saved["event"]["coordinates"]["binding_id"], id);
    assert_eq!(saved["event"]["update"]["membership"], "PRESENT");
    assert!(saved["facts"].is_null());
    println!("DEV16_CRITERION_03=PASS");
    let duplicate = event(&a, 0, receive(&old, 16001, "PRESENT"), &mut o).await;
    assert_eq!(duplicate["receive"]["disposition"], "DUPLICATE");
    assert_eq!(duplicate["receive"]["event_id"], event_id);
    let reread = event(&a, 0, json!({"kind":"read","event_id":event_id}), &mut o).await;
    assert_eq!(saved, reread);
    event_denied(&a, 2, json!({"kind":"read","event_id":event_id}), &mut o).await;

    let partial = event(
        &a,
        0,
        json!({"kind":"process","event_id":event_id,"budget":1}),
        &mut o,
    )
    .await;
    assert_eq!(partial["process"]["applied"].as_array().unwrap().len(), 1);
    assert_eq!(partial["process"]["remaining"].as_array().unwrap().len(), 1);
    let first_result = partial["process"]["applied"][0].clone();
    assert_eq!(first_result["consumer"], "OBSERVATION_PROJECTION");
    let first_read = event(&a, 0, json!({"kind":"read","event_id":event_id}), &mut o).await;
    assert_eq!(first_read["progress"]["completed"][0], first_result);
    assert_eq!(first_read["facts"]["membership_observation"], "PRESENT");
    assert_eq!(first_read["facts"]["local_decision"], "UNKNOWN");
    assert_eq!(first_read["facts"]["sanction_state"], "NOT_REQUESTED");
    let resumed = event(
        &a,
        0,
        json!({"kind":"process","event_id":event_id,"budget":2}),
        &mut o,
    )
    .await;
    assert_eq!(resumed["process"]["applied"].as_array().unwrap().len(), 1);
    assert_eq!(
        resumed["process"]["applied"][0]["consumer"],
        "LOCAL_REVIEW_PROJECTION"
    );
    assert!(
        resumed["process"]["remaining"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let complete = event(&a, 0, json!({"kind":"facts","event_id":event_id}), &mut o).await;
    let results = complete["progress"]["completed"].as_array().unwrap();
    assert_eq!(results.len(), 2);
    assert!(results.contains(&first_result));
    let f = &complete["facts"];
    assert_eq!(f["membership_observation"], "PRESENT");
    assert_eq!(f["local_decision"], "REVIEW_REQUIRED");
    assert_eq!(f["sanction_state"], "NOT_REQUESTED");
    assert_eq!(f["external_observation"]["kind"], "MEMBERSHIP_SNAPSHOT");
    assert_eq!(f["external_observation"]["membership"], "PRESENT");
    assert_eq!(f["applications"].as_object().unwrap().len(), 2);
    println!("DEV16_CRITERION_06=PASS\nDEV16_CRITERION_07=PASS");
    let again = event(
        &a,
        0,
        json!({"kind":"process","event_id":event_id,"budget":2}),
        &mut o,
    )
    .await;
    assert!(again["process"]["applied"].as_array().unwrap().is_empty());
    assert_eq!(
        event(&a, 0, json!({"kind":"read","event_id":event_id}), &mut o).await,
        complete
    );
    let dup = event(&a, 0, receive(&old, 16001, "PRESENT"), &mut o).await;
    assert_eq!(dup["receive"]["event_id"], event_id);
    assert_eq!(dup["receive"]["disposition"], "DUPLICATE");
    assert_eq!(
        event(&a, 0, json!({"kind":"read","event_id":event_id}), &mut o).await,
        complete
    );
    println!("DEV16_CRITERION_04=PASS\nDEV16_CRITERION_08=PASS");
    let conflict = event(&a, 0, receive(&old, 16001, "ABSENT"), &mut o).await;
    assert_eq!(conflict["receive"]["disposition"], "QUARANTINED");
    assert_eq!(conflict["receive"]["event_id"], event_id);
    let conflicted = event(&a, 0, json!({"kind":"read","event_id":event_id}), &mut o).await;
    assert_eq!(conflicted["event"]["quarantined"], true);
    assert_eq!(conflicted["event"]["update"], complete["event"]["update"]);
    assert_eq!(
        conflicted["event"]["coordinates"],
        complete["event"]["coordinates"]
    );
    assert_eq!(
        conflicted["event"]["normalized_digest"],
        complete["event"]["normalized_digest"]
    );
    assert_eq!(conflicted["progress"], complete["progress"]);
    assert_eq!(conflicted["facts"], complete["facts"]);
    println!("DEV16_CRITERION_05=PASS");
    let pending = event(&a, 0, receive(&old, 16002, "PRESENT"), &mut o).await;
    let pending_id = text(&pending["receive"], "event_id");
    let pending_saved = event(&a, 0, json!({"kind":"read","event_id":pending_id}), &mut o).await;
    let replacement = candidate(&a, &first, &control, FixtureBot::OneReplacement, &mut o).await;
    let before = read_binding(&a, &first, &id, &mut o).await;
    let mut m = lifecycle(&before);
    m["new_custody_receipt_id"] = replacement["receipt_id"].clone();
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
    assert!(
        current["credential_epoch"].as_u64().unwrap() > old["credential_epoch"].as_u64().unwrap()
    );
    call(&a, 0, use_command(&current), &mut o).await;
    denied(&a, 0, use_command(&old), &mut o).await;
    event_denied(
        &a,
        0,
        json!({"kind":"process","event_id":pending_id,"budget":1}),
        &mut o,
    )
    .await;
    assert_eq!(
        event(&a, 0, json!({"kind":"read","event_id":pending_id}), &mut o).await,
        pending_saved
    );
    event_denied(&a, 0, receive(&old, 16003, "PRESENT"), &mut o).await;
    let e = call(
        &a,
        0,
        json!({"kind":"control","binding_id":id,"resource_id":"dev14.resource.extra"}),
        &mut o,
    )
    .await;
    protected(&a,&first,&control,json!({"kind":"prepare_resource","evidence_id":e["evidence_id"],"expected_version":e["version"]}),false,&mut o).await;
    let mut new_receive = receive(&current, 16004, "PRESENT");
    new_receive["update"]["provider_chat_id"] = json!("-140002");
    let pending = event(&a, 0, new_receive.clone(), &mut o).await;
    let disabled_pending = text(&pending["receive"], "event_id");
    let pending_saved = event(
        &a,
        0,
        json!({"kind":"read","event_id":disabled_pending}),
        &mut o,
    )
    .await;
    protected(
        &a,
        &first,
        &control,
        json!({"kind":"prepare_disconnect","mutation":lifecycle(&current)}),
        false,
        &mut o,
    )
    .await;
    let disabled = read_binding(&a, &first, &id, &mut o).await;
    assert_eq!(disabled["status"], "DISABLED");
    event_denied(
        &a,
        0,
        json!({"kind":"process","event_id":disabled_pending,"budget":1}),
        &mut o,
    )
    .await;
    new_receive["update"]["update_id"] = json!(16005);
    event_denied(&a, 0, new_receive, &mut o).await;
    assert_eq!(
        event(
            &a,
            0,
            json!({"kind":"read","event_id":disabled_pending}),
            &mut o
        )
        .await,
        pending_saved
    );
    assert_eq!(
        event(&a, 0, json!({"kind":"facts","event_id":event_id}), &mut o).await,
        conflicted
    );
    let history = event(
        &a,
        0,
        json!({"kind":"list","project_id":first.project}),
        &mut o,
    )
    .await;
    assert_eq!(history["events"].as_array().unwrap().len(), 3);
    println!("DEV16_CRITERION_09=PASS");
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
    assert!(count >= 2, "actual protected custody files");
    // All public output is fixed nonsecret markers; ordinary responses/audit are never printed.
}
#[test]
#[ignore = "Chief stable candidate + isolated TLS-PG runner required"]
fn dev16_functional() {
    std::thread::Builder::new()
        .name("dev16-functional".into())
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
