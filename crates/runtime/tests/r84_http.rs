//! Disposable Linux fixture. Only built for the local R8.4 HTTP rehearsal.
#![cfg(all(target_os="linux", feature="ft-provisioning"))]
mod live_activation_fixture;
use live_activation_fixture::{FixtureError, Result};
use std::process::Command;

fn driver(phase:&str, args:&[&str])->Result<()> {
    let path=std::env::current_exe().map_err(|_|FixtureError("R84_PATH"))?.with_file_name("http84.py");
    let status=Command::new("/usr/bin/python3").arg("-I").arg("-B").arg(path)
        .arg(phase).args(args).status().map_err(|_|FixtureError("R84_DRIVER"))?;
    if !status.success(){return Err(FixtureError("R84_STEP"))}
    Ok(())
}

#[tokio::test(flavor="multi_thread",worker_threads=2)]
async fn real_http() -> Result<()> {
    let mut p=live_activation_fixture::prepare_ft_provisioning().await?;
    p.ft_replace_allowlist(&[10001,10002,10003,10004])?;
    let probe=|p:&live_activation_fixture::PreparedPilot, phase:&str| {
        driver(phase,&[&p.core_http_url,&p.origin,p.ca_path.to_str().unwrap(),p.mock_config.to_str().unwrap(),p.fixture.database_name()])
    };
    probe(&p,"run")?;
    p.restart()?;
    p.ft_wait_ready().await?;
    p.ft_assert_same_base().await?;
    probe(&p,"restart")?;
    p.cleanup().await?;
    Ok(())
}
