//! One connected synthetic DEV14 journey through actual authenticated routes.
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
        json!({"kind":"create","name":format!("DEV14 synthetic project {s}")}),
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
    let credential = format!("dev14-synthetic-owner-{s}");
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
    project(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev14-synthetic-control"}),o).await;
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
    call(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev14-synthetic-control"}),o).await;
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
    protected(a,w,control,json!({"kind":"prepare_binding","mutation":{"kind":"stage","project_id":w.project,"resource_id":resource,"custody_receipt_id":receipt["custody_receipt"]["receipt_id"],"expected_receipt_version":1}}),false,o).await
}
async fn journey() {
    let mut observations = Vec::new();
    let mut a = ok(DemoApp::from_environment().await);
    let c = project(
        &mut a,
        3,
        json!({"kind":"control_enroll","credential":"dev14-synthetic-control"}),
        &mut observations,
    )
    .await;
    assert_eq!(c["tenant_authority"], false);
    let control = text(&c, "factor");
    let first = owner(&mut a, 0, &control, &mut observations).await;
    let second = owner(&mut a, 1, &control, &mut observations).await;
    println!("DEV14_CRITERION_10=PASS");
    let staged = stage(&a, &first, &control, "dev14.resource.a", &mut observations).await;
    assert_eq!(staged["binding"]["status"], "STAGED");
    let binding = text(&staged["binding"], "id");
    println!("DEV14_CRITERION_02=PASS\nDEV14_CRITERION_03=PASS");
    let saved = call(
        &a,
        0,
        json!({"kind":"list","project_id":first.project}),
        &mut observations,
    )
    .await;
    assert!(
        saved["bindings"]
            .as_array()
            .expect("bindings")
            .iter()
            .any(|b| b["id"] == binding && b["status"] == "STAGED")
    );
    println!("DEV14_CRITERION_05=PASS");
    let denied=ok(a.call(0,json!({"kind":"prepare_binding","mutation":{"kind":"activate","binding_id":binding,"expected_version":1,"control_evidence_id":"dev14.absent","expected_control_version":1}})).await);
    observations.extend(serde_json::to_vec(&denied).unwrap());
    assert_eq!(denied["status"], "DENIED");
    let evidence = call(
        &a,
        0,
        json!({"kind":"control","binding_id":binding,"resource_id":"dev14.resource.a"}),
        &mut observations,
    )
    .await;
    assert_eq!(evidence["independent_provider"], true);
    println!("DEV14_CRITERION_06=PASS");
    let active=protected(&a,&first,&control,json!({"kind":"prepare_binding","mutation":{"kind":"activate","binding_id":binding,"expected_version":1,"control_evidence_id":evidence["evidence_id"],"expected_control_version":1}}),false,&mut observations).await;
    assert_eq!(active["binding"]["status"], "ACTIVE");
    let saved = call(
        &a,
        0,
        json!({"kind":"list","project_id":first.project}),
        &mut observations,
    )
    .await;
    assert!(
        saved["bindings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["id"] == binding && b["status"] == "ACTIVE")
    );
    println!("DEV14_CRITERION_07=PASS");
    // Same bot receipt under a different actual tenant: stage/activation policy may reject early.
    let receipt = protected(
        &a,
        &second,
        &control,
        json!({"kind":"prepare_intake","project_id":second.project}),
        true,
        &mut observations,
    )
    .await;
    let denied=ok(a.call(1,json!({"kind":"prepare_binding","mutation":{"kind":"stage","project_id":second.project,"resource_id":"dev14.resource.b","custody_receipt_id":receipt["custody_receipt"]["receipt_id"],"expected_receipt_version":1}})).await);
    observations.extend(serde_json::to_vec(&denied).unwrap());
    assert_eq!(denied["status"], "DENIED");
    println!("DEV14_CRITERION_08=PASS");
    let evidence = call(
        &a,
        0,
        json!({"kind":"control","binding_id":binding,"resource_id":"dev14.resource.a"}),
        &mut observations,
    )
    .await;
    protected(&a,&first,&control,json!({"kind":"prepare_resource","evidence_id":evidence["evidence_id"],"expected_version":1}),false,&mut observations).await;
    let saved = call(
        &a,
        0,
        json!({"kind":"list","project_id":first.project}),
        &mut observations,
    )
    .await;
    assert_eq!(
        saved["resources"]
            .as_array()
            .expect("saved resources")
            .len(),
        1
    );
    let rights = call(
        &a,
        0,
        json!({"kind":"rights","resource_id":"dev14.resource.a"}),
        &mut observations,
    )
    .await;
    for key in [
        "is_administrator",
        "can_invite_users",
        "can_restrict_members",
        "can_delete_messages",
    ] {
        assert_eq!(rights["resource"]["rights"][key], true);
    }
    assert_eq!(rights["resource"]["rights"]["can_post_messages"], false);
    for command in [
        json!({"kind":"list","project_id":first.project}),
        json!({"kind":"rights","resource_id":"dev14.resource.a"}),
    ] {
        let denied = ok(a.call(2, command).await);
        observations.extend(serde_json::to_vec(&denied).unwrap());
        assert_eq!(denied["status"], "DENIED");
    }
    println!("DEV14_CRITERION_09=PASS");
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
        observations.extend(row.as_bytes());
    }
    let root = std::env::var("DEV14_CUSTODY_ROOT").unwrap_or("/private/byob".into());
    let mut count = 0;
    for entry in std::fs::read_dir(Path::new(&root)).expect("private custody") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|s| s.to_str()) == Some("token") {
            let mut token = std::fs::read(path).expect("private synthetic token observation");
            assert!(!token.is_empty());
            assert!(
                !observations.windows(token.len()).any(|w| w == token),
                "secret in ordinary surface"
            );
            token.fill(0);
            count += 1;
        }
    }
    assert!(count >= 2, "actual protected custody files");
    // All public output is fixed nonsecret markers; ordinary responses/audit are never printed.
    println!("DEV14_CRITERION_04=PASS");
}
#[test]
#[ignore = "Chief stable candidate + isolated TLS-PG runner required"]
fn dev14_functional() {
    std::thread::Builder::new()
        .name("dev14-functional".into())
        .stack_size(64 * 1024 * 1024)
        .spawn(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("runtime")
                .block_on(Box::pin(journey()));
        })
        .expect("worker")
        .join()
        .expect("functional body");
}
