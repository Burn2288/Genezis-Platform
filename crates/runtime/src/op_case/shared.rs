//! Synthetic non-production OP trust, roster, assertion, and MAC key helpers
//! for the isolated DEV-21 harness. Never hardcodes secret keys or prints secrets.
use super::{
    identity::{OpProviderAssertion, SYNTHETIC_OP_AUDIENCE},
    model::{
        ASSERTION_MAX_AGE_SECS, OpCaseState, OpChallengePurpose, OpJitAction, OpRole,
        OpRosterEntry, OpTrustHead,
    },
    store,
};
use crate::{
    mfa::shared::{MfaError, MfaResult},
    secret_resolver::{SecretRef, SecretResolver},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use sha2::Sha256;

pub(crate) const SYNTHETIC_OP_ISSUER_ID: &str = "dev21.op.issuer.v1";
pub(crate) const SYNTHETIC_OP_KEY_ID: &str = "dev21.op.key.v1";
pub(crate) const SYNTHETIC_OP_DEPLOYMENT_ID: &str = "dev21.deployment.isolated.v1";

pub(crate) const SYNTHETIC_REQUESTER_ROSTER_ID: &str = "dev21.roster.requester.1";
pub(crate) const SYNTHETIC_AUTHORIZER_ROSTER_ID: &str = "dev21.roster.authorizer.1";
pub(crate) const SYNTHETIC_PEER_REQUESTER_ROSTER_ID: &str = "dev21.roster.requester.2";

pub(crate) const SYNTHETIC_REQUESTER_SUBJECT: &str = "dev21.op.sub.requester.1";
pub(crate) const SYNTHETIC_AUTHORIZER_SUBJECT: &str = "dev21.op.sub.authorizer.1";
pub(crate) const SYNTHETIC_PEER_REQUESTER_SUBJECT: &str = "dev21.op.sub.requester.2";

pub(crate) const SYNTHETIC_REQUESTER_FINGERPRINT: &str = "dev21.op.fp.requester.1";
pub(crate) const SYNTHETIC_AUTHORIZER_FINGERPRINT: &str = "dev21.op.fp.authorizer.1";
pub(crate) const SYNTHETIC_PEER_REQUESTER_FINGERPRINT: &str = "dev21.op.fp.requester.2";

const OP_MAC_DERIVE_DOMAIN: &[u8] = b"DEV21_OP_MAC_KEY_DERIVE_V1\0";

/// Derives an isolated domain-separated 32-byte OP MAC key from the mounted
/// `dev10_session_mac/1` secret via `SecretResolver`. Never hardcodes keys.
pub(crate) fn resolve_op_mac_key(resolver: &mut SecretResolver) -> MfaResult<Vec<u8>> {
    let secret_ref = SecretRef::parse("file:///dev10_session_mac?version=1")
        .map_err(|_| MfaError::AuthorityUnavailable)?;
    let epoch = "1"
        .parse::<genezis_contracts::PositiveInteger>()
        .map_err(|_| MfaError::AuthorityUnavailable)?;
    let value = resolver
        .resolve(&secret_ref, &epoch)
        .map_err(|_| MfaError::AuthorityUnavailable)?;
    let derived = value.expose(|text| {
        if text.len() != 43 {
            return Err(MfaError::AuthorityUnavailable);
        }
        let raw = URL_SAFE_NO_PAD
            .decode(text)
            .map_err(|_| MfaError::AuthorityUnavailable)?;
        if raw.len() != 32 || URL_SAFE_NO_PAD.encode(&raw) != text {
            return Err(MfaError::AuthorityUnavailable);
        }
        let mut mac =
            Hmac::<Sha256>::new_from_slice(&raw).map_err(|_| MfaError::AuthorityUnavailable)?;
        mac.update(OP_MAC_DERIVE_DOMAIN);
        Ok(mac.finalize().into_bytes().to_vec())
    })?;
    drop(value);
    Ok(derived)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn synthetic_trust_bundle(
    existing: Option<&OpTrustHead>,
    tenant_ids: Vec<String>,
    resource_ids: Vec<String>,
    version: Option<u64>,
    auth_generation: Option<u64>,
    issuer_epoch: Option<u64>,
    provider_key_id: Option<String>,
    deployment_id: Option<String>,
) -> (OpTrustHead, Vec<OpRosterEntry>) {
    let resolved_version = version.unwrap_or_else(|| existing.map_or(1, |h| h.version.saturating_add(1)));
    let resolved_auth_gen = auth_generation.unwrap_or_else(|| existing.map_or(1, |h| h.auth_generation));
    let resolved_issuer_epoch = issuer_epoch.unwrap_or_else(|| existing.map_or(1, |h| h.issuer_epoch));
    let resolved_key_id = provider_key_id.unwrap_or_else(|| {
        existing.map_or_else(
            || SYNTHETIC_OP_KEY_ID.to_owned(),
            |h| h.provider_key_id.clone(),
        )
    });
    let resolved_deployment_id = deployment_id.unwrap_or_else(|| {
        existing.map_or_else(
            || SYNTHETIC_OP_DEPLOYMENT_ID.to_owned(),
            |h| h.deployment_id.clone(),
        )
    });
    let head = OpTrustHead {
        version: resolved_version,
        auth_generation: resolved_auth_gen,
        issuer_id: SYNTHETIC_OP_ISSUER_ID.to_owned(),
        issuer_epoch: resolved_issuer_epoch,
        provider_key_id: resolved_key_id,
        deployment_id: resolved_deployment_id,
    };

    let all_actions = vec![
        OpJitAction::DiagnosticsRead,
        OpJitAction::ConfigRead,
        OpJitAction::ConfigMigrate,
    ];
    let peer_actions = vec![OpJitAction::DiagnosticsRead, OpJitAction::ConfigRead];

    let roster = vec![
        OpRosterEntry {
            roster_id: SYNTHETIC_REQUESTER_ROSTER_ID.to_owned(),
            issuer_id: head.issuer_id.clone(),
            provider_subject: SYNTHETIC_REQUESTER_SUBJECT.to_owned(),
            allowed_fingerprints: vec![SYNTHETIC_REQUESTER_FINGERPRINT.to_owned()],
            identity_epoch: 1,
            role_epoch: 1,
            role: OpRole::Requester,
            allowed_actions: all_actions.clone(),
            tenant_scopes: tenant_ids.clone(),
            resource_scopes: resource_ids.clone(),
            enabled: true,
        },
        OpRosterEntry {
            roster_id: SYNTHETIC_AUTHORIZER_ROSTER_ID.to_owned(),
            issuer_id: head.issuer_id.clone(),
            provider_subject: SYNTHETIC_AUTHORIZER_SUBJECT.to_owned(),
            allowed_fingerprints: vec![SYNTHETIC_AUTHORIZER_FINGERPRINT.to_owned()],
            identity_epoch: 1,
            role_epoch: 1,
            role: OpRole::Authorizer,
            allowed_actions: all_actions,
            tenant_scopes: tenant_ids.clone(),
            resource_scopes: resource_ids.clone(),
            enabled: true,
        },
        OpRosterEntry {
            roster_id: SYNTHETIC_PEER_REQUESTER_ROSTER_ID.to_owned(),
            issuer_id: head.issuer_id.clone(),
            provider_subject: SYNTHETIC_PEER_REQUESTER_SUBJECT.to_owned(),
            allowed_fingerprints: vec![SYNTHETIC_PEER_REQUESTER_FINGERPRINT.to_owned()],
            identity_epoch: 1,
            role_epoch: 1,
            role: OpRole::Requester,
            allowed_actions: peer_actions,
            tenant_scopes: tenant_ids,
            resource_scopes: resource_ids,
            enabled: true,
        },
    ];

    (head, roster)
}

pub(crate) struct AssertionOverrides {
    pub(crate) assertion_id: Option<String>,
    pub(crate) uv: Option<bool>,
    pub(crate) audience: Option<String>,
    pub(crate) deployment_id: Option<String>,
    pub(crate) provider_subject: Option<String>,
    pub(crate) credential_fingerprint: Option<String>,
    pub(crate) tamper_nonce: bool,
    pub(crate) expired_by_secs: Option<i64>,
}

pub(crate) fn build_synthetic_assertion(
    state: &OpCaseState,
    roster_id: &str,
    challenge_id: &str,
    nonce: &str,
    purpose: OpChallengePurpose,
    now: i64,
    overrides: AssertionOverrides,
) -> MfaResult<OpProviderAssertion> {
    let default_head = OpTrustHead {
        version: 1,
        auth_generation: 1,
        issuer_id: SYNTHETIC_OP_ISSUER_ID.to_owned(),
        issuer_epoch: 1,
        provider_key_id: SYNTHETIC_OP_KEY_ID.to_owned(),
        deployment_id: SYNTHETIC_OP_DEPLOYMENT_ID.to_owned(),
    };
    let head = state.trust_head.as_ref().unwrap_or(&default_head);

    let (default_subject, default_fp) = match state.roster.get(roster_id) {
        Some(entry) => (
            entry.provider_subject.clone(),
            entry
                .allowed_fingerprints
                .first()
                .cloned()
                .unwrap_or_else(|| SYNTHETIC_REQUESTER_FINGERPRINT.to_owned()),
        ),
        None => match roster_id {
            SYNTHETIC_AUTHORIZER_ROSTER_ID => (
                SYNTHETIC_AUTHORIZER_SUBJECT.to_owned(),
                SYNTHETIC_AUTHORIZER_FINGERPRINT.to_owned(),
            ),
            SYNTHETIC_PEER_REQUESTER_ROSTER_ID => (
                SYNTHETIC_PEER_REQUESTER_SUBJECT.to_owned(),
                SYNTHETIC_PEER_REQUESTER_FINGERPRINT.to_owned(),
            ),
            _ => (
                SYNTHETIC_REQUESTER_SUBJECT.to_owned(),
                SYNTHETIC_REQUESTER_FINGERPRINT.to_owned(),
            ),
        },
    };

    let assertion_id = match overrides.assertion_id {
        Some(id) => id,
        None => store::fresh_id("op_assert")?,
    };
    let (issued_at, auth_time, expires_at) = match overrides.expired_by_secs {
        Some(delta) if delta > 0 => {
            let exp = now.saturating_sub(delta);
            let iss = exp.saturating_sub(30);
            (iss, iss, exp)
        }
        _ => (now, now, now.saturating_add(ASSERTION_MAX_AGE_SECS)),
    };
    let effective_nonce = if overrides.tamper_nonce {
        "0".repeat(64)
    } else {
        nonce.to_owned()
    };

    Ok(OpProviderAssertion {
        assertion_id,
        issuer_id: head.issuer_id.clone(),
        provider_key_id: head.provider_key_id.clone(),
        issuer_epoch: head.issuer_epoch,
        provider_subject: overrides.provider_subject.unwrap_or(default_subject),
        credential_fingerprint: overrides.credential_fingerprint.unwrap_or(default_fp),
        challenge_id: challenge_id.to_owned(),
        nonce: effective_nonce,
        purpose,
        audience: overrides
            .audience
            .unwrap_or_else(|| SYNTHETIC_OP_AUDIENCE.to_owned()),
        deployment_id: overrides
            .deployment_id
            .unwrap_or_else(|| head.deployment_id.clone()),
        uv: overrides.uv.unwrap_or(true),
        auth_time,
        issued_at,
        expires_at,
    })
}

pub(crate) fn default_slot_for_roster(roster_id: &str) -> usize {
    match roster_id {
        SYNTHETIC_REQUESTER_ROSTER_ID => 0,
        SYNTHETIC_AUTHORIZER_ROSTER_ID => 1,
        SYNTHETIC_PEER_REQUESTER_ROSTER_ID => 2,
        _ => 0,
    }
}
