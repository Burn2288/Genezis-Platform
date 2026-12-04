//! JSON-lines synthetic authority demonstration; no GUI or production provider.
#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
fn main() {
    let result=std::thread::Builder::new().name("dev12-demo".into()).stack_size(64*1024*1024).spawn(||{
        let rt=tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_|"RUNTIME")?;
        rt.block_on(async {
            use std::io::BufRead;
            let mut app=genezis_runtime::mfa::browser::BrowserApp::from_environment().await?;
            println!("{}",serde_json::json!({"status":"READY","fixture":"SYNTHETIC_NO_REAL_DATA","slots":["Owner","Admin","Moderator","Member"]}));
            for line in std::io::stdin().lock().lines() {
                let line=line.map_err(|_|"INPUT")?;
                if line.len()>16384 {return Err("INPUT_LIMIT");}
                let input:serde_json::Value=serde_json::from_str(&line).map_err(|_|"INPUT_JSON")?;
                let slot=input["slot"].as_u64().filter(|n|*n<4).ok_or("SLOT")? as usize;
                let output=if input["login"]==true {app.login(slot).await?}
                    else if let Some(op)=input.get("mfa"){app.call(slot,op.clone()).await?}
                    else {app.authority_call(slot,input.get("command").ok_or("COMMAND")?.clone()).await?};
                println!("{output}");
            }
            Ok::<(),&'static str>(())
        })
    }).map_err(|_|"THREAD").and_then(|t|t.join().map_err(|_|"RUNTIME_PANIC")).and_then(|r|r);
    if let Err(code) = result {
        eprintln!("DEV12_DEMO_UNAVAILABLE:{code}");
        std::process::exit(1);
    }
}
#[cfg(not(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
)))]
fn main() {
    eprintln!("DEV12_DEMO_REQUIRES_ISOLATED_DEBUG_LINUX_PROFILE");
    std::process::exit(1);
}
