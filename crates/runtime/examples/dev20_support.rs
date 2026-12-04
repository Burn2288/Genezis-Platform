#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
fn main() {
    let result=std::thread::Builder::new().name("dev20-demo".into()).stack_size(64*1024*1024).spawn(|| {
        tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_|"RUNTIME")?.block_on(async {
            use std::io::BufRead;
            use genezis_runtime::support_tickets::{demo::DemoApp,shared::HoursProfile};
            // Fixed server profile for the declared outside-hours scenario only.
            let mut app=DemoApp::from_environment_with_hours(HoursProfile::SyntheticFridayAfterHours).await?;
            println!("{}",serde_json::json!({"status":"READY","fixture":"SYNTHETIC_NO_REAL_DATA","identities":app.identities()}));
            for line in std::io::stdin().lock().lines() {
                let line=line.map_err(|_|"INPUT")?;
                if line.len()>65536 {return Err("INPUT_LIMIT");}
                let input:serde_json::Value=serde_json::from_str(&line).map_err(|_|"JSON")?;
                let slot=input["slot"].as_u64().filter(|n|*n<4).ok_or("SLOT")? as usize;
                let command=input.get("command").ok_or("COMMAND")?.clone();
                let out=match input["route"].as_str().unwrap_or("support") {
                    "project" => if let Some(peer)=input["peer_slot"].as_u64() {
                        app.project_with_peer(slot,command,Some(peer as usize)).await?
                    } else { app.project(slot,command).await? },
                    "support"=>app.call(slot,command).await?,
                    "rules"=>app.rules(slot,command).await?,
                    "automation"=>app.automation(slot,command).await?,
                    _=>return Err("ROUTE"),
                };
                println!("{out}");
            }
            Ok::<(),&'static str>(())
        })
    }).map_err(|_|"THREAD").and_then(|t|t.join().map_err(|_|"RUNTIME_PANIC")).and_then(|r|r);
    if let Err(code) = result {
        eprintln!("DEV20_DEMO_UNAVAILABLE:{code}");
        std::process::exit(1);
    }
}
#[cfg(not(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
)))]
fn main() {
    eprintln!("DEV20_DEMO_REQUIRES_ISOLATED_DEBUG_LINUX_PROFILE");
    std::process::exit(1);
}
