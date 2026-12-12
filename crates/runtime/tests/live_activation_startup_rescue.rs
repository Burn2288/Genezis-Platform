//! FT-STARTUP-RESCUE-01 only: reuse setup, never invoke security/browser suites.
mod live_activation_fixture;
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn existing_release_startup_rescue() {
    let mut pilot = match live_activation_fixture::prepare("security").await {
        Ok(p) => p,
        Err(_) => panic!("LIVE_ACT_STARTUP_SETUP_FAILED"),
    };
    let snapshot = pilot.fixture.startup_snapshot(&pilot.core_http_url).await;
    eprintln!("LIVE_ACT_STARTUP_JSON={snapshot}");
    let html = pilot
        .fixture
        .request(&serde_json::json!({"url":format!("{}/app/",pilot.core_http_url)}))
        .ok();
    let html_ok = html.as_ref().is_some_and(|v| {
        v["status"] == 200 && v["body"].as_str().is_some_and(|s| s.contains("<html"))
    });
    // Fetch all distinct local JS/CSS/vendor references present in actual HTML.
    let mut assets = std::collections::BTreeSet::new();
    if let Some(text) = html.as_ref().and_then(|v| v["body"].as_str()) {
        for (start, _) in text.match_indices("/app/") {
            let path = text[start..]
                .split(['"', '\'', '<', '>', ' '])
                .next()
                .unwrap_or("");
            if path.len() < 256
                && !path.contains("..")
                && (path.ends_with(".js") || path.ends_with(".css"))
            {
                assets.insert(path.to_owned());
            }
        }
    }
    let assets_count = assets.len();
    let mut assets_ok = assets_count > 0 && assets_count <= 32;
    if assets_ok {
        for path in assets {
            assets_ok &= pilot
                .fixture
                .request(&serde_json::json!({"url":format!("{}{path}",pilot.core_http_url)}))
                .ok()
                .is_some_and(|v| v["status"] == 200);
        }
    }
    let denied = pilot
        .fixture
        .request(&serde_json::json!({"url":format!("{}/v2/session",pilot.core_http_url)}))
        .ok()
        .and_then(|v| v["status"].as_u64());
    // Read-only supported interface through the configured HTTPS gateway/Host.
    let runtime_response=pilot.fixture.request(&serde_json::json!({"url":format!("{}/v2/runtime",pilot.origin),"ca_file":pilot.ca_path,"headers":{"origin":pilot.origin}})).ok();
    let runtime_status = runtime_response.as_ref().and_then(|v| v["status"].as_u64());
    let runtime_audience_matches = runtime_response.as_ref().is_some_and(|v| {
        v["body"]["bootstrap_audience"].as_str() == Some(pilot.bootstrap_audience.as_str())
    });
    let runtime_codes = runtime_response
        .as_ref()
        .map(|v| live_activation_fixture::startup_output_codes(v["body"].to_string().as_bytes()))
        .unwrap_or_default();
    if runtime_status != Some(200) {
        let fresh = pilot.fixture.startup_snapshot(&pilot.core_http_url).await;
        eprintln!("LIVE_ACT_STARTUP_JSON={fresh}");
    }
    let cleanup = pilot.cleanup().await.is_ok();
    let ready = snapshot["http_status"] == 200 && snapshot["db_available"] == true;
    eprintln!(
        "LIVE_ACT_STARTUP_SMOKE_JSON={}",
        serde_json::json!({"ready":ready,"miniapp_html":html_ok,"asset":assets_ok,"assets_count":assets_count,"unauthenticated_session_status":denied,"runtime_status":runtime_status,"runtime_audience_matches":runtime_audience_matches,"runtime_codes":runtime_codes.codes,"diagnostic_evidence_gap":runtime_codes.evidence_gap,"login_prerequisite":"REAL_TELEGRAM_PROVIDER_AND_CONFIGURED_OWNER_REQUIRED","cleanup_ok":cleanup})
    );
    assert!(
        ready
            && html_ok
            && assets_ok
            && runtime_status == Some(200)
            && runtime_audience_matches
            && cleanup,
        "LIVE_ACT_STARTUP_SMOKE_FAILED"
    );
}
