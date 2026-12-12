//! One final startup smoke of existing bytes; no security/browser suite or login seed.
mod live_activation_fixture;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn existing_release_startup_rescue() {
    use serde_json::json;
    let mut pilot = match live_activation_fixture::prepare("security").await {
        Ok(p) => p,
        Err(_) => panic!("LIVE_ACT_STARTUP_SETUP_FAILED"),
    };
    let snapshot = pilot.fixture.startup_snapshot(&pilot.core_http_url).await;
    eprintln!("LIVE_ACT_STARTUP_JSON={snapshot}");
    let host = url::Url::parse(&pilot.origin).ok().map(|u| {
        u[url::Position::BeforeHost..url::Position::AfterPort].to_owned()
    }).unwrap_or_default();
    let headers = json!({"host":host,"origin":pilot.origin});
    let html = pilot.fixture.request(&json!({
        "url":format!("{}/app/",pilot.origin),"ca_file":pilot.ca_path,"headers":headers,
    })).ok();
    let html_status = html.as_ref().and_then(|v| v["status"].as_u64());
    let html_ok = html_status == Some(200) && html.as_ref().is_some_and(|v| {
        v["body"].as_str().is_some_and(|s| s.contains("<html"))
    });
    // Fetch every distinct local JS/CSS/vendor/image/font reference in actual HTML.
    let mut assets = std::collections::BTreeSet::new();
    if let Some(text) = html.as_ref().and_then(|v| v["body"].as_str()) {
        for (start, _) in text.match_indices("/app/") {
            let path = text[start..].split(['"', '\'', '<', '>', ' ']).next().unwrap_or("");
            if path.len() < 256 && !path.contains("..") &&
                [".js", ".css", ".svg", ".png", ".ico", ".webp", ".woff", ".woff2"]
                    .iter().any(|extension| path.ends_with(extension))
            {
                assets.insert(path.to_owned());
            }
        }
    }
    let assets_count = assets.len();
    let mut required_asset_statuses = Vec::new();
    let mut assets_ok = assets_count > 0 && assets_count <= 32;
    if assets_ok {
        for path in assets {
            let response = pilot.fixture.request(&json!({
                "url":format!("{}{path}",pilot.origin),"ca_file":pilot.ca_path,"headers":headers,
            })).ok();
            let status = response.as_ref().and_then(|v|v["status"].as_u64());
            assets_ok &= status == Some(200) && response.as_ref().is_some_and(|v| {
                v["body"].as_str().is_some_and(|s| !s.is_empty() && !s.contains("<html"))
            });
            required_asset_statuses.push(status);
        }
    }
    let runtime = pilot.fixture.request(&json!({
        "url":format!("{}/v2/runtime",pilot.origin),"ca_file":pilot.ca_path,"headers":headers,
    })).ok();
    let runtime_status = runtime.as_ref().and_then(|v|v["status"].as_u64());
    let runtime_audience_matches = runtime.as_ref().is_some_and(|v| {
        v["body"]["bootstrap_audience"].as_str() == Some(pilot.bootstrap_audience.as_str())
    });
    let synthetic_personas = runtime.as_ref().and_then(|v|v["body"]["capabilities"]["synthetic_personas"].as_bool());
    let synthetic_entry = runtime.as_ref().and_then(|v|v["body"]["capabilities"]["synthetic_entry"].as_bool());
    let runtime_codes = runtime.as_ref()
        .map(|v|live_activation_fixture::startup_output_codes(v["body"].to_string().as_bytes()))
        .unwrap_or_default();
    // Correct gateway Host/Origin and harmless matching CSRF pair reach the
    // SESSION_COOKIE_REQUIRED guard. No access cookie/identity/factor is invented.
    let denied = pilot.fixture.request(&json!({
        "url":format!("{}/v2/identity/bootstrap/first-owner",pilot.origin),
        "method":"POST","ca_file":pilot.ca_path,
        "headers":{"host":host,"origin":pilot.origin,"content-type":"application/json",
            "cookie":"genezis_csrf=startup-smoke-csrf","x-csrf-token":"startup-smoke-csrf"},
        "body":{"request_id":"startup-unauth","pre_session_context_ref":"startup-context",
            "command":{"op":"create","name":"Unauthorized startup smoke"}},
    })).ok();
    let unauthenticated_action_status = denied.as_ref().and_then(|v|v["status"].as_u64());
    let unauthenticated_action_denied = unauthenticated_action_status == Some(401)
        && denied.as_ref().is_some_and(|v|v["body"]["error"] == "SESSION_COOKIE_REQUIRED");
    let mut synthetic_privileged_statuses = Vec::new();
    for path in ["/v2/testing/synthetic-entry", "/v2/testing/seed-home"] {
        synthetic_privileged_statuses.push(pilot.fixture.request(&json!({
            "url":format!("{}{path}",pilot.origin),"method":"POST","ca_file":pilot.ca_path,
            "headers":headers,"body":{},
        })).ok().and_then(|v|v["status"].as_u64()));
    }
    let synthetic_privileged_denied = synthetic_privileged_statuses.iter().all(|s| *s == Some(404));
    let core_started = snapshot["running"] == true;
    let ready = core_started && snapshot["live_http_status"] == 200
        && snapshot["http_status"] == 200 && snapshot["db_available"] == true;
    let application_ok = ready && html_ok && assets_ok && runtime_status == Some(200)
        && runtime_audience_matches && synthetic_personas == Some(false) && synthetic_entry == Some(false)
        && unauthenticated_action_denied && synthetic_privileged_denied;
    // Preserve application evidence BEFORE cleanup; never serialize raw replies,
    // cookies, headers, tokens, request bodies, HTML, or provider credentials.
    eprintln!("LIVE_ACT_STARTUP_SMOKE_JSON={}", json!({
        "APPLICATION_SMOKE_RESULT":if application_ok {"PASS"} else {"FAILED"},
        "core_started":core_started,"core_ready":ready,"ready":ready,
        "health_live_status":snapshot["live_http_status"],"health_ready_status":snapshot["http_status"],
        "miniapp_html_status":html_status,"miniapp_html":html_ok,"asset":assets_ok,
        "assets_count":assets_count,"required_asset_statuses":required_asset_statuses,
        "runtime_status":runtime_status,"runtime_audience_matches":runtime_audience_matches,
        "runtime_codes":runtime_codes.codes,"diagnostic_evidence_gap":runtime_codes.evidence_gap,
        "synthetic_personas":synthetic_personas,"synthetic_entry":synthetic_entry,
        "unauthenticated_action_status":unauthenticated_action_status,
        "unauthenticated_action_denied":unauthenticated_action_denied,
        "synthetic_privileged_statuses":synthetic_privileged_statuses,
        "synthetic_privileged_denied":synthetic_privileged_denied,
        "login_prerequisite":"REAL_TELEGRAM_PROVIDER_AND_CONFIGURED_OWNER_REQUIRED",
    }));
    let browser_screenshot = pilot.first_browser_screenshot().unwrap_or(false);
    eprintln!("LIVE_ACT_STARTUP_SMOKE_JSON={}", json!({"browser_screenshot":browser_screenshot}));
    let cleanup_ok = pilot.cleanup().await.is_ok();
    eprintln!("LIVE_ACT_STARTUP_CLEANUP_JSON={}", json!({
        "CLEANUP_RESULT":if cleanup_ok {"PASS"} else {"FAILED"},"cleanup_ok":cleanup_ok,
    }));
    assert!(application_ok, "LIVE_ACT_STARTUP_APPLICATION_SMOKE_FAILED");
    assert!(cleanup_ok, "LIVE_ACT_STARTUP_CLEANUP_FAILED");
}
