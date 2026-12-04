#[cfg(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
#[tokio::main]
async fn main() {
    let result = async {
        let app = genezis_runtime::mfa::browser::BrowserApp::from_environment().await?;
        let port = std::env::var("DEV11_BROWSER_PORT")
            .unwrap_or("8111".into())
            .parse()
            .map_err(|_| "PORT")?;
        app.serve(port).await
    }
    .await;
    if let Err(code) = result {
        eprintln!("DEV11_BROWSER_UNAVAILABLE:{code}");
        std::process::exit(1);
    }
}
#[cfg(not(all(
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
)))]
fn main() {
    eprintln!("DEV11_BROWSER_REQUIRES_EXPLICIT_ISOLATED_DEBUG_LINUX_PROFILE");
    std::process::exit(1);
}
