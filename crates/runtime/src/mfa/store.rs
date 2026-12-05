//! Fixed aggregate storage under the accepted transaction kernel. No new pool.
use super::{
    MfaState,
    shared::{MfaError, MfaResult, VerifiedActor},
};
use crate::{
    identity::store::IdentityUnitOfWork,
    postgres::unit_of_work::{CompletionObligation, TransactionBinding, TransactionError},
};

pub(crate) struct LockedMfa {
    pub(crate) state: MfaState,
    pub(crate) version: i64,
    binding: TransactionBinding,
    obligation: CompletionObligation,
}
impl LockedMfa {
    pub(crate) fn matches_uow(&self,uow:&mut IdentityUnitOfWork)->bool {uow.mfa_kernel().matches_binding(&self.binding)}
}
pub(crate) struct MfaCompletion {
    binding: TransactionBinding,
}
impl MfaCompletion {
    pub(crate) fn binding(&self) -> &TransactionBinding {
        &self.binding
    }
}
fn storage(_: TransactionError) -> MfaError {
    MfaError::StorageUnavailable
}

pub(crate) async fn lock(
    uow: &mut IdentityUnitOfWork,
    actor: &VerifiedActor,
) -> MfaResult<LockedMfa> {
    if !actor.matches_uow(uow) {
        return Err(MfaError::Denied);
    }
    let initial =
        serde_json::to_string(&MfaState::default()).map_err(|_| MfaError::StorageUnavailable)?;
    let kernel = uow.mfa_kernel();
    let obligation = kernel.register_obligation().map_err(storage)?;
    let (version, text) = kernel.run(move |conn| Box::pin(async move {
        sqlx::query("INSERT INTO dev11_mfa.state(id,version,payload) VALUES ('isolated-functional',1,$1::jsonb) ON CONFLICT DO NOTHING").bind(initial).execute(&mut *conn).await?;
        sqlx::query_as::<_,(i64,String)>("SELECT version,payload::text FROM dev11_mfa.state WHERE id='isolated-functional' FOR UPDATE").fetch_one(conn).await
    })).await.map_err(storage)?;
    let state = serde_json::from_str(&text).map_err(|_| MfaError::StorageUnavailable)?;
    Ok(LockedMfa {
        state,
        version,
        binding: kernel.binding(),
        obligation,
    })
}

/// Call only after peer checks/mutation. State/proof/counter/revocations/audit commit together.
pub(crate) async fn write(
    uow: &mut IdentityUnitOfWork,
    actor: &VerifiedActor,
    locked: LockedMfa,
    operation: &'static str,
    receipt: String,
) -> MfaResult<(MfaCompletion, String)> {
    if !actor.matches_uow(uow) || !uow.mfa_kernel().matches_binding(&locked.binding) {
        return Err(MfaError::Denied);
    }
    let now = uow.db_utc().await.map_err(storage)?;
    actor.ensure_current(now.value())?;
    let text = serde_json::to_string(&locked.state).map_err(|_| MfaError::StorageUnavailable)?;
    let saved = receipt.clone();
    let session = actor.session_id().to_owned();
    let old = locked.version;
    let next = old.checked_add(1).ok_or(MfaError::Conflict)?;
    let affected=uow.mfa_kernel().run(move|conn|Box::pin(async move {
        let n=sqlx::query("UPDATE dev11_mfa.state SET payload=$1::jsonb,version=$2 WHERE id='isolated-functional' AND version=$3").bind(text).bind(next).bind(old).execute(&mut *conn).await?.rows_affected();
        if n==1 { sqlx::query("INSERT INTO dev11_mfa.audit(receipt_id,state_version,operation,actor_session) VALUES($1,$2,$3,$4)").bind(saved).bind(next).bind(operation).bind(session).execute(conn).await?; }
        Ok(n)
    })).await.map_err(storage)?;
    if affected != 1 {
        uow.fail(crate::postgres::unit_of_work::TransactionErrorKind::VersionConflict);
        return Err(MfaError::Conflict);
    }
    uow.mfa_kernel()
        .resolve_obligation(locked.obligation)
        .map_err(storage)?;
    Ok((
        MfaCompletion {
            binding: locked.binding,
        },
        receipt,
    ))
}

#[cfg_attr(
    not(all(feature = "dev07-isolated-harness", debug_assertions)),
    allow(dead_code)
)]
pub(crate) async fn lock_op(uow: &mut IdentityUnitOfWork) -> MfaResult<LockedMfa> {
    let initial =
        serde_json::to_string(&MfaState::default()).map_err(|_| MfaError::StorageUnavailable)?;
    let kernel = uow.mfa_kernel();
    let obligation = kernel.register_obligation().map_err(storage)?;
    let (version, text) = kernel.run(move |conn| Box::pin(async move {
        sqlx::query("INSERT INTO dev11_mfa.state(id,version,payload) VALUES ('isolated-functional',1,$1::jsonb) ON CONFLICT DO NOTHING").bind(initial).execute(&mut *conn).await?;
        sqlx::query_as::<_,(i64,String)>("SELECT version,payload::text FROM dev11_mfa.state WHERE id='isolated-functional' FOR UPDATE").fetch_one(conn).await
    })).await.map_err(storage)?;
    let state = serde_json::from_str(&text).map_err(|_| MfaError::StorageUnavailable)?;
    Ok(LockedMfa {
        state,
        version,
        binding: kernel.binding(),
        obligation,
    })
}

#[cfg_attr(
    not(all(feature = "dev07-isolated-harness", debug_assertions)),
    allow(dead_code)
)]
pub(crate) async fn write_op(
    uow: &mut IdentityUnitOfWork,
    locked: LockedMfa,
    operation: &'static str,
    receipt: String,
    actor_session: &str,
) -> MfaResult<(MfaCompletion, String)> {
    if !uow.mfa_kernel().matches_binding(&locked.binding) || actor_session.is_empty() {
        return Err(MfaError::Denied);
    }
    let text = serde_json::to_string(&locked.state).map_err(|_| MfaError::StorageUnavailable)?;
    let saved = receipt.clone();
    let session = actor_session.to_owned();
    let old = locked.version;
    let next = old.checked_add(1).ok_or(MfaError::Conflict)?;
    let affected = uow.mfa_kernel().run(move |conn| Box::pin(async move {
        let n = sqlx::query("UPDATE dev11_mfa.state SET payload=$1::jsonb,version=$2 WHERE id='isolated-functional' AND version=$3").bind(text).bind(next).bind(old).execute(&mut *conn).await?.rows_affected();
        if n == 1 {
            sqlx::query("INSERT INTO dev11_mfa.audit(receipt_id,state_version,operation,actor_session) VALUES($1,$2,$3,$4)").bind(saved).bind(next).bind(operation).bind(session).execute(conn).await?;
        }
        Ok(n)
    })).await.map_err(storage)?;
    if affected != 1 {
        uow.fail(crate::postgres::unit_of_work::TransactionErrorKind::VersionConflict);
        return Err(MfaError::Conflict);
    }
    uow.mfa_kernel()
        .resolve_obligation(locked.obligation)
        .map_err(storage)?;
    Ok((
        MfaCompletion {
            binding: locked.binding,
        },
        receipt,
    ))
}

/// All actual old DEV10 sessions for the recovery target are revoked BEFORE replacement admission.
pub(crate) async fn revoke_sessions(
    uow: &mut IdentityUnitOfWork,
    subject: &str,
    audience: &str,
) -> MfaResult<u64> {
    let subject = subject.to_owned();
    let audience = audience.to_owned();
    uow.mfa_kernel().run(move|conn|Box::pin(async move {
        sqlx::query("UPDATE dev10_identity.session SET state='REVOKED',version=version+1,session_epoch=session_epoch+1,updated_at=clock_timestamp() WHERE subject_id=$1 AND audience=$2 AND state <> 'REVOKED'").bind(subject).bind(audience).execute(conn).await.map(|r|r.rows_affected())
    })).await.map_err(storage)
}
