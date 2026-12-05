//! Shared cryptographic, canonical-digest, history/audit, and idempotency helpers
//! for DEV-21 `op_case`. Pure store helpers; callers enforce OP auth and policy.
#![allow(dead_code)]

use super::model::{
    MAX_OP_ID_LEN, OpAuditEntry, OpCaseState, OpCommand, OpHistoryEntry, OpMutationReceipt,
};
use crate::mfa::shared::{MfaError, MfaResult};
use hmac::{Hmac, Mac};
use serde::Serialize;
use sha2::{Digest, Sha256};

type OpHmac = Hmac<Sha256>;

fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn idempotency_index_key(
    command: OpCommand,
    actor_principal_id: &str,
    idempotency_key: &str,
) -> String {
    let cmd = command.as_str();
    format!(
        "{}:{cmd}:{}:{actor_principal_id}:{}:{idempotency_key}",
        cmd.len(),
        actor_principal_id.len(),
        idempotency_key.len(),
    )
}

pub(crate) fn validate_id(id: &str) -> MfaResult<()> {
    if id.is_empty()
        || id.len() > MAX_OP_ID_LEN
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'-' | b'/' | b'@'))
    {
        Err(MfaError::InvalidInput)
    } else {
        Ok(())
    }
}

pub(crate) fn fresh_id(kind: &str) -> MfaResult<String> {
    if kind.is_empty()
        || kind.len() > 32
        || !kind
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err(MfaError::InvalidInput);
    }
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| MfaError::StorageUnavailable)?;
    Ok(format!("dev21.{kind}.{}", encode_hex(&bytes)))
}

pub(crate) fn fresh_secret_hex() -> MfaResult<String> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).map_err(|_| MfaError::StorageUnavailable)?;
    Ok(encode_hex(&bytes))
}

pub(crate) fn next_version(current: u64) -> MfaResult<u64> {
    if current == 0 {
        return Err(MfaError::Conflict);
    }
    current.checked_add(1).ok_or(MfaError::Conflict)
}

pub(crate) fn canonical_digest<T: Serialize>(value: &T) -> MfaResult<String> {
    let canonical = serde_json_canonicalizer::to_vec(value).map_err(|_| MfaError::InvalidInput)?;
    let digest = Sha256::digest(&canonical);
    Ok(encode_hex(&digest))
}

pub(crate) fn hmac_hex(key: &[u8], domain: &str, msg: &[u8]) -> MfaResult<String> {
    if key.is_empty() || domain.is_empty() {
        return Err(MfaError::InvalidInput);
    }
    let mut mac = OpHmac::new_from_slice(key).map_err(|_| MfaError::StorageUnavailable)?;
    mac.update(domain.as_bytes());
    mac.update(b"\0");
    mac.update(msg);
    let tag = mac.finalize().into_bytes();
    Ok(encode_hex(&tag))
}

pub(crate) fn constant_time_eq_hex(a: &str, b: &str) -> bool {
    let a_bytes = a.as_bytes();
    let b_bytes = b.as_bytes();
    if a_bytes.is_empty() || a_bytes.len() != b_bytes.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a_bytes.iter().zip(b_bytes.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn record_history(
    state: &mut OpCaseState,
    case_id: &str,
    grant_id: Option<&str>,
    actor_principal_id: &str,
    command: OpCommand,
    state_label: &str,
    version: u64,
    at: i64,
) -> MfaResult<()> {
    validate_id(case_id)?;
    if let Some(gid) = grant_id {
        validate_id(gid)?;
    }
    validate_id(actor_principal_id)?;
    validate_id(state_label)?;
    let id = fresh_id("history")?;
    state.history.push(OpHistoryEntry {
        id,
        case_id: case_id.to_owned(),
        grant_id: grant_id.map(str::to_owned),
        actor_principal_id: actor_principal_id.to_owned(),
        command,
        state_label: state_label.to_owned(),
        version,
        at,
    });
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn record_audit(
    state: &mut OpCaseState,
    command: OpCommand,
    actor_principal_id: &str,
    session_id: &str,
    case_id: Option<&str>,
    grant_id: Option<&str>,
    outcome: &str,
    at: i64,
) -> MfaResult<String> {
    validate_id(actor_principal_id)?;
    validate_id(session_id)?;
    if let Some(cid) = case_id {
        validate_id(cid)?;
    }
    if let Some(gid) = grant_id {
        validate_id(gid)?;
    }
    validate_id(outcome)?;
    let id = fresh_id("audit")?;
    state.audit.push(OpAuditEntry {
        id: id.clone(),
        command,
        actor_principal_id: actor_principal_id.to_owned(),
        session_id: session_id.to_owned(),
        case_id: case_id.map(str::to_owned),
        grant_id: grant_id.map(str::to_owned),
        outcome: outcome.to_owned(),
        at,
    });
    Ok(id)
}

pub(crate) fn lookup_idempotent(
    state: &OpCaseState,
    command: OpCommand,
    actor_principal_id: &str,
    idempotency_key: &str,
    intent_digest: &str,
) -> MfaResult<Option<OpMutationReceipt>> {
    validate_id(actor_principal_id)?;
    validate_id(idempotency_key)?;
    if !is_sha256_hex(intent_digest) {
        return Err(MfaError::InvalidInput);
    }
    let index = idempotency_index_key(command, actor_principal_id, idempotency_key);
    let Some(receipt_id) = state.receipt_keys.get(&index) else {
        return Ok(None);
    };
    let receipt = state.receipts.get(receipt_id).ok_or(MfaError::Conflict)?;
    if receipt.command != command
        || receipt.actor_principal_id != actor_principal_id
        || receipt.idempotency_key != idempotency_key
        || !constant_time_eq_hex(&receipt.intent_digest, intent_digest)
    {
        return Err(MfaError::Conflict);
    }
    Ok(Some(receipt.clone()))
}

pub(crate) fn store_receipt(
    state: &mut OpCaseState,
    receipt: OpMutationReceipt,
) -> MfaResult<()> {
    validate_id(&receipt.id)?;
    validate_id(&receipt.actor_principal_id)?;
    validate_id(&receipt.session_id)?;
    validate_id(&receipt.target_id)?;
    validate_id(&receipt.result_ref)?;
    validate_id(&receipt.idempotency_key)?;
    if !is_sha256_hex(&receipt.intent_digest) {
        return Err(MfaError::InvalidInput);
    }
    let index = idempotency_index_key(
        receipt.command,
        &receipt.actor_principal_id,
        &receipt.idempotency_key,
    );
    if state.receipts.contains_key(&receipt.id) || state.receipt_keys.contains_key(&index) {
        return Err(MfaError::Conflict);
    }
    let receipt_id = receipt.id.clone();
    state.receipts.insert(receipt_id.clone(), receipt);
    state.receipt_keys.insert(index, receipt_id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::op_case::model::{OpChallenge, OpChallengePurpose, OpSession};

    #[test]
    fn ids_secrets_versions_and_constant_time_eq() {
        assert!(validate_id("dev21.case.0123456789abcdef").is_ok());
        assert!(validate_id("").is_err());
        assert!(validate_id("has space").is_err());
        assert!(validate_id(&"a".repeat(MAX_OP_ID_LEN + 1)).is_err());

        let id = fresh_id("case").unwrap();
        assert!(id.starts_with("dev21.case."));
        assert_eq!(id.len(), "dev21.case.".len() + 32);
        assert!(validate_id(&id).is_ok());
        assert!(fresh_id("bad kind").is_err());

        let sec = fresh_secret_hex().unwrap();
        assert_eq!(sec.len(), 64);
        assert!(is_sha256_hex(&sec));

        assert_eq!(next_version(0), Err(MfaError::Conflict));
        assert_eq!(next_version(u64::MAX), Err(MfaError::Conflict));
        assert_eq!(next_version(1), Ok(2));

        assert!(constant_time_eq_hex(&sec, &sec));
        assert!(!constant_time_eq_hex("", ""));
        assert!(!constant_time_eq_hex(&sec, &"0".repeat(64)));
        assert!(!constant_time_eq_hex("abcd", "abc"));
    }

    #[test]
    fn canonical_digest_and_hmac_domain_separation() {
        let a = serde_json::json!({"b": 2, "a": 1});
        let b = serde_json::json!({"a": 1, "b": 2});
        let da = canonical_digest(&a).unwrap();
        let db = canonical_digest(&b).unwrap();
        assert_eq!(da, db);
        assert!(is_sha256_hex(&da));

        let key = b"synthetic-dev21-mac-key-32-bytes";
        let h1 = hmac_hex(key, "OP_INIT", b"payload").unwrap();
        let h2 = hmac_hex(key, "OP_SESSION", b"payload").unwrap();
        assert_ne!(h1, h2);
        assert!(is_sha256_hex(&h1));
        assert_eq!(hmac_hex(b"", "OP_INIT", b"payload"), Err(MfaError::InvalidInput));
        assert_eq!(hmac_hex(key, "", b"payload"), Err(MfaError::InvalidInput));
    }

    #[test]
    fn idempotent_receipts_history_audit_and_redacted_debug() {
        let mut state = OpCaseState::default();
        let digest_a = canonical_digest(&("open", "case-1")).unwrap();
        let digest_b = canonical_digest(&("open", "case-2")).unwrap();

        assert_eq!(
            lookup_idempotent(&state, OpCommand::OpCaseOpen, "op.p1", "idem-1", &digest_a).unwrap(),
            None
        );

        let receipt = OpMutationReceipt {
            id: fresh_id("receipt").unwrap(),
            command: OpCommand::OpCaseOpen,
            actor_principal_id: "op.p1".into(),
            session_id: "op.s1".into(),
            target_id: "op.case.1".into(),
            result_ref: "op.case.1".into(),
            idempotency_key: "idem-1".into(),
            intent_digest: digest_a.clone(),
            committed_at: 1_700_000_000,
        };
        store_receipt(&mut state, receipt.clone()).unwrap();
        assert_eq!(store_receipt(&mut state, receipt.clone()), Err(MfaError::Conflict));

        assert_eq!(
            lookup_idempotent(&state, OpCommand::OpCaseOpen, "op.p1", "idem-1", &digest_a).unwrap(),
            Some(receipt)
        );
        assert_eq!(
            lookup_idempotent(&state, OpCommand::OpCaseOpen, "op.p1", "idem-1", &digest_b),
            Err(MfaError::Conflict)
        );

        assert_ne!(
            idempotency_index_key(OpCommand::OpCaseOpen, "a:b", "c"),
            idempotency_index_key(OpCommand::OpCaseOpen, "a", "b:c")
        );

        record_history(
            &mut state,
            "op.case.1",
            Some("op.grant.1"),
            "op.p1",
            OpCommand::OpJitRequest,
            "PENDING",
            1,
            1_700_000_010,
        )
        .unwrap();
        let audit_id = record_audit(
            &mut state,
            OpCommand::OpDiagnosticsRead,
            "op.p1",
            "op.s1",
            Some("op.case.1"),
            Some("op.grant.1"),
            "ALLOWED",
            1_700_000_020,
        )
        .unwrap();
        assert_eq!(state.history.len(), 1);
        assert_eq!(state.audit.len(), 1);
        assert_eq!(state.audit[0].id, audit_id);

        let challenge = OpChallenge {
            id: "ch1".into(),
            purpose: OpChallengePurpose::Login,
            roster_id: "r1".into(),
            principal_id: None,
            session_id: None,
            nonce: "SECRET_NONCE_VALUE".into(),
            init_secret_hash: "SECRET_INIT_HASH_VALUE".into(),
            action_binding: None,
            issued_at: 10,
            expires_at: 310,
            consumed: false,
        };
        let ch_dbg = format!("{challenge:?}");
        assert!(!ch_dbg.contains("SECRET_NONCE_VALUE"));
        assert!(!ch_dbg.contains("SECRET_INIT_HASH_VALUE"));

        let session = OpSession {
            id: "s1".into(),
            principal_id: "p1".into(),
            factor_id: "f1".into(),
            roster_id: "r1".into(),
            source_assertion_id: "a1".into(),
            provider_key_id: "k1".into(),
            issuer_epoch: 1,
            identity_epoch: 1,
            role_epoch: 1,
            auth_generation: 1,
            secret_hash: "SECRET_SESSION_HASH_VALUE".into(),
            created_at: 10,
            last_used_at: 10,
            expires_at: 100,
            idle_expires_at: 50,
            revoked: false,
        };
        let sess_dbg = format!("{session:?}");
        assert!(!sess_dbg.contains("SECRET_SESSION_HASH_VALUE"));

        let restored: OpCaseState =
            serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        assert_eq!(state, restored);
        assert!(serde_json::from_str::<OpCaseState>(r#"{"unknown_field": 1}"#).is_err());
    }
}
