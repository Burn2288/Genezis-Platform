//! DEV20 preparation: accepted genuine Core helpers and safe static diagnostics; tickets await actual API.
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
    let credential = format!("dev20-synthetic-owner-{s}");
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
    project(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev20-synthetic-control"}),o).await;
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
    call(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev20-synthetic-control"}),o).await;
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
    call(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev20-synthetic-control"}),o).await;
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
    project(a,3,json!({"kind":"approve","approval":prep["approval"],"factor":control,"credential":"dev20-synthetic-control"}),o).await;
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
struct StaffFixture {
    subject: String,
    factor: String,
    credential: String,
    membership: String,
    grant: String,
    grant_version: Value,
}
async fn project_mutation(
    a: &mut DemoApp,
    slot: usize,
    factor: &str,
    credential: &str,
    reviewer: usize,
    review_factor: &str,
    review_credential: &str,
    mutation: Value,
    o: &mut Vec<u8>,
) -> Value {
    route("project", &json!({"kind":"prepare"}));
    let prep = detail(
        ok(a.project_with_peer(
            slot,
            json!({"kind":"prepare","mutation":mutation}),
            Some(reviewer),
        )
        .await),
        o,
    );
    let proof=project(a,slot,json!({"kind":"prove","challenge":prep["challenge"],"factor":factor,"credential":credential}),o).await;
    project(a,reviewer,json!({"kind":"approve","approval":prep["approval"],"factor":review_factor,"credential":review_credential}),o).await;
    route("project", &json!({"kind":"mutate"}));
    detail(ok(a.project_with_peer(slot,json!({"kind":"mutate","mutation":mutation,"proof":proof["proof"],"approval":prep["approval"]}),Some(reviewer)).await),o)
}
async fn invited_staff(a: &mut DemoApp, w: &Owner, control: &str, o: &mut Vec<u8>) -> StaffFixture {
    // Real invitation, factor enrollment and MAC Session transition; no UID-as-staff.
    let subject = a.identities().reviewer_one;
    let expires = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("synthetic UTC")
            .as_secs(),
    )
    .expect("UTC range")
        + 180;
    let invitation = json!({"recipient_subject_id":subject,"project_id":w.project,"role":"ADMIN","scope":{"kind":"PROJECT","project_id":w.project},"actions":["ticket.self","ticket.read","ticket.review","ticket.reply"],"delegable":false,"parent_grant_id":w.root,"expected_parent_version":1,"expires_at":expires,"recipient_audience":"dev10.fixture.bootstrap-a"});
    let issued = project_mutation(
        a,
        w.slot,
        &w.factor,
        &w.credential,
        3,
        control,
        "dev20-synthetic-control",
        json!({"domain":"team","mutation":{"kind":"invite","invitation":invitation}}),
        o,
    )
    .await;
    let invitation_id = text(&issued["change"], "invitation_id");
    let version = issued["change"]["invitation_version"].clone();
    let start = project(
        a,
        1,
        json!({"kind":"begin_invited","invitation_id":invitation_id,"expected_version":version}),
        o,
    )
    .await;
    let credential = "dev20-synthetic-staff-possession".to_owned();
    let enrolled=project(a,1,json!({"kind":"complete_factor","enrollment":start["enrollment"],"challenge":start["challenge"],"credential":credential}),o).await;
    assert_eq!(enrolled["tenant_authority"], false);
    let factor = text(&enrolled, "factor");
    let accepted=project_mutation(a,1,&factor,&credential,w.slot,&w.factor,&w.credential,json!({"domain":"team","mutation":{"kind":"accept","invitation_id":invitation_id,"expected_version":version}}),o).await;
    let status = project(a, 1, json!({"kind":"status"}), o).await;
    assert_eq!(status["tenant_id"], w.project);
    assert_eq!(status["session_purpose"], "STANDARD");
    let team = project(a, 0, json!({"kind":"team","project_id":w.project}), o).await;
    assert!(
        team["members"]
            .as_array()
            .expect("actual team")
            .iter()
            .any(|m| m["subject_id"] == subject && m["id"] == accepted["change"]["membership_id"])
    );
    StaffFixture {
        subject,
        factor,
        credential,
        membership: text(&accepted["change"], "membership_id"),
        grant: text(&accepted["change"], "grant_id"),
        grant_version: accepted["change"]["grant_version"].clone(),
    }
}
async fn staff_capabilities(
    a: &mut DemoApp,
    w: &Owner,
    control: &str,
    staff: &StaffFixture,
    o: &mut Vec<u8>,
) -> Value {
    project_mutation(a,w.slot,&w.factor,&w.credential,3,control,"dev20-synthetic-control",json!({"domain":"individual","mutation":{"kind":"issue","proposal":{"subject_id":staff.subject,"parent_grant_id":w.root,"expected_parent_version":1,"scope":{"kind":"PROJECT","project_id":w.project},"actions":["ticket.read","ticket.assign","ticket.review","ticket.reply","ticket.escalate","ticket.resolve","ticket.close","ticket.reopen","appeal.review","support.availability"],"delegable":false,"expires_at":null}}}),o).await
}
async fn journey() {
    let mut o = Vec::new();
    let mut a = ok(DemoApp::from_environment().await);
    let control = project(
        &mut a,
        3,
        json!({"kind":"control_enroll","credential":"dev20-synthetic-control"}),
        &mut o,
    )
    .await;
    assert_eq!(control["tenant_authority"], false);
    let control = text(&control, "factor");
    let author = owner(&mut a, 0, &control, &mut o).await;
    let staff = invited_staff(&mut a, &author, &control, &mut o).await;
    // Staff first has read/review/reply but NO assign/escalate/resolve/close.
    // Actual support denial must precede staff_capabilities when S4 service lands.
    // Existing rule_automation DemoApp is used only for this genuine Core prefix;
    // replace facade import with actual published support DemoApp, never guess it.
    assert_ne!(staff.subject, a.identities().target);
    panic!("DEV20_SUPPORT_NOT_WIRED: awaiting actual support command/readback API");
}

#[test]
#[ignore = "Root exact stable source + isolated TLS-PG runner required"]
fn dev20_functional() {
    std::thread::Builder::new()
        .name("dev20-functional".into())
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
