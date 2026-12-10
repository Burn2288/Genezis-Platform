//! One connected release-pilot browser journey. No fixture state is a PASS.
//! S4 owns setup/lifecycle; S2 owns source-bound executed security evidence.
//! Only successful assertions followed by explicit cleanup may publish markers.
mod live_activation_fixture;
#[path = "live_activation_fixture/reviewer.rs"]
mod reviewer;

use live_activation_fixture::{FixtureError, PreparedPilot, Result, TargetFixture};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    process::{Command, Stdio},
};

/// Private browser child output. Fields are observations asserted by the browser,
/// not configuration flags, prefilled criteria, or copied expected outcomes.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct BrowserEvidence {
    project_id: String,
    resource_id: String,
    binding_id: String,
    policy: PolicyEvidence,
    source_commit: String,
    source_tree: String,
    separate_cookie_contexts: u8,
    sdk_boundary_calls: u32,
    verified_provider_consumes: u32,
    tenant_session_reads: u32,
    acknowledged_mutations: u32,
    persisted_after_restart: bool,
    no_repeated_exchange: bool,
    frozen_mutations: u32,
    screenshot_names: Vec<String>,
    safe_requests: Vec<SafeRequestCount>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PolicyEvidence {
    provider_update_id: u64,
    event_id: String,
    input_id: String,
    rule_id: String,
    rule_version: String,
    evaluation_id: String,
    causal_commit_id: String,
    plan_id: String,
    root_id: String,
    operation_id: String,
    effect_id: String,
    adapter_calls: u64,
    terminal_replay_no_send: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SafeRequestCount {
    method: String,
    path: String,
    status: u16,
    count: u32,
}
fn require(condition: bool, code: &'static str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(FixtureError(code))
    }
}
fn validate_browser(evidence: &BrowserEvidence, fixture: &TargetFixture) -> Result<()> {
    require(
        [
            &evidence.project_id,
            &evidence.resource_id,
            &evidence.binding_id,
        ]
        .iter()
        .all(|id| !id.is_empty() && id.len() <= 128),
        "LIVE_ACT_BROWSER_RETURNED_IDS_INVALID",
    )?;
    require(
        evidence.source_commit == fixture.inputs.get("SOURCE_COMMIT")?
            && evidence.source_tree == fixture.inputs.get("SOURCE_TREE")?,
        "LIVE_ACT_BROWSER_SOURCE_MISMATCH",
    )?;
    require(
        evidence.separate_cookie_contexts == 2
            && evidence.sdk_boundary_calls == 1
            && evidence.verified_provider_consumes == 1
            && evidence.tenant_session_reads >= 2,
        "LIVE_ACT_BROWSER_AUTH_NOT_OBSERVED",
    )?;
    require(
        evidence.acknowledged_mutations == 1
            && evidence.persisted_after_restart
            && evidence.no_repeated_exchange
            && evidence.frozen_mutations == 5,
        "LIVE_ACT_BROWSER_CONNECTED_ASSERTIONS_MISSING",
    )?;
    require(
        !evidence.screenshot_names.is_empty() && evidence.screenshot_names.len() <= 20,
        "LIVE_ACT_BROWSER_SCREENSHOTS_MISSING",
    )?;
    let mut names = std::collections::BTreeSet::new();
    for name in &evidence.screenshot_names {
        require(
            name.len() <= 64
                && name.ends_with(".png")
                && name.bytes().all(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'.'
                })
                && !name.contains("..")
                && names.insert(name),
            "LIVE_ACT_UNSAFE_SCREENSHOT_NAME",
        )?;
        let file = fixture.inputs.path("SCREENSHOT_DIR")?.join(name);
        let metadata = fs::symlink_metadata(&file)
            .map_err(|_| FixtureError("LIVE_ACT_SCREENSHOT_UNREADABLE"))?;
        require(
            metadata.is_file()
                && !metadata.file_type().is_symlink()
                && (100..=4 * 1024 * 1024).contains(&metadata.len()),
            "LIVE_ACT_SCREENSHOT_INVALID",
        )?;
        let bytes = fs::read(file).map_err(|_| FixtureError("LIVE_ACT_SCREENSHOT_UNREADABLE"))?;
        require(
            bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            "LIVE_ACT_SCREENSHOT_NOT_PNG",
        )?;
    }
    require(
        !evidence.safe_requests.is_empty() && evidence.safe_requests.len() <= 256,
        "LIVE_ACT_BROWSER_REQUEST_COUNTS_MISSING",
    )?;
    for request in &evidence.safe_requests {
        require(
            matches!(request.method.as_str(), "GET" | "POST")
                && (100..600).contains(&request.status)
                && request.count > 0
                && request.count <= 512
                && request.path.starts_with("/v2/")
                && request.path.len() <= 160
                && request
                    .path
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b)),
            "LIVE_ACT_UNSAFE_REQUEST_SUMMARY",
        )?;
        require(
            !request.path.contains("testing") && !request.path.contains("synthetic"),
            "LIVE_ACT_PILOT_TESTING_REQUEST",
        )?;
    }
    Ok(())
}

/// Read the version from the actual candidate reservation. This neither writes
/// rows nor infers an initial version from a counter or fabricated response.
async fn current_admission_version(fixture: &TargetFixture, candidate: &str) -> Result<u64> {
    use sqlx::Connection;
    let mut connection = fixture.connect().await?;
    let version = sqlx::query_scalar::<_, i64>(
        "SELECT a.version FROM identity_private.bootstrap_telegram_admission a \
         JOIN identity_private.bootstrap_telegram_context c ON c.admission_id=a.id \
         WHERE c.candidate_receipt_id=$1 AND a.context_id=c.id AND c.state='VERIFIED'",
    )
    .bind(candidate)
    .fetch_one(&mut connection)
    .await;
    connection
        .close()
        .await
        .map_err(|_| FixtureError("LIVE_ACT_OBSERVER_CLOSE_FAILED"))?;
    let version = version.map_err(|_| FixtureError("LIVE_ACT_CURRENT_ADMISSION_MISSING"))?;
    require(
        (1..=9_007_199_254_740_991).contains(&version),
        "LIVE_ACT_ADMISSION_VERSION_INVALID",
    )?;
    Ok(version as u64)
}

/// Read-only selectors, never a capability: worker reauthenticates the Node-only
/// Tenant cookie and performs all current PDP/source/UOW checks itself.
async fn current_membership_scope(
    pilot: &PreparedPilot,
    project: &str,
    resource: &str,
    binding_id: &str,
    subject: &str,
) -> Result<serde_json::Value> {
    use serde_json::json;
    let state = pilot.read_aggregate_private().await?;
    let binding = &state["byob"]["bindings"][binding_id];
    let record = &state["byob"]["resources"]["records"][resource];
    require(
        binding["status"] == "ACTIVE"
            && binding["project_id"] == project
            && binding["primary_resource_id"] == resource
            && record["target"]["project_id"] == project
            && record["target"]["binding_id"] == binding_id
            && record["target"]["resource_id"] == resource,
        "LIVE_ACT_CURRENT_MEMBERSHIP_SCOPE_MISSING",
    )?;
    let mut db = pilot.fixture.connect().await?;
    let now: i64 =
        sqlx::query_scalar("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint")
            .fetch_one(&mut db)
            .await
            .map_err(|_| FixtureError("LIVE_ACT_DB_CLOCK_FAILED"))?;
    sqlx::Connection::close(db)
        .await
        .map_err(|_| FixtureError("LIVE_ACT_OBSERVER_CLOSE_FAILED"))?;
    let grants = state["authority"]["grants"]
        .as_object()
        .ok_or(FixtureError("LIVE_ACT_ACTUAL_GRANTS_MISSING"))?;
    let grant = grants
        .values()
        .find(|grant| {
            grant["subject_id"] == subject
                && grant["status"] == "ACTIVE"
                && grant["ownership_epoch"] == binding["ownership_epoch"]
                && grant["expires_at"]
                    .as_i64()
                    .is_none_or(|expires| expires > now)
                && grant["actions"]
                    .as_array()
                    .is_some_and(|actions| actions.iter().any(|a| a == "moderation.restrict"))
                && grant["scope"]["project_id"] == project
                && (grant["scope"]["kind"] == "PROJECT"
                    || (grant["scope"]["kind"] == "RESOURCE"
                        && grant["scope"]["resource_id"] == resource))
        })
        .ok_or(FixtureError("LIVE_ACT_ACTUAL_RESTRICT_GRANT_MISSING"))?;
    for value in [
        &binding["version"],
        &binding["epoch"],
        &binding["credential_epoch"],
        &record["version"],
    ] {
        require(
            value
                .as_u64()
                .is_some_and(|v| v > 0 && v <= 9_007_199_254_740_991),
            "LIVE_ACT_CURRENT_SCOPE_VERSION_INVALID",
        )?;
    }
    for value in [
        &grant["id"],
        &binding["custody_receipt_id"],
        &binding["bot_id"],
    ] {
        require(
            value
                .as_str()
                .is_some_and(|v| !v.is_empty() && v.len() <= 128),
            "LIVE_ACT_CURRENT_SCOPE_ID_INVALID",
        )?;
    }
    Ok(
        json!({"grant_id":grant["id"],"binding_epoch":binding["epoch"],"credential_epoch":binding["credential_epoch"],
        "custody_receipt_id":binding["custody_receipt_id"],"binding_version":binding["version"],"resource_version":record["version"],
        "bot_id":binding["bot_id"],"now_seconds":now}),
    )
}

/// S2's source-bound private receipt. Agreement recorded in this commit body;
/// absent/stale/incomplete receipts fail closed and never supply template PASS.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SecurityEvidence {
    schema: String,
    source_commit: String,
    source_tree: String,
    status: String,
    tests_executed: u32,
    families: Vec<String>,
    release_core: bool,
    core_mode: String,
    session_adapter: bool,
    cleanup_ok: bool,
    no_secret_leak: bool,
}
fn read_security(fixture: &TargetFixture) -> Result<SecurityEvidence> {
    use std::os::unix::fs::PermissionsExt;
    let file = fixture
        .inputs
        .path("WORK_DIR")?
        .join("security-result.json");
    let metadata = fs::symlink_metadata(&file)
        .map_err(|_| FixtureError("LIVE_ACT_EXECUTED_SECURITY_MISSING"))?;
    require(
        metadata.is_file()
            && !metadata.file_type().is_symlink()
            && metadata.len() <= 16_384
            && metadata.permissions().mode() & 0o7777 == 0o600,
        "LIVE_ACT_SECURITY_RECEIPT_CUSTODY",
    )?;
    let bytes = fs::read(file).map_err(|_| FixtureError("LIVE_ACT_SECURITY_RECEIPT_UNREADABLE"))?;
    let receipt: SecurityEvidence = serde_json::from_slice(&bytes)
        .map_err(|_| FixtureError("LIVE_ACT_SECURITY_RECEIPT_INVALID"))?;
    require(
        receipt.schema == "LIVE_ACT_SECURITY_RESULT_V1"
            && receipt.source_commit == fixture.inputs.get("SOURCE_COMMIT")?
            && receipt.source_tree == fixture.inputs.get("SOURCE_TREE")?
            && receipt.status == "PASS"
            && receipt.tests_executed == 1
            && receipt.release_core
            && receipt.core_mode == "pilot"
            && !receipt.session_adapter
            && receipt.cleanup_ok
            && receipt.no_secret_leak,
        "LIVE_ACT_SECURITY_NOT_QUALIFIED",
    )?;
    let expected = std::collections::BTreeSet::from([
        "webhook",
        "webapp_replay",
        "oidc_trust",
        "request_boundary",
        "factor_review",
        "byob_scope",
        "provider_outcome",
        "secret_outputs",
    ]);
    let families: std::collections::BTreeSet<&str> =
        receipt.families.iter().map(String::as_str).collect();
    require(
        receipt.families.len() == expected.len() && families == expected,
        "LIVE_ACT_SECURITY_FAMILY_MISSING",
    )?;
    Ok(receipt)
}

/// Closed private child protocol. No JWT, cookie, CSRF, headers or body fields.
#[derive(Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
enum BrowserMessage {
    #[serde(rename = "admission_version")]
    AdmissionVersion {
        id: u8,
        candidate_receipt_id: String,
    },
    #[serde(rename = "membership_scope")]
    MembershipScope {
        id: u8,
        project_id: String,
        resource_id: String,
        binding_id: String,
        subject_id: String,
    },
    #[serde(rename = "restart")]
    Restart { id: u8 },
    #[serde(rename = "evidence")]
    Evidence { id: u8, evidence: BrowserEvidence },
    #[serde(rename = "failed")]
    Failed,
}
struct BrowserChild(std::process::Child);
impl Drop for BrowserChild {
    fn drop(&mut self) {
        // stdin closes first on error; let Node unwind the Chromium finally
        // block before bounded force-stop. Failed cleanup can never emit PASS.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::time::Instant::now() < deadline {
            if self.0.try_wait().ok().flatten().is_some() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn send_browser(writer: &mut impl std::io::Write, value: &serde_json::Value) -> Result<()> {
    let mut bytes =
        serde_json::to_vec(value).map_err(|_| FixtureError("LIVE_ACT_IPC_ENCODE_FAILED"))?;
    bytes.push(b'\n');
    writer
        .write_all(&bytes)
        .and_then(|_| writer.flush())
        .map_err(|_| FixtureError("LIVE_ACT_IPC_WRITE_FAILED"))
}
/// One private bounded line-JSON controller; child output is never forwarded.
/// S4's actual restart owns stop/start; readiness is observed again here.
async fn invoke_browser(
    pilot: &mut PreparedPilot,
    private_config: serde_json::Value,
) -> Result<BrowserEvidence> {
    use std::{
        io::{BufRead, BufReader, Read},
        sync::mpsc,
        time::{Duration, Instant},
    };
    require(
        serde_json::to_vec(&private_config)
            .map_err(|_| FixtureError("LIVE_ACT_BROWSER_INPUT_INVALID"))?
            .len()
            <= 262_144,
        "LIVE_ACT_BROWSER_INPUT_LIMIT",
    )?;
    let mut child = BrowserChild(
        Command::new(pilot.fixture.inputs.get("NODE_BIN")?)
            .arg(pilot.fixture.inputs.path("E2E_SCRIPT")?)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| FixtureError("LIVE_ACT_BROWSER_START_FAILED"))?,
    );
    let mut writer = child
        .0
        .stdin
        .take()
        .ok_or(FixtureError("LIVE_ACT_BROWSER_STDIN_MISSING"))?;
    let stdout = child
        .0
        .stdout
        .take()
        .ok_or(FixtureError("LIVE_ACT_BROWSER_STDOUT_MISSING"))?;
    let (sender, receiver) = mpsc::sync_channel(1);
    let reader = std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            let mut line = Vec::new();
            let result = (&mut reader).take(65_537).read_until(b'\n', &mut line);
            let message = match result {
                Ok(0) => Ok(None),
                Ok(_) if line.len() <= 65_536 && line.last() == Some(&b'\n') => Ok(Some(line)),
                _ => Err(FixtureError("LIVE_ACT_IPC_LINE_INVALID")),
            };
            let terminal = !matches!(&message, Ok(Some(_)));
            if sender.send(message).is_err() || terminal {
                break;
            }
        }
    });
    send_browser(
        &mut writer,
        &serde_json::json!({"type":"init","config":private_config}),
    )?;
    let deadline = Instant::now() + Duration::from_secs(420);
    let mut expected = 1u8;
    let evidence = loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        require(!remaining.is_zero(), "LIVE_ACT_BROWSER_TIMEOUT")?;
        let line = receiver
            .recv_timeout(remaining.min(Duration::from_secs(150)))
            .map_err(|_| FixtureError("LIVE_ACT_IPC_TIMEOUT"))??
            .ok_or(FixtureError("LIVE_ACT_IPC_EARLY_EOF"))?;
        let message: BrowserMessage = serde_json::from_slice(&line)
            .map_err(|_| FixtureError("LIVE_ACT_IPC_MESSAGE_INVALID"))?;
        match message {
            BrowserMessage::AdmissionVersion {
                id,
                candidate_receipt_id,
            } => {
                require(
                    expected == 1
                        && id == expected
                        && !candidate_receipt_id.is_empty()
                        && candidate_receipt_id.len() <= 128,
                    "LIVE_ACT_IPC_SEQUENCE_INVALID",
                )?;
                let version =
                    current_admission_version(&pilot.fixture, &candidate_receipt_id).await?;
                send_browser(
                    &mut writer,
                    &serde_json::json!({"type":"reply","id":id,"admission_version":version}),
                )?;
                expected += 1;
            }
            BrowserMessage::MembershipScope {
                id,
                project_id,
                resource_id,
                binding_id,
                subject_id,
            } => {
                require(
                    expected == 2
                        && id == expected
                        && [&project_id, &resource_id, &binding_id, &subject_id]
                            .iter()
                            .all(|v| !v.is_empty() && v.len() <= 128),
                    "LIVE_ACT_IPC_SEQUENCE_INVALID",
                )?;
                let scope = current_membership_scope(
                    pilot,
                    &project_id,
                    &resource_id,
                    &binding_id,
                    &subject_id,
                )
                .await?;
                send_browser(
                    &mut writer,
                    &serde_json::json!({"type":"reply","id":id,"scope":scope}),
                )?;
                expected += 1;
            }
            BrowserMessage::Restart { id } => {
                require(
                    expected == 3 && id == expected,
                    "LIVE_ACT_IPC_SEQUENCE_INVALID",
                )?;
                pilot.restart()?;
                let ready_deadline = Instant::now() + Duration::from_secs(30);
                loop {
                    if pilot.fixture.request(&serde_json::json!({"url":format!("{}/health/ready",pilot.core_http_url)}))
                        .ok().is_some_and(|v| v["status"] == 200) { break; }
                    require(
                        Instant::now() < ready_deadline,
                        "LIVE_ACT_RESTART_NOT_READY",
                    )?;
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                send_browser(
                    &mut writer,
                    &serde_json::json!({"type":"reply","id":id,"restarted":true}),
                )?;
                expected += 1;
            }
            BrowserMessage::Evidence { id, evidence } => {
                require(
                    expected == 4 && id == expected,
                    "LIVE_ACT_IPC_SEQUENCE_INVALID",
                )?;
                validate_browser(&evidence, &pilot.fixture)?;
                break evidence;
            }
            BrowserMessage::Failed => return Err(FixtureError("LIVE_ACT_BROWSER_FAILED")),
        }
    };
    drop(writer);
    require(
        receiver
            .recv_timeout(Duration::from_secs(10))
            .map_err(|_| FixtureError("LIVE_ACT_IPC_FINAL_EOF_MISSING"))??
            .is_none(),
        "LIVE_ACT_IPC_EXTRA_OUTPUT",
    )?;
    reader
        .join()
        .map_err(|_| FixtureError("LIVE_ACT_IPC_READER_FAILED"))?;
    let exit_deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(status) = child
            .0
            .try_wait()
            .map_err(|_| FixtureError("LIVE_ACT_BROWSER_WAIT_FAILED"))?
        {
            require(status.success(), "LIVE_ACT_BROWSER_FAILED")?;
            break;
        }
        require(
            Instant::now() < exit_deadline,
            "LIVE_ACT_BROWSER_EXIT_TIMEOUT",
        )?;
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Ok(evidence)
}

/// This is the exact runner matrix, emitted only after all ten observed gates
/// and cleanup succeed. Callers must never substitute an expected_matrix file.
fn publish_after_cleanup(observed: &BTreeMap<u8, bool>, cleanup_ok: bool) -> Result<()> {
    require(
        cleanup_ok && observed.len() == 10 && (1..=10).all(|n| observed.get(&n) == Some(&true)),
        "LIVE_ACT_MISSING_EXECUTED_CRITERION",
    )?;
    let criteria: BTreeMap<String, &str> = (1..=10).map(|n| (n.to_string(), "PASS")).collect();
    let matrix = serde_json::json!({"criteria":criteria,"stage":"FUNCTIONAL_TEST",
        "production_ready":false,"achieved_level":"NONE","audit_2":"NOT_REQUIRED_FOR_FUNCTIONAL_TEST",
        "TELEGRAM_LIVE_GUI_NOT_RUN":true,"observation_mode":"OBSERVED_ONLY","FC-PLAN-PAYMENTS":"PROPOSED",
        "billing_payments_enabled":false,"GUI_NOT_RUN":false,"mock_bot_api":true,"core_mode":"pilot",
        "release_core":true,"session_adapter":false,"cleanup_ok":true});
    println!();
    for n in 1..=10 {
        println!("LIVE_ACT_CRITERION_{n:02}=PASS");
    }
    println!("LIVE_ACT_MATRIX_JSON={matrix}");
    Ok(())
}

fn mock_counts(pilot: &PreparedPilot) -> Result<serde_json::Value> {
    let reply = pilot.fixture.request(
        &serde_json::json!({"url":format!("{}/__fixture/counts",pilot.mock_ready.bot_api_url)}),
    )?;
    require(
        reply["status"] == 200 && reply["body"].is_object(),
        "LIVE_ACT_MOCK_COUNTS_MISSING",
    )?;
    Ok(reply["body"].clone())
}
/// A policy-created effect must have actual causal evaluation/plan/item rows,
/// a committed live receipt and a real ACK attempt. SyntheticConfirmed is denied.
async fn observed_policy_effect(pilot: &PreparedPilot, browser: &BrowserEvidence) -> Result<()> {
    let state = pilot.read_aggregate_private().await?;
    let p = &browser.policy;
    require(
        p.provider_update_id > 0 && p.adapter_calls == 1 && p.terminal_replay_no_send,
        "LIVE_ACT_POLICY_REPLAY_OR_ADAPTER_NOT_OBSERVED",
    )?;
    let event = &state["event_inbox"]["records"][&p.event_id];
    let input = &state["rules_inputs"]["records"][&p.input_id];
    require(
        event["event_id"] == p.event_id
            && event["quarantined"] == false
            && event["update"]["update_id"].as_u64() == Some(p.provider_update_id)
            && event["update"]["membership"] == "PRESENT"
            && input["source_event_id"] == p.event_id
            && input["source_digest"] == event["normalized_digest"]
            && input["fixture"] == "PROVIDER_MEMBERSHIP_PRESENT"
            && input["coordinates"]["resource_id"] == browser.resource_id
            && input["coordinates"]["binding_id"] == browser.binding_id,
        "LIVE_ACT_POLICY_SOURCE_NOT_CORRELATED",
    )?;
    for consumer in ["OBSERVATION_PROJECTION", "LOCAL_REVIEW_PROJECTION"] {
        let progress = &state["event_inbox"]["consumers"]["progress"][&p.event_id][consumer];
        let result_id = progress["result_id"]
            .as_str()
            .ok_or(FixtureError("LIVE_ACT_POLICY_CONSUMER_MARKER_MISSING"))?;
        let result = &state["event_inbox"]["consumers"]["results"][result_id];
        require(
            result["event_id"] == p.event_id
                && result["digest"] == event["normalized_digest"]
                && progress["digest"] == result["digest"],
            "LIVE_ACT_POLICY_CONSUMER_RESULT_MISMATCH",
        )?;
    }
    let causal = &state["causal"];
    let evaluation = &causal["evaluations"][&p.evaluation_id];
    let commit = &causal["commits"][&p.causal_commit_id];
    let plan = &causal["plans"][&p.plan_id];
    let canonical = evaluation["key"]["rule_version"]
        .to_string()
        .parse::<genezis_contracts::PositiveInteger>()
        .map_err(|_| FixtureError("LIVE_ACT_POLICY_RULE_VERSION_INVALID"))?
        .to_string();
    require(
        canonical == p.rule_version
            && evaluation["key"]["rule_id"] == p.rule_id
            && evaluation["key"]["input_id"] == p.input_id
            && evaluation["input"]["source_event_id"] == p.event_id
            && evaluation["root_id"] == p.root_id
            && evaluation["commit_id"] == p.causal_commit_id
            && commit["status"] == "MATCH"
            && commit["evaluation_id"] == p.evaluation_id
            && commit["plan_id"] == p.plan_id
            && plan["evaluation_id"] == p.evaluation_id
            && plan["commit_id"] == p.causal_commit_id
            && plan["root_id"] == p.root_id
            && plan["input_id"] == p.input_id
            && causal["roots"][&p.root_id]["key"]["source_event_id"] == p.event_id,
        "LIVE_ACT_POLICY_EVALUATION_PLAN_MISMATCH",
    )?;
    let items = plan["item_ids"]
        .as_array()
        .ok_or(FixtureError("LIVE_ACT_POLICY_PLAN_ITEMS_MISSING"))?;
    require(items.len() == 1, "LIVE_ACT_POLICY_WHOLE_PLAN_MISMATCH")?;
    let item_id = items[0]
        .as_str()
        .ok_or(FixtureError("LIVE_ACT_POLICY_ITEM_ID_MISSING"))?;
    let item = &causal["items"][item_id];
    let outbox = &state["effect_outbox"];
    let operation = &outbox["operations"][&p.operation_id];
    let effect = &outbox["effects"][&p.effect_id];
    require(
        item["outbox"]["operation_id"] == p.operation_id
            && item["outbox"]["effect_id"] == p.effect_id
            && operation["effect_id"] == p.effect_id
            && operation["status"] == "CONFIRMED"
            && effect["operation_id"] == p.operation_id
            && effect["automation"]["item_id"] == item_id
            && effect["automation"]["evaluation_id"] == p.evaluation_id
            && effect["automation"]["plan_id"] == p.plan_id
            && effect["automation"]["rule_version"] == p.rule_version
            && effect["causation"]["event_id"] == p.event_id
            && effect["intent"]["kind"] == "AUTOMATIC_RULE"
            && effect["intent"]["action"]["type"] == "restrict"
            && effect["intent"]["action"]["durationSeconds"] == 30
            && effect["intent"]["provider_user_id"] == event["update"]["provider_user_id"]
            && effect["authority"]["coordinates"]["project_id"] == browser.project_id
            && effect["authority"]["coordinates"]["resource_id"] == browser.resource_id,
        "LIVE_ACT_POLICY_OUTBOX_LINK_MISMATCH",
    )?;
    let attempts = effect["attempt_ids"]
        .as_array()
        .ok_or(FixtureError("LIVE_ACT_POLICY_ACK_MISSING"))?;
    require(attempts.len() == 1, "LIVE_ACT_POLICY_REPLAY_RESENT")?;
    let attempt = attempts[0]
        .as_str()
        .ok_or(FixtureError("LIVE_ACT_POLICY_ACK_MISSING"))?;
    let ack = &outbox["attempts"][attempt];
    let live = &outbox["live_evidence"][attempt];
    require(
        ack["status"] == "ACK_SUCCESS"
            && ack["result"].is_null()
            && ack["send_started_at"].is_number()
            && ack["completed_at"].is_number()
            && live["kind"] == "LiveConfirmed"
            && live["operation_id"] == p.operation_id
            && live["effect_id"] == p.effect_id
            && live["receipt_id"].as_str().is_some_and(|s| !s.is_empty()),
        "LIVE_ACT_REAL_POLICY_ACK_MISSING",
    )
}

/// Consume exact current S4 mounted input paths/pins, then run S2's actual
/// independent login/current-session/registry checks and ONE initial factor.
/// No fallback to prepare's older precomputed factor/credential is permitted.
async fn install_initial_reviewer(pilot: &PreparedPilot) -> Result<reviewer::PreinstalledReviewer> {
    let config_bytes = fs::read(pilot.fixture.work.join("pilot.json"))
        .map_err(|_| FixtureError("LIVE_ACT_PILOT_CONFIG_UNREADABLE"))?;
    genezis_runtime::config::from_bytes(&config_bytes)
        .map_err(|_| FixtureError("LIVE_ACT_PILOT_CONFIG_INVALID"))?;
    let config: serde_json::Value = serde_json::from_slice(&config_bytes)
        .map_err(|_| FixtureError("LIVE_ACT_PILOT_CONFIG_INVALID"))?;
    let text = |field: &str| {
        config[field]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or(FixtureError("LIVE_ACT_REVIEWER_CONFIG_FIELD_MISSING"))
    };
    let root = std::path::PathBuf::from(text("secrets_root")?);
    require(
        root.is_absolute() && root.starts_with(&pilot.fixture.work),
        "LIVE_ACT_REVIEWER_INPUT_OUTSIDE_FIXTURE",
    )?;
    let mounted = |field: &str| -> Result<std::path::PathBuf> {
        let raw = text(field)?;
        genezis_runtime::secret_resolver::SecretRef::parse(raw)
            .map_err(|_| FixtureError("LIVE_ACT_REVIEWER_SECRET_REF_INVALID"))?;
        let (key, version) = raw
            .strip_prefix("file:///")
            .and_then(|v| v.split_once("?version="))
            .ok_or(FixtureError("LIVE_ACT_REVIEWER_SECRET_REF_INVALID"))?;
        Ok(root.join(key).join(version))
    };
    let policy_path = mounted("bootstrap_telegram_policy_ref")?;
    let registry_path = mounted("trusted_reviewer_registry_ref")?;
    let registry: serde_json::Value = serde_json::from_slice(
        &fs::read(&registry_path)
            .map_err(|_| FixtureError("LIVE_ACT_REVIEWER_REGISTRY_UNREADABLE"))?,
    )
    .map_err(|_| FixtureError("LIVE_ACT_REVIEWER_REGISTRY_INVALID"))?;
    let entries = registry["reviewers"]
        .as_array()
        .ok_or(FixtureError("LIVE_ACT_REVIEWER_REGISTRY_INVALID"))?;
    require(entries.len() == 1, "LIVE_ACT_REVIEWER_INPUT_AMBIGUOUS")?;
    let reviewer_id = entries[0]["reviewer_id"]
        .as_str()
        .ok_or(FixtureError("LIVE_ACT_REVIEWER_REGISTRY_INVALID"))?;
    let mock: serde_json::Value = serde_json::from_slice(
        &fs::read(&pilot.mock_config)
            .map_err(|_| FixtureError("LIVE_ACT_MOCK_INPUT_UNREADABLE"))?,
    )
    .map_err(|_| FixtureError("LIVE_ACT_MOCK_INPUT_INVALID"))?;
    let telegram_user_id = mock["reviewer_user_id"]
        .as_u64()
        .ok_or(FixtureError("LIVE_ACT_REVIEWER_USER_INPUT_MISSING"))?;
    reviewer::provision_initial_reviewer(
        &pilot.fixture,
        &reviewer::ReviewerInput {
            gateway_url: &pilot.mock_ready.gateway_url,
            origin: &pilot.origin,
            ca_file: &pilot.ca_path,
            telegram_user_id,
            reviewer_id,
            factor_id: &pilot.reviewer_factor_id,
            policy_path: &policy_path,
            policy_sha256: text("bootstrap_telegram_policy_sha256")?,
            registry_path: &registry_path,
            registry_sha256: text("trusted_reviewer_registry_sha256")?,
        },
    )
    .await
}

async fn connected_scenario(pilot: &mut PreparedPilot) -> Result<BTreeMap<u8, bool>> {
    use serde_json::json;
    let security = read_security(&pilot.fixture)?;
    let reviewer = install_initial_reviewer(pilot).await?;
    let mut observed = BTreeMap::new();
    let before = mock_counts(pilot)?;
    let user: u64 = pilot
        .fixture
        .inputs
        .get("OWNER_TELEGRAM_USER_ID")?
        .parse()
        .map_err(|_| FixtureError("LIVE_ACT_OWNER_INPUT_INVALID"))?;
    let mut clock = pilot.fixture.connect().await?;
    let now: i64 =
        sqlx::query_scalar("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint")
            .fetch_one(&mut clock)
            .await
            .map_err(|_| FixtureError("LIVE_ACT_DB_CLOCK_FAILED"))?;
    sqlx::Connection::close(clock)
        .await
        .map_err(|_| FixtureError("LIVE_ACT_OBSERVER_CLOSE_FAILED"))?;
    let start = pilot.webhook(json!({"update_id":1,"message":{"message_id":1,
        "from":{"id":user,"is_bot":false,"first_name":"Synthetic"},"chat":{"id":user,"type":"private"},
        "date":now,"text":"/start"}}))?;
    require(
        start["status"] == 200 && pilot.observed_start_url()? == format!("{}/app/", pilot.origin),
        "LIVE_ACT_PLATFORM_START_NOT_OBSERVED",
    )?;
    let started = mock_counts(pilot)?;
    require(
        started["sendMessage"].as_u64() == Some(before["sendMessage"].as_u64().unwrap_or(0) + 1),
        "LIVE_ACT_PLATFORM_START_SEND_COUNT",
    )?;
    observed.insert(1, true);
    let config = json!({"origin":pilot.origin,"chromeBin":pilot.fixture.inputs.path("CHROME_BIN")?,
        "botApiUrl":pilot.mock_ready.bot_api_url,"screenshotDir":pilot.fixture.inputs.path("SCREENSHOT_DIR")?,"sourceCommit":pilot.fixture.inputs.get("SOURCE_COMMIT")?,
        "sourceTree":pilot.fixture.inputs.get("SOURCE_TREE")?,"reviewerInitData":pilot.reviewer_init_data,
        "mockConfigPath":pilot.mock_config,"caPath":pilot.ca_path,"ownerCredential":pilot.owner_credential,
        "reviewerCredential":reviewer.credential(),"reviewerSubjectId":reviewer.subject_id(),"byobToken":pilot.byob_token,"chatId":pilot.byob_chat_id.to_string()});
    let browser = invoke_browser(pilot, config).await?;
    let webapp = browser
        .safe_requests
        .iter()
        .filter(|r| r.path == "/v2/auth/telegram/webapp" && r.status == 200)
        .map(|r| r.count)
        .sum::<u32>();
    require(webapp == 1, "LIVE_ACT_SIGNED_WEBAPP_NOT_VERIFIED")?;
    observed.insert(2, true);
    require(
        browser.verified_provider_consumes == 1 && browser.tenant_session_reads >= 2,
        "LIVE_ACT_OWNER_NATIVE_ADMISSION_MISSING",
    )?;
    observed.insert(3, true);
    require(
        browser.separate_cookie_contexts == 2 && browser.screenshot_names.len() >= 1,
        "LIVE_ACT_BROWSER_NOT_OBSERVED",
    )?;
    observed.insert(4, true);
    let after = mock_counts(pilot)?;
    for method in ["getMe", "getChat", "getChatMember"] {
        require(
            after[method].as_u64().unwrap_or(0) > started[method].as_u64().unwrap_or(0),
            "LIVE_ACT_ACTUAL_BYOB_PROBE_MISSING",
        )?;
    }
    require(
        browser.frozen_mutations == 5,
        "LIVE_ACT_BYOB_MUTATION_MISSING",
    )?;
    observed.insert(5, true);
    // Exact policy producer/worker correlation must survive the later restart.
    observed_policy_effect(pilot, &browser).await?;
    let effects = mock_counts(pilot)?;
    let methods = [
        "approveChatJoinRequest",
        "declineChatJoinRequest",
        "restrictChatMember",
        "deleteMessage",
    ];
    let effect_calls = |counts: &serde_json::Value| {
        methods
            .iter()
            .map(|method| counts[*method].as_u64().unwrap_or(0))
            .sum::<u64>()
    };
    require(
        effect_calls(&effects) > effect_calls(&started),
        "LIVE_ACT_ACTUAL_POLICY_ADAPTER_CALL_MISSING",
    )?;
    observed.insert(6, true);
    require(
        browser.persisted_after_restart
            && browser.acknowledged_mutations == 1
            && browser.no_repeated_exchange,
        "LIVE_ACT_PERSISTENCE_NOT_OBSERVED",
    )?;
    observed.insert(7, true);
    require(
        security.no_secret_leak && security.cleanup_ok,
        "LIVE_ACT_SECURITY_RECEIPT_INCOMPLETE",
    )?;
    observed.insert(8, true);
    let repo = pilot.fixture.inputs.path("REPO_ROOT")?;
    let epoch = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args([
            "show",
            "-s",
            "--format=%ct",
            pilot.fixture.inputs.get("SOURCE_COMMIT")?,
        ])
        .output()
        .map_err(|_| FixtureError("LIVE_ACT_SOURCE_EPOCH_FAILED"))?;
    require(epoch.status.success(), "LIVE_ACT_SOURCE_EPOCH_FAILED")?;
    let epoch: u64 = std::str::from_utf8(&epoch.stdout)
        .map_err(|_| FixtureError("LIVE_ACT_SOURCE_EPOCH_FAILED"))?
        .trim()
        .parse()
        .map_err(|_| FixtureError("LIVE_ACT_SOURCE_EPOCH_FAILED"))?;
    let digest = pilot.fixture.compare_packaging(
        &repo.join("apps/mini-app/dist"),
        &repo.join("migrations"),
        &repo.join("deploy"),
        epoch,
    )?;
    require(
        digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
        "LIVE_ACT_PACKAGING_PROOF_INVALID",
    )?;
    observed.insert(9, true);
    let safe =
        serde_json::to_vec(&browser).map_err(|_| FixtureError("LIVE_ACT_SAFE_EVIDENCE_INVALID"))?;
    for canary in [
        pilot.owner_credential.as_str(),
        reviewer.credential(),
        pilot.byob_token.as_str(),
    ] {
        require(
            canary.len() >= 16
                && !safe
                    .windows(canary.len())
                    .any(|part| part == canary.as_bytes()),
            "LIVE_ACT_SAFE_EVIDENCE_SECRET",
        )?;
    }
    observed.insert(10, true);
    Ok(observed)
}

/// FUNCTIONAL_TEST native credential/challenge comparison only. No FIDO,
/// hardware or phishing-resistance qualification is made by this journey.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires ROOT-pinned isolated live activation runner"]
async fn release_pilot_connected_browser_journey() -> Result<()> {
    let mut pilot = live_activation_fixture::prepare("functional").await?;
    let result = connected_scenario(&mut pilot).await;
    // Always clean actual Core/mock/owned DB/files, including assertion failure.
    let cleanup = pilot.cleanup().await;
    let observed = result?;
    cleanup?;
    publish_after_cleanup(&observed, true)
}
