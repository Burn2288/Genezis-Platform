// Same twelve audit inputs, same actual loader. Debug formatting supports both
// historical u64 and the approved exact PositiveInteger without requiring Display.
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("synthetic probe input");
        match genezis_runtime::config::from_bytes(line.as_bytes()) {
            Ok(c) => println!("ACCEPT version={:?}", c.config_version()),
            Err(e) => println!("REJECT {}", e),
        }
    }
}
