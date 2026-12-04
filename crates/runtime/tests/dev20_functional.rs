//! DEV20 preparation: accepted genuine Core helpers and safe static diagnostics; tickets await actual API.
#![allow(dead_code, unused_imports)]
#![cfg(all(
    target_os = "linux",
    feature = "dev07-isolated-harness",
    debug_assertions
))]
use genezis_runtime::support_tickets::{demo::DemoApp, shared::HoursProfile};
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
        Some("mutate") => "mutate",
        Some("reply") => "reply",
        Some("messages") => "messages",
        Some("history") => "history",
        Some("assignees") => "assignees",
        Some("availability") => "availability",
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

async fn support(a: &DemoApp, slot: usize, c: Value, o: &mut Vec<u8>) -> Value {
    route("support", &c);
    detail(ok(a.call(slot, c).await), o)
}
async fn support_denied(a: &DemoApp, slot: usize, c: Value, o: &mut Vec<u8>) {
    route("support", &c);
    let v = ok(a.call(slot, c).await);
    o.extend(serde_json::to_vec(&v).unwrap());
    assert_eq!(v["status"], "DENIED");
}
async fn ticket(a: &DemoApp, slot: usize, id: &str, view: &str, o: &mut Vec<u8>) -> Value {
    support(
        a,
        slot,
        json!({"kind":"read","ticket_id":id,"view":view}),
        o,
    )
    .await["ticket"]
        .clone()
}
fn mutation(t: &Value, key: &str, m: Value) -> Value {
    json!({"kind":"mutate","input":{"ticket_id":t["id"],"expected_version":t["version"],"idempotency_key":key,"mutation":m}})
}
async fn change(
    a: &DemoApp,
    slot: usize,
    t: &Value,
    key: &str,
    m: Value,
    o: &mut Vec<u8>,
) -> Value {
    let r = support(a, slot, mutation(t, key, m), o).await;
    let saved = ticket(
        a,
        slot,
        t["id"].as_str().unwrap(),
        if slot == 0 { "OWN" } else { "QUEUE" },
        o,
    )
    .await;
    assert_eq!(saved["version"], r["mutation"]["receipt"]["ticket_version"]);
    saved
}
async fn create_ticket(a: &DemoApp, kind: &str, key: &str, o: &mut Vec<u8>) -> Value {
    let mut input = json!({"community_id":"dev20-community","kind":kind,"body":format!("Synthetic {kind} opening message"),"expected_version":1,"idempotency_key":key});
    if kind == "APPEAL" {
        input["restriction_id"] = json!("dev20-own-measure-a");
    }
    let r = support(a, 0, json!({"kind":"create","input":input}), o).await;
    let id = text(&r["mutation"]["receipt"], "ticket_id");
    let t = ticket(a, 0, &id, "OWN", o).await;
    assert_eq!(t["state"], "OPEN");
    assert_eq!(t["kind"], kind);
    t
}
async fn pages(
    a: &DemoApp,
    slot: usize,
    id: &str,
    view: &str,
    kind: &str,
    o: &mut Vec<u8>,
) -> Vec<Value> {
    let mut after = 0u64;
    let mut all = Vec::new();
    for _ in 0..64 {
        let result = support(
            a,
            slot,
            json!({"kind":kind,"ticket_id":id,"view":view,"after_version":after,"limit":1}),
            o,
        )
        .await;
        let page = &result[kind];
        let items = page["items"].as_array().expect("actual bounded page");
        all.extend(items.iter().cloned());
        if page["next"].is_null() {
            return all;
        }
        let next = page["next"].as_u64().expect("actual cursor");
        assert!(next > after, "page must advance");
        after = next;
    }
    panic!("bounded synthetic history did not terminate");
}
async fn own_list(a: &DemoApp, o: &mut Vec<u8>) -> Vec<Value> {
    let mut after = Value::Null;
    let mut all = Vec::new();
    for _ in 0..16 {
        let r = support(
            a,
            0,
            json!({"kind":"list","view":"OWN","after_id":after,"limit":1}),
            o,
        )
        .await;
        all.extend(r["tickets"]["items"].as_array().unwrap().iter().cloned());
        if r["tickets"]["next"].is_null() {
            return all;
        }
        assert_ne!(r["tickets"]["next"], after);
        after = r["tickets"]["next"].clone();
    }
    panic!("bounded synthetic list did not terminate");
}
async fn journey() {
    let mut o = Vec::new();
    let mut a =
        ok(DemoApp::from_environment_with_hours(HoursProfile::SyntheticFridayAfterHours).await);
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
    let availability = support(
        &a,
        0,
        json!({"kind":"availability","community_id":"dev20-community"}),
        &mut o,
    )
    .await;
    assert_eq!(availability["availability"]["window_state"], "CLOSED");
    assert_eq!(availability["availability"]["time_zone"], "UTC");
    assert_eq!(
        availability["availability"]["next_window_start"],
        "2026-12-07T07:00:00Z"
    );
    let help = create_ticket(&a, "HELP", "dev20.help", &mut o).await;
    let complaint = create_ticket(&a, "COMPLAINT", "dev20.complaint", &mut o).await;
    let mut appeal = create_ticket(&a, "APPEAL", "dev20.appeal", &mut o).await;
    let id = text(&appeal, "id");
    let basis = appeal["basis"].clone();
    assert_eq!(basis["external_state"], "UNKNOWN");
    assert_eq!(basis["subject_id"], a.identities().target);
    let initial = pages(&a, 0, &id, "OWN", "messages", &mut o).await;
    assert_eq!(initial.len(), 1);
    assert_eq!(initial[0]["body"], "Synthetic APPEAL opening message");
    assert_eq!(initial[0]["visibility"], "PUBLIC");
    println!("DEV20_CRITERION_02=PASS");
    let own = own_list(&a, &mut o).await;
    assert_eq!(own.len(), 3);
    for t in [&help, &complaint, &appeal] {
        assert!(own.iter().any(|v| v["id"] == t["id"]));
    }
    println!("DEV20_CRITERION_03=PASS");
    support_denied(
        &a,
        2,
        json!({"kind":"read","ticket_id":id,"view":"OWN"}),
        &mut o,
    )
    .await;
    support_denied(
        &a,
        1,
        json!({"kind":"read","ticket_id":id,"view":"OWN"}),
        &mut o,
    )
    .await;
    support_denied(
        &a,
        1,
        mutation(
            &appeal,
            "dev20.insufficient",
            json!({"kind":"assign","assignee_id":staff.subject,"reason_code":"SYNTHETIC_ASSIGN"}),
        ),
        &mut o,
    )
    .await;
    assert_eq!(ticket(&a, 0, &id, "OWN", &mut o).await, appeal);
    println!("DEV20_CRITERION_04=PASS");
    staff_capabilities(&mut a, &author, &control, &staff, &mut o).await;
    let queue = support(
        &a,
        1,
        json!({"kind":"list","view":"QUEUE","queue_id":"GENERAL","limit":5}),
        &mut o,
    )
    .await;
    assert!(
        queue["tickets"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["id"] == id)
    );
    let candidates = support(
        &a,
        1,
        json!({"kind":"assignees","ticket_id":id,"limit":5}),
        &mut o,
    )
    .await;
    assert!(
        candidates["assignees"]["items"]
            .as_array()
            .unwrap()
            .contains(&json!(staff.subject))
    );
    appeal = change(
        &a,
        1,
        &appeal,
        "dev20.assign",
        json!({"kind":"assign","assignee_id":staff.subject,"reason_code":"SYNTHETIC_ASSIGN"}),
        &mut o,
    )
    .await;
    assert_eq!(appeal["state"], "ASSIGNED");
    assert_eq!(appeal["assignee_id"], staff.subject);
    println!("DEV20_CRITERION_05=PASS");
    let stale = appeal.clone();
    appeal = change(
        &a,
        1,
        &appeal,
        "dev20.review",
        json!({"kind":"start_review"}),
        &mut o,
    )
    .await;
    assert_eq!(appeal["state"], "IN_REVIEW");
    support_denied(
        &a,
        1,
        mutation(&stale, "dev20.stale", json!({"kind":"start_review"})),
        &mut o,
    )
    .await;
    let reply=support(&a,1,json!({"kind":"reply","input":{"ticket_id":id,"expected_version":appeal["version"],"idempotency_key":"dev20.reply","body":"Synthetic public staff reply","visibility":"PUBLIC"}}),&mut o).await;
    appeal = ticket(&a, 1, &id, "QUEUE", &mut o).await;
    assert_eq!(
        appeal["version"],
        reply["mutation"]["receipt"]["ticket_version"]
    );
    assert_eq!(appeal["state"], "IN_REVIEW");
    support(&a,1,json!({"kind":"reply","input":{"ticket_id":id,"expected_version":appeal["version"],"idempotency_key":"dev20.private","body":"Synthetic staff internal note","visibility":"STAFF_ONLY"}}),&mut o).await;
    appeal = ticket(&a, 1, &id, "QUEUE", &mut o).await;
    let own_messages = pages(&a, 0, &id, "OWN", "messages", &mut o).await;
    let staff_messages = pages(&a, 1, &id, "QUEUE", "messages", &mut o).await;
    assert_eq!(own_messages.len(), 2);
    assert_eq!(staff_messages.len(), 3);
    assert!(own_messages.iter().all(|m| m["visibility"] == "PUBLIC"));
    assert!(
        own_messages
            .iter()
            .any(|m| m["body"] == "Synthetic public staff reply")
    );
    println!("DEV20_CRITERION_06=PASS");
    appeal=change(&a,1,&appeal,"dev20.escalate",json!({"kind":"escalate","target_queue_id":"ESCALATED","reason_code":"SYNTHETIC_ESCALATION"}),&mut o).await;
    assert_eq!(appeal["state"], "OPEN");
    assert_eq!(appeal["queue_id"], "ESCALATED");
    assert!(appeal["assignee_id"].is_null());
    appeal = change(
        &a,
        1,
        &appeal,
        "dev20.reassign",
        json!({"kind":"assign","assignee_id":staff.subject,"reason_code":"SYNTHETIC_REASSIGN"}),
        &mut o,
    )
    .await;
    appeal = change(
        &a,
        1,
        &appeal,
        "dev20.rereview",
        json!({"kind":"start_review"}),
        &mut o,
    )
    .await;
    println!("DEV20_CRITERION_07=PASS");
    support_denied(
        &a,
        1,
        mutation(&appeal, "dev20.invalidclose", json!({"kind":"close"})),
        &mut o,
    )
    .await;
    assert_eq!(ticket(&a, 1, &id, "QUEUE", &mut o).await, appeal);
    appeal = change(
        &a,
        1,
        &appeal,
        "dev20.appealreview",
        json!({"kind":"appeal_review","decision":"UPHOLD","reason_code":"SYNTHETIC_UPHOLD"}),
        &mut o,
    )
    .await;
    assert_eq!(appeal["review"]["decision"], "UPHOLD");
    appeal=change(&a,1,&appeal,"dev20.resolve",json!({"kind":"resolve","outcome":"UPHELD","participant_reason":"Synthetic recorded appeal decision"}),&mut o).await;
    assert_eq!(appeal["state"], "RESOLVED");
    assert_eq!(appeal["resolution"]["outcome"], "UPHELD");
    appeal = change(
        &a,
        1,
        &appeal,
        "dev20.close",
        json!({"kind":"close"}),
        &mut o,
    )
    .await;
    assert_eq!(appeal["state"], "CLOSED");
    assert!(appeal["closed_at"].is_number());
    assert_eq!(appeal["basis"], basis);
    let closed = appeal.clone();
    println!("DEV20_CRITERION_08=PASS");
    let before_history = pages(&a, 0, &id, "OWN", "history", &mut o).await;
    assert!(
        before_history
            .iter()
            .any(|h| h["state"] == "CLOSED" && h["resolution"]["outcome"] == "UPHELD")
    );
    let current = ticket(&a, 0, &id, "OWN", &mut o).await;
    appeal = change(
        &a,
        0,
        &current,
        "dev20.reopen",
        json!({"kind":"reopen","body":"Synthetic author follow-up"}),
        &mut o,
    )
    .await;
    assert_eq!(appeal["state"], "OPEN");
    assert_eq!(appeal["basis"], basis);
    let history = pages(&a, 0, &id, "OWN", "history", &mut o).await;
    for h in before_history {
        assert!(history.contains(&h));
    }
    assert!(
        history
            .iter()
            .any(|h| h["state"] == "CLOSED" && h["closed_at"] == closed["closed_at"])
    );
    let messages = pages(&a, 0, &id, "OWN", "messages", &mut o).await;
    assert_eq!(messages.len(), 3);
    assert!(
        messages
            .iter()
            .any(|m| m["body"] == "Synthetic author follow-up")
    );
    println!("DEV20_CRITERION_09=PASS");
    assert_eq!(
        support(
            &a,
            0,
            json!({"kind":"availability","community_id":"dev20-community"}),
            &mut o
        )
        .await,
        availability
    );
    assert_eq!(own_list(&a, &mut o).await.len(), 3);
    let status = project(&mut a, 1, json!({"kind":"status"}), &mut o).await;
    assert_eq!(status["tenant_id"], author.project);
    println!("DEV20_CRITERION_10=PASS");
    // Support-only journey has no bot-token producer. Scan the actual runtime DB/MAC
    // secrets and any existing custody token files privately against responses/audit.
    use sqlx::Connection;
    let mut db_credential =
        std::fs::read("/run/dev10-secrets/database/1").expect("private DB input");
    let options: sqlx::postgres::PgConnectOptions = std::str::from_utf8(&db_credential)
        .expect("DB input encoding")
        .parse()
        .expect("DB options");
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
    let mut mac = std::fs::read("/run/dev10-secrets/dev10_session_mac/1").expect("private MAC");
    for secret in [&db_credential, &mac] {
        assert!(!secret.is_empty());
        assert!(
            !o.windows(secret.len()).any(|w| w == secret),
            "private material in ordinary surface"
        );
    }
    db_credential.fill(0);
    mac.fill(0);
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
