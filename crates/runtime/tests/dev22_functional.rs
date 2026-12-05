//! DEV-22 single connected 10-criterion functional integration test for
//! Privacy, Export & Recovery Barriers (`FC-DATA-REGISTER`, `FC-DATA-EXPORT`,
//! `FC-DATA-RESTORE`) plus DEV-20 support tickets and DEV-21 OP_CASE
//! diagnostics regressions over isolated TLS-PG.
#![allow(dead_code, unused_imports)]
#![cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]

use genezis_runtime::{privacy::demo::DemoApp, support_tickets::shared::HoursProfile};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;

const CONTROL_CREDENTIAL: &str = "dev22-synthetic-control";
const SENSITIVE_TICKET_BODY: &str = "DEV22_SENSITIVE_TICKET_BODY_SECRET";
const SENSITIVE_STAFF_NOTE: &str = "DEV22_STAFF_ONLY_SECRET_NOTE";
const CUSTODY_NOTE_MARKER: &str = "DEV22_PRIVATE_CUSTODY_NOTE_ONLY";
const CRED_MARKER_A: &str = "DEV22_MARKER_CRED_A";
const CRED_MARKER_B: &str = "DEV22_CREDENTIAL_SECRET";

const DAY_SECS: i64 = 86_400;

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
        Some("read") => "read",
        Some("list") => "list",
        Some("reply") => "reply",
        Some("messages") => "messages",
        Some("history") => "history",
        Some("seed_trust") => "seed_trust",
        Some("login_begin") => "login_begin",
        Some("login_complete") => "login_complete",
        Some("session_read") => "session_read",
        Some("step_up_begin") => "step_up_begin",
        Some("step_up_complete") => "step_up_complete",
        Some("open_case") => "open_case",
        Some("request_jit") => "request_jit",
        Some("decide_jit") => "decide_jit",
        Some("diagnostics_read") => "diagnostics_read",
        Some("register_summary") => "register_summary",
        Some("register_check") => "register_check",
        Some("register_retention_check") => "register_retention_check",
        Some("seed_submission") => "seed_submission",
        Some("seed_global_profile") => "seed_global_profile",
        Some("seed_credential") => "seed_credential",
        Some("seed_security_audit") => "seed_security_audit",
        Some("seed_unknown_effect") => "seed_unknown_effect",
        Some("read_submission") => "read_submission",
        Some("read_global_profile") => "read_global_profile",
        Some("read_global_profile_deletion_status") => "read_global_profile_deletion_status",
        Some("read_state_snapshot") => "read_state_snapshot",
        Some("correct_submission") => "correct_submission",
        Some("delete_submission") => "delete_submission",
        Some("read_correction") => "read_correction",
        Some("get_correction_watermark") => "get_correction_watermark",
        Some("purge_tenant_subject") => "purge_tenant_subject",
        Some("delete_global_profile") => "delete_global_profile",
        Some("export_request") => "export_request",
        Some("export_materialize") => "export_materialize",
        Some("export_read") => "export_read",
        Some("export_download_issue") => "export_download_issue",
        Some("export_download_revoke") => "export_download_revoke",
        Some("export_download_redeem") => "export_download_redeem",
        Some("export_audit_read") => "export_audit_read",
        Some("seal_watermark") => "seal_watermark",
        Some("run_consumer_lane") => "run_consumer_lane",
        Some("run_four_cleanup_consumers") => "run_four_cleanup_consumers",
        Some("run_restore_consumer_ack") => "run_restore_consumer_ack",
        Some("record_external_ack") => "record_external_ack",
        Some("evaluate_quorum") => "evaluate_quorum",
        Some("get_watermark") => "get_watermark",
        Some("capture_snapshot") => "capture_snapshot",
        Some("restore_snapshot") => "restore_snapshot",
        Some("attempt_restore_reopen") => "attempt_restore_reopen",
        Some("delete_external_control") => "delete_external_control",
        Some("restore_external_control_backup") => "restore_external_control_backup",
        Some("external_revoke_session") => "external_revoke_session",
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

async fn privacy_ok(a: &DemoApp, slot: usize, c: Value, o: &mut Vec<u8>) -> Value {
    route("privacy", &c);
    detail(ok(a.privacy_call(slot, c).await), o)
}

#[track_caller]
async fn privacy_denied(a: &DemoApp, slot: usize, c: Value, o: &mut Vec<u8>) -> Value {
    route("privacy", &c);
    let v = ok(a.privacy_call(slot, c).await);
    o.extend(serde_json::to_vec(&v).expect("safe denial"));
    assert_eq!(
        v["status"],
        "DENIED",
        "privacy route must fail closed: {} {}",
        ROUTE.with(|r| r.get().0),
        ROUTE.with(|r| r.get().1)
    );
    v
}

async fn op_auth_ok(a: &DemoApp, c: Value, o: &mut Vec<u8>) -> Value {
    route("op_auth", &c);
    detail(ok(a.op_auth(c).await), o)
}

async fn op_case_ok(a: &DemoApp, op_slot: usize, c: Value, o: &mut Vec<u8>) -> Value {
    route("op_case", &c);
    detail(ok(a.op_case(op_slot, c).await), o)
}

async fn op_read_ok(a: &DemoApp, op_slot: usize, c: Value, o: &mut Vec<u8>) -> Value {
    route("op_read", &c);
    detail(ok(a.op_read(op_slot, c).await), o)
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
        json!({"kind": "create", "name": format!("DEV22 synthetic project {s}")}),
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
    let credential = format!("dev22-synthetic-owner-{s}");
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

struct MemberFixture {
    slot: usize,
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

async fn invite_member(
    a: &mut DemoApp,
    w: &Owner,
    control: &str,
    slot: usize,
    subject: String,
    role: &str,
    actions: Value,
    o: &mut Vec<u8>,
) -> MemberFixture {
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
        "role": role,
        "scope": {"kind": "PROJECT", "project_id": w.project},
        "actions": actions,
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
        slot,
        json!({
            "kind": "begin_invited",
            "invitation_id": invitation_id,
            "expected_version": version
        }),
        o,
    )
    .await;
    let credential = format!("dev22-synthetic-member-{slot}");
    let enrolled = project(
        a,
        slot,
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
        slot,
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
    let status = project(a, slot, json!({"kind": "status"}), o).await;
    assert_eq!(status["tenant_id"], w.project);
    assert_eq!(status["session_purpose"], "STANDARD");
    MemberFixture {
        slot,
        subject,
        factor,
        credential,
    }
}

async fn grant_staff_ticket_actions(
    a: &mut DemoApp,
    w: &Owner,
    control: &str,
    staff: &MemberFixture,
    o: &mut Vec<u8>,
) {
    // Deliberately omits `data.export` so slot 1 tests unauthorized export denial in Criterion 5
    // while supporting DEV-20 staff ticket operations in Criterion 10.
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
    .await;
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

async fn op_step_up_proof(a: &DemoApp, op_slot: usize, intent: Value, o: &mut Vec<u8>) -> String {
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

async fn journey() {
    let mut o = Vec::new();
    let mut app = if let Ok(dir) = std::env::var("DEV22_PRIVATE_STORAGE_DIR") {
        ok(DemoApp::from_environment_with_root(HoursProfile::CurrentUtc, PathBuf::from(dir)).await)
    } else {
        ok(DemoApp::from_environment().await)
    };

    // -------------------------------------------------------------------------
    // Setup: genuine DEV-13 bootstrap/project/members:
    // - slot 0: owner of tenant_a (has Action::DataExport & Action::SubmissionPrivacy)
    // - slot 1: invited ADMIN member of tenant_a WITHOUT Action::DataExport (has ticket.*)
    // - slot 2: invited MODERATOR member of tenant_a (used for GLOBAL_OWNER quorum &
    //           Criterion 9 external session revocation)
    // - slot 3: independent control factor & outsider/non-member of tenant_a (GLOBAL_OWNER)
    // -------------------------------------------------------------------------
    let ids = app.identities();
    let control = project(
        &mut app,
        3,
        json!({"kind": "control_enroll", "credential": CONTROL_CREDENTIAL}),
        &mut o,
    )
    .await;
    assert_eq!(control["tenant_authority"], false);
    let control = text(&control, "factor");

    let author = owner(&mut app, 0, &control, &mut o).await;
    let tenant_a = author.project.clone();
    let tenant_scope = json!({"kind": "TENANT", "tenant_id": tenant_a});
    let global_scope = json!({"kind": "GLOBAL_OWNER"});

    let staff = invite_member(
        &mut app,
        &author,
        &control,
        1,
        ids.reviewer_one.clone(),
        "ADMIN",
        json!(["ticket.self", "ticket.read", "ticket.review", "ticket.reply"]),
        &mut o,
    )
    .await;
    grant_staff_ticket_actions(&mut app, &author, &control, &staff, &mut o).await;

    let _member2 = invite_member(
        &mut app,
        &author,
        &control,
        2,
        ids.reviewer_two.clone(),
        "MODERATOR",
        json!(["ticket.self", "ticket.read"]),
        &mut o,
    )
    .await;

    // -------------------------------------------------------------------------
    // Criterion 02: Data Register (`FC-DATA-REGISTER`)
    // -------------------------------------------------------------------------
    let reg = privacy_ok(&app, 0, json!({"kind": "register_summary"}), &mut o).await;
    assert_eq!(reg["category_count"], 11);
    let policies = reg["policies"].as_array().expect("policies array");
    assert_eq!(policies.len(), 11);

    let find_policy = |cat: &str| -> &Value {
        policies
            .iter()
            .find(|p| p["category"] == cat)
            .expect("registered policy")
    };
    assert_eq!(find_policy("DRAFT")["retention_days"], 7);
    assert_eq!(find_policy("DIAGNOSTICS")["retention_days"], 14);
    assert_eq!(find_policy("BACKUP")["retention_days"], 30);
    assert_eq!(find_policy("CLOSED_OPERATION")["retention_days"], 30);
    assert!(
        find_policy("PRIVACY_LEDGER")["retention_days"]
            .as_u64()
            .expect("ledger days")
            >= 37
    );
    assert_eq!(
        find_policy("PRIVACY_LEDGER")["requires_restore_horizon_floor"],
        true
    );
    assert_eq!(find_policy("ATTRIBUTION")["retention_days"], 90);
    assert_eq!(find_policy("TICKET_RESTRICTION")["retention_days"], 90);
    assert_eq!(find_policy("SECURITY_AUDIT")["retention_days"], 90);
    assert_eq!(find_policy("CREDENTIAL")["exportable"], false);
    assert_eq!(find_policy("SECURITY_AUDIT")["exportable"], false);
    assert_eq!(find_policy("SECURITY_AUDIT")["deletable"], false);

    // Allowed checks: ANSWER_SUBMISSION under TENANT; PROFILE under GLOBAL_OWNER.
    for usage in ["EXPORT", "CORRECT", "DELETE"] {
        let chk = privacy_ok(
            &app,
            0,
            json!({
                "kind": "register_check",
                "category": "ANSWER_SUBMISSION",
                "usage": usage,
                "scope_kind": "TENANT",
                "purpose": "SUBMISSION_PROCESSING"
            }),
            &mut o,
        )
        .await;
        assert_eq!(chk["allowed"], true);
    }
    for usage in ["EXPORT", "CORRECT", "DELETE"] {
        let chk = privacy_ok(
            &app,
            0,
            json!({
                "kind": "register_check",
                "category": "PROFILE",
                "usage": usage,
                "scope_kind": "GLOBAL_OWNER",
                "purpose": "OPTIONAL_PROFILE"
            }),
            &mut o,
        )
        .await;
        assert_eq!(chk["allowed"], true);
    }

    // Denied checks: CREDENTIAL export, SECURITY_AUDIT export/delete, wrong scope, wrong purpose.
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "register_check",
            "category": "CREDENTIAL",
            "usage": "EXPORT",
            "scope_kind": "DEPLOYMENT_CUSTODY",
            "purpose": "AUTHENTICATION_CUSTODY"
        }),
        &mut o,
    )
    .await;
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "register_check",
            "category": "SECURITY_AUDIT",
            "usage": "EXPORT",
            "scope_kind": "TENANT",
            "purpose": "SECURITY_AUDITABILITY"
        }),
        &mut o,
    )
    .await;
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "register_check",
            "category": "SECURITY_AUDIT",
            "usage": "DELETE",
            "scope_kind": "TENANT",
            "purpose": "SECURITY_AUDITABILITY"
        }),
        &mut o,
    )
    .await;
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "register_check",
            "category": "ANSWER_SUBMISSION",
            "usage": "READ",
            "scope_kind": "GLOBAL_OWNER",
            "purpose": "SUBMISSION_PROCESSING"
        }),
        &mut o,
    )
    .await;
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "register_check",
            "category": "PROFILE",
            "usage": "READ",
            "scope_kind": "GLOBAL_OWNER",
            "purpose": "SUBMISSION_PROCESSING"
        }),
        &mut o,
    )
    .await;

    // Retention expiry + PrivacyLedger max_restore_horizon_ts protection.
    let db_clock_probe = privacy_ok(
        &app,
        0,
        json!({
            "kind": "register_retention_check",
            "category": "DRAFT",
            "reference_ts": 1_700_000_000i64
        }),
        &mut o,
    )
    .await;
    let base_ts = db_clock_probe["checked_at"].as_i64().expect("db clock ts");

    let draft_fresh = privacy_ok(
        &app,
        0,
        json!({
            "kind": "register_retention_check",
            "category": "DRAFT",
            "reference_ts": base_ts,
            "now_ts": base_ts + 6 * DAY_SECS
        }),
        &mut o,
    )
    .await;
    assert_eq!(draft_fresh["expired"], false);

    let draft_expired = privacy_ok(
        &app,
        0,
        json!({
            "kind": "register_retention_check",
            "category": "DRAFT",
            "reference_ts": base_ts,
            "now_ts": base_ts + 7 * DAY_SECS
        }),
        &mut o,
    )
    .await;
    assert_eq!(draft_expired["expired"], true);

    // PrivacyLedger: 38 days > 37d minimum, but max_restore_horizon_ts at +45d blocks purge!
    let ledger_blocked = privacy_ok(
        &app,
        0,
        json!({
            "kind": "register_retention_check",
            "category": "PRIVACY_LEDGER",
            "reference_ts": base_ts,
            "now_ts": base_ts + 38 * DAY_SECS,
            "max_restore_horizon_ts": base_ts + 45 * DAY_SECS
        }),
        &mut o,
    )
    .await;
    assert_eq!(ledger_blocked["expired"], false);
    assert_eq!(ledger_blocked["ledger_retention_valid"], false);

    let ledger_ok = privacy_ok(
        &app,
        0,
        json!({
            "kind": "register_retention_check",
            "category": "PRIVACY_LEDGER",
            "reference_ts": base_ts,
            "now_ts": base_ts + 46 * DAY_SECS,
            "max_restore_horizon_ts": base_ts + 45 * DAY_SECS
        }),
        &mut o,
    )
    .await;
    assert_eq!(ledger_ok["expired"], true);
    assert_eq!(ledger_ok["ledger_retention_valid"], true);
    println!("DEV22_CRITERION_02=PASS");

    // -------------------------------------------------------------------------
    // Criterion 03: Scope & Authority (TENANT vs GLOBAL_OWNER separation)
    // -------------------------------------------------------------------------
    // Slot 3 (outsider/bootstrap GLOBAL_OWNER) seeds its global profile.
    let s3_prof = privacy_ok(
        &app,
        3,
        json!({
            "kind": "seed_global_profile",
            "display_name": "Synthetic Outsider Profile",
            "bio": "Global bio preserved across tenant purge",
            "clock_override": base_ts
        }),
        &mut o,
    )
    .await;
    assert_eq!(s3_prof["owner_subject_id"], ids.invited);

    // Server derives owner_subject_id from verified actor on {"kind":"GLOBAL_OWNER"}.
    let s3_read = privacy_ok(
        &app,
        3,
        json!({
            "kind": "read_global_profile",
            "scope": global_scope,
            "clock_override": base_ts
        }),
        &mut o,
    )
    .await;
    assert_eq!(s3_read["owner_subject_id"], ids.invited);
    assert_eq!(s3_read["display_name"], "Synthetic Outsider Profile");

    // Raw extra client "owner_subject_id" in GLOBAL_OWNER scope JSON MUST fail closed!
    privacy_denied(
        &app,
        3,
        json!({
            "kind": "read_global_profile",
            "scope": {"kind": "GLOBAL_OWNER", "owner_subject_id": ids.target},
            "clock_override": base_ts
        }),
        &mut o,
    )
    .await;

    // Foreign TENANT scope denied (both slot 0 targeting foreign tenant & outsider slot 3 targeting tenant_a).
    let s3_sub_in_a = privacy_ok(
        &app,
        0,
        json!({
            "kind": "seed_submission",
            "tenant_id": tenant_a,
            "owner_subject_id": ids.invited,
            "choice_id": "choice_s3_a",
            "answer_text": "Outsider tenant-scoped submission",
            "clock_override": base_ts
        }),
        &mut o,
    )
    .await;
    let s3_sub_id = text(&s3_sub_in_a, "submission_id");

    privacy_denied(
        &app,
        0,
        json!({
            "kind": "read_submission",
            "scope": {"kind": "TENANT", "tenant_id": "foreign.tenant.999"},
            "submission_id": s3_sub_id,
            "clock_override": base_ts
        }),
        &mut o,
    )
    .await;
    privacy_denied(
        &app,
        3,
        json!({
            "kind": "read_submission",
            "scope": tenant_scope,
            "submission_id": s3_sub_id,
            "clock_override": base_ts
        }),
        &mut o,
    )
    .await;

    // purge_tenant_subject cleans slot 3's tenant_a submission while preserving slot 3's GLOBAL_OWNER profile!
    let purged = privacy_ok(
        &app,
        0,
        json!({
            "kind": "purge_tenant_subject",
            "tenant_id": tenant_a,
            "target_subject_id": ids.invited,
            "clock_override": base_ts + 1
        }),
        &mut o,
    )
    .await;
    assert_eq!(purged["purged"], true);
    assert!(
        purged["purged_submission_ids"]
            .as_array()
            .expect("purged ids")
            .iter()
            .any(|v| v == &json!(s3_sub_id))
    );
    // Complete all 5 consumers on C03's purge watermarks so zero unfinished
    // watermarks linger before C09's snapshot.
    let mut purge_wm_ids = vec![text(&purged, "watermark_id")];
    for wm_val in purged["submission_watermark_ids"]
        .as_array()
        .expect("submission watermark ids")
    {
        purge_wm_ids.push(wm_val.as_str().expect("wm id").to_owned());
    }
    for wm_id in &purge_wm_ids {
        privacy_ok(
            &app,
            0,
            json!({
                "kind": "run_four_cleanup_consumers",
                "watermark_id": wm_id,
                "clock_override": base_ts + 1
            }),
            &mut o,
        )
        .await;
        privacy_ok(
            &app,
            0,
            json!({
                "kind": "run_restore_consumer_ack",
                "watermark_id": wm_id,
                "clock_override": base_ts + 1
            }),
            &mut o,
        )
        .await;
    }
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "read_submission",
            "scope": tenant_scope,
            "submission_id": s3_sub_id,
            "clock_override": base_ts + 2
        }),
        &mut o,
    )
    .await;
    let s3_prof_after_purge = privacy_ok(
        &app,
        3,
        json!({
            "kind": "read_global_profile",
            "scope": global_scope,
            "clock_override": base_ts + 2
        }),
        &mut o,
    )
    .await;
    assert_eq!(s3_prof_after_purge["state"], "PUBLISHED");
    assert_eq!(
        s3_prof_after_purge["display_name"],
        "Synthetic Outsider Profile"
    );

    // delete_global_profile on slot 1 enters DELETION_PENDING until 5-lane quorum confirms,
    // while preserving slot 1's operational project membership in tenant_a!
    let s1_prof = privacy_ok(
        &app,
        1,
        json!({
            "kind": "seed_global_profile",
            "display_name": "Staff Global Profile",
            "bio": "Temporary global bio",
            "clock_override": base_ts + 2
        }),
        &mut o,
    )
    .await;
    assert_eq!(s1_prof["version"], 1);
    let s1_del_prof = privacy_ok(
        &app,
        1,
        json!({
            "kind": "delete_global_profile",
            "expected_version": 1,
            "idempotency_key": "dev22.s1.del.profile",
            "clock_override": base_ts + 3
        }),
        &mut o,
    )
    .await;
    assert_eq!(s1_del_prof["state"], "DELETION_PENDING");
    let s1_del_corr_id = text(&s1_del_prof, "correction_id");
    let s1_del_wm_id = text(&s1_del_prof, "watermark_id");
    privacy_denied(
        &app,
        1,
        json!({
            "kind": "read_global_profile",
            "scope": global_scope,
            "clock_override": base_ts + 4
        }),
        &mut o,
    )
    .await;
    let s1_del_st_0 = privacy_ok(
        &app,
        1,
        json!({
            "kind": "read_global_profile_deletion_status",
            "scope": global_scope,
            "correction_id": s1_del_corr_id
        }),
        &mut o,
    )
    .await;
    assert_eq!(s1_del_st_0["state"], "DELETION_PENDING");
    assert!(s1_del_st_0.get("display_name").is_none());
    assert!(s1_del_st_0.get("bio").is_none());
    assert!(s1_del_st_0.get("context_ids").is_none());

    // After 4 cleanup consumers only, state MUST remain DELETION_PENDING.
    privacy_ok(
        &app,
        1,
        json!({
            "kind": "run_four_cleanup_consumers",
            "watermark_id": s1_del_wm_id,
            "clock_override": base_ts + 4
        }),
        &mut o,
    )
    .await;
    let s1_del_st_4 = privacy_ok(
        &app,
        1,
        json!({
            "kind": "read_global_profile_deletion_status",
            "scope": global_scope,
            "correction_id": s1_del_corr_id
        }),
        &mut o,
    )
    .await;
    assert_eq!(s1_del_st_4["state"], "DELETION_PENDING");
    assert_eq!(s1_del_st_4["remaining_consumers"], json!(["RESTORE"]));

    // After 5th RESTORE lane ACK, state transitions atomically to DELETED + CONFIRMED.
    privacy_ok(
        &app,
        1,
        json!({
            "kind": "run_restore_consumer_ack",
            "watermark_id": s1_del_wm_id,
            "clock_override": base_ts + 4
        }),
        &mut o,
    )
    .await;
    let s1_del_st_5 = privacy_ok(
        &app,
        1,
        json!({
            "kind": "read_global_profile_deletion_status",
            "scope": global_scope,
            "correction_id": s1_del_corr_id
        }),
        &mut o,
    )
    .await;
    assert_eq!(s1_del_st_5["state"], "DELETED");
    assert_eq!(s1_del_st_5["correction_status"], "CONFIRMED");
    assert_eq!(s1_del_st_5["remaining_consumers"], json!([]));

    let s1_snap = privacy_ok(&app, 1, json!({"kind": "read_state_snapshot"}), &mut o).await;
    assert!(
        s1_snap["actor_active_membership_projects"]
            .as_array()
            .expect("memberships")
            .iter()
            .any(|p| p == &json!(tenant_a)),
        "global profile deletion must preserve operational project membership"
    );
    println!("DEV22_CRITERION_03=PASS");

    // -------------------------------------------------------------------------
    // Criterion 04: Correction (`CR-13.submission.correct.v1` + watermark + no stale read)
    // -------------------------------------------------------------------------
    let sub_corr = privacy_ok(
        &app,
        0,
        json!({
            "kind": "seed_submission",
            "tenant_id": tenant_a,
            "choice_id": "choice_old_v1",
            "answer_text": "Initial answer text",
            "internal_custody_note": CUSTODY_NOTE_MARKER,
            "retention_anchor_at": base_ts + 5,
            "clock_override": base_ts + 5
        }),
        &mut o,
    )
    .await;
    let sub_corr_id = text(&sub_corr, "submission_id");
    assert_eq!(sub_corr["version"], 1);

    let corrected = privacy_ok(
        &app,
        0,
        json!({
            "kind": "correct_submission",
            "scope": tenant_scope,
            "submission_id": sub_corr_id,
            "new_choice_id": "choice_new_v2",
            "new_answer_text": "Corrected answer text",
            "expected_version": 1,
            "reason_code": "USER_FIX",
            "idempotency_key": "dev22.corr.sub.1",
            "clock_override": base_ts + 6
        }),
        &mut o,
    )
    .await;
    assert_eq!(corrected["state"], "CORRECTED");
    assert_eq!(corrected["version"], 2);
    let corr_id = text(&corrected, "correction_id");

    // Stale expected_version: 1 fails closed.
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "correct_submission",
            "scope": tenant_scope,
            "submission_id": sub_corr_id,
            "new_choice_id": "choice_stale",
            "expected_version": 1,
            "idempotency_key": "dev22.corr.sub.stale",
            "clock_override": base_ts + 6
        }),
        &mut o,
    )
    .await;

    let corr_status_pre = privacy_ok(
        &app,
        0,
        json!({
            "kind": "read_correction",
            "scope": tenant_scope,
            "correction_id": corr_id,
            "clock_override": base_ts + 6
        }),
        &mut o,
    )
    .await;
    assert_eq!(corr_status_pre["correction_id"], corr_id);
    assert_ne!(corr_status_pre["state"], "CONFIRMED");

    let corr_wm = privacy_ok(
        &app,
        0,
        json!({
            "kind": "get_correction_watermark",
            "scope": tenant_scope,
            "correction_id": corr_id
        }),
        &mut o,
    )
    .await;
    let corr_wm_id = text(&corr_wm, "watermark_id");

    // Pre-quorum read_submission fails closed so no stale representation is exposed.
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "read_submission",
            "scope": tenant_scope,
            "submission_id": sub_corr_id,
            "clock_override": base_ts + 7
        }),
        &mut o,
    )
    .await;

    // Confirm all 5 consumers for correction watermark, then read updated representation.
    privacy_ok(
        &app,
        0,
        json!({
            "kind": "run_four_cleanup_consumers",
            "watermark_id": corr_wm_id,
            "clock_override": base_ts + 7
        }),
        &mut o,
    )
    .await;
    privacy_ok(
        &app,
        0,
        json!({
            "kind": "run_restore_consumer_ack",
            "watermark_id": corr_wm_id,
            "clock_override": base_ts + 7
        }),
        &mut o,
    )
    .await;
    let corr_status_post = privacy_ok(
        &app,
        0,
        json!({
            "kind": "read_correction",
            "scope": tenant_scope,
            "correction_id": corr_id,
            "clock_override": base_ts + 8
        }),
        &mut o,
    )
    .await;
    assert_eq!(corr_status_post["state"], "CONFIRMED");

    let sub_after_corr = privacy_ok(
        &app,
        0,
        json!({
            "kind": "read_submission",
            "scope": tenant_scope,
            "submission_id": sub_corr_id,
            "clock_override": base_ts + 8
        }),
        &mut o,
    )
    .await;
    assert_eq!(sub_after_corr["choice_id"], "choice_new_v2");
    assert_eq!(sub_after_corr["answer_text"], "Corrected answer text");
    assert_eq!(sub_after_corr["version"], 2);
    assert_eq!(sub_after_corr["state"], "CORRECTED");
    let corr_wire = serde_json::to_string(&sub_after_corr).expect("serialize submission");
    assert!(!corr_wire.contains("choice_old_v1"));
    assert!(!corr_wire.contains(CUSTODY_NOTE_MARKER));
    assert!(!corr_wire.contains("internal_custody_note"));
    println!("DEV22_CRITERION_04=PASS");

    // -------------------------------------------------------------------------
    // Criterion 05: Export Job (`CR-13.export.request.v1` + OP/role/foreign denials)
    // -------------------------------------------------------------------------
    // Seed credentials (never exportable), security audit (never exportable),
    // out-of-range submission, and in-range submission.
    let cred_a = privacy_ok(
        &app,
        0,
        json!({
            "kind": "seed_credential",
            "tenant_id": tenant_a,
            "raw_secret_marker": CRED_MARKER_A,
            "clock_override": base_ts + 10
        }),
        &mut o,
    )
    .await;
    assert_eq!(cred_a["stored"], true);
    let cred_b = privacy_ok(
        &app,
        0,
        json!({
            "kind": "seed_credential",
            "tenant_id": tenant_a,
            "raw_secret_marker": CRED_MARKER_B,
            "clock_override": base_ts + 10
        }),
        &mut o,
    )
    .await;
    assert_eq!(cred_b["stored"], true);

    let sec_aud = privacy_ok(
        &app,
        0,
        json!({
            "kind": "seed_security_audit",
            "tenant_id": tenant_a,
            "action": "SECURITY_CHECK_EVENT",
            "clock_override": base_ts + 10
        }),
        &mut o,
    )
    .await;
    assert_eq!(sec_aud["category"], "SECURITY_AUDIT");

    let sub_out_of_range = privacy_ok(
        &app,
        0,
        json!({
            "kind": "seed_submission",
            "tenant_id": tenant_a,
            "choice_id": "choice_out_of_range",
            "answer_text": "Out of export time window",
            "retention_anchor_at": base_ts - 7200,
            "clock_override": base_ts - 7200
        }),
        &mut o,
    )
    .await;
    let sub_oor_id = text(&sub_out_of_range, "submission_id");

    let sub_in_range = privacy_ok(
        &app,
        0,
        json!({
            "kind": "seed_submission",
            "tenant_id": tenant_a,
            "choice_id": "choice_in_range",
            "answer_text": "In-range exportable answer",
            "internal_custody_note": CUSTODY_NOTE_MARKER,
            "retention_anchor_at": base_ts + 15,
            "clock_override": base_ts + 15
        }),
        &mut o,
    )
    .await;
    let sub_in_range_id = text(&sub_in_range, "submission_id");

    // Seed DEV-21 OP trust & authenticate OP sessions (needed both here for real
    // Dispatcher OP-on-privacy denial and in Criterion 10 for DEV-21 regression).
    let res_a = "dev22.resource.a";
    route("op_auth", &json!({"kind": "seed_trust"}));
    detail(
        ok(app
            .op_seed_trust(vec![tenant_a.clone()], vec![res_a.to_owned()])
            .await),
        &mut o,
    );
    let op_req_chal = op_auth_ok(
        &app,
        json!({"kind": "login_begin", "roster_id": "dev21.roster.requester.1"}),
        &mut o,
    )
    .await;
    op_auth_ok(
        &app,
        json!({
            "kind": "login_complete",
            "op_slot": 0,
            "challenge_id": op_req_chal["challenge_id"],
            "uv": true
        }),
        &mut o,
    )
    .await;
    let op_auth_chal = op_auth_ok(
        &app,
        json!({"kind": "login_begin", "roster_id": "dev21.roster.authorizer.1"}),
        &mut o,
    )
    .await;
    op_auth_ok(
        &app,
        json!({
            "kind": "login_complete",
            "op_slot": 1,
            "challenge_id": op_auth_chal["challenge_id"],
            "uv": true
        }),
        &mut o,
    )
    .await;

    // Denied export requests:
    // (a) Ordinary ADMIN slot 1 without Action::DataExport
    privacy_denied(
        &app,
        1,
        json!({
            "kind": "export_request",
            "scope": tenant_scope,
            "from_ts": base_ts + 10,
            "to_ts": base_ts + 60,
            "expected_version": 1,
            "idempotency_key": "dev22.exp.deny.role",
            "clock_override": base_ts + 20
        }),
        &mut o,
    )
    .await;
    // (b) Outsider slot 3
    privacy_denied(
        &app,
        3,
        json!({
            "kind": "export_request",
            "scope": tenant_scope,
            "from_ts": base_ts + 10,
            "to_ts": base_ts + 60,
            "expected_version": 1,
            "idempotency_key": "dev22.exp.deny.outsider",
            "clock_override": base_ts + 20
        }),
        &mut o,
    )
    .await;
    // (c) Foreign tenant scope
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "export_request",
            "scope": {"kind": "TENANT", "tenant_id": "foreign.tenant.999"},
            "from_ts": base_ts + 10,
            "to_ts": base_ts + 60,
            "expected_version": 1,
            "idempotency_key": "dev22.exp.deny.foreign",
            "clock_override": base_ts + 20
        }),
        &mut o,
    )
    .await;
    // (d) OP session on privacy export route -> PolicyError::WrongRealm, handler_calls == 0
    route("op_on_privacy", &json!({"kind": "export_request"}));
    let op_exp_deny = ok(app
        .privacy_op_export_attempt(
            0,
            json!({
                "kind": "export_request",
                "scope": tenant_scope,
                "from_ts": base_ts + 10,
                "to_ts": base_ts + 60,
                "expected_version": 1,
                "idempotency_key": "dev22.exp.deny.op",
                "clock_override": base_ts + 20
            }),
        )
        .await);
    o.extend(serde_json::to_vec(&op_exp_deny).expect("safe denial"));
    assert_eq!(op_exp_deny["status"], "DENIED");
    assert_eq!(op_exp_deny["handler_calls"], 0);
    assert_eq!(op_exp_deny["execution_entered"], false);

    // Authorized owner (slot 0) export_request + export_materialize.
    let exp_req = privacy_ok(
        &app,
        0,
        json!({
            "kind": "export_request",
            "scope": tenant_scope,
            "from_ts": base_ts + 10,
            "to_ts": base_ts + 60,
            "expected_version": 1,
            "idempotency_key": "dev22.exp.req.1",
            "clock_override": base_ts + 20
        }),
        &mut o,
    )
    .await;
    assert_eq!(exp_req["state"], "QUEUED");
    assert_eq!(exp_req["version"], 1);
    let export_id = text(&exp_req, "export_id");

    let exp_mat = privacy_ok(
        &app,
        0,
        json!({
            "kind": "export_materialize",
            "export_id": export_id,
            "clock_override": base_ts + 25
        }),
        &mut o,
    )
    .await;
    assert_eq!(exp_mat["state"], "READY");
    assert_eq!(exp_mat["version"], 2);
    let expected_sha256 = text(&exp_mat, "artifact_sha256");
    assert_eq!(expected_sha256.len(), 64);
    println!("DEV22_CRITERION_05=PASS");

    // -------------------------------------------------------------------------
    // Criterion 06: Export Delivery (no receipt on read, explicit issue, ZIP redeem,
    // replay/expiry/revocation denials, safe audit)
    // -------------------------------------------------------------------------
    let exp_status_pre = privacy_ok(
        &app,
        0,
        json!({
            "kind": "export_read",
            "scope": tenant_scope,
            "export_id": export_id,
            "clock_override": base_ts + 26
        }),
        &mut o,
    )
    .await;
    assert_eq!(exp_status_pre["state"], "READY");
    assert_eq!(exp_status_pre["version"], 2);
    assert_eq!(exp_status_pre["download_available"], true);
    assert!(exp_status_pre["download_receipt_id"].is_null());

    // Explicit receipt issuance leaves ExportJob.version unchanged (still 2).
    let rcpt1_res = privacy_ok(
        &app,
        0,
        json!({
            "kind": "export_download_issue",
            "scope": tenant_scope,
            "export_id": export_id,
            "expected_version": 2,
            "idempotency_key": "dev22.rcpt.issue.1",
            "clock_override": base_ts + 27
        }),
        &mut o,
    )
    .await;
    assert_eq!(rcpt1_res["state"], "ISSUED");
    assert_eq!(rcpt1_res["version"], 1);
    assert_eq!(rcpt1_res["redeem_path"], "/v2/exports/download");
    let rcpt1_id = text(&rcpt1_res, "download_receipt_id");

    let exp_status_post_issue = privacy_ok(
        &app,
        0,
        json!({
            "kind": "export_read",
            "scope": tenant_scope,
            "export_id": export_id,
            "clock_override": base_ts + 27
        }),
        &mut o,
    )
    .await;
    assert_eq!(exp_status_post_issue["version"], 2);
    assert_eq!(exp_status_post_issue["download_receipt_id"], rcpt1_id);

    // Redeem receipt 1: verify ZIP headers, magic, SHA-256, in-range records ONLY, redaction.
    route("privacy_download", &json!({"kind": "export_download_redeem"}));
    let dl1 = detail(
        ok(app.privacy_download_at(0, &rcpt1_id, Some(base_ts + 28)).await),
        &mut o,
    );
    assert_eq!(dl1["content_type"], "application/zip");
    assert_eq!(dl1["cache_control"], "private, no-store");
    assert_eq!(dl1["zip_magic_ok"], true);
    assert_eq!(dl1["artifact_sha256"], expected_sha256);

    let dl1_records = dl1["data"]["records"].as_array().expect("export records");
    assert!(
        dl1_records
            .iter()
            .any(|r| r["submission_id"] == sub_in_range_id && r["choice_id"] == "choice_in_range")
    );
    assert!(
        !dl1_records
            .iter()
            .any(|r| r["submission_id"] == sub_oor_id),
        "out-of-range submission must be excluded"
    );
    assert!(
        !dl1_records
            .iter()
            .any(|r| r["submission_id"] == s3_sub_id),
        "purged subject submission must be excluded"
    );
    let dl1_wire = serde_json::to_string(&dl1).expect("serialize download");
    for forbidden in [
        CRED_MARKER_A,
        CRED_MARKER_B,
        CUSTODY_NOTE_MARKER,
        "internal_custody_note",
        "SECURITY_CHECK_EVENT",
        "choice_out_of_range",
    ] {
        assert!(
            !dl1_wire.contains(forbidden),
            "disallowed record or secret marker leaked in export artifact"
        );
    }

    // Single-use replay denial on receipt 1.
    let replay_denial = ok(app.privacy_download_at(0, &rcpt1_id, Some(base_ts + 29)).await);
    o.extend(serde_json::to_vec(&replay_denial).expect("safe denial"));
    assert_eq!(replay_denial["status"], "DENIED");

    // Expired receipt denial via clock_override past 300s TTL.
    let rcpt2_res = privacy_ok(
        &app,
        0,
        json!({
            "kind": "export_download_issue",
            "scope": tenant_scope,
            "export_id": export_id,
            "expected_version": 2,
            "idempotency_key": "dev22.rcpt.issue.2",
            "clock_override": base_ts + 30
        }),
        &mut o,
    )
    .await;
    let rcpt2_id = text(&rcpt2_res, "download_receipt_id");
    let exp_denial = ok(app.privacy_download_at(0, &rcpt2_id, Some(base_ts + 400)).await);
    o.extend(serde_json::to_vec(&exp_denial).expect("safe denial"));
    assert_eq!(exp_denial["status"], "DENIED");

    // Revoked receipt denial.
    let rcpt3_res = privacy_ok(
        &app,
        0,
        json!({
            "kind": "export_download_issue",
            "scope": tenant_scope,
            "export_id": export_id,
            "expected_version": 2,
            "idempotency_key": "dev22.rcpt.issue.3",
            "clock_override": base_ts + 31
        }),
        &mut o,
    )
    .await;
    let rcpt3_id = text(&rcpt3_res, "download_receipt_id");
    let rev_res = privacy_ok(
        &app,
        0,
        json!({
            "kind": "export_download_revoke",
            "receipt_id": rcpt3_id,
            "clock_override": base_ts + 32
        }),
        &mut o,
    )
    .await;
    assert_eq!(rev_res["state"], "REVOKED");
    let rev_denial = ok(app.privacy_download_at(0, &rcpt3_id, Some(base_ts + 33)).await);
    o.extend(serde_json::to_vec(&rev_denial).expect("safe denial"));
    assert_eq!(rev_denial["status"], "DENIED");

    // Safe export audit readback.
    let exp_audits = privacy_ok(
        &app,
        0,
        json!({"kind": "export_audit_read", "scope": tenant_scope}),
        &mut o,
    )
    .await;
    let audit_items = exp_audits["audits"].as_array().expect("export audits");
    for ev in [
        "EXPORT_REQUESTED",
        "EXPORT_READY",
        "EXPORT_DOWNLOAD_ISSUED",
        "EXPORT_DOWNLOAD_REDEEMED",
        "EXPORT_DOWNLOAD_REVOKED",
    ] {
        assert!(
            audit_items.iter().any(|a| a["event"] == ev),
            "missing expected export audit event"
        );
    }
    let audit_wire = serde_json::to_string(&exp_audits).expect("serialize audit");
    assert!(!audit_wire.contains(CRED_MARKER_A));
    assert!(!audit_wire.contains(CRED_MARKER_B));
    assert!(!audit_wire.contains(CUSTODY_NOTE_MARKER));
    println!("DEV22_CRITERION_06=PASS");

    // -------------------------------------------------------------------------
    // Criterion 07: Deletion & Consumer Work (immediate denial, incomplete cleanup)
    // -------------------------------------------------------------------------
    let del_res = privacy_ok(
        &app,
        0,
        json!({
            "kind": "delete_submission",
            "scope": tenant_scope,
            "submission_id": sub_in_range_id,
            "expected_version": 1,
            "reason_code": "USER_ERASURE",
            "idempotency_key": "dev22.del.sub.inrange",
            "clock_override": base_ts + 40
        }),
        &mut o,
    )
    .await;
    assert_eq!(del_res["state"], "DELETION_PENDING");
    assert_eq!(del_res["version"], 2);
    let del_corr_id = text(&del_res, "correction_id");

    // IMMEDIATELY denied on read_submission.
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "read_submission",
            "scope": tenant_scope,
            "submission_id": sub_in_range_id,
            "clock_override": base_ts + 41
        }),
        &mut o,
    )
    .await;

    // IMMEDIATELY excluded from a fresh export.
    let exp2_req = privacy_ok(
        &app,
        0,
        json!({
            "kind": "export_request",
            "scope": tenant_scope,
            "from_ts": base_ts + 10,
            "to_ts": base_ts + 60,
            "expected_version": 1,
            "idempotency_key": "dev22.exp.req.after.del",
            "clock_override": base_ts + 42
        }),
        &mut o,
    )
    .await;
    let exp2_id = text(&exp2_req, "export_id");
    privacy_ok(
        &app,
        0,
        json!({
            "kind": "export_materialize",
            "export_id": exp2_id,
            "clock_override": base_ts + 43
        }),
        &mut o,
    )
    .await;
    let exp2_rcpt = privacy_ok(
        &app,
        0,
        json!({
            "kind": "export_download_issue",
            "scope": tenant_scope,
            "export_id": exp2_id,
            "expected_version": 2,
            "idempotency_key": "dev22.rcpt.after.del",
            "clock_override": base_ts + 44
        }),
        &mut o,
    )
    .await;
    let exp2_dl = detail(
        ok(app
            .privacy_download_at(0, &text(&exp2_rcpt, "download_receipt_id"), Some(base_ts + 45))
            .await),
        &mut o,
    );
    assert!(
        !exp2_dl["data"]["records"]
            .as_array()
            .expect("exp2 records")
            .iter()
            .any(|r| r["submission_id"] == sub_in_range_id),
        "deleted submission must be excluded from new exports immediately"
    );

    // read_correction shows incomplete (!= CONFIRMED).
    let del_corr_status = privacy_ok(
        &app,
        0,
        json!({
            "kind": "read_correction",
            "scope": tenant_scope,
            "correction_id": del_corr_id,
            "clock_override": base_ts + 45
        }),
        &mut o,
    )
    .await;
    assert_ne!(del_corr_status["state"], "CONFIRMED");

    let del_wm_info = privacy_ok(
        &app,
        0,
        json!({
            "kind": "get_correction_watermark",
            "scope": tenant_scope,
            "correction_id": del_corr_id
        }),
        &mut o,
    )
    .await;
    let del_wm_id = text(&del_wm_info, "watermark_id");

    // Execute real 4 cleanup consumers (SOURCE, PROJECTION, JOBS, CACHE).
    let four_acks = privacy_ok(
        &app,
        0,
        json!({
            "kind": "run_four_cleanup_consumers",
            "watermark_id": del_wm_id,
            "clock_override": base_ts + 46
        }),
        &mut o,
    )
    .await;
    let acks_arr = four_acks["acks"].as_array().expect("4 consumer acks");
    assert_eq!(acks_arr.len(), 4);

    // 5-lane quorum still incomplete (missing RESTORE), deleted data remains DENIED!
    let q_four = privacy_ok(
        &app,
        0,
        json!({
            "kind": "evaluate_quorum",
            "watermark_id": del_wm_id,
            "require_restore_lane": true
        }),
        &mut o,
    )
    .await;
    assert_eq!(q_four["confirmed"], false);
    assert_eq!(q_four["missing_lanes"], json!(["RESTORE"]));

    privacy_denied(
        &app,
        0,
        json!({
            "kind": "read_submission",
            "scope": tenant_scope,
            "submission_id": sub_in_range_id,
            "clock_override": base_ts + 47
        }),
        &mut o,
    )
    .await;
    println!("DEV22_CRITERION_07=PASS");

    // -------------------------------------------------------------------------
    // Criterion 08: Exact 5-Lane Quorum (TENANT & GLOBAL_OWNER + negative ACKs)
    // -------------------------------------------------------------------------
    let source_ack_template = acks_arr[0].clone();

    // (a) Duplicate SOURCE lane ACK with new id cannot satisfy 5-lane quorum.
    let mut dup_ack = source_ack_template.clone();
    dup_ack["id"] = json!("ack.dup.source.1");
    let dup_q = privacy_ok(
        &app,
        0,
        json!({
            "kind": "record_external_ack",
            "ack": dup_ack,
            "clock_override": base_ts + 48
        }),
        &mut o,
    )
    .await;
    assert_eq!(dup_q["confirmed"], false);
    assert_eq!(dup_q["missing_lanes"], json!(["RESTORE"]));

    // (b) Wrong scope (GLOBAL_OWNER ACK on TENANT watermark) denied.
    let mut wrong_scope_ack = source_ack_template.clone();
    wrong_scope_ack["id"] = json!("ack.wrong.scope.1");
    wrong_scope_ack["scope"] = json!({"kind": "GLOBAL_OWNER", "owner_subject_id": ids.target});
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "record_external_ack",
            "ack": wrong_scope_ack,
            "clock_override": base_ts + 48
        }),
        &mut o,
    )
    .await;

    // (c) Wrong manifest_digest denied.
    let mut wrong_digest_ack = source_ack_template.clone();
    wrong_digest_ack["id"] = json!("ack.wrong.digest.1");
    wrong_digest_ack["lane"] = json!("RESTORE");
    wrong_digest_ack["store_id"] = json!("restore-vault-1");
    wrong_digest_ack["manifest_digest"] = json!("0".repeat(64));
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "record_external_ack",
            "ack": wrong_digest_ack,
            "clock_override": base_ts + 48
        }),
        &mut o,
    )
    .await;

    // (d) Wrong store_generation denied.
    let mut wrong_gen_ack = source_ack_template.clone();
    wrong_gen_ack["id"] = json!("ack.wrong.gen.1");
    wrong_gen_ack["lane"] = json!("RESTORE");
    wrong_gen_ack["store_id"] = json!("restore-vault-1");
    wrong_gen_ack["store_generation"] = json!(99u64);
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "record_external_ack",
            "ack": wrong_gen_ack,
            "clock_override": base_ts + 48
        }),
        &mut o,
    )
    .await;

    // Complete 5th RESTORE lane on TENANT watermark -> confirmed: true, all 5 lanes.
    privacy_ok(
        &app,
        0,
        json!({
            "kind": "run_restore_consumer_ack",
            "watermark_id": del_wm_id,
            "clock_override": base_ts + 49
        }),
        &mut o,
    )
    .await;
    let q_tenant = privacy_ok(
        &app,
        0,
        json!({
            "kind": "evaluate_quorum",
            "watermark_id": del_wm_id,
            "require_restore_lane": true
        }),
        &mut o,
    )
    .await;
    assert_eq!(q_tenant["confirmed"], true);
    assert_eq!(q_tenant["present_lanes"].as_array().expect("5 lanes").len(), 5);
    assert!(q_tenant["missing_lanes"].as_array().expect("missing").is_empty());

    // Separate GLOBAL_OWNER profile deletion + 5-lane quorum on slot 2.
    privacy_ok(
        &app,
        2,
        json!({
            "kind": "seed_global_profile",
            "display_name": "Member 2 Global Profile",
            "bio": "To be deleted with 5-lane quorum",
            "clock_override": base_ts + 50
        }),
        &mut o,
    )
    .await;
    let s2_del = privacy_ok(
        &app,
        2,
        json!({
            "kind": "delete_global_profile",
            "expected_version": 1,
            "idempotency_key": "dev22.s2.del.profile",
            "clock_override": base_ts + 51
        }),
        &mut o,
    )
    .await;
    assert_eq!(s2_del["state"], "DELETION_PENDING");
    let s2_del_corr_id = text(&s2_del, "correction_id");
    let global_wm_id = text(&s2_del, "watermark_id");

    // Immediately closed on read_global_profile; deletion status shows DELETION_PENDING with zero leaked fields.
    privacy_denied(
        &app,
        2,
        json!({
            "kind": "read_global_profile",
            "scope": global_scope,
            "clock_override": base_ts + 51
        }),
        &mut o,
    )
    .await;
    let s2_st_0 = privacy_ok(
        &app,
        2,
        json!({
            "kind": "read_global_profile_deletion_status",
            "scope": global_scope,
            "correction_id": s2_del_corr_id
        }),
        &mut o,
    )
    .await;
    assert_eq!(s2_st_0["state"], "DELETION_PENDING");
    assert_eq!(s2_st_0["correction_status"], "APPLYING");
    assert!(s2_st_0.get("display_name").is_none());
    assert!(s2_st_0.get("bio").is_none());
    assert!(s2_st_0.get("context_ids").is_none());

    privacy_ok(
        &app,
        2,
        json!({
            "kind": "run_four_cleanup_consumers",
            "watermark_id": global_wm_id,
            "clock_override": base_ts + 52
        }),
        &mut o,
    )
    .await;
    let q_global_4 = privacy_ok(
        &app,
        2,
        json!({
            "kind": "evaluate_quorum",
            "watermark_id": global_wm_id,
            "require_restore_lane": true
        }),
        &mut o,
    )
    .await;
    assert_eq!(q_global_4["confirmed"], false);
    let s2_st_4 = privacy_ok(
        &app,
        2,
        json!({
            "kind": "read_global_profile_deletion_status",
            "scope": global_scope,
            "correction_id": s2_del_corr_id
        }),
        &mut o,
    )
    .await;
    assert_eq!(s2_st_4["state"], "DELETION_PENDING");
    assert_eq!(s2_st_4["remaining_consumers"], json!(["RESTORE"]));
    privacy_denied(
        &app,
        2,
        json!({
            "kind": "read_global_profile",
            "scope": global_scope,
            "clock_override": base_ts + 52
        }),
        &mut o,
    )
    .await;

    privacy_ok(
        &app,
        2,
        json!({
            "kind": "run_restore_consumer_ack",
            "watermark_id": global_wm_id,
            "clock_override": base_ts + 53
        }),
        &mut o,
    )
    .await;
    let q_global_5 = privacy_ok(
        &app,
        2,
        json!({
            "kind": "evaluate_quorum",
            "watermark_id": global_wm_id,
            "require_restore_lane": true
        }),
        &mut o,
    )
    .await;
    assert_eq!(q_global_5["confirmed"], true);
    assert_eq!(q_global_5["scope"]["kind"], "GLOBAL_OWNER");
    assert_eq!(q_global_5["present_lanes"].as_array().expect("5 lanes").len(), 5);

    let s2_st_5 = privacy_ok(
        &app,
        2,
        json!({
            "kind": "read_global_profile_deletion_status",
            "scope": global_scope,
            "correction_id": s2_del_corr_id
        }),
        &mut o,
    )
    .await;
    assert_eq!(s2_st_5["state"], "DELETED");
    assert_eq!(s2_st_5["correction_status"], "CONFIRMED");
    assert_eq!(s2_st_5["remaining_consumers"], json!([]));
    privacy_denied(
        &app,
        2,
        json!({
            "kind": "read_global_profile",
            "scope": global_scope,
            "clock_override": base_ts + 53
        }),
        &mut o,
    )
    .await;
    let s2_snap = privacy_ok(&app, 2, json!({"kind": "read_state_snapshot"}), &mut o).await;
    assert!(
        s2_snap["actor_active_membership_projects"]
            .as_array()
            .expect("s2 memberships")
            .iter()
            .any(|p| p == &json!(tenant_a))
    );
    println!("DEV22_CRITERION_08=PASS");

    // -------------------------------------------------------------------------
    // Criterion 09: Restore Barrier (RESTORE_LOCKED, missing ext control failure,
    // multi-target mandatory restore_targets binding, arbitrary/partial/stale
    // reopen denials, post-restore 5-lane quorum on ALL targets, zero resurrection)
    // -------------------------------------------------------------------------
    // Seed sub_live (owned by slot 2 so both slot 0 & slot 2 can read it pre-revoke),
    // sub_del_after_snap (Target 1), slot 0's prof_del_after_snap (Target 2),
    // and unknown effect eff-unknown-1.
    let sub_live = privacy_ok(
        &app,
        0,
        json!({
            "kind": "seed_submission",
            "tenant_id": tenant_a,
            "owner_subject_id": ids.reviewer_two,
            "choice_id": "choice_live_survives",
            "answer_text": "Must survive snapshot restore",
            "retention_anchor_at": base_ts + 60,
            "clock_override": base_ts + 60
        }),
        &mut o,
    )
    .await;
    let sub_live_id = text(&sub_live, "submission_id");

    let sub_del_after = privacy_ok(
        &app,
        0,
        json!({
            "kind": "seed_submission",
            "tenant_id": tenant_a,
            "choice_id": "choice_must_not_resurrect",
            "answer_text": "Deleted after snapshot",
            "retention_anchor_at": base_ts + 60,
            "clock_override": base_ts + 60
        }),
        &mut o,
    )
    .await;
    let sub_del_after_id = text(&sub_del_after, "submission_id");

    let s0_prof = privacy_ok(
        &app,
        0,
        json!({
            "kind": "seed_global_profile",
            "display_name": "Owner Global Profile Pre-Snap",
            "bio": "Deleted after snapshot without pre-restore quorum",
            "clock_override": base_ts + 60
        }),
        &mut o,
    )
    .await;
    let prof_del_after_id = text(&s0_prof, "profile_id");
    let s0_prof_pre = privacy_ok(
        &app,
        0,
        json!({
            "kind": "read_global_profile",
            "scope": global_scope,
            "clock_override": base_ts + 61
        }),
        &mut o,
    )
    .await;
    assert_eq!(s0_prof_pre["state"], "PUBLISHED");

    let unk = privacy_ok(
        &app,
        0,
        json!({"kind": "seed_unknown_effect", "effect_id": "eff-unknown-1"}),
        &mut o,
    )
    .await;
    assert_eq!(unk["tracked_unknown"], true);

    // Verify slot 2 can read sub_live BEFORE snapshot & session revocation.
    let pre_rev_read = privacy_ok(
        &app,
        2,
        json!({
            "kind": "read_submission",
            "scope": tenant_scope,
            "submission_id": sub_live_id,
            "clock_override": base_ts + 61
        }),
        &mut o,
    )
    .await;
    assert_eq!(pre_rev_read["choice_id"], "choice_live_survives");

    // Capture synthetic snapshot while both submissions, slot 0 profile & slot 2 session are active.
    let snap = privacy_ok(
        &app,
        0,
        json!({
            "kind": "capture_snapshot",
            "snapshot_id": "snap-dev22-1",
            "clock_override": base_ts + 65
        }),
        &mut o,
    )
    .await;
    assert_eq!(snap["snapshot_id"], "snap-dev22-1");

    // Target 1: Delete sub_del_after_snap and confirm 5-lane quorum (at restore_generation = 1).
    let del_after_res = privacy_ok(
        &app,
        0,
        json!({
            "kind": "delete_submission",
            "scope": tenant_scope,
            "submission_id": sub_del_after_id,
            "expected_version": 1,
            "reason_code": "POST_SNAP_DELETE",
            "idempotency_key": "dev22.del.after.snap",
            "clock_override": base_ts + 70
        }),
        &mut o,
    )
    .await;
    let del_after_corr_id = text(&del_after_res, "correction_id");
    let del_after_wm_info = privacy_ok(
        &app,
        0,
        json!({
            "kind": "get_correction_watermark",
            "scope": tenant_scope,
            "correction_id": del_after_corr_id
        }),
        &mut o,
    )
    .await;
    let old_gen_wm_id = text(&del_after_wm_info, "watermark_id");
    privacy_ok(
        &app,
        0,
        json!({
            "kind": "run_four_cleanup_consumers",
            "watermark_id": old_gen_wm_id,
            "clock_override": base_ts + 71
        }),
        &mut o,
    )
    .await;
    privacy_ok(
        &app,
        0,
        json!({
            "kind": "run_restore_consumer_ack",
            "watermark_id": old_gen_wm_id,
            "clock_override": base_ts + 71
        }),
        &mut o,
    )
    .await;

    // Target 2: Delete slot 0's prof_del_after_snap -> stays DELETION_PENDING (0 consumers run)
    // before restore_snapshot!
    let s0_prof_del = privacy_ok(
        &app,
        0,
        json!({
            "kind": "delete_global_profile",
            "expected_version": 1,
            "idempotency_key": "dev22.s0.del.after.snap",
            "clock_override": base_ts + 72
        }),
        &mut o,
    )
    .await;
    assert_eq!(s0_prof_del["state"], "DELETION_PENDING");

    // Externally revoke slot 2's session after snapshot.
    privacy_ok(&app, 2, json!({"kind": "external_revoke_session"}), &mut o).await;

    // Negative test: deleting external control MUST cause restore_snapshot to fail closed (ControlUnavailable).
    privacy_ok(&app, 0, json!({"kind": "delete_external_control"}), &mut o).await;
    let no_ctrl_denial = privacy_denied(
        &app,
        0,
        json!({
            "kind": "restore_snapshot",
            "snapshot_id": "snap-dev22-1",
            "clock_override": base_ts + 80
        }),
        &mut o,
    )
    .await;
    assert_eq!(no_ctrl_denial["dispatch_error"], "TemporarilyUnavailable");

    // Restore external control backup, then restore snapshot into RESTORE_LOCKED.
    privacy_ok(
        &app,
        0,
        json!({"kind": "restore_external_control_backup"}),
        &mut o,
    )
    .await;
    let restored = privacy_ok(
        &app,
        0,
        json!({
            "kind": "restore_snapshot",
            "snapshot_id": "snap-dev22-1",
            "clock_override": base_ts + 85
        }),
        &mut o,
    )
    .await;
    assert_eq!(restored["restored"], true);
    assert_eq!(restored["status"], "RESTORE_LOCKED");
    assert_eq!(restored["ready_acknowledged"], false);
    assert!(restored["restore_generation"].as_u64().expect("restore gen") >= 2);
    assert!(
        restored["unknown_effect_ids_preserved"]
            .as_u64()
            .expect("unknown effects")
            >= 1
    );
    let req_targets = restored["required_restore_targets"]
        .as_array()
        .expect("required_restore_targets");
    assert_eq!(req_targets.len(), 2);
    let req_wm_1 = req_targets
        .iter()
        .find(|t| t["target_id"] == sub_del_after_id)
        .and_then(|t| t["required_watermark_id"].as_str())
        .expect("required watermark for Target 1")
        .to_owned();
    let req_wm_2 = req_targets
        .iter()
        .find(|t| t["target_id"] == prof_del_after_id)
        .and_then(|t| t["required_watermark_id"].as_str())
        .expect("required watermark for Target 2")
        .to_owned();

    // While RESTORE_LOCKED, read_submission on sub_live & read_global_profile on slot 0 MUST fail closed!
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "read_submission",
            "scope": tenant_scope,
            "submission_id": sub_live_id,
            "clock_override": base_ts + 86
        }),
        &mut o,
    )
    .await;
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "read_global_profile",
            "scope": global_scope,
            "clock_override": base_ts + 86
        }),
        &mut o,
    )
    .await;

    // Negative 1: Stale-generation reopen attempt using old pre-restore watermark MUST fail closed!
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "attempt_restore_reopen",
            "watermark_id": old_gen_wm_id,
            "clock_override": base_ts + 87
        }),
        &mut o,
    )
    .await;

    // Negative 2: Arbitrary non-required watermark with full 5-lane quorum CANNOT substitute for mandatory targets!
    let arb_wm_res = privacy_ok(
        &app,
        0,
        json!({
            "kind": "seal_watermark",
            "scope": tenant_scope,
            "target_kind": "SUBMISSION",
            "target_id": sub_live_id,
            "action": "CORRECT",
            "target_revision": 1,
            "clock_override": base_ts + 88
        }),
        &mut o,
    )
    .await;
    let arbitrary_wm_id = text(&arb_wm_res["watermark"], "id");
    privacy_ok(
        &app,
        0,
        json!({
            "kind": "run_four_cleanup_consumers",
            "watermark_id": arbitrary_wm_id,
            "clock_override": base_ts + 88
        }),
        &mut o,
    )
    .await;
    privacy_ok(
        &app,
        0,
        json!({
            "kind": "run_restore_consumer_ack",
            "watermark_id": arbitrary_wm_id,
            "clock_override": base_ts + 88
        }),
        &mut o,
    )
    .await;
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "attempt_restore_reopen",
            "watermark_id": arbitrary_wm_id,
            "clock_override": base_ts + 89
        }),
        &mut o,
    )
    .await;
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "attempt_restore_reopen",
            "clock_override": base_ts + 89
        }),
        &mut o,
    )
    .await;

    // Negative 3: Complete all 5 lanes on Target 1 (req_wm_1), but ONLY 4 lanes on Target 2 (req_wm_2)
    // -> reopen MUST fail closed (both with req_wm_1 hint and without hint) and barrier MUST stay locked!
    privacy_ok(
        &app,
        0,
        json!({
            "kind": "run_four_cleanup_consumers",
            "watermark_id": req_wm_1,
            "clock_override": base_ts + 90
        }),
        &mut o,
    )
    .await;
    privacy_ok(
        &app,
        0,
        json!({
            "kind": "run_restore_consumer_ack",
            "watermark_id": req_wm_1,
            "clock_override": base_ts + 90
        }),
        &mut o,
    )
    .await;
    privacy_ok(
        &app,
        0,
        json!({
            "kind": "run_four_cleanup_consumers",
            "watermark_id": req_wm_2,
            "clock_override": base_ts + 90
        }),
        &mut o,
    )
    .await;
    let q_req2_4 = privacy_ok(
        &app,
        0,
        json!({
            "kind": "evaluate_quorum",
            "watermark_id": req_wm_2,
            "require_restore_lane": true
        }),
        &mut o,
    )
    .await;
    assert_eq!(q_req2_4["confirmed"], false);
    assert_eq!(q_req2_4["missing_lanes"], json!(["RESTORE"]));

    privacy_denied(
        &app,
        0,
        json!({
            "kind": "attempt_restore_reopen",
            "watermark_id": req_wm_1,
            "clock_override": base_ts + 91
        }),
        &mut o,
    )
    .await;
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "attempt_restore_reopen",
            "clock_override": base_ts + 91
        }),
        &mut o,
    )
    .await;
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "read_submission",
            "scope": tenant_scope,
            "submission_id": sub_live_id,
            "clock_override": base_ts + 91
        }),
        &mut o,
    )
    .await;

    // Positive: Complete 5th RESTORE lane on Target 2 (req_wm_2) -> attempt_restore_reopen SUCCEEDS!
    privacy_ok(
        &app,
        0,
        json!({
            "kind": "run_restore_consumer_ack",
            "watermark_id": req_wm_2,
            "clock_override": base_ts + 92
        }),
        &mut o,
    )
    .await;
    let reopened = privacy_ok(
        &app,
        0,
        json!({
            "kind": "attempt_restore_reopen",
            "clock_override": base_ts + 92
        }),
        &mut o,
    )
    .await;
    assert_eq!(reopened["reopened"], true);
    assert_eq!(reopened["status"], "NORMAL");
    assert_eq!(reopened["ready_acknowledged"], true);
    assert_eq!(reopened["verified_target_count"], 2);

    // Post-reopen invariants:
    // (1) sub_live works for owner slot 0.
    let live_after = privacy_ok(
        &app,
        0,
        json!({
            "kind": "read_submission",
            "scope": tenant_scope,
            "submission_id": sub_live_id,
            "clock_override": base_ts + 93
        }),
        &mut o,
    )
    .await;
    assert_eq!(live_after["choice_id"], "choice_live_survives");
    // (2) sub_del_after_snap did NOT resurrect!
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "read_submission",
            "scope": tenant_scope,
            "submission_id": sub_del_after_id,
            "clock_override": base_ts + 93
        }),
        &mut o,
    )
    .await;
    // (3) prof_del_after_snap is now DELETED (confirmed post-restore) and read_global_profile stays DENIED!
    let s0_prof_st_after = privacy_ok(
        &app,
        0,
        json!({
            "kind": "read_global_profile_deletion_status",
            "scope": global_scope
        }),
        &mut o,
    )
    .await;
    assert_eq!(s0_prof_st_after["profile_id"], prof_del_after_id);
    assert_eq!(s0_prof_st_after["state"], "DELETED");
    assert_eq!(s0_prof_st_after["watermark_state"], "CONFIRMED");
    assert_eq!(s0_prof_st_after["remaining_consumers"], json!([]));
    assert!(s0_prof_st_after.get("display_name").is_none());
    assert!(s0_prof_st_after.get("bio").is_none());
    privacy_denied(
        &app,
        0,
        json!({
            "kind": "read_global_profile",
            "scope": global_scope,
            "clock_override": base_ts + 93
        }),
        &mut o,
    )
    .await;
    // (4) Externally revoked slot 2 session remains DENIED!
    privacy_denied(
        &app,
        2,
        json!({
            "kind": "read_submission",
            "scope": tenant_scope,
            "submission_id": sub_live_id,
            "clock_override": base_ts + 93
        }),
        &mut o,
    )
    .await;
    // (5) Tombstones and unknown_effect_ids preserved.
    let post_snap = privacy_ok(&app, 0, json!({"kind": "read_state_snapshot"}), &mut o).await;
    assert!(post_snap["tombstone_count"].as_u64().expect("tombstones") >= 1);
    assert!(
        post_snap["unknown_effect_ids"]
            .as_array()
            .expect("unknown effects")
            .iter()
            .any(|v| v == "eff-unknown-1")
    );
    println!("DEV22_CRITERION_09=PASS");

    // -------------------------------------------------------------------------
    // Criterion 10: Integrated DEV-20 support tickets & DEV-21 OP_CASE diagnostics
    // regressions + private DB/MAC secret leak scan
    // -------------------------------------------------------------------------
    // DEV-20 support ticket lifecycle with STAFF_ONLY note + paginated OWN reads.
    let created_t = support(
        &app,
        0,
        json!({
            "kind": "create",
            "input": {
                "community_id": "dev20-community",
                "kind": "HELP",
                "body": SENSITIVE_TICKET_BODY,
                "expected_version": 1,
                "idempotency_key": "dev22.ticket.a.create"
            }
        }),
        &mut o,
    )
    .await;
    let ticket_a_id = text(&created_t["mutation"]["receipt"], "ticket_id");
    let mut ticket_a = read_ticket(&app, 0, &ticket_a_id, "OWN", &mut o).await;
    assert_eq!(ticket_a["state"], "OPEN");

    support(
        &app,
        1,
        json!({
            "kind": "mutate",
            "input": {
                "ticket_id": ticket_a_id,
                "expected_version": ticket_a["version"],
                "idempotency_key": "dev22.ticket.a.assign",
                "mutation": {
                    "kind": "assign",
                    "assignee_id": staff.subject,
                    "reason_code": "DEV22_ASSIGN"
                }
            }
        }),
        &mut o,
    )
    .await;
    ticket_a = read_ticket(&app, 1, &ticket_a_id, "QUEUE", &mut o).await;

    support(
        &app,
        1,
        json!({
            "kind": "mutate",
            "input": {
                "ticket_id": ticket_a_id,
                "expected_version": ticket_a["version"],
                "idempotency_key": "dev22.ticket.a.review",
                "mutation": {"kind": "start_review"}
            }
        }),
        &mut o,
    )
    .await;
    ticket_a = read_ticket(&app, 1, &ticket_a_id, "QUEUE", &mut o).await;

    support(
        &app,
        1,
        json!({
            "kind": "reply",
            "input": {
                "ticket_id": ticket_a_id,
                "expected_version": ticket_a["version"],
                "idempotency_key": "dev22.ticket.a.staff_note",
                "body": SENSITIVE_STAFF_NOTE,
                "visibility": "STAFF_ONLY"
            }
        }),
        &mut o,
    )
    .await;
    ticket_a = read_ticket(&app, 1, &ticket_a_id, "QUEUE", &mut o).await;

    support(
        &app,
        1,
        json!({
            "kind": "reply",
            "input": {
                "ticket_id": ticket_a_id,
                "expected_version": ticket_a["version"],
                "idempotency_key": "dev22.ticket.a.public_reply",
                "body": "Synthetic public reply for DEV-22 regression",
                "visibility": "PUBLIC"
            }
        }),
        &mut o,
    )
    .await;

    // Paginate messages with limit=1 and history with limit=5 (per support_tickets/service.rs).
    let own_msgs = support_pages(&app, 0, &ticket_a_id, "OWN", "messages", 1, &mut o).await;
    assert_eq!(own_msgs.len(), 2);
    assert!(own_msgs.iter().all(|m| m["visibility"] == "PUBLIC"));
    assert!(own_msgs.iter().all(|m| m["body"] != SENSITIVE_STAFF_NOTE));

    let own_hist = support_pages(&app, 0, &ticket_a_id, "OWN", "history", 5, &mut o).await;
    assert!(!own_hist.is_empty());

    // DEV-21 OP_CASE regression: open TenantCase -> step-up request_jit -> independent approve -> diagnostics_read.
    let op_opened = op_case_ok(
        &app,
        0,
        json!({
            "kind": "open_case",
            "input": {
                "scope": {
                    "kind": "TENANT_CASE",
                    "tenant_id": tenant_a,
                    "ticket_id": ticket_a_id,
                    "resource_ids": [res_a]
                },
                "reason_code": "TICKET_DIAGNOSTICS",
                "requested_actions": ["DIAGNOSTICS_READ"],
                "duration_seconds": 1800,
                "idempotency_key": "dev22.op.open.case"
            }
        }),
        &mut o,
    )
    .await;
    let op_case_id = text(&op_opened["case"], "id");

    let op_req_proof = op_step_up_proof(
        &app,
        0,
        json!({
            "target": "jit_request",
            "case_id": op_case_id,
            "requested_duration_seconds": 300,
            "expected_version": 1
        }),
        &mut o,
    )
    .await;
    let op_req = op_case_ok(
        &app,
        0,
        json!({
            "kind": "request_jit",
            "input": {
                "case_id": op_case_id,
                "requested_duration_seconds": 300,
                "proof_id": op_req_proof,
                "idempotency_key": "dev22.op.req.jit"
            }
        }),
        &mut o,
    )
    .await;
    let op_grant_id = text(&op_req["grant"], "id");

    let op_decide_proof = op_step_up_proof(
        &app,
        1,
        json!({
            "target": "jit_decide",
            "case_id": op_case_id,
            "grant_id": op_grant_id,
            "approve": true,
            "expected_version": 1
        }),
        &mut o,
    )
    .await;
    let op_decided = op_case_ok(
        &app,
        1,
        json!({
            "kind": "decide_jit",
            "input": {
                "grant_id": op_grant_id,
                "approve": true,
                "expected_version": 1,
                "proof_id": op_decide_proof,
                "idempotency_key": "dev22.op.decide.jit"
            }
        }),
        &mut o,
    )
    .await;
    assert_eq!(op_decided["grant"]["state"], "ACTIVE");

    let op_diag = op_read_ok(
        &app,
        0,
        json!({
            "kind": "diagnostics_read",
            "case_id": op_case_id,
            "grant_id": op_grant_id,
            "ticket_id": ticket_a_id,
            "resource_id": res_a,
            "limit": 10,
            "cursor": null
        }),
        &mut o,
    )
    .await;
    let diag_page = &op_diag["page"];
    assert!(!diag_page["rows"].as_array().expect("diag rows").is_empty());
    let diag_wire = serde_json::to_string(diag_page).expect("serialize diag");
    assert!(!diag_wire.contains(SENSITIVE_TICKET_BODY));
    assert!(!diag_wire.contains(SENSITIVE_STAFF_NOTE));
    assert!(!diag_wire.contains(CRED_MARKER_A));
    assert!(!diag_wire.contains(CRED_MARKER_B));
    assert!(!diag_wire.contains("STAFF_ONLY"));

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
    println!("DEV22_CRITERION_10=PASS");
}

#[tokio::test]
#[ignore = "Root exact stable source + isolated TLS-PG runner required"]
async fn dev22_functional() {
    tokio::task::spawn_blocking(|| {
        std::thread::Builder::new()
            .name("dev22-functional".into())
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
