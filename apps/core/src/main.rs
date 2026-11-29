use std::env;
use std::io::{self, Write};
use std::process::ExitCode;

const EX_USAGE: u8 = 64;
const HELP: &str = "genezis-core — DEV-01 Core scaffold\n\n\
Usage: genezis-core --help | --version\n\n\
Options:\n  -h, --help     Show this help\n  -V, --version  Show the package version\n\n\
This build provides CLI information only. Static configuration validation\n\
is available to the Rust harness; no public validation command is provided.\n\
Serving, startup, listeners, database access and readiness are not implemented.\n";
const USAGE_ERROR: &str = "genezis-core: unsupported arguments; DEV-01 supports only --help or --version.\n\
No startup was performed. See genezis-core --help.\n";

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let output = match args.as_slice() {
        [arg] if arg == "--help" || arg == "-h" => HELP,
        [arg] if arg == "--version" || arg == "-V" => {
            concat!("genezis-core ", env!("CARGO_PKG_VERSION"), "\n")
        }
        _ => {
            // Do not echo arbitrary arguments: future callers may pass secrets.
            let _ = io::stderr().lock().write_all(USAGE_ERROR.as_bytes());
            return ExitCode::from(EX_USAGE);
        }
    };
    match io::stdout().lock().write_all(output.as_bytes()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
