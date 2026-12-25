use super::*;

// Select the D2 response explicitly. The management list is a compatibility
// projection with additional fields and must never be returned as a detail.
pub(super) fn detail(r: &CustodyReceiptRecord, usable: bool, consumed: bool, now: i64) -> Value {
    let expired = now >= r.expires_at_secs;
    let status = match r.state.as_str() {
        "VERIFIED" | "REJECTED" | "REVOKED" | "EXPIRED" => r.state.as_str(),
        _ if expired => "EXPIRED",
        "VERIFYING" | "PENDING_VALIDATION" | "RETRYABLE_VALIDATION" => r.state.as_str(),
        _ => "REJECTED",
    };
    let issued = status == "VERIFIED" && !r.custody_receipt_id.is_empty();
    let receipt = if r.receipt_state == "REVOKED" {
        "REVOKED"
    } else if consumed || r.receipt_state == "CONSUMED" {
        "CONSUMED"
    } else if expired || r.receipt_state == "EXPIRED" {
        "EXPIRED"
    } else if r.receipt_state == "STORED" || r.receipt_state == "ISSUED" {
        "ISSUED"
    } else {
        "REVOKED"
    };
    let ready = issued && usable && receipt == "ISSUED" && r.readiness == "READY";
    let readiness = match status {
        "PENDING_VALIDATION" | "VERIFYING" | "RETRYABLE_VALIDATION" => "PENDING_VALIDATION",
        _ if ready => "READY",
        "VERIFIED" if receipt == "ISSUED" && r.readiness == "EXTERNAL_CONFIRMATION_PENDING" => {
            "EXTERNAL_CONFIRMATION_PENDING"
        }
        _ => "TERMINAL",
    };
    json!({"intake_request_id":r.intake_request_id,"intake_version":r.intake_version,
        "custody_receipt_id":issued.then_some(&r.custody_receipt_id),
        "receipt_version":issued.then_some(r.receipt_version),"receipt_state":issued.then_some(receipt),
        "state":status,"bot_identity":issued.then(||json!({"bot_id":r.bot_id,"username":null})),
        "credential_version":issued.then_some(r.credential_version),"expires_at":format_utc_rfc3339(r.expires_at_secs),
        "receipt_usable":ready,"readiness":readiness})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn byob_transfer_and_status_preserve_confirmation_boundaries() {
        let r = CustodyReceiptRecord {
            custody_receipt_id: "rec".into(),
            intake_request_id: "req".into(),
            tenant_id: "ft-project-a".into(),
            resource_id: "group".into(),
            binding_id: "".into(),
            intent_id: "intent".into(),
            control_evidence_id: "control".into(),
            purpose: "STAGE".into(),
            bot_id: "bot".into(),
            bot_identity: "hidden".into(),
            token_fingerprint_sha256: "hidden".into(),
            sealed_file_name: "hidden".into(),
            credential_version: 1,
            receipt_version: 1,
            intake_version: 1,
            receipt_state: "STORED".into(),
            state: "VERIFIED".into(),
            readiness: "READY".into(),
            receipt_usable: true,
            created_at_secs: 1,
            expires_at_secs: 10,
        };
        let active = detail(&r, true, false, 9);
        assert_eq!(active["receipt_state"], "ISSUED");
        assert_eq!(active["receipt_usable"], true);
        assert!(!active.to_string().contains("hidden"));
        let history = detail(&r, true, true, 11);
        assert_eq!(history["state"], "VERIFIED");
        assert_eq!(history["receipt_state"], "CONSUMED");
        assert_eq!(history["receipt_usable"], false);
        assert_eq!(detail(&r, true, false, 10)["receipt_state"], "EXPIRED");
        let s = crate::mfa::MfaState::default();
        let request = json!({"scope":{"kind":"TENANT","tenant_id":"ft-project-a"},"request_id":"req",
            "idempotency_key":"key","expected_version":1,"input":{"binding_id":"missing","target_tenant_id":"ft-project-b"}});
        assert!(byob_transfer::release_target(&s, &request).is_err());
        assert!(s.byob.transfers.records.is_empty());
    }
}
