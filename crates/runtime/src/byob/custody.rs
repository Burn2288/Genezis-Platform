//! DEV14 S1: isolated synthetic-only custody. Private Linux0700/0600 store,
//! HMAC-authenticated scoped metadata; NOT industrial encryption/ledger/provider.
//! Token is never part of common MfaState/read DTO/Debug/audit. No token getter.
//!
//! S4 authenticates current actor and binding.manage/exact intake intent/proof
//! using existing Core BEFORE intake. This producer only binds facts, not rights.
//! Persist safe `receipt.view()` in S2 ByobState and audit in existing UOW; release
//! result only after confirmed commit. S2 stage loads that COMMITTED safe record,
//! resolves/validates sealed receipt, and consumes its ID with binding mutation.
//! Rollback may leave a private unreferenced file, never a published permission.
//! Resource-control evidence is S3's separate producer; getMe identifies only bot.
use crate::{
    identity::{
        session::{SessionPurpose, SessionScopeKind},
        store::{DbUtc, IdentityUnitOfWork},
    },
    mfa::shared::VerifiedActor,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::{fmt, path::PathBuf};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CustodyError {
    InvalidInput,
    Denied,
    Expired,
    NotFound,
    Unavailable,
    StorageUnavailable,
    EntropyUnavailable,
}
pub type CustodyResult<T> = Result<T, CustodyError>;
impl fmt::Display for CustodyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CUSTODY:{self:?}")
    }
}
impl std::error::Error for CustodyError {}

/// Bounded private input only. Rejects real Telegram token formats by profile.
pub struct SyntheticToken {
    bytes: Vec<u8>,
}
impl SyntheticToken {
    pub fn parse(bytes: Vec<u8>) -> CustodyResult<Self> {
        if bytes.len() > 256
            || !bytes.starts_with(b"DEV14_TEST:")
            || !bytes.iter().all(|b| b.is_ascii_graphic())
        {
            return Err(CustodyError::InvalidInput);
        }
        Ok(Self { bytes })
    }
}
impl Drop for SyntheticToken {
    fn drop(&mut self) {
        self.bytes.fill(0);
    }
}
/// Ordinary persisted/result DATA, not a seal or authority. Client selects only ID.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReceiptView {
    pub receipt_id: String,
    pub tenant_id: String,
    pub actor_subject_id: String,
    pub actor_session_id: String,
    pub audience: String,
    pub bot_id: String,
    pub identity_epoch: String,
    pub session_epoch: String,
    pub version: u64,
    pub issued_at: i64,
    pub expires_at: i64,
}
/// No Deserialize/Clone/public constructor; minted only by actual protected store.
pub struct SealedCustodyReceipt {
    view: ReceiptView,
}
impl SealedCustodyReceipt {
    pub fn view(&self) -> &ReceiptView {
        &self.view
    }
    pub fn receipt_id(&self) -> &str {
        &self.view.receipt_id
    }
    pub fn bot_id(&self) -> &str {
        &self.view.bot_id
    }
    pub(crate) fn ensure_current(
        &self,
        actor: &VerifiedActor,
        uow: &IdentityUnitOfWork,
        tenant: &str,
        clock: &DbUtc,
    ) -> CustodyResult<()> {
        current_actor(actor, uow, tenant, clock)?;
        let v = &self.view;
        let epochs = actor.epochs();
        if v.tenant_id != tenant
            || v.actor_subject_id != actor.subject_id()
            || v.actor_session_id != actor.session_id()
            || v.audience != actor.audience()
            || v.identity_epoch != epochs.identity.to_string()
            || v.session_epoch != epochs.session.to_string()
            || v.version != 1
        {
            return Err(CustodyError::Denied);
        }
        if clock.value().timestamp() < v.issued_at || clock.value().timestamp() >= v.expires_at {
            return Err(CustodyError::Expired);
        }
        Ok(())
    }
}
pub struct PrivateCustody {
    root: PathBuf,
    key: [u8; 32],
}
impl Drop for PrivateCustody {
    fn drop(&mut self) {
        self.key.fill(0);
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FixtureBot {
    One,
    Two,
}
struct KnownBot {
    id: &'static str,
    token: Vec<u8>,
}
/// Real bounded fixture credential matching, no Telegram/network calls.
pub struct SyntheticProvider {
    bots: [KnownBot; 2],
}
impl Drop for SyntheticProvider {
    fn drop(&mut self) {
        for bot in &mut self.bots {
            bot.token.fill(0);
        }
    }
}
fn current_actor(
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    tenant: &str,
    clock: &DbUtc,
) -> CustodyResult<()> {
    actor
        .ensure_current(clock.value())
        .map_err(|_| CustodyError::Denied)?;
    if !actor.matches_uow(uow)
        || !uow.matches_binding(clock.binding())
        || actor.purpose() != SessionPurpose::Standard
        || actor.scope_kind() != SessionScopeKind::Tenant
        || actor.tenant_id() != Some(tenant)
    {
        return Err(CustodyError::Denied);
    }
    Ok(())
}
macro_rules! redacted {($($t:ty),+) => {$(impl fmt::Debug for $t {fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result {f.write_str(concat!(stringify!($t),"([REDACTED])"))}})+}}
redacted!(
    SyntheticToken,
    SealedCustodyReceipt,
    PrivateCustody,
    SyntheticProvider
);

// Concrete storage/adapter API being implemented in this file:
// SyntheticProvider::fixture() -> Result<Self>; fixture_input(FixtureBot) -> SyntheticToken.
// PrivateCustody::open(&Path) -> Result<Self> (trusted private server path only).
// intake(input,provider,actor,uow,tenant,&DbUtc,upstream_expiry) -> SealedCustodyReceipt.
// resolve(receipt_id,actor,uow,tenant,&DbUtc) -> SealedCustodyReceipt (signature/current scope).
// secret_is_protected(&SealedCustodyReceipt) -> bool; no decrypt/raw read API to peers.
// Receipt binding facts do NOT prove owner permission or independent resource control.
