//! DEV-21 single connected 10-criterion functional integration test for
//! OP_CASE & Scoped Diagnostics (`FC-OP-JIT`, `FC-DIAG-OWNER`,
//! `FC-DIAG-REDACT`, `FC-DIAG-CASE-LINK`) over isolated TLS-PG.
#![allow(dead_code, unused_imports)]
#![cfg(all(
    target_os = "linux",
    feature = "dev07-isolated-harness",
    debug_assertions
))]

use genezis_runtime::op_case::demo::DemoApp;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const CONTROL_CREDENTIAL: &str = "dev21-synthetic-control";
const SENSITIVE_TICKET_BODY: &str = "DEV21_SENSITIVE_TICKET_BODY_SECRET";
const SENSITIVE_STAFF_NOTE: &str = "DEV21_STAFF_ONLY_SECRET_NOTE";
const SENSITIVE_FOREIGN_BODY: &str = "DEV21_FOREIGN_TICKET_SECRET_BODY";
const DEPLOYMENT_ID: &str = "dev21.deployment.isolated.v1";

const ALLOWED_DIAG_CODES: &[&str] = &[
    "SUPPORT_TICKET_OPEN",
    "SUPPORT_TICKET_LIFECYCLE",
    "SUPPORT_APPEAL_BASIS",
    "INBOX_EVENT_OBSERVED",
    "OUTBOX_OPERATION_STATE",
    "RULES_EVALUATION_RESULT",
    "AUTOMATION_BUDGET_STATE",
    "AUTHORITY_CHECK_EVENT",
];

const ALLOWED_DIAG_COMPONENTS: &[&str] = &[
    "SUPPORT",
    "INBOX",
    "OUTBOX",
    "RULES",
    "AUTOMATION",
    "AUTHORITY",
    "OTHER",
];

const ALLOWED_DIAG_SEVERITIES: &[&str] = &["INFO", "WARN", "ERROR"];
const ALLOWED_DIAG_RESULTS: &[&str] = &["OK", "DENIED", "FAILED", "UNKNOWN"];

const CLOSED_DIAG_ROW_KEYS: &[&str] = &[
    "attempt_state",
    "code",
    "component",
    "diagnostic_id",
    "error_class",
    "occurred_at",
    "operation_state",
    "resource_id",
    "result",
    "severity",
];

fn ok<T>(r: Result<T, &'static str>) -> T {
    r.unwrap_or_else(|e| panic!("fixture route: {e}"))
}

thread_local! {
    static ROUTE: std::cell::Cell<(&'static str, &'static str)> =
        const { std::cell::Cell::new(("setup", "unknown")) };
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
        Some("prepare") => "prepare",
        Some("prove") => "prove",
        Some("mutate") => "mutate",
        Some("begin_invited") => "begin_invited",
        Some("team") => "team",
        Some("read") => "read",
        Some("list") => "list",
        Some("reply") => "reply",
        Some("messages") => "messages",
        Some("history") => "history",
        Some("seed_trust") => "seed_trust",
        Some("login_begin") => "login_begin",
        Some("login_complete") => "login_complete",
        Some("session_read") => "session_read",
        Some("session_revoke") => "session_revoke",
        Some("step_up_begin") => "step_up_begin",
        Some("step_up_complete") => "step_up_complete",
        Some("open_case") => "open_case",
        Some("request_jit") => "request_jit",
        Some("decide_jit") => "decide_jit",
        Some("revoke_jit") => "revoke_jit",
        Some("jit_status") => "jit_status",
        Some("diagnostics_read") => "diagnostics_read",
        Some("history_read") => "history_read",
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
        ROUTE.with(|r| r.get().0),
        ROUTE.with(|r| r.get().1)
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

async fn support(a: &DemoApp, slot: usize, c: Value, o: &mut Vec<u8>) -> Value {
    route("support", &c);
    detail(ok(a.support_call(slot, c).await), o)
}

async fn support_denied(a: &DemoApp, slot: usize, c: Value, o: &mut Vec<u8>) {
    route("support", &c);
    let v = ok(a.support_call(slot, c).await);
    o.extend(serde_json::to_vec(&v).expect("safe denial"));
    assert_eq!(v["status"], "DENIED", "support route must fail closed");
}

async fn op_auth_ok(a: &DemoApp, c: Value, o: &mut Vec<u8>) -> Value {
    route("op_auth", &c);
    detail(ok(a.op_auth(c).await), o)
}

async fn op_auth_denied(a: &DemoApp, c: Value, o: &mut Vec<u8>) {
    route("op_auth", &c);
    let v = ok(a.op_auth(c).await);
    o.extend(serde_json::to_vec(&v).expect("safe denial"));
    assert_eq!(v["status"], "DENIED", "op_auth route must fail closed");
}

async fn op_case_ok(a: &DemoApp, op_slot: usize, c: Value, o: &mut Vec<u8>) -> Value {
    route("op_case", &c);
    detail(ok(a.op_case(op_slot, c).await), o)
}

async fn op_case_denied(a: &DemoApp, op_slot: usize, c: Value, o: &mut Vec<u8>) {
    route("op_case", &c);
    let v = ok(a.op_case(op_slot, c).await);
    o.extend(serde_json::to_vec(&v).expect("safe denial"));
    assert_eq!(v["status"], "DENIED", "op_case route must fail closed");
}

async fn op_read_ok(a: &DemoApp, op_slot: usize, c: Value, o: &mut Vec<u8>) -> Value {
    route("op_read", &c);
    detail(ok(a.op_read(op_slot, c).await), o)
}

async fn op_read_denied(a: &DemoApp, op_slot: usize, c: Value, o: &mut Vec<u8>) {
    route("op_read", &c);
    let v = ok(a.op_read(op_slot, c).await);
    o.extend(serde_json::to_vec(&v).expect("safe denial"));
    assert_eq!(v["status"], "DENIED", "op_read route must fail closed");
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
        json!({"kind": "create", "name": format!("DEV21 synthetic project {s}")}),
        o,
    )
    .await;
    assert_eq!(p["state"], "STAGED");
    let id = text(&p, "project_id");
    route("project", &json!({"kind": "review_first"}));
    detail(
        ok(
            a.project_with_peer(3, json!({"kind": "review_first", "project_id": id}), Some(s))
                .await,
        ),
        o,
    );
    let start = project(a, s, json!({"kind": "begin_first", "project_id": id}), o).await;
    let enrollment = text(&start, "enrollment");
    let credential = format!("dev21-synthetic-owner-{s}");
    let f = project(
        a,
        s,
        json!({
            "kind": "complete_factor",
            "enrollment": enrollment,
            "challenge": start["challenge"],
            "credential": credential
        }),
        o,
    )
    .await;
    let factor = text(&f, "factor");
    let prep = project(
        a,
        s,
        json!({"kind": "prepare_owner", "project_id": id, "enrollment": enrollment}),
        o,
    )
    .await;
    let proof = project(
        a,
        s,
        json!({
            "kind": "prove_owner",
            "project_id": id,
            "enrollment": enrollment,
            "challenge": prep["challenge"],
            "factor": factor,
            "credential": credential
        }),
        o,
    )
    .await;
    project(
        a,
        3,
        json!({
            "kind": "approve",
            "approval": prep["approval"],
            "factor": control,
            "credential": CONTROL_CREDENTIAL
        }),
        o,
    )
    .await;
    route("project", &json!({"kind": "activate_owner"}));
    let raw = ok(a
        .project(
            s,
            json!({
                "kind": "activate_owner",
                "project_id": id,
                "enrollment": enrollment,
                "proof": proof["proof"],
                "approval": prep["approval"]
            }),
        )
        .await);
    assert_eq!(raw["private_cookie_rotated"], true);
    let active = detail(raw, o);
    assert_eq!(active["status"], "ACTIVE");
    let status = project(a, s, json!({"kind": "status"}), o).await;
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
}

#[allow(clippy::too_many_arguments)]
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
    route("project", &json!({"kind": "prepare"}));
    let prep = detail(
        ok(a.project_with_peer(
            slot,
            json!({"kind": "prepare", "mutation": mutation}),
            Some(reviewer),
        )
        .await),
        o,
    );
    let proof = project(
        a,
        slot,
        json!({
            "kind": "prove",
            "challenge": prep["challenge"],
            "factor": factor,
            "credential": credential
        }),
        o,
    )
    .await;
    project(
        a,
        reviewer,
        json!({
            "kind": "approve",
            "approval": prep["approval"],
            "factor": review_factor,
            "credential": review_credential
        }),
        o,
    )
    .await;
    route("project", &json!({"kind": "mutate"}));
    detail(
        ok(a.project_with_peer(
            slot,
            json!({
                "kind": "mutate",
                "mutation": mutation,
                "proof": proof["proof"],
                "approval": prep["approval"]
            }),
            Some(reviewer),
        )
        .await),
        o,
    )
}

async fn invited_staff(a: &mut DemoApp, w: &Owner, control: &str, o: &mut Vec<u8>) -> StaffFixture {
    let subject = a.identities().reviewer_one;
    let expires = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("synthetic UTC")
            .as_secs(),
    )
    .expect("UTC range")
        + 180;
    let invitation = json!({
        "recipient_subject_id": subject,
        "project_id": w.project,
        "role": "ADMIN",
        "scope": {"kind": "PROJECT", "project_id": w.project},
        "actions": ["ticket.self", "ticket.read", "ticket.review", "ticket.reply"],
        "delegable": false,
        "parent_grant_id": w.root,
        "expected_parent_version": 1,
        "expires_at": expires,
        "recipient_audience": "dev10.fixture.bootstrap-a"
    });
    let issued = project_mutation(
        a,
        w.slot,
        &w.factor,
        &w.credential,
        3,
        control,
        CONTROL_CREDENTIAL,
        json!({"domain": "team", "mutation": {"kind": "invite", "invitation": invitation}}),
        o,
    )
    .await;
    let invitation_id = text(&issued["change"], "invitation_id");
    let version = issued["change"]["invitation_version"].clone();
    let start = project(
        a,
        1,
        json!({
            "kind": "begin_invited",
            "invitation_id": invitation_id,
            "expected_version": version
        }),
        o,
    )
    .await;
    let credential = "dev21-synthetic-staff-possession".to_owned();
    let enrolled = project(
        a,
        1,
        json!({
            "kind": "complete_factor",
            "enrollment": start["enrollment"],
            "challenge": start["challenge"],
            "credential": credential
        }),
        o,
    )
    .await;
    assert_eq!(enrolled["tenant_authority"], false);
    let factor = text(&enrolled, "factor");
    project_mutation(
        a,
        1,
        &factor,
        &credential,
        w.slot,
        &w.factor,
        &w.credential,
        json!({
            "domain": "team",
            "mutation": {
                "kind": "accept",
                "invitation_id": invitation_id,
                "expected_version": version
            }
        }),
        o,
    )
    .await;
    let status = project(a, 1, json!({"kind": "status"}), o).await;
    assert_eq!(status["tenant_id"], w.project);
    assert_eq!(status["session_purpose"], "STANDARD");
    StaffFixture {
        subject,
        factor,
        credential,
    }
}

async fn staff_capabilities(
    a: &mut DemoApp,
    w: &Owner,
    control: &str,
    staff: &StaffFixture,
    o: &mut Vec<u8>,
) -> Value {
    project_mutation(
        a,
        w.slot,
        &w.factor,
        &w.credential,
        3,
        control,
        CONTROL_CREDENTIAL,
        json!({
            "domain": "individual",
            "mutation": {
                "kind": "issue",
                "proposal": {
                    "subject_id": staff.subject,
                    "parent_grant_id": w.root,
                    "expected_parent_version": 1,
                    "scope": {"kind": "PROJECT", "project_id": w.project},
                    "actions": [
                        "ticket.read",
                        "ticket.assign",
                        "ticket.review",
                        "ticket.reply",
                        "ticket.escalate",
                        "ticket.resolve",
                        "ticket.close",
                        "ticket.reopen",
                        "appeal.review",
                        "support.availability"
                    ],
                    "delegable": false,
                    "expires_at": null
                }
            }
        }),
        o,
    )
    .await
}

async fn read_ticket(a: &DemoApp, slot: usize, id: &str, view: &str, o: &mut Vec<u8>) -> Value {
    support(
        a,
        slot,
        json!({"kind": "read", "ticket_id": id, "view": view}),
        o,
    )
    .await["ticket"]
        .clone()
}

async fn support_pages(
    a: &DemoApp,
    slot: usize,
    id: &str,
    view: &str,
    kind: &str,
    limit: usize,
    o: &mut Vec<u8>,
) -> Vec<Value> {
    let mut after = 0u64;
    let mut all = Vec::new();
    for _ in 0..64 {
        let result = support(
            a,
            slot,
            json!({
                "kind": kind,
                "ticket_id": id,
                "view": view,
                "after_version": after,
                "limit": limit
            }),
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
    panic!("bounded synthetic support pagination did not terminate");
}

async fn step_up_proof(a: &DemoApp, op_slot: usize, intent: Value, o: &mut Vec<u8>) -> String {
    let begun = op_case_ok(
        a,
        op_slot,
        json!({"kind": "step_up_begin", "intent": intent}),
        o,
    )
    .await;
    let challenge_id = text(&begun, "challenge_id");
    let completed = op_case_ok(
        a,
        op_slot,
        json!({"kind": "step_up_complete", "challenge_id": challenge_id}),
        o,
    )
    .await;
    text(&completed, "proof_id")
}

fn assert_closed_diagnostic_page(page: &Value, forbidden: &[&str]) {
    let wire = serde_json::to_string(page).expect("serialize diagnostic page");
    assert!(wire.len() <= 8192, "diagnostic wire payload exceeds 8192 bytes");
    let lower = wire.to_ascii_lowercase();
    for needle in [
        "postgresql://",
        "postgres://",
        "-----begin",
        "private key",
        "staff_only",
        "secret_hash",
        "init_secret",
    ] {
        assert!(
            !lower.contains(needle),
            "forbidden sensitive pattern present in diagnostics wire output"
        );
    }
    for value in forbidden {
        assert!(!value.is_empty(), "forbidden value must be non-empty");
        assert!(
            !wire.contains(value),
            "disallowed tenant/secret value leaked in diagnostics wire output"
        );
    }

    let expected_keys: BTreeSet<&str> = CLOSED_DIAG_ROW_KEYS.iter().copied().collect();
    let rows = page["rows"].as_array().expect("diagnostic rows array");
    assert!(!rows.is_empty(), "diagnostic rows must be non-empty");
    for row in rows {
        let obj = row.as_object().expect("diagnostic row object");
        let actual_keys: BTreeSet<&str> = obj.keys().map(String::as_str).collect();
        assert_eq!(actual_keys, expected_keys, "diagnostic row must match closed schema");
        let diag_id = obj["diagnostic_id"].as_str().expect("diagnostic_id string");
        assert!(!diag_id.is_empty(), "diagnostic_id non-empty");
        assert!(obj["occurred_at"].is_i64(), "occurred_at i64");
        let component = obj["component"].as_str().expect("component string");
        assert!(
            ALLOWED_DIAG_COMPONENTS.contains(&component),
            "component in closed enum"
        );
        let code = obj["code"].as_str().expect("code string");
        assert!(
            ALLOWED_DIAG_CODES.contains(&code),
            "code in closed allowlist"
        );
        let severity = obj["severity"].as_str().expect("severity string");
        assert!(
            ALLOWED_DIAG_SEVERITIES.contains(&severity),
            "severity in closed enum"
        );
        let result = obj["result"].as_str().expect("result string");
        assert!(
            ALLOWED_DIAG_RESULTS.contains(&result),
            "result in closed enum"
        );
    }
}

async fn journey() {
    let mut o = Vec::new();
    let mut a = ok(DemoApp::from_environment().await);

    // -------------------------------------------------------------------------
    // Setup: genuine DEV-13/20 tenants, owner (slot 0), invited staff (slot 1),
    // independent control (slot 3), foreign owner (slot 2), and real tickets.
    // -------------------------------------------------------------------------
    let control = project(
        &mut a,
        3,
        json!({"kind": "control_enroll", "credential": CONTROL_CREDENTIAL}),
        &mut o,
    )
    .await;
    assert_eq!(control["tenant_authority"], false);
    let control = text(&control, "factor");

    let author = owner(&mut a, 0, &control, &mut o).await;
    let staff = invited_staff(&mut a, &author, &control, &mut o).await;
    staff_capabilities(&mut a, &author, &control, &staff, &mut o).await;
    let foreign = owner(&mut a, 2, &control, &mut o).await;
    assert_ne!(author.project, foreign.project);

    let res_a = "dev21.resource.a";
    let res_b = "dev21.resource.b";

    // Genuine DEV-20 support ticket in tenant_a with sensitive opening body
    // and sensitive STAFF_ONLY internal note.
    let created_a = support(
        &a,
        0,
        json!({
            "kind": "create",
            "input": {
                "community_id": "dev20-community",
                "kind": "HELP",
                "body": SENSITIVE_TICKET_BODY,
                "expected_version": 1,
                "idempotency_key": "dev21.ticket.a.create"
            }
        }),
        &mut o,
    )
    .await;
    let ticket_a_id = text(&created_a["mutation"]["receipt"], "ticket_id");
    let mut ticket_a = read_ticket(&a, 0, &ticket_a_id, "OWN", &mut o).await;
    assert_eq!(ticket_a["state"], "OPEN");

    support(
        &a,
        1,
        json!({
            "kind": "mutate",
            "input": {
                "ticket_id": ticket_a_id,
                "expected_version": ticket_a["version"],
                "idempotency_key": "dev21.ticket.a.assign",
                "mutation": {
                    "kind": "assign",
                    "assignee_id": staff.subject,
                    "reason_code": "DEV21_ASSIGN"
                }
            }
        }),
        &mut o,
    )
    .await;
    ticket_a = read_ticket(&a, 1, &ticket_a_id, "QUEUE", &mut o).await;
    assert_eq!(ticket_a["state"], "ASSIGNED");

    support(
        &a,
        1,
        json!({
            "kind": "mutate",
            "input": {
                "ticket_id": ticket_a_id,
                "expected_version": ticket_a["version"],
                "idempotency_key": "dev21.ticket.a.review",
                "mutation": {"kind": "start_review"}
            }
        }),
        &mut o,
    )
    .await;
    ticket_a = read_ticket(&a, 1, &ticket_a_id, "QUEUE", &mut o).await;
    assert_eq!(ticket_a["state"], "IN_REVIEW");

    support(
        &a,
        1,
        json!({
            "kind": "reply",
            "input": {
                "ticket_id": ticket_a_id,
                "expected_version": ticket_a["version"],
                "idempotency_key": "dev21.ticket.a.staff_only",
                "body": SENSITIVE_STAFF_NOTE,
                "visibility": "STAFF_ONLY"
            }
        }),
        &mut o,
    )
    .await;
    ticket_a = read_ticket(&a, 1, &ticket_a_id, "QUEUE", &mut o).await;

    // Separate genuine DEV-20 ticket on foreign owner slot 2 (tenant_b).
    let created_foreign = support(
        &a,
        2,
        json!({
            "kind": "create",
            "input": {
                "community_id": "dev20-community",
                "kind": "HELP",
                "body": SENSITIVE_FOREIGN_BODY,
                "expected_version": 1,
                "idempotency_key": "dev21.ticket.foreign.create"
            }
        }),
        &mut o,
    )
    .await;
    let ticket_foreign_id = text(&created_foreign["mutation"]["receipt"], "ticket_id");
    let ticket_foreign = read_ticket(&a, 2, &ticket_foreign_id, "OWN", &mut o).await;
    assert_eq!(ticket_foreign["state"], "OPEN");
    support_denied(
        &a,
        0,
        json!({"kind": "read", "ticket_id": ticket_foreign_id, "view": "OWN"}),
        &mut o,
    )
    .await;

    // -------------------------------------------------------------------------
    // Criterion 2: Separate synthetic OP trust + login identification + uv=false denial.
    // -------------------------------------------------------------------------
    route("op_auth", &json!({"kind": "seed_trust"}));
    let seeded = detail(
        ok(a.op_seed_trust(
            vec![author.project.clone()],
            vec![res_a.to_owned(), res_b.to_owned()],
        )
        .await),
        &mut o,
    );
    assert_eq!(seeded["trust_head"]["deployment_id"], DEPLOYMENT_ID);

    // Negative login: uv = false MUST be rejected and establish no session.
    let bad_login = op_auth_ok(
        &a,
        json!({"kind": "login_begin", "roster_id": "dev21.roster.requester.1"}),
        &mut o,
    )
    .await;
    op_auth_denied(
        &a,
        json!({
            "kind": "login_complete",
            "op_slot": 0,
            "challenge_id": bad_login["challenge_id"],
            "uv": false
        }),
        &mut o,
    )
    .await;
    op_auth_denied(&a, json!({"kind": "session_read", "op_slot": 0}), &mut o).await;

    // Requester login (op_slot = 0).
    let req_chal = op_auth_ok(
        &a,
        json!({"kind": "login_begin", "roster_id": "dev21.roster.requester.1"}),
        &mut o,
    )
    .await;
    let req_login = op_auth_ok(
        &a,
        json!({
            "kind": "login_complete",
            "op_slot": 0,
            "challenge_id": req_chal["challenge_id"],
            "uv": true
        }),
        &mut o,
    )
    .await;
    assert_eq!(req_login["role"], "REQUESTER");
    assert_eq!(req_login["roster_id"], "dev21.roster.requester.1");
    let req_principal_id = text(&req_login, "principal_id");
    let ids = a.identities();
    assert_ne!(req_principal_id, ids.target);
    assert_ne!(req_principal_id, ids.reviewer_one);
    assert_ne!(req_principal_id, ids.reviewer_two);
    assert_ne!(req_principal_id, ids.invited);

    let req_sess = op_auth_ok(&a, json!({"kind": "session_read", "op_slot": 0}), &mut o).await;
    assert_eq!(req_sess["active"], true);
    assert_eq!(req_sess["principal_id"], req_principal_id);
    assert_eq!(req_sess["role"], "REQUESTER");

    // Independent authorizer login (op_slot = 1).
    let auth_chal = op_auth_ok(
        &a,
        json!({"kind": "login_begin", "roster_id": "dev21.roster.authorizer.1"}),
        &mut o,
    )
    .await;
    let auth_login = op_auth_ok(
        &a,
        json!({
            "kind": "login_complete",
            "op_slot": 1,
            "challenge_id": auth_chal["challenge_id"],
            "uv": true
        }),
        &mut o,
    )
    .await;
    assert_eq!(auth_login["role"], "AUTHORIZER");
    assert_eq!(auth_login["roster_id"], "dev21.roster.authorizer.1");
    let auth_principal_id = text(&auth_login, "principal_id");
    assert_ne!(auth_principal_id, req_principal_id);

    let auth_sess = op_auth_ok(&a, json!({"kind": "session_read", "op_slot": 1}), &mut o).await;
    assert_eq!(auth_sess["active"], true);
    assert_eq!(auth_sess["principal_id"], auth_principal_id);
    assert_eq!(auth_sess["role"], "AUTHORIZER");
    println!("DEV21_CRITERION_02=PASS");

    // -------------------------------------------------------------------------
    // Criterion 3: Open TenantCase + step-up request_jit -> Pending JitGrant & OpApproval.
    // -------------------------------------------------------------------------
    let opened = op_case_ok(
        &a,
        0,
        json!({
            "kind": "open_case",
            "input": {
                "scope": {
                    "kind": "TENANT_CASE",
                    "tenant_id": author.project,
                    "ticket_id": ticket_a_id,
                    "resource_ids": [res_a]
                },
                "reason_code": "TICKET_DIAGNOSTICS",
                "requested_actions": ["DIAGNOSTICS_READ"],
                "duration_seconds": 1800,
                "idempotency_key": "dev21.open.case.a"
            }
        }),
        &mut o,
    )
    .await;
    assert_eq!(opened["case"]["state"], "OPEN");
    assert_eq!(opened["case"]["version"], 1);
    assert_eq!(opened["case"]["operator_principal_id"], req_principal_id);
    let case_a_id = text(&opened["case"], "id");

    let req_jit_proof = step_up_proof(
        &a,
        0,
        json!({
            "target": "jit_request",
            "case_id": case_a_id,
            "requested_duration_seconds": 300,
            "expected_version": 1
        }),
        &mut o,
    )
    .await;
    let req_jit = op_case_ok(
        &a,
        0,
        json!({
            "kind": "request_jit",
            "input": {
                "case_id": case_a_id,
                "requested_duration_seconds": 300,
                "proof_id": req_jit_proof,
                "idempotency_key": "dev21.request.jit.a"
            }
        }),
        &mut o,
    )
    .await;
    assert_eq!(req_jit["grant"]["state"], "PENDING");
    assert_eq!(req_jit["grant"]["version"], 1);
    assert_eq!(req_jit["grant"]["case_id"], case_a_id);
    assert_eq!(req_jit["approval"]["state"], "PENDING");
    assert_eq!(req_jit["approval"]["approver_principal_id"], auth_principal_id);
    assert_eq!(req_jit["receipt"]["command"], "OP_JIT_REQUEST");
    let grant_a_id = text(&req_jit["grant"], "id");
    println!("DEV21_CRITERION_03=PASS");

    // -------------------------------------------------------------------------
    // Criterion 4: Pre-ACTIVE jit_status readable; diagnostics_read DENIED.
    // -------------------------------------------------------------------------
    let pre_status = op_read_ok(
        &a,
        0,
        json!({"kind": "jit_status", "case_id": case_a_id, "grant_id": grant_a_id}),
        &mut o,
    )
    .await;
    assert_eq!(pre_status["status"]["effective_state"], "PENDING");
    assert_eq!(pre_status["status"]["stored_grant_state"], "PENDING");
    assert_eq!(pre_status["status"]["diagnostics_ready"], false);
    assert_eq!(pre_status["status"]["grant_id"], grant_a_id);

    op_read_denied(
        &a,
        0,
        json!({
            "kind": "diagnostics_read",
            "case_id": case_a_id,
            "grant_id": grant_a_id,
            "ticket_id": ticket_a_id,
            "resource_id": res_a,
            "limit": 10,
            "cursor": null
        }),
        &mut o,
    )
    .await;
    println!("DEV21_CRITERION_04=PASS");

    // -------------------------------------------------------------------------
    // Criterion 5: Self-approval DENIED; independent authorizer activates grant.
    // -------------------------------------------------------------------------
    let self_decide_proof = step_up_proof(
        &a,
        0,
        json!({
            "target": "jit_decide",
            "case_id": case_a_id,
            "grant_id": grant_a_id,
            "approve": true,
            "expected_version": 1
        }),
        &mut o,
    )
    .await;
    op_case_denied(
        &a,
        0,
        json!({
            "kind": "decide_jit",
            "input": {
                "grant_id": grant_a_id,
                "approve": true,
                "expected_version": 1,
                "proof_id": self_decide_proof,
                "idempotency_key": "dev21.self.decide.denied"
            }
        }),
        &mut o,
    )
    .await;

    let auth_decide_proof = step_up_proof(
        &a,
        1,
        json!({
            "target": "jit_decide",
            "case_id": case_a_id,
            "grant_id": grant_a_id,
            "approve": true,
            "expected_version": 1
        }),
        &mut o,
    )
    .await;
    let decided = op_case_ok(
        &a,
        1,
        json!({
            "kind": "decide_jit",
            "input": {
                "grant_id": grant_a_id,
                "approve": true,
                "expected_version": 1,
                "proof_id": auth_decide_proof,
                "idempotency_key": "dev21.decide.jit.a"
            }
        }),
        &mut o,
    )
    .await;
    assert_eq!(decided["grant"]["state"], "ACTIVE");
    assert_eq!(decided["grant"]["version"], 2);
    assert!(decided["grant"]["expires_at"].is_i64());
    assert_eq!(decided["approval"]["state"], "APPROVED");
    assert_eq!(decided["approval"]["approver_principal_id"], auth_principal_id);
    assert_eq!(decided["receipt"]["command"], "OP_JIT_DECIDE");

    let active_status = op_read_ok(
        &a,
        0,
        json!({"kind": "jit_status", "case_id": case_a_id, "grant_id": grant_a_id}),
        &mut o,
    )
    .await;
    assert_eq!(active_status["status"]["effective_state"], "ACTIVE");
    assert_eq!(active_status["status"]["diagnostics_ready"], true);
    assert_eq!(active_status["status"]["allowed_resource_ids"], json!([res_a]));
    println!("DEV21_CRITERION_05=PASS");

    // -------------------------------------------------------------------------
    // Criterion 6: Authorized operator reads real persisted scoped diagnostics.
    // -------------------------------------------------------------------------
    let diag = op_read_ok(
        &a,
        0,
        json!({
            "kind": "diagnostics_read",
            "case_id": case_a_id,
            "grant_id": grant_a_id,
            "ticket_id": ticket_a_id,
            "resource_id": res_a,
            "limit": 10,
            "cursor": null
        }),
        &mut o,
    )
    .await;
    let page = &diag["page"];
    assert_eq!(page["case_id"], case_a_id);
    assert_eq!(page["grant_id"], grant_a_id);
    assert_eq!(page["ticket_id"], ticket_a_id);
    let read_audit_id = text(page, "read_audit_id");
    assert!(read_audit_id.starts_with("dev21.audit."));
    let rows = page["rows"].as_array().expect("rows array");
    assert!(!rows.is_empty());
    assert!(
        rows.iter()
            .any(|r| r["component"] == "SUPPORT" && r["code"] == "SUPPORT_TICKET_OPEN"),
        "expected persisted SUPPORT_TICKET_OPEN diagnostic row"
    );
    assert!(
        rows.iter()
            .any(|r| r["component"] == "SUPPORT" && r["code"] == "SUPPORT_TICKET_LIFECYCLE"),
        "expected persisted SUPPORT_TICKET_LIFECYCLE diagnostic row"
    );

    // Bounded HMAC cursor pagination check (limit=1 -> page 2 + tampered cursor denial).
    let page1 = op_read_ok(
        &a,
        0,
        json!({
            "kind": "diagnostics_read",
            "case_id": case_a_id,
            "grant_id": grant_a_id,
            "ticket_id": ticket_a_id,
            "resource_id": res_a,
            "limit": 1,
            "cursor": null
        }),
        &mut o,
    )
    .await;
    let p1_rows = page1["page"]["rows"].as_array().expect("page1 rows");
    assert_eq!(p1_rows.len(), 1);
    let cursor = text(&page1["page"], "next_cursor");
    let page2 = op_read_ok(
        &a,
        0,
        json!({
            "kind": "diagnostics_read",
            "case_id": case_a_id,
            "grant_id": grant_a_id,
            "ticket_id": ticket_a_id,
            "resource_id": res_a,
            "limit": 1,
            "cursor": cursor
        }),
        &mut o,
    )
    .await;
    let p2_rows = page2["page"]["rows"].as_array().expect("page2 rows");
    assert_eq!(p2_rows.len(), 1);
    assert_ne!(p1_rows[0]["diagnostic_id"], p2_rows[0]["diagnostic_id"]);

    let mut tampered_cursor = cursor.clone();
    let flip = if tampered_cursor.ends_with('0') { '1' } else { '0' };
    tampered_cursor.pop();
    tampered_cursor.push(flip);
    op_read_denied(
        &a,
        0,
        json!({
            "kind": "diagnostics_read",
            "case_id": case_a_id,
            "grant_id": grant_a_id,
            "ticket_id": ticket_a_id,
            "resource_id": res_a,
            "limit": 1,
            "cursor": tampered_cursor
        }),
        &mut o,
    )
    .await;
    println!("DEV21_CRITERION_06=PASS");

    // -------------------------------------------------------------------------
    // Criterion 7: Redaction & closed OpDiagnosticRow schema verification.
    // -------------------------------------------------------------------------
    let forbidden_values = [
        SENSITIVE_TICKET_BODY,
        SENSITIVE_STAFF_NOTE,
        SENSITIVE_FOREIGN_BODY,
        ids.target.as_str(),
        staff.subject.as_str(),
        ids.reviewer_two.as_str(),
        ids.invited.as_str(),
        req_principal_id.as_str(),
        auth_principal_id.as_str(),
    ];
    assert_closed_diagnostic_page(page, &forbidden_values);
    assert_closed_diagnostic_page(&page1["page"], &forbidden_values);
    assert_closed_diagnostic_page(&page2["page"], &forbidden_values);
    println!("DEV21_CRITERION_07=PASS");

    // -------------------------------------------------------------------------
    // Criterion 8: All 5 fail-closed scope/realm denials.
    // -------------------------------------------------------------------------
    // (a) Foreign ticket under grant_a.
    op_read_denied(
        &a,
        0,
        json!({
            "kind": "diagnostics_read",
            "case_id": case_a_id,
            "grant_id": grant_a_id,
            "ticket_id": ticket_foreign_id,
            "resource_id": res_a,
            "limit": 10,
            "cursor": null
        }),
        &mut o,
    )
    .await;

    // (b) Out-of-scope resource res_b under grant_a.
    op_read_denied(
        &a,
        0,
        json!({
            "kind": "diagnostics_read",
            "case_id": case_a_id,
            "grant_id": grant_a_id,
            "ticket_id": ticket_a_id,
            "resource_id": res_b,
            "limit": 10,
            "cursor": null
        }),
        &mut o,
    )
    .await;

    // (c) Empty resource_ids (no wildcard) denied at open_case.
    op_case_denied(
        &a,
        0,
        json!({
            "kind": "open_case",
            "input": {
                "scope": {
                    "kind": "TENANT_CASE",
                    "tenant_id": author.project,
                    "ticket_id": ticket_a_id,
                    "resource_ids": []
                },
                "reason_code": "WILDCARD_DENIED",
                "requested_actions": ["DIAGNOSTICS_READ"],
                "duration_seconds": 300,
                "idempotency_key": "dev21.open.wildcard.denied"
            }
        }),
        &mut o,
    )
    .await;

    // (d) Ordinary tenant Session attempting OP lane -> DENIED, handler_calls==0, execution_entered==false.
    route("tenant_on_op", &json!({"kind": "diagnostics_read"}));
    let tenant_probe = ok(a
        .attempt_op_with_tenant_session(
            0,
            json!({
                "kind": "diagnostics_read",
                "case_id": case_a_id,
                "grant_id": grant_a_id,
                "ticket_id": ticket_a_id,
                "resource_id": res_a,
                "limit": 10,
                "cursor": null
            }),
        )
        .await);
    o.extend(serde_json::to_vec(&tenant_probe).expect("safe denial"));
    assert_eq!(tenant_probe["status"], "DENIED");
    assert_eq!(tenant_probe["handler_calls"], 0);
    assert_eq!(tenant_probe["execution_entered"], false);

    // (e) Genuine Deployment OpCase + independently approved Deployment JitGrant (CONFIG_READ)
    // attempting OP_CASE diagnostics_read on ticket_a -> DENIED.
    let deploy_case = op_case_ok(
        &a,
        0,
        json!({
            "kind": "open_case",
            "input": {
                "scope": {
                    "kind": "DEPLOYMENT",
                    "deployment_id": DEPLOYMENT_ID
                },
                "reason_code": "DEPLOY_CONFIG",
                "requested_actions": ["CONFIG_READ"],
                "duration_seconds": 1800,
                "idempotency_key": "dev21.open.deploy.case"
            }
        }),
        &mut o,
    )
    .await;
    let deploy_case_id = text(&deploy_case["case"], "id");
    let deploy_req_proof = step_up_proof(
        &a,
        0,
        json!({
            "target": "jit_request",
            "case_id": deploy_case_id,
            "requested_duration_seconds": 300,
            "expected_version": 1
        }),
        &mut o,
    )
    .await;
    let deploy_jit = op_case_ok(
        &a,
        0,
        json!({
            "kind": "request_jit",
            "input": {
                "case_id": deploy_case_id,
                "requested_duration_seconds": 300,
                "proof_id": deploy_req_proof,
                "idempotency_key": "dev21.request.deploy.jit"
            }
        }),
        &mut o,
    )
    .await;
    let deploy_grant_id = text(&deploy_jit["grant"], "id");
    let deploy_decide_proof = step_up_proof(
        &a,
        1,
        json!({
            "target": "jit_decide",
            "case_id": deploy_case_id,
            "grant_id": deploy_grant_id,
            "approve": true,
            "expected_version": 1
        }),
        &mut o,
    )
    .await;
    let deploy_active = op_case_ok(
        &a,
        1,
        json!({
            "kind": "decide_jit",
            "input": {
                "grant_id": deploy_grant_id,
                "approve": true,
                "expected_version": 1,
                "proof_id": deploy_decide_proof,
                "idempotency_key": "dev21.decide.deploy.jit"
            }
        }),
        &mut o,
    )
    .await;
    assert_eq!(deploy_active["grant"]["state"], "ACTIVE");

    op_read_denied(
        &a,
        0,
        json!({
            "kind": "diagnostics_read",
            "case_id": deploy_case_id,
            "grant_id": deploy_grant_id,
            "ticket_id": ticket_a_id,
            "resource_id": res_a,
            "limit": 10,
            "cursor": null
        }),
        &mut o,
    )
    .await;
    println!("DEV21_CRITERION_08=PASS");

    // -------------------------------------------------------------------------
    // Criterion 9: Explicit revoke_jit + DB-clock expiration both deny further
    // diagnostics while preserving request/grant/approval/audit history.
    // -------------------------------------------------------------------------
    // (a) Independent authorizer revokes grant_a with OpJitRevoke step-up proof.
    let revoke_proof = step_up_proof(
        &a,
        1,
        json!({
            "target": "jit_revoke",
            "case_id": case_a_id,
            "grant_id": grant_a_id,
            "expected_version": 2
        }),
        &mut o,
    )
    .await;
    let revoked = op_case_ok(
        &a,
        1,
        json!({
            "kind": "revoke_jit",
            "input": {
                "grant_id": grant_a_id,
                "expected_version": 2,
                "proof_id": revoke_proof,
                "idempotency_key": "dev21.revoke.jit.a"
            }
        }),
        &mut o,
    )
    .await;
    assert_eq!(revoked["grant"]["state"], "REVOKED");
    assert_eq!(revoked["grant"]["version"], 3);

    op_read_denied(
        &a,
        0,
        json!({
            "kind": "diagnostics_read",
            "case_id": case_a_id,
            "grant_id": grant_a_id,
            "ticket_id": ticket_a_id,
            "resource_id": res_a,
            "limit": 10,
            "cursor": null
        }),
        &mut o,
    )
    .await;

    let revoked_status = op_read_ok(
        &a,
        0,
        json!({"kind": "jit_status", "case_id": case_a_id, "grant_id": grant_a_id}),
        &mut o,
    )
    .await;
    assert_eq!(revoked_status["status"]["effective_state"], "REVOKED");
    assert_eq!(revoked_status["status"]["diagnostics_ready"], false);

    let revoked_history = op_read_ok(
        &a,
        0,
        json!({"kind": "history_read", "case_id": case_a_id, "grant_id": grant_a_id}),
        &mut o,
    )
    .await;
    let rev_hist_entries = revoked_history["history"].as_array().expect("history array");
    assert!(rev_hist_entries.iter().any(|h| h["command"] == "OP_JIT_REQUEST"));
    assert!(rev_hist_entries.iter().any(|h| h["command"] == "OP_JIT_DECIDE"));
    assert!(rev_hist_entries.iter().any(|h| h["command"] == "OP_JIT_REVOKE"));

    // (b) Fresh short-lived JitGrant (2s) -> succeeds immediately -> expires after 3s DB clock.
    let short_req_proof = step_up_proof(
        &a,
        0,
        json!({
            "target": "jit_request",
            "case_id": case_a_id,
            "requested_duration_seconds": 2,
            "expected_version": 1
        }),
        &mut o,
    )
    .await;
    let short_jit = op_case_ok(
        &a,
        0,
        json!({
            "kind": "request_jit",
            "input": {
                "case_id": case_a_id,
                "requested_duration_seconds": 2,
                "proof_id": short_req_proof,
                "idempotency_key": "dev21.request.jit.short"
            }
        }),
        &mut o,
    )
    .await;
    let grant_short_id = text(&short_jit["grant"], "id");

    let short_decide_proof = step_up_proof(
        &a,
        1,
        json!({
            "target": "jit_decide",
            "case_id": case_a_id,
            "grant_id": grant_short_id,
            "approve": true,
            "expected_version": 1
        }),
        &mut o,
    )
    .await;
    let short_active = op_case_ok(
        &a,
        1,
        json!({
            "kind": "decide_jit",
            "input": {
                "grant_id": grant_short_id,
                "approve": true,
                "expected_version": 1,
                "proof_id": short_decide_proof,
                "idempotency_key": "dev21.decide.jit.short"
            }
        }),
        &mut o,
    )
    .await;
    assert_eq!(short_active["grant"]["state"], "ACTIVE");

    let short_diag = op_read_ok(
        &a,
        0,
        json!({
            "kind": "diagnostics_read",
            "case_id": case_a_id,
            "grant_id": grant_short_id,
            "ticket_id": ticket_a_id,
            "resource_id": res_a,
            "limit": 10,
            "cursor": null
        }),
        &mut o,
    )
    .await;
    assert_closed_diagnostic_page(&short_diag["page"], &forbidden_values);

    tokio::time::sleep(std::time::Duration::from_secs(3)).await;

    op_read_denied(
        &a,
        0,
        json!({
            "kind": "diagnostics_read",
            "case_id": case_a_id,
            "grant_id": grant_short_id,
            "ticket_id": ticket_a_id,
            "resource_id": res_a,
            "limit": 10,
            "cursor": null
        }),
        &mut o,
    )
    .await;

    let expired_status = op_read_ok(
        &a,
        0,
        json!({"kind": "jit_status", "case_id": case_a_id, "grant_id": grant_short_id}),
        &mut o,
    )
    .await;
    assert_eq!(expired_status["status"]["effective_state"], "EXPIRED");
    assert_eq!(expired_status["status"]["diagnostics_ready"], false);

    let full_history = op_read_ok(
        &a,
        0,
        json!({"kind": "history_read", "case_id": case_a_id, "grant_id": null}),
        &mut o,
    )
    .await;
    assert_eq!(full_history["grants"].as_array().expect("grants").len(), 2);
    assert_eq!(
        full_history["approvals"].as_array().expect("approvals").len(),
        2
    );
    let all_hist = full_history["history"].as_array().expect("full history");
    assert!(all_hist.iter().any(|h| h["command"] == "OP_CASE_OPEN"));
    assert!(all_hist.iter().any(|h| h["command"] == "OP_JIT_REQUEST"));
    assert!(all_hist.iter().any(|h| h["command"] == "OP_JIT_DECIDE"));
    assert!(all_hist.iter().any(|h| h["command"] == "OP_JIT_REVOKE"));
    let all_audit = full_history["audit"].as_array().expect("full audit");
    assert!(
        all_audit
            .iter()
            .any(|e| e["command"] == "OP_DIAGNOSTICS_READ" && e["outcome"] == "ALLOWED")
    );
    println!("DEV21_CRITERION_09=PASS");

    // -------------------------------------------------------------------------
    // Criterion 10: Full DemoApp route parity (including session_revoke) and
    // affected DEV-20 support ticket flows remain working cleanly.
    // -------------------------------------------------------------------------
    let rev_sess = op_auth_ok(&a, json!({"kind": "session_revoke", "op_slot": 0}), &mut o).await;
    assert_eq!(rev_sess["revoked"], true);
    op_auth_denied(&a, json!({"kind": "session_read", "op_slot": 0}), &mut o).await;
    op_read_denied(
        &a,
        0,
        json!({"kind": "jit_status", "case_id": case_a_id, "grant_id": grant_short_id}),
        &mut o,
    )
    .await;

    // Affected DEV-20 support ticket flows (list, read, reply, history) on ticket_a.
    let own_list = support(
        &a,
        0,
        json!({"kind": "list", "view": "OWN", "after_id": null, "limit": 5}),
        &mut o,
    )
    .await;
    assert!(
        own_list["tickets"]["items"]
            .as_array()
            .expect("own list")
            .iter()
            .any(|t| t["id"] == ticket_a_id)
    );
    let current_a = read_ticket(&a, 0, &ticket_a_id, "OWN", &mut o).await;
    assert_eq!(current_a["id"], ticket_a_id);
    assert_eq!(current_a["state"], "IN_REVIEW");

    let pub_reply = support(
        &a,
        1,
        json!({
            "kind": "reply",
            "input": {
                "ticket_id": ticket_a_id,
                "expected_version": ticket_a["version"],
                "idempotency_key": "dev21.ticket.a.public_reply",
                "body": "Synthetic public reply after OP diagnostics",
                "visibility": "PUBLIC"
            }
        }),
        &mut o,
    )
    .await;
    assert_eq!(
        pub_reply["mutation"]["receipt"]["ticket_id"],
        ticket_a_id
    );

    let msg_items = support_pages(&a, 0, &ticket_a_id, "OWN", "messages", 1, &mut o).await;
    assert_eq!(msg_items.len(), 2);
    assert!(msg_items.iter().all(|m| m["visibility"] == "PUBLIC"));
    assert!(
        msg_items
            .iter()
            .all(|m| m["body"] != SENSITIVE_STAFF_NOTE)
    );

    let own_hist = support_pages(&a, 0, &ticket_a_id, "OWN", "history", 5, &mut o).await;
    assert!(!own_hist.is_empty());

    // Private DB/MAC secret leak scan across all captured wire bytes and persisted audit rows.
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
    let audit_rows: Vec<(String,)> =
        sqlx::query_as("SELECT row_to_json(a)::text FROM dev11_mfa.audit a")
            .fetch_all(&mut db)
            .await
            .expect("existing audit readback");
    assert!(!audit_rows.is_empty());
    for (row,) in audit_rows {
        o.extend(row.as_bytes());
    }
    let mut mac = std::fs::read("/run/dev10-secrets/dev10_session_mac/1").expect("private MAC");
    for secret in [&db_credential, &mac] {
        assert!(!secret.is_empty());
        assert!(
            !o.windows(secret.len()).any(|w| w == secret),
            "private material leaked in wire or audit surface"
        );
    }
    db_credential.fill(0);
    mac.fill(0);
    println!("DEV21_CRITERION_10=PASS");
}

#[tokio::test]
#[ignore = "Root exact stable source + isolated TLS-PG runner required"]
async fn dev21_functional() {
    tokio::task::spawn_blocking(|| {
        std::thread::Builder::new()
            .name("dev21-functional".into())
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
            .expect("functional body")
    })
    .await
    .expect("functional join");
}
