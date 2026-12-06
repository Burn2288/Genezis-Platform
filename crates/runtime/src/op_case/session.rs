//! Separate OP_CASE authentication sessions, step-up proofs, and server context.
//! Never falls back to tenant cookies or InternalIdentity sessions.
#![allow(dead_code)]

use super::{
    identity::{self, OpProviderAssertion},
    model::{
        ApprovalState, JitGrantState, LOGIN_CHALLENGE_TTL_SECS, OP_SESSION_IDLE_TTL_SECS,
        OP_SESSION_TTL_SECS, OpActionBinding, OpCaseState, OpChallenge, OpChallengePurpose,
        OpCommand, OpPrincipal, OpProof, OpProofAction, OpProofPhase, OpRole, OpSession,
        STEP_UP_PROOF_TTL_SECS,
    },
    store,
};
use crate::{
    identity::store::{IdentityUnitOfWork, UowBinding},
    mfa::shared::{MfaError, MfaResult},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fmt};

const OP_INIT_HMAC_DOMAIN: &str = "OP_INIT";
const OP_SESSION_HMAC_DOMAIN: &str = "OP_SESSION";

/// Server-verified OP authentication context bound to one live UnitOfWork.
/// No public constructor or deserializer; never minted from tenant cookies.
pub(crate) struct OpServerContext {
    principal_id: String,
    factor_id: String,
    session_id: String,
    roster_id: String,
    role: OpRole,
    issuer_epoch: u64,
    identity_epoch: u64,
    role_epoch: u64,
    auth_generation: u64,
    session_expires_at: i64,
    uow_binding: Option<UowBinding>,
}

impl fmt::Debug for OpServerContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OpServerContext([REDACTED])")
    }
}

impl OpServerContext {
    pub(crate) fn principal_id(&self) -> &str {
        &self.principal_id
    }

    pub(crate) fn factor_id(&self) -> &str {
        &self.factor_id
    }

    pub(crate) fn session_id(&self) -> &str {
        &self.session_id
    }

    pub(crate) fn roster_id(&self) -> &str {
        &self.roster_id
    }

    pub(crate) fn role(&self) -> OpRole {
        self.role
    }

    pub(crate) fn issuer_epoch(&self) -> u64 {
        self.issuer_epoch
    }

    pub(crate) fn identity_epoch(&self) -> u64 {
        self.identity_epoch
    }

    pub(crate) fn role_epoch(&self) -> u64 {
        self.role_epoch
    }

    pub(crate) fn auth_generation(&self) -> u64 {
        self.auth_generation
    }

    pub(crate) fn session_expires_at(&self) -> i64 {
        self.session_expires_at
    }

    pub(crate) fn matches_uow(&self, uow: &IdentityUnitOfWork) -> bool {
        self.uow_binding
            .as_ref()
            .is_some_and(|b| uow.matches_binding(b))
    }
}

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpSessionHandle {
    pub(crate) session_id: String,
    pub(crate) secret: String,
}

impl fmt::Debug for OpSessionHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OpSessionHandle([REDACTED])")
    }
}

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpInitiatorHandle {
    pub(crate) challenge_id: String,
    pub(crate) init_secret: String,
}

impl fmt::Debug for OpInitiatorHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OpInitiatorHandle([REDACTED])")
    }
}

fn require_mac_key(mac_key: &[u8]) -> MfaResult<()> {
    if mac_key.is_empty() {
        return Err(MfaError::AuthorityUnavailable);
    }
    Ok(())
}

fn validate_action_binding(binding: &OpActionBinding) -> MfaResult<()> {
    store::validate_id(&binding.case_id)?;
    store::validate_id(&binding.target_id)?;
    store::validate_id(&binding.intent_digest)?;
    if binding.expected_version == 0 {
        return Err(MfaError::InvalidInput);
    }
    let phase_matches = matches!(
        (binding.action, binding.phase),
        (OpProofAction::OpJitRequest, OpProofPhase::JitRequest)
            | (OpProofAction::OpJitDecide, OpProofPhase::JitDecide)
            | (OpProofAction::OpJitRevoke, OpProofPhase::JitRevoke)
            | (OpProofAction::OpConfigApply, OpProofPhase::ConfigApply)
            | (OpProofAction::OpConfigActivate, OpProofPhase::ConfigActivate)
            | (OpProofAction::OpConfigMigrate, OpProofPhase::ConfigMigrate)
            | (OpProofAction::OpReleaseSwitch, OpProofPhase::ReleaseSwitch)
    );
    if !phase_matches {
        return Err(MfaError::InvalidInput);
    }
    Ok(())
}

fn verify_active_session_context(
    state: &OpCaseState,
    ctx: &OpServerContext,
    now: i64,
) -> MfaResult<OpPrincipal> {
    let session = state
        .sessions
        .get(ctx.session_id())
        .ok_or(MfaError::Denied)?;
    if session.revoked {
        return Err(MfaError::Denied);
    }
    if now >= session.expires_at || now >= session.idle_expires_at {
        return Err(MfaError::Expired);
    }
    if session.principal_id != ctx.principal_id()
        || session.factor_id != ctx.factor_id()
        || session.roster_id != ctx.roster_id()
    {
        return Err(MfaError::Denied);
    }

    let (head, roster) = identity::verify_current_roster_entry(state, &session.roster_id)?;
    let principal = state
        .principals
        .get(&session.principal_id)
        .ok_or(MfaError::Denied)?;
    let factor = state
        .factors
        .get(&session.factor_id)
        .ok_or(MfaError::Denied)?;

    if !principal.active
        || principal.roster_id != session.roster_id
        || principal.issuer_id != head.issuer_id
        || principal.provider_subject != roster.provider_subject
        || principal.role != roster.role
        || principal.role != ctx.role()
    {
        return Err(MfaError::Denied);
    }
    if !factor.active
        || factor.principal_id != principal.id
        || !roster
            .allowed_fingerprints
            .contains(&factor.credential_fingerprint)
    {
        return Err(MfaError::Denied);
    }
    if session.provider_key_id != head.provider_key_id
        || session.issuer_epoch != head.issuer_epoch
        || session.auth_generation != head.auth_generation
        || principal.auth_generation != head.auth_generation
        || session.identity_epoch != roster.identity_epoch
        || principal.identity_epoch != roster.identity_epoch
        || session.role_epoch != roster.role_epoch
        || principal.role_epoch != roster.role_epoch
        || ctx.issuer_epoch() != head.issuer_epoch
        || ctx.identity_epoch() != roster.identity_epoch
        || ctx.role_epoch() != roster.role_epoch
        || ctx.auth_generation() != head.auth_generation
    {
        return Err(MfaError::Denied);
    }

    Ok(principal.clone())
}

pub(crate) fn begin_login(
    state: &mut OpCaseState,
    mac_key: &[u8],
    roster_id: &str,
    now: i64,
) -> MfaResult<(OpInitiatorHandle, String)> {
    require_mac_key(mac_key)?;
    store::validate_id(roster_id)?;
    let (_head, roster) = identity::verify_current_roster_entry(state, roster_id)?;
    let verified_roster_id = roster.roster_id.clone();

    let challenge_id = store::fresh_id("op_chal")?;
    let nonce = store::fresh_secret_hex()?;
    let init_secret = store::fresh_secret_hex()?;
    let init_secret_hash =
        store::hmac_hex(mac_key, OP_INIT_HMAC_DOMAIN, init_secret.as_bytes())?;
    let expires_at = now
        .checked_add(LOGIN_CHALLENGE_TTL_SECS)
        .ok_or(MfaError::InvalidInput)?;

    let challenge = OpChallenge {
        id: challenge_id.clone(),
        purpose: OpChallengePurpose::Login,
        roster_id: verified_roster_id,
        principal_id: None,
        session_id: None,
        nonce: nonce.clone(),
        init_secret_hash,
        action_binding: None,
        issued_at: now,
        expires_at,
        consumed: false,
    };
    state.challenges.insert(challenge_id.clone(), challenge);

    Ok((
        OpInitiatorHandle {
            challenge_id,
            init_secret,
        },
        nonce,
    ))
}

pub(crate) fn establish_session(
    state: &mut OpCaseState,
    mac_key: &[u8],
    init: &OpInitiatorHandle,
    assertion: &OpProviderAssertion,
    now: i64,
) -> MfaResult<(OpSessionHandle, OpPrincipal)> {
    require_mac_key(mac_key)?;
    store::validate_id(&init.challenge_id)?;
    if init.init_secret.is_empty() {
        return Err(MfaError::Denied);
    }

    let challenge = state
        .challenges
        .get(&init.challenge_id)
        .cloned()
        .ok_or(MfaError::NotFound)?;
    if challenge.purpose != OpChallengePurpose::Login {
        return Err(MfaError::Denied);
    }

    let expected_init_hash =
        store::hmac_hex(mac_key, OP_INIT_HMAC_DOMAIN, init.init_secret.as_bytes())?;
    if !store::constant_time_eq_hex(&challenge.init_secret_hash, &expected_init_hash) {
        return Err(MfaError::Denied);
    }
    if challenge.consumed {
        return Err(MfaError::Consumed);
    }
    if now >= challenge.expires_at {
        return Err(MfaError::Expired);
    }

    let (head, roster) = {
        let (head_ref, roster_ref) =
            identity::verify_provider_assertion(state, &challenge, assertion, now)?;
        (head_ref.clone(), roster_ref.clone())
    };
    let (principal_id, factor_id) =
        identity::import_or_validate_principal_and_factor(state, &head, &roster, assertion, now)?;

    let principal = state
        .principals
        .get(&principal_id)
        .cloned()
        .ok_or(MfaError::NotFound)?;
    if !principal.active
        || principal.identity_epoch != roster.identity_epoch
        || principal.role_epoch != roster.role_epoch
        || principal.auth_generation != head.auth_generation
    {
        return Err(MfaError::Denied);
    }

    if let Some(stored_challenge) = state.challenges.get_mut(&init.challenge_id) {
        stored_challenge.consumed = true;
    }

    let session_id = store::fresh_id("op_sess")?;
    let secret = store::fresh_secret_hex()?;
    let secret_hash = store::hmac_hex(mac_key, OP_SESSION_HMAC_DOMAIN, secret.as_bytes())?;
    let expires_at = now
        .checked_add(OP_SESSION_TTL_SECS)
        .ok_or(MfaError::InvalidInput)?;
    let idle_expires_at = now
        .checked_add(OP_SESSION_IDLE_TTL_SECS)
        .ok_or(MfaError::InvalidInput)?
        .min(expires_at);

    let session = OpSession {
        id: session_id.clone(),
        principal_id: principal.id.clone(),
        factor_id,
        roster_id: roster.roster_id.clone(),
        source_assertion_id: assertion.assertion_id.clone(),
        provider_key_id: head.provider_key_id.clone(),
        issuer_epoch: head.issuer_epoch,
        identity_epoch: roster.identity_epoch,
        role_epoch: roster.role_epoch,
        auth_generation: head.auth_generation,
        secret_hash,
        created_at: now,
        last_used_at: now,
        expires_at,
        idle_expires_at,
        revoked: false,
    };
    state.sessions.insert(session_id.clone(), session);

    let _ = store::record_audit(
        state,
        OpCommand::OpSessionEstablish,
        &principal.id,
        &session_id,
        None,
        None,
        "ESTABLISHED",
        now,
    )?;

    Ok((OpSessionHandle { session_id, secret }, principal))
}

fn authenticate_session_inner(
    state: &mut OpCaseState,
    mac_key: &[u8],
    handle: &OpSessionHandle,
    now: i64,
    uow_binding: Option<UowBinding>,
) -> MfaResult<OpServerContext> {
    require_mac_key(mac_key)?;
    store::validate_id(&handle.session_id)?;
    if handle.secret.is_empty() {
        return Err(MfaError::Denied);
    }

    let session = state
        .sessions
        .get(&handle.session_id)
        .ok_or(MfaError::Denied)?;
    let expected_hash =
        store::hmac_hex(mac_key, OP_SESSION_HMAC_DOMAIN, handle.secret.as_bytes())?;
    if !store::constant_time_eq_hex(&session.secret_hash, &expected_hash) {
        return Err(MfaError::Denied);
    }
    if session.revoked {
        return Err(MfaError::Denied);
    }
    if now >= session.expires_at || now >= session.idle_expires_at {
        return Err(MfaError::Expired);
    }

    let (head, roster) = identity::verify_current_roster_entry(state, &session.roster_id)?;
    let principal = state
        .principals
        .get(&session.principal_id)
        .ok_or(MfaError::Denied)?;
    let factor = state
        .factors
        .get(&session.factor_id)
        .ok_or(MfaError::Denied)?;

    if !principal.active
        || principal.roster_id != session.roster_id
        || principal.issuer_id != head.issuer_id
        || principal.provider_subject != roster.provider_subject
        || principal.role != roster.role
    {
        return Err(MfaError::Denied);
    }
    if !factor.active
        || factor.principal_id != principal.id
        || !roster
            .allowed_fingerprints
            .contains(&factor.credential_fingerprint)
    {
        return Err(MfaError::Denied);
    }
    if session.provider_key_id != head.provider_key_id
        || session.issuer_epoch != head.issuer_epoch
        || session.auth_generation != head.auth_generation
        || principal.auth_generation != head.auth_generation
        || session.identity_epoch != roster.identity_epoch
        || principal.identity_epoch != roster.identity_epoch
        || session.role_epoch != roster.role_epoch
        || principal.role_epoch != roster.role_epoch
    {
        return Err(MfaError::Denied);
    }

    let session_expires_at = session.expires_at;
    let next_idle_expires_at = now
        .checked_add(OP_SESSION_IDLE_TTL_SECS)
        .ok_or(MfaError::InvalidInput)?
        .min(session_expires_at);

    let ctx = OpServerContext {
        principal_id: principal.id.clone(),
        factor_id: factor.id.clone(),
        session_id: session.id.clone(),
        roster_id: roster.roster_id.clone(),
        role: roster.role,
        issuer_epoch: head.issuer_epoch,
        identity_epoch: roster.identity_epoch,
        role_epoch: roster.role_epoch,
        auth_generation: head.auth_generation,
        session_expires_at,
        uow_binding,
    };

    if let Some(stored_session) = state.sessions.get_mut(&handle.session_id) {
        stored_session.last_used_at = now;
        stored_session.idle_expires_at = next_idle_expires_at;
    }

    Ok(ctx)
}

pub(crate) fn authenticate_session(
    state: &mut OpCaseState,
    mac_key: &[u8],
    handle: &OpSessionHandle,
    now: i64,
    uow_binding: UowBinding,
) -> MfaResult<OpServerContext> {
    authenticate_session_inner(state, mac_key, handle, now, Some(uow_binding))
}

pub(crate) fn authenticate_deployment_session(
    state: &mut OpCaseState,
    mac_key: &[u8],
    handle: &OpSessionHandle,
    now: i64,
) -> MfaResult<OpServerContext> {
    authenticate_session_inner(state, mac_key, handle, now, None)
}

pub(crate) fn revoke_session(
    state: &mut OpCaseState,
    ctx: &OpServerContext,
    now: i64,
) -> MfaResult<()> {
    let session = state
        .sessions
        .get_mut(ctx.session_id())
        .ok_or(MfaError::NotFound)?;
    if session.principal_id != ctx.principal_id() {
        return Err(MfaError::Denied);
    }
    session.revoked = true;

    for challenge in state.challenges.values_mut() {
        if challenge.session_id.as_deref() == Some(ctx.session_id()) && !challenge.consumed {
            challenge.consumed = true;
        }
    }

    for proof in state.proofs.values_mut() {
        if proof.session_id == ctx.session_id() && !proof.consumed {
            proof.consumed = true;
        }
    }

    let mut revoked_grants: Vec<(String, String, u64)> = Vec::new();
    let mut revoked_grant_ids: BTreeSet<String> = BTreeSet::new();
    for grant in state.grants.values_mut() {
        if grant.requester_session_id == ctx.session_id()
            && matches!(grant.state, JitGrantState::Pending | JitGrantState::Active)
        {
            grant.state = JitGrantState::Revoked;
            grant.version = store::next_version(grant.version)?;
            grant.terminated_at = Some(now);
            revoked_grant_ids.insert(grant.id.clone());
            revoked_grants.push((grant.case_id.clone(), grant.id.clone(), grant.version));
        }
    }

    for approval in state.approvals.values_mut() {
        let tied_to_session = approval.approver_session_id.as_deref() == Some(ctx.session_id())
            || revoked_grant_ids.contains(&approval.grant_id);
        if tied_to_session
            && matches!(
                approval.state,
                ApprovalState::Pending | ApprovalState::Approved
            )
        {
            approval.state = ApprovalState::Revoked;
        }
    }

    for (case_id, grant_id, version) in revoked_grants {
        store::record_history(
            state,
            &case_id,
            Some(&grant_id),
            ctx.principal_id(),
            OpCommand::OpSessionRevoke,
            "SESSION_REVOKED",
            version,
            now,
        )?;
    }

    let _ = store::record_audit(
        state,
        OpCommand::OpSessionRevoke,
        ctx.principal_id(),
        ctx.session_id(),
        None,
        None,
        "REVOKED",
        now,
    )?;

    Ok(())
}

pub(crate) fn begin_step_up(
    state: &mut OpCaseState,
    mac_key: &[u8],
    ctx: &OpServerContext,
    binding: OpActionBinding,
    now: i64,
) -> MfaResult<(OpInitiatorHandle, String)> {
    require_mac_key(mac_key)?;
    validate_action_binding(&binding)?;
    let _principal = verify_active_session_context(state, ctx, now)?;

    let challenge_id = store::fresh_id("op_chal")?;
    let nonce = store::fresh_secret_hex()?;
    let init_secret = store::fresh_secret_hex()?;
    let init_secret_hash =
        store::hmac_hex(mac_key, OP_INIT_HMAC_DOMAIN, init_secret.as_bytes())?;
    let expires_at = now
        .checked_add(LOGIN_CHALLENGE_TTL_SECS)
        .ok_or(MfaError::InvalidInput)?
        .min(ctx.session_expires_at());
    if now >= expires_at {
        return Err(MfaError::Expired);
    }

    let case_id_for_audit = binding.case_id.clone();
    let challenge = OpChallenge {
        id: challenge_id.clone(),
        purpose: OpChallengePurpose::StepUp,
        roster_id: ctx.roster_id().to_owned(),
        principal_id: Some(ctx.principal_id().to_owned()),
        session_id: Some(ctx.session_id().to_owned()),
        nonce: nonce.clone(),
        init_secret_hash,
        action_binding: Some(binding),
        issued_at: now,
        expires_at,
        consumed: false,
    };
    state.challenges.insert(challenge_id.clone(), challenge);

    let _ = store::record_audit(
        state,
        OpCommand::OpStepUpBegin,
        ctx.principal_id(),
        ctx.session_id(),
        Some(&case_id_for_audit),
        None,
        "ISSUED",
        now,
    )?;

    Ok((
        OpInitiatorHandle {
            challenge_id,
            init_secret,
        },
        nonce,
    ))
}

pub(crate) fn establish_proof(
    state: &mut OpCaseState,
    mac_key: &[u8],
    ctx: &OpServerContext,
    init: &OpInitiatorHandle,
    assertion: &OpProviderAssertion,
    now: i64,
) -> MfaResult<OpProof> {
    require_mac_key(mac_key)?;
    store::validate_id(&init.challenge_id)?;
    if init.init_secret.is_empty() {
        return Err(MfaError::Denied);
    }

    let principal = verify_active_session_context(state, ctx, now)?;

    let challenge = state
        .challenges
        .get(&init.challenge_id)
        .cloned()
        .ok_or(MfaError::NotFound)?;
    if challenge.purpose != OpChallengePurpose::StepUp
        || challenge.session_id.as_deref() != Some(ctx.session_id())
        || challenge.principal_id.as_deref() != Some(ctx.principal_id())
        || challenge.roster_id != ctx.roster_id()
    {
        return Err(MfaError::Denied);
    }

    let expected_init_hash =
        store::hmac_hex(mac_key, OP_INIT_HMAC_DOMAIN, init.init_secret.as_bytes())?;
    if !store::constant_time_eq_hex(&challenge.init_secret_hash, &expected_init_hash) {
        return Err(MfaError::Denied);
    }
    if challenge.consumed {
        return Err(MfaError::Consumed);
    }
    if now >= challenge.expires_at {
        return Err(MfaError::Expired);
    }

    let action_binding = challenge.action_binding.clone().ok_or(MfaError::Denied)?;
    validate_action_binding(&action_binding)?;

    if assertion.provider_subject != principal.provider_subject {
        return Err(MfaError::Denied);
    }

    let (head, roster) = {
        let (head_ref, roster_ref) =
            identity::verify_provider_assertion(state, &challenge, assertion, now)?;
        (head_ref.clone(), roster_ref.clone())
    };
    let (asserted_principal_id, asserted_factor_id) =
        identity::import_or_validate_principal_and_factor(state, &head, &roster, assertion, now)?;
    if asserted_principal_id != ctx.principal_id() {
        return Err(MfaError::Denied);
    }

    if let Some(stored_challenge) = state.challenges.get_mut(&init.challenge_id) {
        stored_challenge.consumed = true;
    }

    let proof_id = store::fresh_id("op_proof")?;
    let expires_at = now
        .checked_add(STEP_UP_PROOF_TTL_SECS)
        .ok_or(MfaError::InvalidInput)?
        .min(ctx.session_expires_at());
    if now >= expires_at {
        return Err(MfaError::Expired);
    }

    let case_id_for_audit = action_binding.case_id.clone();
    let proof = OpProof {
        id: proof_id.clone(),
        session_id: ctx.session_id().to_owned(),
        principal_id: ctx.principal_id().to_owned(),
        factor_id: asserted_factor_id,
        source_assertion_id: assertion.assertion_id.clone(),
        provider_key_id: head.provider_key_id.clone(),
        issuer_epoch: head.issuer_epoch,
        identity_epoch: roster.identity_epoch,
        role_epoch: roster.role_epoch,
        auth_generation: head.auth_generation,
        action_binding,
        issued_at: now,
        expires_at,
        consumed: false,
        mutation_receipt_id: None,
    };
    state.proofs.insert(proof_id, proof.clone());

    let _ = store::record_audit(
        state,
        OpCommand::OpProofEstablish,
        ctx.principal_id(),
        ctx.session_id(),
        Some(&case_id_for_audit),
        None,
        "ESTABLISHED",
        now,
    )?;

    Ok(proof)
}
