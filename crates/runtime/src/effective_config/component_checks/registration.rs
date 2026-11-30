// Registration only: real published modules; no implementations or mocks.
pub use genezis_runtime::config;
#[path = "../src/secret_resolver/mod.rs"]
pub mod secret_resolver;
#[path = "../src/effective_config.rs"]
mod effective_config;
