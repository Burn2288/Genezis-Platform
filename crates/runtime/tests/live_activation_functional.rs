//! One connected release-pilot browser journey. No fixture state is a PASS.
//! S4 owns setup/lifecycle; S2 owns source-bound executed security evidence.
//! Only successful assertions followed by explicit cleanup may publish markers.
mod live_activation_fixture;

use live_activation_fixture::{FixtureError, PreparedPilot, Result, TargetFixture};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs,
    process::{Command, Stdio},
};

/// Private browser child output. Fields are observations asserted by the browser,
/// not configuration flags, prefilled criteria, or copied expected outcomes.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BrowserEvidence {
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
#[derive(Deserialize)]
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
            BrowserMessage::Restart { id } => {
                require(
                    expected == 2 && id == expected,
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
                    expected == 3 && id == expected,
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

// No #[test] or pretend executed row while S4's actual signed install/R1 setup,
// source-bound S2 receipt and packaging/restart APIs remain unpublished.
// This checkpoint is deliberately NOT_RUN; runner rejects a zero-test target.
