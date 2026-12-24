//! One disposable FT operator-profile scenario. Actual HMAC -> server UOW ->
//! Session; no reviewer, ready owner/authority rows or signed OIDC substitution.
#![cfg(feature = "ft-provisioning")]
mod live_activation_fixture;
use live_activation_fixture::{FixtureError, PreparedPilot, Result};
use serde_json::{Value, json};
use sqlx::Connection;

fn require(ok: bool, code: &'static str) -> Result<()> {
    if ok { Ok(()) } else { Err(FixtureError(code)) }
}
fn post(
    pilot: &PreparedPilot,
    path: &str,
    body: Value,
    cookie: Option<&str>,
    csrf: Option<&str>,
) -> Result<Value> {
    let mut headers = json!({"origin":pilot.origin,"content-type":"application/json",
        "X-Contract-Manifest":"2","X-Contract-Version":"1"});
    if let Some(cookie) = cookie {
        headers["cookie"] = json!(cookie);
    }
    if let Some(csrf) = csrf {
        headers["x-csrf-token"] = json!(csrf);
    }
    pilot.fixture.request(
        &json!({"url":format!("{}{path}",pilot.origin),"method":"POST",
        "ca_file":pilot.ca_path,"headers":headers,"body":body}),
    )
}
fn wire(pilot: &PreparedPilot, user: u64) -> Result<String> {
    let reply = pilot.fixture.request(&json!({"url":format!("{}/__fixture/webapp",pilot.mock_ready.gateway_url),
        "method":"POST","ca_file":pilot.ca_path,"headers":{"content-type":"application/json"},"body":{"user_id":user}}))?;
    require(reply["status"] == 200, "FT_REAL_HMAC_FIXTURE_FAILED")?;
    reply["body"]["init_data"]
        .as_str()
        .map(str::to_owned)
        .ok_or(FixtureError("FT_HMAC_INPUT_MISSING"))
}
fn cookies(reply: &Value) -> Result<String> {
    let list = reply["headers"]["set-cookie"]
        .as_array()
        .ok_or(FixtureError("FT_SESSION_COOKIE_MISSING"))?;
    let mut pairs = Vec::new();
    for value in list {
        let raw = value
            .as_str()
            .ok_or(FixtureError("FT_SESSION_COOKIE_INVALID"))?;
        let pair = raw
            .split(';')
            .next()
            .ok_or(FixtureError("FT_SESSION_COOKIE_INVALID"))?;
        if pair.starts_with("genezis_session=") || pair.starts_with("genezis_csrf=") {
            require(
                raw.contains("Secure") && raw.contains("SameSite=Strict"),
                "FT_SESSION_COOKIE_POLICY",
            )?;
            if pair.starts_with("genezis_session=") {
                require(raw.contains("HttpOnly"), "FT_SESSION_COOKIE_HTTPONLY")?;
            }
            pairs.push(pair.to_owned());
        }
    }
    require(pairs.len() == 2, "FT_SESSION_COOKIE_MISSING")?;
    Ok(pairs.join("; "))
}
fn session(pilot: &PreparedPilot, cookie: &str, csrf: &str) -> Result<Value> {
    post(
        pilot,
        "/v2/contracts/CR-02.session.read.v1",
        json!({"request_id":"ft-current-session",
        "scope":{"kind":"GLOBAL_OWNER"},"input":{}}),
        Some(cookie),
        Some(csrf),
    )
}
enum ClaimPhase {
    BeforeAdmission,
    AfterAdmission,
}
async fn claimed(pilot: &PreparedPilot, phase: ClaimPhase) -> Result<Vec<String>> {
    let mut db = pilot.fixture.connect().await?;
    let result: Result<Vec<String>> = async {
        let (schema_exists, relation_exists): (bool, bool) = sqlx::query_as(
            "SELECT to_regnamespace('dev10_identity') IS NOT NULL, to_regclass('dev10_identity.telegram_application') IS NOT NULL",
        ).fetch_one(&mut db).await.map_err(|_| FixtureError("FT_OWNER_CATALOG_OBSERVER_FAILED"))?;
        require(schema_exists, "FT_IDENTITY_SCHEMA_MISSING")?;
        if !relation_exists {
            require(matches!(phase, ClaimPhase::BeforeAdmission), "FT_OWNER_RELATION_MISSING_AFTER_ADMISSION")?;
            // Actual store creates this relation lazily on verified admission.
            // Only a successful catalogue NULL before admission means empty.
            return Ok(Vec::new());
        }
        let owners = sqlx::query_scalar::<_, String>(
            "SELECT claimed_owner_subject_id FROM dev10_identity.telegram_application WHERE claimed_owner_subject_id IS NOT NULL ORDER BY id",
        ).fetch_all(&mut db).await.map_err(|_| FixtureError("FT_OWNER_OBSERVER_FAILED"))?;
        if matches!(phase, ClaimPhase::AfterAdmission) {
            require(!owners.is_empty(), "FT_OWNER_MARKER_MISSING_AFTER_ADMISSION")?;
        }
        Ok(owners)
    }.await;
    let closed = db
        .close()
        .await
        .map_err(|_| FixtureError("FT_OBSERVER_CLOSE_FAILED"));
    // Preserve a SQL/catalogue failure even if closing the connection also fails.
    let owners = result?;
    closed?;
    Ok(owners)
}

fn closed(pilot: &PreparedPilot, cookie: &str, csrf: &str) -> Result<()> {
    for (path, body) in [
        ("/v2/auth/telegram/owner-bootstrap", json!({})),
        (
            "/v2/identity/bootstrap/telegram/begin",
            json!({"request_id":"ft-closed-begin","bootstrap_audience":pilot.bootstrap_audience}),
        ),
        (
            "/v2/identity/bootstrap/first-owner",
            json!({"request_id":"ft-closed-first","pre_session_context_ref":"ft-closed-selector","command":{"op":"create","name":"Must not create"}}),
        ),
    ] {
        let reply = post(pilot, path, body, Some(cookie), Some(csrf))?;
        require(
            matches!(reply["status"].as_u64(), Some(403 | 404 | 409)),
            "FT_PUBLIC_PROVISIONING_NOT_CLOSED",
        )?;
    }
    for path in ["/v2/testing/synthetic-entry", "/v2/testing/seed-home"] {
        require(
            post(pilot, path, json!({}), Some(cookie), Some(csrf))?["status"] == 404,
            "FT_SYNTHETIC_ENDPOINT_EXPOSED",
        )?;
    }
    Ok(())
}
async fn scenario(pilot: &mut PreparedPilot) -> Result<()> {
    pilot.ft_assert_single_owner_inputs()?;
    require(
        pilot
            .ft_activation_receipt
            .as_ref()
            .is_some_and(|receipt| !receipt.is_empty()),
        "FT_GENUINE_INITIAL_ACTIVE_RECEIPT_REQUIRED",
    )?;
    let owner: u64 = pilot
        .fixture
        .inputs
        .get("OWNER_TELEGRAM_USER_ID")?
        .parse()
        .map_err(|_| FixtureError("FT_OWNER_INPUT_INVALID"))?;
    let mock: Value = serde_json::from_slice(
        &std::fs::read(&pilot.mock_config).map_err(|_| FixtureError("FT_MOCK_INPUT_UNREADABLE"))?,
    )
    .map_err(|_| FixtureError("FT_MOCK_INPUT_INVALID"))?;
    let outsider = mock["reviewer_user_id"]
        .as_u64()
        .ok_or(FixtureError("FT_OUTSIDER_INPUT_MISSING"))?;
    require(owner != outsider, "FT_DISTINCT_INPUTS_REQUIRED")?;
    require(
        claimed(pilot, ClaimPhase::BeforeAdmission)
            .await?
            .is_empty(),
        "FT_READY_OWNER_SEED_FORBIDDEN",
    )?;
    // First visitor has an ACTUAL valid signature, but is not operator-allowed.
    let denied = post(
        pilot,
        "/v2/auth/telegram/webapp",
        json!({"initData":wire(pilot,outsider)?}),
        None,
        None,
    )?;
    require(
        denied["status"] == 403 && denied["body"]["code"] == "FORBIDDEN",
        "FT_OUTSIDER_ADMITTED",
    )?;
    require(
        claimed(pilot, ClaimPhase::BeforeAdmission)
            .await?
            .is_empty(),
        "FT_OUTSIDER_CHANGED_OWNER",
    )?;
    let mut tampered = wire(pilot, owner)?;
    let position = tampered
        .find("hash=")
        .ok_or(FixtureError("FT_HMAC_INPUT_INVALID"))?
        + 5;
    let byte = tampered.as_bytes()[position];
    tampered.replace_range(position..position + 1, if byte == b'a' { "b" } else { "a" });
    let bad = post(
        pilot,
        "/v2/auth/telegram/webapp",
        json!({"initData":tampered}),
        None,
        None,
    )?;
    require(
        bad["status"] == 403 && bad["body"]["code"] == "FORBIDDEN",
        "FT_SIGNATURE_NOT_VERIFIED",
    )?;
    let login = post(
        pilot,
        "/v2/auth/telegram/webapp",
        json!({"initData":wire(pilot,owner)?}),
        None,
        None,
    )?;
    require(
        login["status"] == 200
            && login["body"]["authenticated"] == true
            && login["body"]["role"] == "owner"
            && login["body"]["owner_bootstrap_required"] == false,
        "FT_REAL_OWNER_ADMISSION_FAILED",
    )?;
    let subject = login["body"]["subject_id"]
        .as_str()
        .ok_or(FixtureError("FT_OWNER_SUBJECT_MISSING"))?;
    let cookie = cookies(&login)?;
    let csrf = login["body"]["csrf_token"]
        .as_str()
        .ok_or(FixtureError("FT_CURRENT_CSRF_MISSING"))?;
    if pilot.ft_continuous_enabled()? {
        pilot.ft_continuous_window(&cookie, csrf, subject).await?;
        eprintln!("FT_CHECK=REFRESH_PASS");
        pilot.ft_assert_same_base().await?;
    }
    let current = session(pilot, &cookie, csrf)?;
    require(
        current["status"] == 200
            && current["body"]["result"]["subject_id"] == subject
            && current["body"]["result"]["role"] == "owner"
            && current["body"]["result"]["purpose"] == "STANDARD",
        "FT_ACTUAL_SESSION_REQUIRED",
    )?;
    if pilot.ft_continuous_enabled()? {
        eprintln!("FT_CHECK=SESSION_PASS");
        pilot.restart()?;
        pilot.ft_wait_ready().await?;
        pilot.ft_assert_same_base().await?;
        let resumed = session(pilot, &cookie, csrf)?;
        require(
            resumed["status"] == 200
                && resumed["body"]["result"]["subject_id"] == subject
                && resumed["body"]["result"]["role"] == "owner",
            "FT_RESTART_SAME_SESSION_REQUIRED",
        )?;
        eprintln!("FT_CHECK=RESTART_PASS");
    }
    let marker = claimed(pilot, ClaimPhase::AfterAdmission).await?;
    require(
        marker == vec![subject.to_owned()],
        "FT_COMMITTED_OWNER_MARKER_MISSING",
    )?;
    for path in ["/app/", "/v2/runtime"] {
        let reply = pilot.fixture.request(
            &json!({"url":format!("{}{path}",pilot.origin),"ca_file":pilot.ca_path,
            "headers":{"origin":pilot.origin,"cookie":cookie}}),
        )?;
        require(reply["status"] == 200, "FT_UI_RUNTIME_UNAVAILABLE")?;
        if path == "/app/" {
            let html = reply["body"]
                .as_str()
                .ok_or(FixtureError("FT_HTML_MISSING"))?;
            require(
                html.contains("<html") && html.contains("/app/"),
                "FT_HTML_INVALID",
            )?;
            let asset = html
                .match_indices("/app/")
                .map(|(start, _)| {
                    html[start..]
                        .split(['\"', '\'', '<', '>', ' '])
                        .next()
                        .unwrap_or("")
                })
                .find(|path| path.ends_with(".js") && !path.contains("..") && path.len() < 256)
                .ok_or(FixtureError("FT_UI_ASSET_MISSING"))?;
            require(
                pilot.fixture.request(
                    &json!({"url":format!("{}{asset}",pilot.origin),"ca_file":pilot.ca_path}),
                )?["status"]
                    == 200,
                "FT_UI_ASSET_UNAVAILABLE",
            )?;
        } else {
            require(
                reply["body"]["ft_operator_profile"] == true
                    && reply["body"]["environment"] == "pilot"
                    && reply["body"]["capabilities"]["synthetic_personas"] == false
                    && reply["body"]["capabilities"]["synthetic_entry"] == false,
                "FT_RUNTIME_PROFILE_INVALID",
            )?;
        }
    }
    closed(pilot, &cookie, csrf)?;
    // Protected file is reread for BOTH current-cookie use and new verified login.
    pilot.ft_replace_allowlist(&[outsider])?;
    let revoked = session(pilot, &cookie, csrf)?;
    require(
        revoked["status"] == 403 && revoked["body"]["code"] == "FORBIDDEN",
        "FT_CURRENT_SESSION_NOT_REVOKED",
    )?;
    require(
        post(
            pilot,
            "/v2/auth/telegram/webapp",
            json!({"initData":wire(pilot,owner)?}),
            None,
            None,
        )?["status"]
            == 403,
        "FT_REVOKED_LOGIN_ADMITTED",
    )?;
    let member = post(
        pilot,
        "/v2/auth/telegram/webapp",
        json!({"initData":wire(pilot,outsider)?}),
        None,
        None,
    )?;
    require(
        member["status"] == 200
            && member["body"]["role"] == "member"
            && member["body"]["owner_bootstrap_required"] == false,
        "FT_REVOCATION_TRANSFERRED_OWNER",
    )?;
    let member_cookie = cookies(&member)?;
    let member_csrf = member["body"]["csrf_token"]
        .as_str()
        .ok_or(FixtureError("FT_MEMBER_CSRF_MISSING"))?;
    closed(pilot, &member_cookie, member_csrf)?;
    require(
        claimed(pilot, ClaimPhase::AfterAdmission).await? == marker,
        "FT_PERMANENT_OWNER_MARKER_CHANGED",
    )?;
    if pilot.ft_continuous_enabled()? {
        pilot.ft_reject_tampered_authorization().await?;
        eprintln!("FT_CHECK=BAD_SIGNATURE_REJECTED");
        require(
            claimed(pilot, ClaimPhase::AfterAdmission).await? == marker,
            "FT_RESTART_OWNER_CHANGED",
        )?;
        let resumed = session(pilot, &member_cookie, member_csrf)?;
        require(
            resumed["status"] == 200 && resumed["body"]["result"]["role"] == "member",
            "FT_RESTORED_SESSION_REQUIRED",
        )?;
        println!("FT_CONTINUOUS_SCENARIO=PASS");
    }
    Ok(())
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn operator_verified_owner_outsider_revoke_ui() -> Result<()> {
    let mut pilot = live_activation_fixture::prepare_ft_provisioning().await?;
    let mut installer = pilot.fixture.connect().await?;
    sqlx::raw_sql(include_str!("../../../scripts/release/ft_telegram_application_v1.sql"))
        .execute(&mut installer).await.map_err(|_| FixtureError("FT_TELEGRAM_SCHEMA_FAILED"))?;
    installer.close().await.map_err(|_| FixtureError("FT_INSTALLER_CLOSE_FAILED"))?;
    let result = scenario(&mut pilot).await;
    if result.is_err() {
        let diagnostic = pilot.fixture.startup_snapshot(&pilot.core_http_url).await;
        eprintln!("LIVE_ACT_STARTUP_JSON={diagnostic}");
    }
    let cleanup = pilot.cleanup().await;
    result?;
    cleanup?;
    println!("FT_PROVISIONING_SCENARIO=PASS");
    Ok(())
}
