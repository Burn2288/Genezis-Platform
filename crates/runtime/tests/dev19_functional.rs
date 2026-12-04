//! DEV19 preparation: accepted helpers and safe static diagnostics; automation awaits actual API.
#![allow(dead_code, unused_imports)]
#![cfg(all(
    target_os = "linux",
    feature = "dev07-isolated-harness",
    debug_assertions
))]
use genezis_runtime::{byob::custody::FixtureBot, rule_automation::demo::DemoApp};
use serde_json::{Value, json};
use std::path::Path;
fn ok<T>(r: Result<T, &'static str>) -> T {
    r.unwrap_or_else(|e| panic!("fixture route: {e}"))
}
thread_local! {
    static ROUTE: std::cell::Cell<(&'static str, &'static str)> = const { std::cell::Cell::new(("setup", "unknown")) };
}
fn route(name: &'static str, command: &Value) {
    // Closed static labels only: never print caller strings, selectors or payload.
    let kind = match command["kind"].as_str() {
        Some("control_enroll") => "control_enroll",
        Some("create") => "create",
        Some("review_first") => "review_first",
        Some("begin_first") => "begin_first",
        Some("complete_factor") => "complete_factor",
        Some("prepare_owner") => "prepare_owner",
        Some("prove_owner") => "prove_owner",
        Some("approve") => "approve",
        Some("activate_owner") => "activate_owner",
        Some("status") => "status",
        Some("prepare_intake") => "prepare_intake",
        Some("prepare_binding") => "prepare_binding",
        Some("prepare_resource") => "prepare_resource",
        Some("prove") => "prove",
        Some("intake") => "intake",
        Some("commit") => "commit",
        Some("control") => "control",
        Some("list") => "list",
        Some("rights") => "rights",
        Some("use_credential") => "use_credential",
        Some("receive") => "receive",
        Some("read") => "read",
        Some("facts") => "facts",
        Some("process") => "process",
        Some("save") => "save",
        Some("observe") => "observe",
        Some("input") => "input",
        Some("preview") => "preview",
        Some("reserve") => "reserve",
        Some("complete") => "complete",
        Some("kill") => "kill",
        Some("kill_read") => "kill_read",
        _ => "other",
    };
    ROUTE.with(|label| label.set((name, kind)));
}
#[track_caller]
fn detail(v: Value, observations: &mut Vec<u8>) -> Value {
    observations.extend(serde_json::to_vec(&v).expect("safe response"));
    assert!(
        v["status"] != "DENIED" && v["status"] != "COMMIT_OUTCOME_UNAVAILABLE",
        "actual route refused: {} {}",
        ROUTE.with(|v| v.get().0),
        ROUTE.with(|v| v.get().1)
    );
    assert!(v["result"]["detail"].is_object(), "actual result detail");
    v["result"]["detail"].clone()
}
fn text(v: &Value, k: &str) -> String {
    v[k].as_str().expect("actual result selector").into()
}
async fn project(a: &mut DemoApp, s: usize, c: Value, o: &mut Vec<u8>) -> Value {
    route("project", &c);
    detail(ok(a.project(s, c).await), o)
}
async fn call(a: &DemoApp, s: usize, c: Value, o: &mut Vec<u8>) -> Value {
    route("byob", &c);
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
    route("project", &json!({"kind":"review_first"}));
    detail(
        ok(
            a.project_with_peer(3, json!({"kind":"review_first","project_id":id}), Some(s))
                .await,
        ),
        o,
    );
    let start = project(a, s, json!({"kind":"begin_first","project_id":id}), o).await;
    let enrollment = text(&start, "enrollment");
    let credential = format!("dev19-synthetic-owner-{s}");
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
    project(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev19-synthetic-control"}),o).await;
    route("project", &json!({"kind":"activate_owner"}));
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
    call(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev19-synthetic-control"}),o).await;
    let c = json!({"kind":if intake{"intake"}else{"commit"},"challenge":prep["challenge"],"proof":proof["proof"],"approval":prep["approval"]});
    route(if intake { "private_intake" } else { "byob" }, &c);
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
    call(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev19-synthetic-control"}),o).await;
    let receipt=detail(ok(a.intake(w.slot,json!({"kind":"intake","challenge":prep["challenge"],"proof":proof["proof"],"approval":prep["approval"]}),bot).await),o);
    assert_eq!(receipt["secret_protected"], true);
    receipt["custody_receipt"].clone()
}
async fn event(a: &DemoApp, slot: usize, c: Value, o: &mut Vec<u8>) -> Value {
    route("events", &c);
    detail(ok(a.events(slot, c).await), o)
}
fn expected(b: &Value) -> Value {
    json!({"binding_id":b["id"],"custody_receipt_id":b["custody_receipt_id"],"binding_epoch":b["epoch"],"credential_epoch":b["credential_epoch"]})
}
fn receive(b: &Value, id: u64, membership: &str) -> Value {
    json!({"kind":"receive","expected":expected(b),"update":{"kind":"MEMBERSHIP_SNAPSHOT","update_id":id,"provider_chat_id":"-140001","provider_user_id":"170001","membership":membership}})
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
    project(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev19-synthetic-control"}),o).await;
    project(a,w.slot,json!({"kind":"mutate","mutation":mutation,"proof":proof["proof"],"approval":prep["approval"]}),o).await
}
async fn effects(a: &DemoApp, c: Value, o: &mut Vec<u8>) -> Value {
    route("effects", &c);
    detail(ok(a.effects(0, c).await), o)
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
    ROUTE.with(|v| v.set(("effects", "run")));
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

async fn rule_call(a: &DemoApp, c: Value, o: &mut Vec<u8>) -> Value {
    route("rules", &c);
    detail(ok(a.rules(0, c).await), o)
}
async fn rule_denied(a: &DemoApp, c: Value, o: &mut Vec<u8>) {
    let v = ok(a.rules(0, c).await);
    o.extend(serde_json::to_vec(&v).unwrap());
    assert_eq!(v["status"], "DENIED", "actual rule route must reject");
}
fn spec(w: &Owner, id: &str, trigger: &str, predicate: Value, actions: Value) -> Value {
    json!({"ruleId":id,"tenantId":w.project,"resourceId":"dev14.resource.a","version":1,"enabled":true,"trigger":trigger,"predicate":predicate,"actions":actions,"limitsVersion":2})
}
fn eq(field: &str, value: Value) -> Value {
    json!({"op":"eq","field":field,"value":value})
}
async fn save(a: &DemoApp, r: &Value, o: &mut Vec<u8>) {
    let v = rule_call(a, json!({"kind":"save","rule_json":r.to_string()}), o).await;
    assert_eq!(v["rule"]["spec"]["ruleId"], r["ruleId"]);
}
async fn preview(a: &DemoApp, r: &Value, input: &str, o: &mut Vec<u8>) -> Value {
    let v=rule_call(a,json!({"kind":"preview","rules":[{"rule_id":r["ruleId"],"version":r["version"]}],"input_id":input}),o).await;
    assert_eq!(v["mode"], "PREVIEW");
    assert_eq!(v["effects_created"], 0);
    for result in v["results"].as_array().unwrap() {
        assert!(result["budget"]["compute_units"].as_u64().unwrap() <= 10000);
        assert!(result["budget"]["allocation_bytes"].as_u64().unwrap() <= 1048576);
        assert!(result["budget"]["elapsed_micros"].as_u64().unwrap() < 10000);
    }
    v["results"][0]["plan"].clone()
}
async fn automation(a: &DemoApp, c: Value, o: &mut Vec<u8>) -> Value {
    route("automation", &c);
    detail(ok(a.call(0, c).await), o)
}
fn reserve(rule: &Value, input: &str, grant: &str) -> Value {
    json!({"kind":"reserve","rule_id":rule["ruleId"],"version":rule["version"],"input_id":input,"grant_id":grant})
}
async fn journey() {
    let mut o = Vec::new();
    let mut a = ok(DemoApp::from_environment().await);
    let c = project(
        &mut a,
        3,
        json!({"kind":"control_enroll","credential":"dev19-synthetic-control"}),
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

    let cause =
        json!({"event_id":event_id,"normalized_digest":complete["event"]["normalized_digest"]});
    let created = queue(&a, &first.root, "dev18.baseline", "170001", cause, &mut o).await;
    let operation_id = text(&created["created"], "operation_id");
    let confirmed = run_ok(&a, &operation_id, &mut o).await;
    assert_eq!(confirmed["operation"]["status"], "CONFIRMED");
    assert_eq!(confirmed["adapter_calls"], 1);
    let mut inputs = std::collections::BTreeMap::new();
    for fixture in [
        "MESSAGE_GREETING",
        "MESSAGE_OTHER",
        "MESSAGE_BUDGET",
        "MODERATION_FACT",
        "MISSING_FIELDS",
    ] {
        let observed = rule_call(
            &a,
            json!({"kind":"observe","source_event_id":event_id,"fixture":fixture}),
            &mut o,
        )
        .await;
        inputs.insert(fixture, text(&observed["input"], "id"));
    }
    let greeting = &inputs["MESSAGE_GREETING"];
    let other = &inputs["MESSAGE_OTHER"];
    let budget_input = &inputs["MESSAGE_BUDGET"];
    let fact = &inputs["MODERATION_FACT"];
    let missing = &inputs["MISSING_FIELDS"];
    let observed = rule_call(&a, json!({"kind":"input","input_id":greeting}), &mut o).await;
    assert_eq!(observed["text"], "Hello GENEZIS synthetic world");
    assert!(observed["is_newcomer"].is_null());
    let baseline_outbox = effects(
        &a,
        json!({"kind":"list","project_id":first.project}),
        &mut o,
    )
    .await;
    let baseline_operation = read_op(&a, &operation_id, &mut o).await;
    let baseline_facts = event(&a, 0, json!({"kind":"facts","event_id":event_id}), &mut o).await;

    let rule = spec(
        &first,
        "dev19.multi",
        "MESSAGE",
        eq("event.type", json!("MESSAGE")),
        json!([{"type":"warn"},{"type":"review"},{"type":"restrict","durationSeconds":60,"dimension":"sendMessages"}]),
    );
    save(&a, &rule, &mut o).await;
    let saved = rule_call(
        &a,
        json!({"kind":"read","rule_id":rule["ruleId"],"version":rule["version"]}),
        &mut o,
    )
    .await;
    assert_eq!(saved["rule"]["spec"]["actions"], rule["actions"]);
    assert_eq!(
        preview(&a, &rule, greeting, &mut o).await["actions"],
        rule["actions"]
    );
    let mut unknown_receive = receive(&old, 19003, "PRESENT");
    unknown_receive["update"]["provider_user_id"] = json!("170003");
    let unknown_source = event(&a, 0, unknown_receive, &mut o).await;
    let unknown_event = text(&unknown_source["receive"], "event_id");
    let unknown_input = rule_call(
        &a,
        json!({"kind":"observe","source_event_id":unknown_event,"fixture":"MESSAGE_GREETING"}),
        &mut o,
    )
    .await;
    assert_eq!(unknown_input["input"]["subject_id"], "170003");
    assert_eq!(observed["input"]["subject_id"], "170001");
    let e1 = automation(&a, reserve(&rule, greeting, &first.root), &mut o).await;

    let evaluation_id = text(&e1["evaluation"], "id");
    let admitted = automation(
        &a,
        json!({"kind":"read","evaluation_id":evaluation_id}),
        &mut o,
    )
    .await;
    assert_eq!(admitted, e1);
    assert_eq!(admitted["root"]["source"]["subject_id"], "170001");
    assert_eq!(admitted["root"]["key"]["source_event_id"], event_id);
    assert_eq!(admitted["root"]["intents_committed"], 0);
    assert_eq!(admitted["root"]["events_committed"], 0);
    assert_eq!(
        admitted["root"]["expires_at"].as_i64().unwrap()
            - admitted["root"]["created_at"].as_i64().unwrap(),
        86400
    );
    println!("DEV19_CRITERION_02=PASS");
    assert_eq!(admitted["reservation"]["state"], "RESERVED");
    assert_eq!(admitted["reservation"]["compute_upper_bound"], 10000);
    assert_eq!(admitted["reservation"]["compute_debited"], 10000);
    assert_eq!(admitted["reservation"]["intent_units"], 0);
    assert_eq!(admitted["reservation"]["event_units"], 0);
    assert_eq!(admitted["root"]["compute_debited"], 10000);
    println!("DEV19_CRITERION_03=PASS");
    let completed = automation(
        &a,
        json!({"kind":"complete","evaluation_id":evaluation_id}),
        &mut o,
    )
    .await;
    assert_eq!(completed["commit"]["status"], "MATCH");
    assert_eq!(completed["items"].as_array().unwrap().len(), 3);
    assert_eq!(completed["root"]["intents_committed"], 3);
    let root_id = text(&completed["root"], "id");
    let plan_id = text(&completed["plan"], "id");
    let mut operations = Vec::new();
    for (index, item) in completed["items"].as_array().unwrap().iter().enumerate() {
        assert_eq!(item["action"], rule["actions"][index]);
        assert_eq!(item["subject_id"], "170001");
        assert_eq!(item["resource_id"], "dev14.resource.a");
        assert_eq!(item["plan_id"], plan_id);
        let op = text(&item["outbox"], "operation_id");
        let out = read_op(&a, &op, &mut o).await;
        assert_eq!(out["effect"]["id"], item["outbox"]["effect_id"]);
        assert_eq!(out["action"]["id"], item["outbox"]["action_id"]);
        assert_eq!(
            out["effect"]["normalized_digest"],
            item["outbox"]["normalized_digest"]
        );
        let attribution = &out["effect"]["automation"];
        assert_eq!(attribution["root_id"], root_id);
        assert_eq!(attribution["evaluation_id"], evaluation_id);
        assert_eq!(attribution["plan_id"], plan_id);
        assert_eq!(attribution["item_id"], item["id"]);
        assert_eq!(out["effect"]["intent"]["action"], item["action"]);
        assert_eq!(out["effect"]["intent"]["provider_user_id"], "170001");
        assert_eq!(out["adapter_calls"], 0);
        operations.push(op);
    }
    println!("DEV19_CRITERION_04=PASS");
    let before = effects(
        &a,
        json!({"kind":"list","project_id":first.project}),
        &mut o,
    )
    .await;
    assert_eq!(
        automation(&a, reserve(&rule, greeting, &first.root), &mut o).await,
        completed
    );
    assert_eq!(
        automation(
            &a,
            json!({"kind":"complete","evaluation_id":evaluation_id}),
            &mut o
        )
        .await,
        completed
    );
    assert_eq!(
        effects(
            &a,
            json!({"kind":"list","project_id":first.project}),
            &mut o
        )
        .await,
        before
    );
    println!("DEV19_CRITERION_06=PASS");
    // Same ORIGINAL Inbox cause, distinct immutable versions consume its real8 intents.
    for (version, count) in [(2, 3usize), (3, 2usize)] {
        let mut next = rule.clone();
        next["version"] = json!(version);
        next["actions"] = json!(rule["actions"].as_array().unwrap()[..count].to_vec());
        save(&a, &next, &mut o).await;
        let e = automation(&a, reserve(&next, greeting, &first.root), &mut o).await;
        assert_eq!(e["root"]["id"], root_id);
        let eid = text(&e["evaluation"], "id");
        let c = automation(&a, json!({"kind":"complete","evaluation_id":eid}), &mut o).await;
        assert_eq!(c["commit"]["status"], "MATCH");
        assert_eq!(c["items"].as_array().unwrap().len(), count);
    }
    let before_zero = effects(
        &a,
        json!({"kind":"list","project_id":first.project}),
        &mut o,
    )
    .await;
    let mut overflow = rule.clone();
    overflow["version"] = json!(4);
    save(&a, &overflow, &mut o).await;
    let e = automation(&a, reserve(&overflow, greeting, &first.root), &mut o).await;
    assert_eq!(e["root"]["id"], root_id);
    assert_eq!(e["root"]["intents_committed"], 8);
    let over_id = text(&e["evaluation"], "id");
    let zero = automation(
        &a,
        json!({"kind":"complete","evaluation_id":over_id}),
        &mut o,
    )
    .await;
    assert_eq!(zero["commit"]["status"], "STOPPED");
    assert_eq!(zero["commit"]["reason"], "INTENT_CAPACITY");
    assert_eq!(zero["commit"]["committed_intents"], 0);
    assert_eq!(zero["commit"]["committed_events"], 0);
    assert!(zero["plan"].is_null());
    assert!(zero["items"].as_array().unwrap().is_empty());
    assert_eq!(zero["root"]["intents_committed"], 8);
    assert_eq!(
        effects(
            &a,
            json!({"kind":"list","project_id":first.project}),
            &mut o
        )
        .await,
        before_zero
    );
    println!("DEV19_CRITERION_05=PASS");
    let confirmed = run_ok(&a, &operations[0], &mut o).await;
    assert_eq!(confirmed["operation"]["status"], "CONFIRMED");
    assert_eq!(confirmed["adapter_calls"], 1);
    println!("DEV19_CRITERION_07=PASS");
    let unknown_input_id = text(&unknown_input["input"], "id");
    let u = automation(&a, reserve(&rule, &unknown_input_id, &first.root), &mut o).await;
    assert_ne!(u["root"]["id"], root_id);
    let uid = text(&u["evaluation"], "id");
    let unknown_plan = automation(&a, json!({"kind":"complete","evaluation_id":uid}), &mut o).await;
    assert_eq!(unknown_plan["commit"]["status"], "MATCH");
    let unknown_op = text(&unknown_plan["items"][0]["outbox"], "operation_id");
    let unknown = run_ok(&a, &unknown_op, &mut o).await;
    assert_eq!(unknown["operation"]["status"], "UNKNOWN");
    assert_eq!(unknown["adapter_calls"], 1);
    let queued = read_op(&a, &operations[1], &mut o).await;
    assert_eq!(queued["operation"]["status"], "QUEUED");
    assert_eq!(queued["adapter_calls"], 0);
    let kill = automation(
        &a,
        json!({"kind":"kill_read","resource_id":"dev14.resource.a"}),
        &mut o,
    )
    .await;
    let stopped=automation(&a,json!({"kind":"kill","resource_id":"dev14.resource.a","expected_epoch":kill["kill"]["epoch"],"enabled":false}),&mut o).await;
    assert_eq!(stopped["kill"]["enabled"], false);
    assert!(stopped["kill"]["epoch"].as_u64().unwrap() > kill["kill"]["epoch"].as_u64().unwrap());
    let blocked = run_ok(&a, &operations[1], &mut o).await;
    assert_eq!(blocked["dispatch"], "BLOCKED_CURRENT_SOURCE");
    let cancelled = read_op(&a, &operations[1], &mut o).await;
    assert_eq!(cancelled["operation"]["status"], "CANCELLED");
    assert_eq!(cancelled["adapter_calls"], 0);
    println!("DEV19_CRITERION_08=PASS");
    assert_eq!(read_op(&a, &unknown_op, &mut o).await, unknown);
    run_denied(&a, &unknown_op, &mut o).await;
    assert_eq!(read_op(&a, &unknown_op, &mut o).await, unknown);
    println!("DEV19_CRITERION_09=PASS");
    let rows = automation(
        &a,
        json!({"kind":"list","resource_id":"dev14.resource.a"}),
        &mut o,
    )
    .await;
    assert_eq!(rows["evaluations"].as_array().unwrap().len(), 5);
    assert_eq!(
        event(&a, 0, json!({"kind":"facts","event_id":event_id}), &mut o).await,
        baseline_facts
    );
    assert_eq!(
        preview(&a, &rule, greeting, &mut o).await["actions"],
        rule["actions"]
    );
    println!("DEV19_CRITERION_10=PASS");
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
#[ignore = "Root exact stable source + isolated TLS-PG runner required"]
fn dev19_functional() {
    std::thread::Builder::new()
        .name("dev19-functional".into())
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
