//! DEV17 preparation: accepted owner/BYOB/Inbox helpers; Outbox awaits actual API.
#![allow(dead_code, unused_imports)]
#![cfg(all(
    target_os = "linux",
    feature = "dev07-isolated-harness",
    debug_assertions
))]
use genezis_runtime::{byob::custody::FixtureBot, effect_outbox::demo::DemoApp};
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
    root: String,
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
    let credential = format!("dev17-synthetic-owner-{s}");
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
    project(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev17-synthetic-control"}),o).await;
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
        root: text(&active, "root_grant_id"),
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
    call(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev17-synthetic-control"}),o).await;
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
    call(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev17-synthetic-control"}),o).await;
    let receipt=detail(ok(a.intake(w.slot,json!({"kind":"intake","challenge":prep["challenge"],"proof":proof["proof"],"approval":prep["approval"]}),bot).await),o);
    assert_eq!(receipt["secret_protected"], true);
    receipt["custody_receipt"].clone()
}
async fn event(a: &DemoApp, slot: usize, c: Value, o: &mut Vec<u8>) -> Value {
    detail(ok(a.events(slot, c).await), o)
}
fn expected(b: &Value) -> Value {
    json!({"binding_id":b["id"],"custody_receipt_id":b["custody_receipt_id"],"binding_epoch":b["epoch"],"credential_epoch":b["credential_epoch"]})
}
fn receive(b: &Value, id: u64, membership: &str) -> Value {
    json!({"kind":"receive","expected":expected(b),"update":{"kind":"MEMBERSHIP_SNAPSHOT","update_id":id,"provider_chat_id":"-140001","provider_user_id":"160001","membership":membership}})
}
async fn event_denied(a: &DemoApp, slot: usize, c: Value, o: &mut Vec<u8>) {
    let v = ok(a.events(slot, c).await);
    o.extend(serde_json::to_vec(&v).unwrap());
    assert_eq!(v["status"], "DENIED");
}

async fn manage(
    a: &mut DemoApp,
    w: &Owner,
    control: &str,
    mutation: Value,
    o: &mut Vec<u8>,
) -> Value {
    let prep = project(a, w.slot, json!({"kind":"prepare","mutation":mutation}), o).await;
    let proof=project(a,w.slot,json!({"kind":"prove","challenge":prep["challenge"],"factor":w.factor,"credential":w.credential}),o).await;
    project(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev17-synthetic-control"}),o).await;
    project(a,w.slot,json!({"kind":"mutate","mutation":mutation,"proof":proof["proof"],"approval":prep["approval"]}),o).await
}
async fn effects(a: &DemoApp, c: Value, o: &mut Vec<u8>) -> Value {
    detail(ok(a.call(0, c).await), o)
}
async fn read_op(a: &DemoApp, id: &str, o: &mut Vec<u8>) -> Value {
    effects(a, json!({"kind":"read","operation_id":id}), o).await
}
async fn queue(
    a: &DemoApp,
    grant: &str,
    key: &str,
    user: &str,
    cause: Value,
    o: &mut Vec<u8>,
) -> Value {
    effects(a,json!({"kind":"create","grant_id":grant,"resource_id":"dev14.resource.a","request":{"request_key":key,"intent":{"kind":"SYNTHETIC_MODERATION","provider_user_id":user},"causation":cause}}),o).await
}
async fn run_ok(a: &DemoApp, id: &str, o: &mut Vec<u8>) -> Value {
    detail(ok(a.run(0, id).await), o)
}
async fn run_denied(a: &DemoApp, id: &str, o: &mut Vec<u8>) {
    match a.run(0, id).await {
        Err(e) => {
            assert_ne!(e, "ADAPTER_OUTCOME_UNAVAILABLE");
        }
        Ok(v) => {
            o.extend(serde_json::to_vec(&v).unwrap());
            assert_eq!(v["status"], "DENIED");
        }
    }
}
async fn journey() {
    let mut o = Vec::new();
    let mut a = ok(DemoApp::from_environment().await);
    let c = project(
        &mut a,
        3,
        json!({"kind":"control_enroll","credential":"dev17-synthetic-control"}),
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

    let received = event(&a, 0, receive(&old, 16001, "PRESENT"), &mut o).await;
    assert_eq!(received["receive"]["disposition"], "RECEIVED");
    assert_eq!(received["receive"]["quarantined"], false);
    let event_id = text(&received["receive"], "event_id");

    let saved = event(&a, 0, json!({"kind":"read","event_id":event_id}), &mut o).await;
    assert_eq!(saved["event"]["event_id"], event_id);
    assert_eq!(saved["event"]["coordinates"]["project_id"], first.project);
    assert_eq!(saved["event"]["coordinates"]["binding_id"], id);
    assert_eq!(saved["event"]["update"]["membership"], "PRESENT");
    assert!(saved["facts"].is_null());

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

    let baseline_facts = complete["facts"].clone();
    println!("DEV17_CRITERION_10=PASS");
    let subject = a.identities().target;
    let granted=manage(&mut a,&first,&control,json!({"domain":"individual","mutation":{"kind":"issue","proposal":{"subject_id":subject,"parent_grant_id":first.root,"expected_parent_version":1,"scope":{"kind":"PROJECT","project_id":first.project},"actions":["moderation.restrict"],"delegable":false,"expires_at":null}}}),&mut o).await;
    let child = text(&granted["change"], "grant_id");
    let child_version = granted["change"]["grant_version"].clone();
    let cause =
        json!({"event_id":event_id,"normalized_digest":complete["event"]["normalized_digest"]});
    let created = queue(&a, &child, "dev17.confirm", "170001", cause.clone(), &mut o).await;
    let confirmed_id = text(&created["created"], "operation_id");
    let queued = read_op(&a, &confirmed_id, &mut o).await;
    assert_eq!(queued["operation"]["status"], "QUEUED");
    assert_eq!(queued["adapter_calls"], 0);
    assert_eq!(queued["action"]["operation_id"], confirmed_id);
    assert_eq!(queued["effect"]["authority"]["grant"]["id"], child);
    assert_eq!(queued["effect"]["causation"], cause);
    let replay = queue(&a, &child, "dev17.confirm", "170001", cause.clone(), &mut o).await;
    assert_eq!(replay["created"]["operation_id"], confirmed_id);
    assert_eq!(replay["created"]["replayed"], true);
    println!("DEV17_CRITERION_02=PASS");
    let picked = effects(&a, json!({"kind":"pick","limit":16}), &mut o).await;
    assert!(
        picked["pending"]
            .as_array()
            .unwrap()
            .iter()
            .any(|id| id == &confirmed_id)
    );
    let confirmed = run_ok(&a, &confirmed_id, &mut o).await;
    assert_eq!(confirmed["operation"]["status"], "CONFIRMED");
    assert_eq!(confirmed["adapter_calls"], 1);
    assert_eq!(confirmed["attempts"].as_array().unwrap().len(), 1);
    assert_eq!(confirmed["attempts"][0]["status"], "ACK_SUCCESS");
    assert_eq!(confirmed["attempts"][0]["result"], "SYNTHETIC_CONFIRMED");
    assert!(confirmed["attempts"][0]["send_started_at"].is_number());
    assert_eq!(read_op(&a, &confirmed_id, &mut o).await, confirmed);
    println!("DEV17_CRITERION_03=PASS\nDEV17_CRITERION_05=PASS\nDEV17_CRITERION_06=PASS");
    let c = queue(&a, &child, "dev17.retry", "170002", cause.clone(), &mut o).await;
    let retry_id = text(&c["created"], "operation_id");
    let temporary = run_ok(&a, &retry_id, &mut o).await;
    assert_eq!(temporary["operation"]["status"], "QUEUED");
    assert_eq!(temporary["adapter_calls"], 1);
    assert_eq!(
        temporary["attempts"][0]["result"],
        "TEMPORARY_NON_APPLICATION"
    );
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let retried = run_ok(&a, &retry_id, &mut o).await;
    assert_eq!(retried["operation"]["status"], "CONFIRMED");
    assert_eq!(retried["adapter_calls"], 2);
    assert_eq!(retried["attempts"].as_array().unwrap().len(), 2);
    for key in [
        "id",
        "operation_id",
        "action_id",
        "intent",
        "normalized_digest",
        "authority",
        "causation",
    ] {
        assert_eq!(temporary["effect"][key], retried["effect"][key]);
    }
    assert_eq!(retried["attempts"][0], temporary["attempts"][0]);
    assert_ne!(retried["attempts"][0]["id"], retried["attempts"][1]["id"]);
    assert!(
        retried["attempts"][1]["fence"].as_u64().unwrap()
            > retried["attempts"][0]["fence"].as_u64().unwrap()
    );
    println!("DEV17_CRITERION_07=PASS");
    let c = queue(&a, &child, "dev17.unknown", "170003", cause.clone(), &mut o).await;
    let unknown_id = text(&c["created"], "operation_id");
    let unknown = run_ok(&a, &unknown_id, &mut o).await;
    assert_eq!(unknown["operation"]["status"], "UNKNOWN");
    assert_eq!(unknown["adapter_calls"], 1);
    assert_eq!(unknown["attempts"][0]["result"], "POSSIBLE_APPLICATION");
    run_denied(&a, &unknown_id, &mut o).await;
    let cancel=effects(&a,json!({"kind":"cancel","operation_id":unknown_id,"expected_version":unknown["operation"]["version"]}),&mut o).await;
    assert_eq!(
        cancel["operation"], unknown["operation"],
        "cancel preserves possible-send UNKNOWN exactly"
    );
    let picked = effects(&a, json!({"kind":"pick","limit":16}), &mut o).await;
    assert!(
        !picked["pending"]
            .as_array()
            .unwrap()
            .iter()
            .any(|id| id == &unknown_id)
    );
    assert_eq!(read_op(&a, &unknown_id, &mut o).await, unknown);
    println!("DEV17_CRITERION_08=PASS");
    let c = queue(&a, &child, "dev17.revoke", "170001", cause.clone(), &mut o).await;
    let revoked_id = text(&c["created"], "operation_id");
    manage(&mut a,&first,&control,json!({"domain":"individual","mutation":{"kind":"revoke","grant_id":child,"expected_version":child_version}}),&mut o).await;
    let blocked = run_ok(&a, &revoked_id, &mut o).await;
    assert_eq!(blocked["dispatch"], "BLOCKED_CURRENT_SOURCE");
    let cancelled = read_op(&a, &revoked_id, &mut o).await;
    assert_eq!(cancelled["operation"]["status"], "CANCELLED");
    assert_eq!(cancelled["adapter_calls"], 0);
    assert!(
        cancelled["attempts"]
            .as_array()
            .unwrap()
            .iter()
            .all(|a| a["send_started_at"].is_null())
    );
    assert_eq!(read_op(&a, &unknown_id, &mut o).await, unknown);
    let c = queue(&a, &first.root, "dev17.disable", "170001", cause, &mut o).await;
    let disabled_id = text(&c["created"], "operation_id");
    let current = read_binding(&a, &first, &id, &mut o).await;
    protected(
        &a,
        &first,
        &control,
        json!({"kind":"prepare_disconnect","mutation":lifecycle(&current)}),
        false,
        &mut o,
    )
    .await;
    let blocked = run_ok(&a, &disabled_id, &mut o).await;
    assert_eq!(blocked["dispatch"], "BLOCKED_CURRENT_SOURCE");
    let cancelled = read_op(&a, &disabled_id, &mut o).await;
    assert_eq!(cancelled["operation"]["status"], "CANCELLED");
    assert_eq!(cancelled["adapter_calls"], 0);
    assert_eq!(read_op(&a, &unknown_id, &mut o).await, unknown);
    run_denied(&a, &unknown_id, &mut o).await;
    assert_eq!(read_op(&a, &unknown_id, &mut o).await, unknown);
    assert_eq!(
        event(&a, 0, json!({"kind":"facts","event_id":event_id}), &mut o).await["facts"],
        baseline_facts
    );
    println!("DEV17_CRITERION_04=PASS\nDEV17_CRITERION_09=PASS");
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
    assert!(count >= 1, "actual protected custody files");
    // All public output is fixed nonsecret markers; ordinary responses/audit are never printed.
}
#[test]
#[ignore = "Chief stable candidate + isolated TLS-PG runner required"]
fn dev17_functional() {
    std::thread::Builder::new()
        .name("dev17-functional".into())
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
