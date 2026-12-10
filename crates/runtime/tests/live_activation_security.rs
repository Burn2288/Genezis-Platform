//! Finite Wave3 security assertions against the release Core pilot HTTP.
//! No session adapter, ready owner/proof/approval insertion, or component crypto replay.
//! Shared real setup/scenario operations are supplied by Stream4's fixture.
use serde_json::Value;

/// Only status is included in assertion diagnostics; raw bodies/headers may be secret.
fn rejected(status: u16, family: &str) {
    assert!((400..500).contains(&status), "{family}: expected bounded rejection; status={status}");
}
fn testing_route_closed(status: u16) {
    assert_eq!(status, 404, "pilot testing route must be absent");
}
/// Compare actual read-only DB/mock observations, never a request-supplied allow.
/// Field names are the proposed tiny observation seam pending S4 publication.
fn no_authority_or_effect_delta(before: &Value, after: &Value) {
    for key in ["owner_memberships", "owner_grants", "active_projects", "outbox_rows", "send_requests"] {
        let a = before.get(key).and_then(Value::as_u64).expect("missing pre-operation observation");
        let b = after.get(key).and_then(Value::as_u64).expect("missing post-operation observation");
        assert_eq!(a, b, "rejected operation changed {key}");
    }
}
fn zero_sends(observed: &Value) {
    assert_eq!(observed.get("send_requests").and_then(Value::as_u64), Some(0), "invalid webhook caused send");
}
/// Each safe artifact is scanned independently; diagnostics reveal no canary value.
fn no_canaries(safe: &[u8], canaries: &[Vec<u8>]) {
    assert!(!canaries.is_empty(), "secret canary inventory missing");
    for secret in canaries {
        assert!(secret.len() >= 16, "short canary cannot establish meaningful leak check");
        assert!(!safe.windows(secret.len()).any(|part| part == secret), "secret canary in safe output");
    }
}
fn definite_rejection(observed: &Value) {
    assert_eq!(observed.get("outcome").and_then(Value::as_str), Some("DEFINITE_REJECTED"), "definite failure classification");
    assert_eq!(observed.get("confirmed").and_then(Value::as_bool), Some(false), "provider rejection confirmed an effect");
}
fn ambiguous_without_resend(first: &Value, after_next_worker_tick: &Value) {
    assert_eq!(first.get("outcome").and_then(Value::as_str), Some("UNKNOWN"), "ambiguous failure must remain UNKNOWN");
    assert_eq!(first.get("confirmed").and_then(Value::as_bool), Some(false), "ambiguous outcome confirmed an effect");
    let n = first.get("send_requests").and_then(Value::as_u64).expect("missing initial send counter");
    assert!(n > 0, "ambiguous case never reached actual adapter");
    assert_eq!(after_next_worker_tick.get("outcome").and_then(Value::as_str), Some("UNKNOWN"), "UNKNOWN was silently promoted");
    assert_eq!(after_next_worker_tick.get("send_requests").and_then(Value::as_u64), Some(n), "UNKNOWN automatically resent");
}
