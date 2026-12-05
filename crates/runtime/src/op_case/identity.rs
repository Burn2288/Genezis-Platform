//! Separate synthetic OP identity trust head, roster, assertion verification,
//! and independent principal enforcement (never aliases `InternalIdentity`).
#![cfg_attr(
    not(all(feature = "dev07-isolated-harness", debug_assertions)),
    allow(dead_code)
)]

use super::model::{
    ASSERTION_MAX_AGE_SECS, OpCaseState, OpChallenge, OpChallengePurpose, OpFactor, OpPrincipal,
    OpRole, OpRosterEntry, OpTrustHead,
};
use super::store;
use crate::mfa::shared::{MfaError, MfaResult};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const CLOCK_SKEW_SECS: i64 = 5;

pub(crate) const SYNTHETIC_OP_AUDIENCE: &str = "dev21.op.audience.v1";

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpProviderAssertion {
    pub(crate) assertion_id: String,
    pub(crate) issuer_id: String,
    pub(crate) provider_key_id: String,
    pub(crate) issuer_epoch: u64,
    pub(crate) provider_subject: String,
    pub(crate) credential_fingerprint: String,
    pub(crate) challenge_id: String,
    pub(crate) nonce: String,
    pub(crate) purpose: OpChallengePurpose,
    pub(crate) audience: String,
    pub(crate) deployment_id: String,
    pub(crate) uv: bool,
    pub(crate) auth_time: i64,
    pub(crate) issued_at: i64,
    pub(crate) expires_at: i64,
}

impl fmt::Debug for OpProviderAssertion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpProviderAssertion")
            .field("assertion_id", &self.assertion_id)
            .field("issuer_id", &self.issuer_id)
            .field("provider_key_id", &self.provider_key_id)
            .field("issuer_epoch", &self.issuer_epoch)
            .field("provider_subject", &"[REDACTED]")
            .field("credential_fingerprint", &"[REDACTED]")
            .field("challenge_id", &self.challenge_id)
            .field("nonce", &"[REDACTED]")
            .field("purpose", &self.purpose)
            .field("audience", &self.audience)
            .field("deployment_id", &self.deployment_id)
            .field("uv", &self.uv)
            .field("auth_time", &self.auth_time)
            .field("issued_at", &self.issued_at)
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

pub(crate) fn seed_synthetic_trust(
    state: &mut OpCaseState,
    head: OpTrustHead,
    roster: Vec<OpRosterEntry>,
) -> MfaResult<()> {
    if head.version == 0 || head.auth_generation == 0 || head.issuer_epoch == 0 {
        return Err(MfaError::InvalidInput);
    }
    store::validate_id(&head.issuer_id)?;
    store::validate_id(&head.provider_key_id)?;
    store::validate_id(&head.deployment_id)?;

    if roster.is_empty() {
        return Err(MfaError::InvalidInput);
    }

    let mut seen_roster_ids: BTreeSet<String> = BTreeSet::new();
    let mut seen_subjects: BTreeSet<String> = BTreeSet::new();
    let mut enabled_fingerprints: BTreeSet<String> = BTreeSet::new();
    let mut enabled_requesters: usize = 0;
    let mut enabled_authorizers: usize = 0;

    for entry in &roster {
        store::validate_id(&entry.roster_id)?;
        store::validate_id(&entry.issuer_id)?;
        store::validate_id(&entry.provider_subject)?;

        if entry.issuer_id != head.issuer_id
            || entry.identity_epoch == 0
            || entry.role_epoch == 0
            || entry.allowed_fingerprints.is_empty()
            || entry.allowed_actions.is_empty()
        {
            return Err(MfaError::InvalidInput);
        }

        if !seen_roster_ids.insert(entry.roster_id.clone()) {
            return Err(MfaError::InvalidInput);
        }
        if !seen_subjects.insert(entry.provider_subject.clone()) {
            return Err(MfaError::InvalidInput);
        }

        let mut entry_fps: BTreeSet<&str> = BTreeSet::new();
        for fp in &entry.allowed_fingerprints {
            store::validate_id(fp)?;
            if !entry_fps.insert(fp.as_str()) {
                return Err(MfaError::InvalidInput);
            }
        }

        for tenant_id in &entry.tenant_scopes {
            store::validate_id(tenant_id)?;
        }
        for resource_id in &entry.resource_scopes {
            store::validate_id(resource_id)?;
        }

        if entry.enabled {
            for fp in &entry.allowed_fingerprints {
                if !enabled_fingerprints.insert(fp.clone()) {
                    return Err(MfaError::InvalidInput);
                }
            }
            match entry.role {
                OpRole::Requester => enabled_requesters += 1,
                OpRole::Authorizer => enabled_authorizers += 1,
            }
        }
    }

    if enabled_requesters == 0 || enabled_authorizers == 0 {
        return Err(MfaError::InvalidInput);
    }

    if let Some(existing) = &state.trust_head {
        if head.version < existing.version {
            return Err(MfaError::Conflict);
        }
        if head.version == existing.version {
            if existing.deployment_id == head.deployment_id
                && existing.auth_generation == head.auth_generation
                && existing.issuer_id == head.issuer_id
                && existing.issuer_epoch == head.issuer_epoch
                && existing.provider_key_id == head.provider_key_id
            {
                return Ok(());
            }
            return Err(MfaError::Conflict);
        }
        if head.deployment_id != existing.deployment_id
            || head.auth_generation < existing.auth_generation
            || head.issuer_epoch < existing.issuer_epoch
        {
            return Err(MfaError::Conflict);
        }
    }

    let mut roster_map: BTreeMap<String, OpRosterEntry> = BTreeMap::new();
    for entry in roster {
        roster_map.insert(entry.roster_id.clone(), entry);
    }

    state.trust_head = Some(head);
    state.roster = roster_map;
    Ok(())
}

pub(crate) fn verify_current_roster_entry<'a>(
    state: &'a OpCaseState,
    roster_id: &str,
) -> MfaResult<(&'a OpTrustHead, &'a OpRosterEntry)> {
    store::validate_id(roster_id)?;
    let head = state
        .trust_head
        .as_ref()
        .ok_or(MfaError::AuthorityUnavailable)?;
    if head.version == 0 || head.auth_generation == 0 || head.issuer_epoch == 0 {
        return Err(MfaError::Denied);
    }

    let roster = state.roster.get(roster_id).ok_or(MfaError::Denied)?;
    if !roster.enabled
        || roster.issuer_id != head.issuer_id
        || roster.identity_epoch == 0
        || roster.role_epoch == 0
        || roster.allowed_fingerprints.is_empty()
        || roster.allowed_actions.is_empty()
    {
        return Err(MfaError::Denied);
    }

    Ok((head, roster))
}

pub(crate) fn verify_provider_assertion<'a>(
    state: &'a OpCaseState,
    challenge: &OpChallenge,
    assertion: &OpProviderAssertion,
    now: i64,
) -> MfaResult<(&'a OpTrustHead, &'a OpRosterEntry)> {
    store::validate_id(&assertion.assertion_id)?;
    store::validate_id(&assertion.issuer_id)?;
    store::validate_id(&assertion.provider_key_id)?;
    store::validate_id(&assertion.provider_subject)?;
    store::validate_id(&assertion.credential_fingerprint)?;
    store::validate_id(&assertion.challenge_id)?;
    store::validate_id(&assertion.deployment_id)?;
    if assertion.nonce.is_empty() || assertion.audience.is_empty() {
        return Err(MfaError::InvalidInput);
    }

    if !assertion.uv {
        return Err(MfaError::Denied);
    }

    if state.used_assertions.contains_key(&assertion.assertion_id) {
        return Err(MfaError::Consumed);
    }

    if challenge.consumed {
        return Err(MfaError::Consumed);
    }
    if now >= challenge.expires_at {
        return Err(MfaError::Expired);
    }
    if challenge.id != assertion.challenge_id
        || !store::constant_time_eq_hex(&challenge.nonce, &assertion.nonce)
        || challenge.purpose != assertion.purpose
        || assertion.audience != SYNTHETIC_OP_AUDIENCE
    {
        return Err(MfaError::Denied);
    }

    let (head, roster) = verify_current_roster_entry(state, &challenge.roster_id)?;
    if assertion.issuer_id != head.issuer_id
        || assertion.provider_key_id != head.provider_key_id
        || assertion.issuer_epoch != head.issuer_epoch
        || assertion.deployment_id != head.deployment_id
        || assertion.provider_subject != roster.provider_subject
        || !roster
            .allowed_fingerprints
            .iter()
            .any(|fp| fp == &assertion.credential_fingerprint)
    {
        return Err(MfaError::Denied);
    }

    let max_future = now.saturating_add(CLOCK_SKEW_SECS);
    if assertion.issued_at > max_future || assertion.auth_time > max_future {
        return Err(MfaError::Denied);
    }
    if now >= assertion.expires_at {
        return Err(MfaError::Expired);
    }

    let assertion_lifetime = assertion
        .expires_at
        .checked_sub(assertion.issued_at)
        .ok_or(MfaError::InvalidInput)?;
    if assertion_lifetime <= 0 || assertion_lifetime > ASSERTION_MAX_AGE_SECS {
        return Err(MfaError::Denied);
    }

    let auth_age = now
        .checked_sub(assertion.auth_time)
        .ok_or(MfaError::InvalidInput)?;
    if auth_age > ASSERTION_MAX_AGE_SECS {
        return Err(MfaError::Expired);
    }

    Ok((head, roster))
}

pub(crate) fn import_or_validate_principal_and_factor(
    state: &mut OpCaseState,
    head: &OpTrustHead,
    roster: &OpRosterEntry,
    assertion: &OpProviderAssertion,
    now: i64,
) -> MfaResult<(String, String)> {
    store::validate_id(&assertion.assertion_id)?;
    store::validate_id(&assertion.credential_fingerprint)?;

    if state.used_assertions.contains_key(&assertion.assertion_id) {
        return Err(MfaError::Consumed);
    }
    if !roster.enabled
        || roster.issuer_id != head.issuer_id
        || assertion.issuer_id != head.issuer_id
        || assertion.provider_subject != roster.provider_subject
        || !roster
            .allowed_fingerprints
            .iter()
            .any(|fp| fp == &assertion.credential_fingerprint)
    {
        return Err(MfaError::Denied);
    }

    let existing_principal_id = state
        .principals
        .values()
        .find(|p| p.issuer_id == head.issuer_id && p.provider_subject == roster.provider_subject)
        .map(|p| p.id.clone());

    let (principal_id, new_principal) = if let Some(pid) = existing_principal_id {
        let existing = state.principals.get(&pid).ok_or(MfaError::Denied)?;
        if !existing.active
            || existing.roster_id != roster.roster_id
            || existing.role != roster.role
            || existing.identity_epoch != roster.identity_epoch
            || roster.role_epoch < existing.role_epoch
            || head.auth_generation < existing.auth_generation
        {
            return Err(MfaError::Denied);
        }
        (pid, None)
    } else {
        let pid = store::fresh_id("op_principal")?;
        let principal = OpPrincipal {
            id: pid.clone(),
            roster_id: roster.roster_id.clone(),
            issuer_id: head.issuer_id.clone(),
            provider_subject: roster.provider_subject.clone(),
            role: roster.role,
            identity_epoch: roster.identity_epoch,
            role_epoch: roster.role_epoch,
            auth_generation: head.auth_generation,
            active: true,
            created_at: now,
        };
        (pid, Some(principal))
    };

    let existing_factor_id = state
        .factors
        .values()
        .find(|f| {
            f.principal_id == principal_id
                && f.credential_fingerprint == assertion.credential_fingerprint
        })
        .map(|f| f.id.clone());

    let (factor_id, new_factor) = if let Some(fid) = existing_factor_id {
        let existing = state.factors.get(&fid).ok_or(MfaError::Denied)?;
        if !existing.active || existing.factor_epoch == 0 {
            return Err(MfaError::Denied);
        }
        (fid, None)
    } else {
        let fid = store::fresh_id("op_factor")?;
        let factor = OpFactor {
            id: fid.clone(),
            principal_id: principal_id.clone(),
            credential_fingerprint: assertion.credential_fingerprint.clone(),
            factor_epoch: 1,
            active: true,
            created_at: now,
        };
        (fid, Some(factor))
    };

    state
        .used_assertions
        .insert(assertion.assertion_id.clone(), assertion.expires_at);

    if let Some(principal) = new_principal {
        state.principals.insert(principal_id.clone(), principal);
    } else if let Some(existing) = state.principals.get_mut(&principal_id) {
        existing.role_epoch = roster.role_epoch;
        existing.auth_generation = head.auth_generation;
    }

    if let Some(factor) = new_factor {
        state.factors.insert(factor_id.clone(), factor);
    }

    Ok((principal_id, factor_id))
}

pub(crate) fn assert_distinct_independent_principals(
    state: &OpCaseState,
    requester_principal_id: &str,
    approver_principal_id: &str,
) -> MfaResult<()> {
    store::validate_id(requester_principal_id)?;
    store::validate_id(approver_principal_id)?;

    if requester_principal_id == approver_principal_id {
        return Err(MfaError::Denied);
    }

    let requester = state
        .principals
        .get(requester_principal_id)
        .ok_or(MfaError::Denied)?;
    let approver = state
        .principals
        .get(approver_principal_id)
        .ok_or(MfaError::Denied)?;

    if !requester.active || !approver.active {
        return Err(MfaError::Denied);
    }
    if requester.roster_id == approver.roster_id {
        return Err(MfaError::Denied);
    }
    if requester.issuer_id == approver.issuer_id
        && requester.provider_subject == approver.provider_subject
    {
        return Err(MfaError::Denied);
    }

    let (_req_head, req_roster) = verify_current_roster_entry(state, &requester.roster_id)?;
    let (_app_head, app_roster) = verify_current_roster_entry(state, &approver.roster_id)?;

    if req_roster.roster_id == app_roster.roster_id {
        return Err(MfaError::Denied);
    }
    if req_roster.issuer_id == app_roster.issuer_id
        && req_roster.provider_subject == app_roster.provider_subject
    {
        return Err(MfaError::Denied);
    }
    if requester.issuer_id != req_roster.issuer_id
        || requester.provider_subject != req_roster.provider_subject
        || approver.issuer_id != app_roster.issuer_id
        || approver.provider_subject != app_roster.provider_subject
    {
        return Err(MfaError::Denied);
    }

    let req_roster_fps: BTreeSet<&str> = req_roster
        .allowed_fingerprints
        .iter()
        .map(String::as_str)
        .collect();
    let app_roster_fps: BTreeSet<&str> = app_roster
        .allowed_fingerprints
        .iter()
        .map(String::as_str)
        .collect();
    if req_roster_fps.intersection(&app_roster_fps).next().is_some() {
        return Err(MfaError::Denied);
    }

    let req_factor_fps: BTreeSet<&str> = state
        .factors
        .values()
        .filter(|f| f.principal_id == requester.id)
        .map(|f| f.credential_fingerprint.as_str())
        .collect();
    for factor in state.factors.values() {
        if factor.principal_id == approver.id
            && (req_factor_fps.contains(factor.credential_fingerprint.as_str())
                || req_roster_fps.contains(factor.credential_fingerprint.as_str()))
        {
            return Err(MfaError::Denied);
        }
        if factor.principal_id == requester.id
            && app_roster_fps.contains(factor.credential_fingerprint.as_str())
        {
            return Err(MfaError::Denied);
        }
    }

    Ok(())
}
