#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
fn main() {
    let result = std::thread::Builder::new()
        .name("dev22-demo".into())
        .stack_size(64 * 1024 * 1024)
        .spawn(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|_| "RUNTIME")?
                .block_on(async {
                    use genezis_runtime::privacy::demo::DemoApp;
                    use std::io::BufRead;

                    let mut app = DemoApp::from_environment().await?;
                    println!(
                        "{}",
                        serde_json::json!({
                            "status": "READY",
                            "fixture": "SYNTHETIC_NO_REAL_DATA",
                            "identities": app.identities(),
                        })
                    );
                    for line in std::io::stdin().lock().lines() {
                        let line = line.map_err(|_| "INPUT")?;
                        if line.len() > 65536 {
                            return Err("INPUT_LIMIT");
                        }
                        let input: serde_json::Value =
                            serde_json::from_str(&line).map_err(|_| "JSON")?;
                        let route = input["route"].as_str().unwrap_or("privacy");
                        let out = match route {
                            "project" => {
                                let slot =
                                    input["slot"].as_u64().filter(|n| *n < 4).ok_or("SLOT")?
                                        as usize;
                                let command = input.get("command").ok_or("COMMAND")?.clone();
                                if let Some(peer) = input["peer_slot"].as_u64() {
                                    app.project_with_peer(slot, command, Some(peer as usize))
                                        .await?
                                } else {
                                    app.project(slot, command).await?
                                }
                            }
                            "support" => {
                                let slot =
                                    input["slot"].as_u64().filter(|n| *n < 4).ok_or("SLOT")?
                                        as usize;
                                let command = input.get("command").ok_or("COMMAND")?.clone();
                                app.support_call(slot, command).await?
                            }
                            "rules" => {
                                let slot =
                                    input["slot"].as_u64().filter(|n| *n < 4).ok_or("SLOT")?
                                        as usize;
                                let command = input.get("command").ok_or("COMMAND")?.clone();
                                app.rules(slot, command).await?
                            }
                            "automation" => {
                                let slot =
                                    input["slot"].as_u64().filter(|n| *n < 4).ok_or("SLOT")?
                                        as usize;
                                let command = input.get("command").ok_or("COMMAND")?.clone();
                                app.automation(slot, command).await?
                            }
                            "privacy" => {
                                let slot =
                                    input["slot"].as_u64().filter(|n| *n < 4).ok_or("SLOT")?
                                        as usize;
                                let command = input.get("command").ok_or("COMMAND")?.clone();
                                app.privacy_call(slot, command).await?
                            }
                            "privacy_download" => {
                                let slot =
                                    input["slot"].as_u64().filter(|n| *n < 4).ok_or("SLOT")?
                                        as usize;
                                let receipt_id = input["download_receipt_id"]
                                    .as_str()
                                    .ok_or("DOWNLOAD_RECEIPT_ID")?;
                                let clock_override = input["clock_override"].as_i64();
                                app.privacy_download_at(slot, receipt_id, clock_override)
                                    .await?
                            }
                            "op_seed_trust" => {
                                let tenant_ids: Vec<String> = serde_json::from_value(
                                    input.get("tenant_ids").ok_or("TENANT_IDS")?.clone(),
                                )
                                .map_err(|_| "TENANT_IDS")?;
                                let resource_ids: Vec<String> = serde_json::from_value(
                                    input.get("resource_ids").ok_or("RESOURCE_IDS")?.clone(),
                                )
                                .map_err(|_| "RESOURCE_IDS")?;
                                app.op_seed_trust(tenant_ids, resource_ids).await?
                            }
                            "op_auth" => {
                                let command = input.get("command").ok_or("COMMAND")?.clone();
                                app.op_auth(command).await?
                            }
                            "op_case" => {
                                let op_slot = input["op_slot"]
                                    .as_u64()
                                    .filter(|n| *n < 8)
                                    .ok_or("OP_SLOT")?
                                    as usize;
                                let command = input.get("command").ok_or("COMMAND")?.clone();
                                app.op_case(op_slot, command).await?
                            }
                            "op_read" => {
                                let op_slot = input["op_slot"]
                                    .as_u64()
                                    .filter(|n| *n < 8)
                                    .ok_or("OP_SLOT")?
                                    as usize;
                                let command = input.get("command").ok_or("COMMAND")?.clone();
                                app.op_read(op_slot, command).await?
                            }
                            "attempt_tenant_on_op" => {
                                let slot =
                                    input["slot"].as_u64().filter(|n| *n < 4).ok_or("SLOT")?
                                        as usize;
                                let command = input.get("command").ok_or("COMMAND")?.clone();
                                app.attempt_op_with_tenant_session(slot, command).await?
                            }
                            "privacy_op_export_attempt" => {
                                let op_slot = input["op_slot"]
                                    .as_u64()
                                    .filter(|n| *n < 8)
                                    .ok_or("OP_SLOT")?
                                    as usize;
                                let command = input.get("command").ok_or("COMMAND")?.clone();
                                app.privacy_op_export_attempt(op_slot, command).await?
                            }
                            _ => return Err("ROUTE"),
                        };
                        println!("{out}");
                    }
                    Ok::<(), &'static str>(())
                })
        })
        .map_err(|_| "THREAD")
        .and_then(|t| t.join().map_err(|_| "RUNTIME_PANIC"))
        .and_then(|r| r);
    if let Err(code) = result {
        eprintln!("DEV22_DEMO_UNAVAILABLE:{code}");
        std::process::exit(1);
    }
}

#[cfg(not(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
)))]
fn main() {
    eprintln!("DEV22_DEMO_REQUIRES_ISOLATED_DEBUG_LINUX_PROFILE");
    std::process::exit(1);
}
