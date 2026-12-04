#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
fn main() {
    let result=std::thread::Builder::new().name("dev19-demo".into()).stack_size(64*1024*1024).spawn(||{
        tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_|"RUNTIME")?.block_on(async{
            use std::io::BufRead;let mut app=genezis_runtime::rule_automation::demo::DemoApp::from_environment().await?;
            println!("{}",serde_json::json!({"status":"READY","fixture":"SYNTHETIC_NO_REAL_DATA","slots":["owner_candidate_a","owner_candidate_b","outsider","independent_control"],"identities":app.identities()}));
            for line in std::io::stdin().lock().lines(){let line=line.map_err(|_|"INPUT")?;if line.len()>65536{return Err("INPUT_LIMIT");}let input:serde_json::Value=serde_json::from_str(&line).map_err(|_|"JSON")?;let slot=input["slot"].as_u64().filter(|n|*n<4).ok_or("SLOT")?;let command=input.get("command").ok_or("COMMAND")?.clone();let out=match input["route"].as_str().unwrap_or("automation"){"project"=>{if let Some(peer)=input["peer_slot"].as_u64(){app.project_with_peer(slot as usize,command,Some(peer as usize)).await?}else{app.project(slot as usize,command).await?}},"intake"=>{let bot=match input["fixture_bot"].as_str().unwrap_or("one"){"one"=>genezis_runtime::byob::custody::FixtureBot::One,"two"=>genezis_runtime::byob::custody::FixtureBot::Two,"one_replacement"=>genezis_runtime::byob::custody::FixtureBot::OneReplacement,_=>return Err("FIXTURE")};app.intake(slot as usize,command,bot).await?},"byob"=>app.byob(slot as usize,command).await?,"events"=>app.events(slot as usize,command).await?,"effects"=>app.effects(slot as usize,command).await?,"rules"=>app.rules(slot as usize,command).await?,"automation"=>app.call(slot as usize,command).await?,"execute"=>app.execute(slot as usize,command).await?,"run"=>app.run(slot as usize,command["operation_id"].as_str().ok_or("OPERATION")?).await?,_=>return Err("ROUTE")};println!("{out}");}
            Ok::<(),&'static str>(())
        })
    }).map_err(|_|"THREAD").and_then(|t|t.join().map_err(|_|"RUNTIME_PANIC")).and_then(|r|r);
    if let Err(code) = result {
        eprintln!("DEV19_DEMO_UNAVAILABLE:{code}");
        std::process::exit(1);
    }
}
#[cfg(not(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
)))]
fn main() {
    eprintln!("DEV19_DEMO_REQUIRES_ISOLATED_DEBUG_LINUX_PROFILE");
    std::process::exit(1);
}
