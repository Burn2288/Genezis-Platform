use std::io::{self, BufRead};

// Auditor-only adapter. Links the unmodified X-prime release rlib.
// All inputs and displayed numeric values are synthetic test data.
fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("test input read");
        match genezis_runtime::config::from_bytes(line.as_bytes()) {
            Ok(c) => println!(
                "ACCEPT\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                c.config_version(), c.op_session_hash_key_version(),
                c.session_credential_hash_key_version(), c.queue_per_tenant(),
                c.worker_concurrency(), c.ingress_max_bytes(), c.max_attempts()
            ),
            Err(e) => println!("REJECT\t{}", e),
        }
    }
}
