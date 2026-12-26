//! BYOB custody: isolated fixtures and commit-gated live FUNCTIONAL_TEST input.
//! Existing private Linux0700/0600 store,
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
        store::{DbUtc, IdentityUnitOfWork, UowBinding},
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
/// Private live input. No serde/Clone; never enters ordinary domain records.
pub(crate) struct LiveToken {
    bytes: Vec<u8>,
}
impl LiveToken {
    pub(crate) fn parse(mut bytes: Vec<u8>) -> CustodyResult<Self> {
        let valid = std::str::from_utf8(&bytes).ok().is_some_and(|s| {
            s.split_once(':').is_some_and(|(id, key)| {
                id.parse::<u64>().ok().is_some_and(|v| v > 0)
                    && key.len() >= 20
                    && key.len() <= 128
                    && key
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            })
        });
        if !valid {
            bytes.fill(0);
            return Err(CustodyError::InvalidInput);
        }
        Ok(Self { bytes })
    }
}
impl Drop for LiveToken {
    fn drop(&mut self) {
        self.bytes.fill(0)
    }
}
impl fmt::Debug for LiveToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LiveToken([REDACTED])")
    }
}
/// A token's getMe identity, obtained outside SQL from commit-released intake.
/// Bot identity is NOT proof of owner authority or resource control.
pub(crate) struct LiveIntakeObservation {
    token: LiveToken,
    bot_id: String,
    pin: LiveIntakePin,
}
impl LiveIntakeObservation {
    pub(crate) fn matches_bot(&self, bot: &str) -> bool {
        self.bot_id == bot
    }
}
struct LiveIntakePin {
    expected_bot: Option<String>,
    subject: String,
    session: String,
    tenant: String,
    audience: String,
    expires_at: i64,
}
pub(crate) struct PendingLiveIntake {
    token: LiveToken,
    binding: UowBinding,
    pin: LiveIntakePin,
}
pub(crate) struct CommittedLiveIntake {
    token: LiveToken,
    pin: LiveIntakePin,
}
impl PendingLiveIntake {
    pub(crate) fn release(
        self,
        commit: &crate::postgres::unit_of_work::CommitReceipt,
    ) -> CustodyResult<CommittedLiveIntake> {
        if !self.binding.matches_commit(commit) {
            return Err(CustodyError::Denied);
        }
        Ok(CommittedLiveIntake {
            token: self.token,
            pin: self.pin,
        })
    }
}
impl CommittedLiveIntake {
    pub(crate) fn observe(
        self,
        client: &crate::core_ops::telegram_bot_api::TelegramBotApiClient,
    ) -> CustodyResult<LiveIntakeObservation> {
        let text =
            std::str::from_utf8(&self.token.bytes).map_err(|_| CustodyError::InvalidInput)?;
        let me = client.get_me(text).map_err(|_| CustodyError::Unavailable)?;
        let me = me.get("result").unwrap_or(&me);
        let id = me
            .get("id")
            .and_then(serde_json::Value::as_u64)
            .filter(|v| *v > 0)
            .ok_or(CustodyError::Denied)?;
        if me.get("is_bot").and_then(serde_json::Value::as_bool) != Some(true) {
            return Err(CustodyError::Denied);
        }
        let bot_id = id.to_string();
        if self.pin.expected_bot.as_ref().is_some_and(|bot| bot != &bot_id) {
            return Err(CustodyError::Denied);
        }
        Ok(LiveIntakeObservation {
            token: self.token,
            bot_id,
            pin: self.pin,
        })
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
    functional_runtime: bool,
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
    /// A different synthetic credential for the SAME bot900001.
    OneReplacement,
}
struct KnownBot {
    id: &'static str,
    token: Vec<u8>,
}
/// Real bounded fixture credential matching, no Telegram/network calls.
pub struct SyntheticProvider {
    bots: [KnownBot; 3],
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

use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::Path,
};
type ReceiptMac = Hmac<Sha256>;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredReceipt {
    view: ReceiptView,
    secret_digest: [u8; 32],
    tag: Vec<u8>,
}
fn storage<T>(_: T) -> CustodyError {
    CustodyError::StorageUnavailable
}
fn isolated() -> CustodyResult<()> {
    if cfg!(all(
        feature = "dev07-isolated-harness",
        debug_assertions,
        target_os = "linux"
    )) {
        Ok(())
    } else {
        Err(CustodyError::Unavailable)
    }
}
fn random<const N: usize>() -> CustodyResult<[u8; N]> {
    let mut data = [0u8; N];
    getrandom::getrandom(&mut data).map_err(|_| CustodyError::EntropyUnavailable)?;
    Ok(data)
}
fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}
fn valid_receipt_id(id: &str) -> bool {
    id.strip_prefix("custody-").is_some_and(|suffix| {
        suffix.len() == 32
            && suffix
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}
fn new_file(path: &Path) -> CustodyResult<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
        .open(path)
        .map_err(storage)
}
fn read_private(path: &Path, max: usize) -> CustodyResult<Vec<u8>> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
        .open(path)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                CustodyError::NotFound
            } else {
                storage(e)
            }
        })?;
    let metadata = file.metadata().map_err(storage)?;
    if !metadata.is_file()
        || metadata.permissions().mode() & 0o777 != 0o600
        || metadata.len() > max as u64
    {
        return Err(CustodyError::StorageUnavailable);
    }
    let mut bytes = Vec::new();
    file.take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(storage)?;
    if bytes.len() > max {
        bytes.fill(0);
        return Err(CustodyError::StorageUnavailable);
    }
    Ok(bytes)
}
impl SyntheticProvider {
    /// Finite isolated provider: two bots and a same-bot replacement credential, NOT
    /// Telegram validation. An unknown credential cannot obtain an identity.
    pub fn fixture() -> CustodyResult<Self> {
        isolated()?;
        let token = || -> CustodyResult<Vec<u8>> {
            Ok(format!("DEV14_TEST:{}", hex(&random::<32>()?)).into_bytes())
        };
        Ok(Self {
            bots: [
                KnownBot {
                    id: "900001",
                    token: token()?,
                },
                KnownBot {
                    id: "900002",
                    token: token()?,
                },
                KnownBot {
                    id: "900001",
                    token: token()?,
                },
            ],
        })
    }
    /// Models the private input channel. No printable/serializable credential.
    pub fn fixture_input(&self, bot: FixtureBot) -> SyntheticToken {
        let index = match bot {
            FixtureBot::One => 0,
            FixtureBot::Two => 1,
            FixtureBot::OneReplacement => 2,
        };
        SyntheticToken {
            bytes: self.bots[index].token.clone(),
        }
    }
    fn identify(&self, input: &SyntheticToken) -> CustodyResult<&str> {
        isolated()?;
        let supplied: [u8; 32] = Sha256::digest(&input.bytes).into();
        self.bots
            .iter()
            .find(|bot| <[u8; 32]>::from(Sha256::digest(&bot.token)) == supplied)
            .map(|bot| bot.id)
            .ok_or(CustodyError::Denied)
    }
}
impl PrivateCustody {
    /// Trusted server-configured private path; never supplied by a request.
    /// This functional profile uses OS access protection, not encryption at rest.
    pub fn open(path: &Path) -> CustodyResult<Self> {
        isolated()?;
        Self::open_inner(path, false)
    }
    /// Crate-private functional runtime opener for `core_ops::worker_bridge`
    /// inside `--release genezis-core serve`. Reuses the same private store for
    /// sealed live intake and current active use. Public `open`, synthetic
    /// `intake`, and `SyntheticProvider` retain their isolated fixture boundary.
    #[cfg(target_os = "linux")]
    pub(crate) fn open_core_ops_functional(path: &Path) -> CustodyResult<Self> {
        Self::open_inner(path, true)
    }
    fn open_inner(path: &Path, functional_runtime: bool) -> CustodyResult<Self> {
        if !path.is_absolute() {
            return Err(CustodyError::InvalidInput);
        }
        match fs::symlink_metadata(path) {
            Ok(m)
                if m.is_dir()
                    && !m.file_type().is_symlink()
                    && m.permissions().mode() & 0o777 == 0o700 => {}
            Ok(_) => return Err(CustodyError::StorageUnavailable),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                DirBuilder::new()
                    .mode(0o700)
                    .create(path)
                    .map_err(storage)?;
            }
            Err(e) => return Err(storage(e)),
        }
        let key_path = path.join("receipt-key");
        let mut key = [0u8; 32];
        match new_file(&key_path) {
            Ok(mut file) => {
                key = random()?;
                file.write_all(&key).map_err(storage)?;
                file.sync_all().map_err(storage)?;
            }
            Err(_) => {
                let mut data = read_private(&key_path, 32)?;
                if data.len() != 32 {
                    data.fill(0);
                    return Err(CustodyError::StorageUnavailable);
                }
                key.copy_from_slice(&data);
                data.fill(0);
            }
        }
        Ok(Self {
            root: path.into(),
            key,
            functional_runtime,
        })
    }
    /// S4 supplies a CURRENT actor/DB clock and actual upstream proof expiry, and
    /// authorizes owner/binding.manage separately before entering this method.
    pub(crate) fn intake(
        &self,
        input: SyntheticToken,
        provider: &SyntheticProvider,
        actor: &VerifiedActor,
        uow: &IdentityUnitOfWork,
        tenant: &str,
        clock: &DbUtc,
        upstream_expires_at: DateTime<Utc>,
    ) -> CustodyResult<SealedCustodyReceipt> {
        isolated()?;
        current_actor(actor, uow, tenant, clock)?;
        let bot_id = provider.identify(&input)?.to_owned();
        let now = clock.value();
        let expires_at = (now + chrono::Duration::seconds(300))
            .min(actor.not_after())
            .min(upstream_expires_at)
            .timestamp();
        if expires_at <= now.timestamp() {
            return Err(CustodyError::Expired);
        }
        let epochs = actor.epochs();
        let view = ReceiptView {
            receipt_id: format!("custody-{}", hex(&random::<16>()?)),
            tenant_id: tenant.into(),
            actor_subject_id: actor.subject_id().into(),
            actor_session_id: actor.session_id().into(),
            audience: actor.audience().into(),
            bot_id,
            identity_epoch: epochs.identity.to_string(),
            session_epoch: epochs.session.to_string(),
            version: 1,
            issued_at: now.timestamp(),
            expires_at,
        };
        self.store(input, view)
    }
    pub(crate) fn prepare_live_intake(
        &self,
        input: LiveToken,
        actor: &VerifiedActor,
        uow: &IdentityUnitOfWork,
        tenant: &str,
        clock: &DbUtc,
    ) -> CustodyResult<PendingLiveIntake> {
        if !self.functional_runtime {
            return Err(CustodyError::Unavailable);
        }
        current_actor(actor, uow, tenant, clock)?;
        Ok(PendingLiveIntake {
            token: input,
            binding: uow.binding(),
            pin: LiveIntakePin {
                expected_bot: None,
                subject: actor.subject_id().into(),
                session: actor.session_id().into(),
                tenant: tenant.into(),
                audience: actor.audience().into(),
                expires_at: (clock.value().timestamp() + 300).min(actor.not_after().timestamp()),
            },
        })
    }
    pub(crate) fn store_live_observation(
        &self,
        observation: LiveIntakeObservation,
        actor: &VerifiedActor,
        uow: &IdentityUnitOfWork,
        tenant: &str,
        clock: &DbUtc,
    ) -> CustodyResult<SealedCustodyReceipt> {
        current_actor(actor, uow, tenant, clock)?;
        if observation.pin.subject != actor.subject_id()
            || observation.pin.session != actor.session_id()
            || observation.pin.tenant != tenant
            || observation.pin.audience != actor.audience()
            || clock.value().timestamp() >= observation.pin.expires_at
        {
            return Err(CustodyError::Denied);
        }
        let epochs = actor.epochs();
        let now = clock.value();
        let view = ReceiptView {
            receipt_id: format!("custody-{}", hex(&random::<16>()?)),
            tenant_id: tenant.into(),
            actor_subject_id: actor.subject_id().into(),
            actor_session_id: actor.session_id().into(),
            audience: actor.audience().into(),
            bot_id: observation.bot_id,
            identity_epoch: epochs.identity.to_string(),
            session_epoch: epochs.session.to_string(),
            version: 1,
            issued_at: now.timestamp(),
            expires_at: (now + chrono::Duration::seconds(300))
                .min(actor.not_after())
                .timestamp(),
        };
        self.store_bytes(&observation.token.bytes, view)
    }
    /// An expired receipt identifies the original input only. A fresh committed
    /// getMe must still confirm the staged bot before a receipt can be issued.
    pub(crate) fn prepare_staged_recheck(
        &self,
        binding: &super::model::BotBinding,
        actor: &VerifiedActor,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> CustodyResult<PendingLiveIntake> {
        let tenant = &binding.project_id;
        current_actor(actor, uow, tenant, clock)?;
        if !self.functional_runtime
            || binding.status != super::model::BindingStatus::Staged
            || binding.activated_at.is_some()
            || binding.staged_by != actor.subject_id()
            || binding.audience != actor.audience()
        {
            return Err(CustodyError::Denied);
        }
        let (receipt, digest) = self.load_with_digest(&binding.custody_receipt_id)?;
        let view = receipt.view();
        // The original session may have ended. This is a new intake under
        // the current verified owner and pinned device, never redemption
        // of an expired receipt. A repeated intake can postdate staging.
        if view.bot_id != binding.bot_id
            || view.tenant_id != *tenant
            || view.actor_subject_id != actor.subject_id()
            || view.audience != actor.audience()
            || view.identity_epoch != actor.epochs().identity.to_string()
            || view.version != 1 || view.issued_at >= view.expires_at
            || (binding.version == 1 && binding.created_at < view.issued_at)
            || binding.created_at >= view.expires_at
            || clock.value().timestamp() < view.expires_at
        {
            return Err(CustodyError::Denied);
        }
        let path = self.root.join(format!("{}.token", binding.custody_receipt_id));
        let token = LiveToken::parse(read_private(&path, 256)?)?;
        if <[u8; 32]>::from(Sha256::digest(&token.bytes)) != digest
            || token.bytes.split(|b| *b == b':').next() != Some(binding.bot_id.as_bytes())
        {
            return Err(CustodyError::Denied);
        }
        let mut pending = self.prepare_live_intake(token, actor, uow, tenant, clock)?;
        pending.pin.expected_bot = Some(binding.bot_id.clone());
        Ok(pending)
    }
    pub(crate) fn prepare_live_candidate(
        &self,
        binding: &super::model::BotBinding,
        actor: &VerifiedActor,
        uow: &IdentityUnitOfWork,
        clock: &DbUtc,
    ) -> CustodyResult<super::resources::PendingLiveCredential> {
        let receipt = self.resolve(
            &binding.custody_receipt_id,
            actor,
            uow,
            &binding.project_id,
            clock,
        )?;
        if receipt.bot_id() != binding.bot_id || receipt.view().audience != binding.audience {
            return Err(CustodyError::Denied);
        }
        self.export_live(binding, uow)
    }
    fn export_live(
        &self,
        binding: &super::model::BotBinding,
        uow: &IdentityUnitOfWork,
    ) -> CustodyResult<super::resources::PendingLiveCredential> {
        let bytes = read_private(
            &self
                .root
                .join(format!("{}.token", binding.custody_receipt_id)),
            256,
        )?;
        let token = LiveToken::parse(bytes)?;
        super::resources::PendingLiveCredential::from_custody(token.bytes.clone(), binding, uow)
            .map_err(|_| CustodyError::Denied)
    }
    pub(super) fn prepare_current_live(
        &self,
        permit: &super::rotation::ActiveCredentialPermit<'_>,
        uow: &IdentityUnitOfWork,
    ) -> CustodyResult<super::resources::PendingLiveCredential> {
        let binding = permit.binding();
        let receipt = self.load(&binding.custody_receipt_id)?;
        if receipt.view() != permit.receipt_view() {
            return Err(CustodyError::Denied);
        }
        self.export_live(binding, uow)
    }
    fn authenticated_bytes(view: &ReceiptView, digest: &[u8; 32]) -> CustodyResult<Vec<u8>> {
        serde_json::to_vec(&("DEV14_PRIVATE_RECEIPT_V1", view, digest)).map_err(storage)
    }
    fn store(
        &self,
        input: SyntheticToken,
        view: ReceiptView,
    ) -> CustodyResult<SealedCustodyReceipt> {
        self.store_bytes(&input.bytes, view)
    }
    fn store_bytes(&self, input: &[u8], view: ReceiptView) -> CustodyResult<SealedCustodyReceipt> {
        if !valid_receipt_id(&view.receipt_id) {
            return Err(CustodyError::InvalidInput);
        }
        let secret_digest: [u8; 32] = Sha256::digest(input).into();
        let mut mac = ReceiptMac::new_from_slice(&self.key).map_err(storage)?;
        mac.update(&Self::authenticated_bytes(&view, &secret_digest)?);
        let record = StoredReceipt {
            view: view.clone(),
            secret_digest,
            tag: mac.finalize().into_bytes().to_vec(),
        };
        let token_path = self.root.join(format!("{}.token", view.receipt_id));
        let receipt_path = self.root.join(format!("{}.receipt", view.receipt_id));
        let mut token = new_file(&token_path)?;
        let write = (|| -> CustodyResult<()> {
            token.write_all(input).map_err(storage)?;
            token.sync_all().map_err(storage)?;
            let data = serde_json::to_vec(&record).map_err(storage)?;
            let mut file = new_file(&receipt_path)?;
            file.write_all(&data).map_err(storage)?;
            file.sync_all().map_err(storage)?;
            Ok(())
        })();
        if let Err(error) = write {
            let _ = fs::remove_file(token_path);
            let _ = fs::remove_file(receipt_path);
            return Err(error);
        }
        Ok(SealedCustodyReceipt { view })
    }
    fn load(&self, receipt_id: &str) -> CustodyResult<SealedCustodyReceipt> {
        self.load_with_digest(receipt_id).map(|(receipt, _)| receipt)
    }
    fn load_with_digest(&self, receipt_id: &str) -> CustodyResult<(SealedCustodyReceipt, [u8; 32])> {
        if !self.functional_runtime {
            isolated()?;
        }
        if !valid_receipt_id(receipt_id) {
            return Err(CustodyError::InvalidInput);
        }
        let bytes = read_private(&self.root.join(format!("{receipt_id}.receipt")), 4096)?;
        let record: StoredReceipt = serde_json::from_slice(&bytes).map_err(storage)?;
        if record.view.receipt_id != receipt_id || record.view.version != 1 {
            return Err(CustodyError::Denied);
        }
        let mut mac = ReceiptMac::new_from_slice(&self.key).map_err(storage)?;
        mac.update(&Self::authenticated_bytes(
            &record.view,
            &record.secret_digest,
        )?);
        mac.verify_slice(&record.tag)
            .map_err(|_| CustodyError::Denied)?;
        let mut input = read_private(&self.root.join(format!("{receipt_id}.token")), 256)?;
        let format_valid = if input.starts_with(b"DEV14_TEST:") {
            SyntheticToken::parse(input.clone()).is_ok()
        } else {
            LiveToken::parse(input.clone()).is_ok()
        };
        let matches =
            format_valid && <[u8; 32]>::from(Sha256::digest(&input)) == record.secret_digest;
        input.fill(0);
        if !matches {
            return Err(CustodyError::Denied);
        }
        Ok((SealedCustodyReceipt { view: record.view }, record.secret_digest))
    }
    /// A client ID is a locator only. Metadata/MAC/body integrity and actual
    /// current actor/UOW/tenant/audience/epoch/expiry are checked on each resolve.
    pub(crate) fn resolve(
        &self,
        receipt_id: &str,
        actor: &VerifiedActor,
        uow: &IdentityUnitOfWork,
        tenant: &str,
        clock: &DbUtc,
    ) -> CustodyResult<SealedCustodyReceipt> {
        current_actor(actor, uow, tenant, clock)?;
        let receipt = self.load(receipt_id)?;
        receipt.ensure_current(actor, uow, tenant, clock)?;
        Ok(receipt)
    }
    pub fn secret_is_protected(&self, receipt: &SealedCustodyReceipt) -> bool {
        let directory = fs::symlink_metadata(&self.root).is_ok_and(|m| {
            m.is_dir() && !m.file_type().is_symlink() && m.permissions().mode() & 0o777 == 0o700
        });
        directory
            && ["token", "receipt"].iter().all(|suffix| {
                fs::symlink_metadata(self.root.join(format!("{}.{suffix}", receipt.receipt_id())))
                    .is_ok_and(|m| {
                        m.is_file()
                            && !m.file_type().is_symlink()
                            && m.permissions().mode() & 0o777 == 0o600
                    })
            })
    }
}

#[cfg(all(
    test,
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
mod tests {
    use super::*;
    fn root() -> PathBuf {
        std::env::temp_dir().join(format!("dev14-custody-{}", hex(&random::<16>().unwrap())))
    }
    fn view() -> ReceiptView {
        ReceiptView {
            receipt_id: format!("custody-{}", hex(&random::<16>().unwrap())),
            tenant_id: "tenant".into(),
            actor_subject_id: "actor".into(),
            actor_session_id: "session".into(),
            audience: "audience".into(),
            bot_id: "900001".into(),
            identity_epoch: "1e0".into(),
            session_epoch: "1e0".into(),
            version: 1,
            issued_at: 100,
            expires_at: 400,
        }
    }
    #[test]
    fn live_private_store_accepts_only_live_format_and_authenticates_secret_bytes() {
        let path = root();
        let vault = PrivateCustody::open_core_ops_functional(&path).unwrap();
        let token = LiveToken::parse(b"900001:isolated_mock_credential_123456".to_vec()).unwrap();
        assert_eq!(format!("{token:?}"), "LiveToken([REDACTED])");
        assert!(LiveToken::parse(b"DEV14_TEST:not_live".to_vec()).is_err());
        assert!(LiveToken::parse(b"0:isolated_mock_credential_123456".to_vec()).is_err());
        let receipt = vault.store_bytes(&token.bytes, view()).unwrap();
        let loaded = vault.load(receipt.receipt_id()).unwrap();
        assert_eq!(loaded.view(), receipt.view());
        assert!(
            !serde_json::to_string(loaded.view())
                .unwrap()
                .contains("isolated_mock")
        );
        fs::write(
            path.join(format!("{}.token", receipt.receipt_id())),
            b"900001:modified_mock_credential_123456",
        )
        .unwrap();
        assert!(vault.load(receipt.receipt_id()).is_err());
    }

    #[test]
    fn protected_secret_survives_reopen_without_entering_safe_result() {
        let path = root();
        let provider = SyntheticProvider::fixture().unwrap();
        let token = provider.fixture_input(FixtureBot::One);
        let mut expected = token.bytes.clone();
        let vault = PrivateCustody::open(&path).unwrap();
        let receipt = vault.store(token, view()).unwrap();
        assert!(vault.secret_is_protected(&receipt));
        let result = serde_json::to_string(receipt.view()).unwrap();
        assert!(
            !result
                .as_bytes()
                .windows(expected.len())
                .any(|part| part == expected)
        );
        let debug = format!("{vault:?} {receipt:?} {provider:?}");
        assert!(
            !debug
                .as_bytes()
                .windows(expected.len())
                .any(|part| part == expected)
        );
        let mut stored =
            read_private(&path.join(format!("{}.token", receipt.receipt_id())), 256).unwrap();
        assert!(stored == expected);
        stored.fill(0);
        expected.fill(0);
        drop(vault);
        let reopened = PrivateCustody::open(&path).unwrap();
        assert_eq!(
            reopened.load(receipt.receipt_id()).unwrap().view(),
            receipt.view()
        );
        drop(reopened);
        fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn modified_receipt_cannot_be_restored_as_sealed() {
        let path = root();
        let vault = PrivateCustody::open(&path).unwrap();
        let provider = SyntheticProvider::fixture().unwrap();
        let receipt = vault
            .store(provider.fixture_input(FixtureBot::One), view())
            .unwrap();
        let file = path.join(format!("{}.receipt", receipt.receipt_id()));
        let mut record: StoredReceipt =
            serde_json::from_slice(&read_private(&file, 4096).unwrap()).unwrap();
        record.view.tenant_id = "other-tenant".into();
        fs::write(&file, serde_json::to_vec(&record).unwrap()).unwrap();
        assert_eq!(
            vault.load(receipt.receipt_id()).unwrap_err(),
            CustodyError::Denied
        );
        drop(vault);
        fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn synthetic_identity_requires_actual_fixture_credential() {
        let provider = SyntheticProvider::fixture().unwrap();
        let token = provider.fixture_input(FixtureBot::One);
        assert_eq!(provider.identify(&token).unwrap(), "900001");
        let unknown =
            SyntheticToken::parse(b"DEV14_TEST:not-the-fixture-credential".to_vec()).unwrap();
        assert_eq!(provider.identify(&unknown), Err(CustodyError::Denied));
        assert!(SyntheticToken::parse(b"not-a-synthetic-token".to_vec()).is_err());
        assert!(SyntheticToken::parse(vec![b'x'; 257]).is_err());
        assert_eq!(format!("{token:?}"), "SyntheticToken([REDACTED])");
    }
}

// DEV15: raw candidate resolve above is historical custody validation only.
// It does not authorize an ACTIVE credential. Use rotation::resolve_active with
// current global ByobState/current authority/actual actor/UOW and exact expected
// reference + binding/credential epochs. No remote Telegram revocation is claimed.

impl PrivateCustody {
    /// No public arbitrary-expiry waiver. This can only receive the private
    /// permit from rotation's complete CURRENT ACTIVE owner/reference/epoch gate.
    pub(super) fn use_current_active(
        &self,
        permit: &super::rotation::ActiveCredentialPermit<'_>,
    ) -> CustodyResult<super::rotation::ActiveCredentialView> {
        let binding = permit.binding();
        let receipt = self.load(&binding.custody_receipt_id)?;
        if receipt.view() != permit.receipt_view() {
            return Err(CustodyError::Denied);
        }
        Ok(super::rotation::ActiveCredentialView {
            binding_id: binding.id.clone(),
            project_id: binding.project_id.clone(),
            bot_id: binding.bot_id.clone(),
            custody_receipt_id: binding.custody_receipt_id.clone(),
            binding_epoch: binding.epoch,
            credential_epoch: binding.credential_epoch,
            synthetic_use: super::rotation::SyntheticUseSignal::ProtectedLocalCredentialVerified,
        })
    }
}

#[cfg(all(
    test,
    feature = "dev07-isolated-harness",
    debug_assertions,
    target_os = "linux"
))]
mod replacement_tests {
    use super::*;
    #[test]
    fn replacement_is_distinct_credential_of_same_bot_not_second_bot() {
        let provider = SyntheticProvider::fixture().unwrap();
        let old = provider.fixture_input(FixtureBot::One);
        let new = provider.fixture_input(FixtureBot::OneReplacement);
        let other = provider.fixture_input(FixtureBot::Two);
        assert!(old.bytes != new.bytes);
        assert_eq!(
            provider.identify(&old).unwrap(),
            provider.identify(&new).unwrap()
        );
        assert_ne!(
            provider.identify(&new).unwrap(),
            provider.identify(&other).unwrap()
        );
        assert_eq!(format!("{new:?}"), "SyntheticToken([REDACTED])");
    }
}
