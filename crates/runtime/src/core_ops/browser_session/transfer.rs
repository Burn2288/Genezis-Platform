//! The project selector is never a credential. Only an explicit enter command
//! may open a scoped session for an already admitted team member.
use super::*;
use crate::core_ops::{ft_projects, management_ops::{ManagementError, owner_transfer as transfer_op}};
use crate::mfa::shared::VerifiedActor;
use BrowserSessionError as E;

pub(super) fn handles(command: &str) -> bool {
    matches!(command, transfer_op::STAGE | transfer_op::ACCEPT)
}

// An ordinary activation keeps its original assurance route. A second
// project can accept only an existing released binding.
pub(super) fn binding_review(state: &MfaState, command: &str, binding: Option<&str>) -> bool {
    use crate::core_ops::management_ops::byob_transfer;
    command == byob_transfer::COMMAND || (command == "CR-01.binding.activate.v1" &&
        binding.is_some_and(|id| byob_transfer::pending(state, id).is_some()))
}

#[derive(serde::Deserialize)]
#[serde(tag="op", rename_all="snake_case", deny_unknown_fields)]
pub(super) enum Workspace {
    OwnerEnter { project_id: String },
    OwnerOptions { project_id: String },
    OwnerFactors { project_id: String },
    OwnerStatus { project_id: String, approval_id: String, intent_id: String },
    OwnerRevoke { project_id: String, request: Value, phase: RevokePhase },
}

#[derive(serde::Deserialize)]
#[serde(tag="kind", rename_all="snake_case", deny_unknown_fields)]
pub(super) enum RevokePhase {
    Confirm {},
    Prove { challenge_id: String, credential: management_ops::FirstOwnerCredential },
    Apply {},
}

pub(super) fn workspace_command(body: &[u8]) -> Option<Workspace> {
    serde_json::from_slice(body).ok()
}

fn denied() -> E { E::Forbidden("OWNER_TRANSFER_DENIED") }

fn unavailable() -> E { E::Unavailable("OWNER_TRANSFER_STORAGE") }

fn response(result: Result<Value, ManagementError>, corr: &str) -> BrowserHttpOutcome {
    match result {
        Ok(v) => BrowserHttpOutcome::ok(v),
        Err(e) => BrowserHttpOutcome {
            status: e.status, body: e.to_error_envelope(corr), set_cookies: Vec::new(),
        },
    }
}

impl BrowserSessionService {
    // Resolve the independent reviewer from the same policy used by CR-14,
    // never from the requester or from a UI role.
    fn transfer_reviewer(&self, state: &MfaState, tenant: &str, now: i64) -> Result<String, E> {
        let owner = &state.authority.projects.get(tenant).ok_or_else(denied)?.owner_subject_id;
        let authority = self.transfer_review_authority(now)?;
        let selected = authority.policy().eligible_reviewer(owner, now).map_err(|_| denied())?;
        let (_, uid, factor_id) = self.review_deployment_selectors()?;
        let reviewer = &selected.identity_ref;
        let factor = state.factors.factor(&factor_id).ok_or_else(denied)?;
        let team = state.project_team.projects.get(tenant).ok_or_else(denied)?;
        if reviewer != &format!("subj-tg-{uid}") || reviewer == owner ||
            factor.subject != *reviewer || factor.audience != team.audience ||
            factor.status != crate::mfa::factors::FactorStatus::Active ||
            !state.authority.membership(tenant, reviewer).is_some_and(|m|
                m.status == crate::authority::model::Status::Active) {
            return Err(denied());
        }
        Ok(reviewer.clone())
    }

    fn transfer_policy(&self, session: &AuthenticatedBrowserSession)
        -> Result<crate::core_ops::ft_access::FtAccessPolicy, E>
    {
        if self.environment != "pilot" || self.live_management.is_none()
            || session.telegram_user_id.is_none() || session.purpose != "STANDARD"
        { return Err(denied()); }
        self.ft_access_policy()?.ok_or_else(denied)
    }

    pub(super) async fn transfer_subject(&self, session: &AuthenticatedBrowserSession,
        uow: &mut IdentityUnitOfWork, tenant: &str) -> Result<VerifiedActor, E>
    {
        self.transfer_policy(session)?;
        let parent = uow.current_telegram_session(&session.session_id, &session.access_token_hash)
            .await.map_err(|_| denied())?;
        let actor = ft_projects::transfer_actor(uow, &parent, tenant, &self.config.secrets_dir, &self.environment)
            .await.map_err(|_| denied())?;
        if actor.subject_id() != session.subject_id || actor.tenant_id() != Some(tenant)
            || actor.audience() != session.audience_bot_id { return Err(denied()); }
        Ok(actor)
    }

    pub(super) async fn assurance_subject(&self, uow: &mut IdentityUnitOfWork,
        key: &[u8], cookie: &str, transfer_project: Option<&str>) -> Result<VerifiedActor, E> {
        match transfer_project {
            Some(tenant) => {
                let (session, _) = self.authenticate_cookie_in_uow(uow, key, cookie).await?;
                self.transfer_subject(&session, uow, tenant).await
            }
            None => self.actor_from_cookie_in_uow(uow, key, cookie).await,
        }
    }

    pub(super) async fn transfer_workspace(&self, command: Workspace, mut uow: IdentityUnitOfWork,
        key: &[u8], session: &AuthenticatedBrowserSession, corr: &str) -> Result<BrowserHttpOutcome, E>
    {
        let policy = self.transfer_policy(session)?;
        let tenant = match &command {
            Workspace::OwnerEnter { project_id } | Workspace::OwnerOptions { project_id }
            | Workspace::OwnerFactors { project_id } | Workspace::OwnerStatus { project_id, .. }
            | Workspace::OwnerRevoke { project_id, .. } => project_id,
        };
        if !tenant.starts_with("ft-project-") || tenant.len() > 128 { return Err(denied()); }
        let ok = |value: Value| BrowserHttpOutcome::ok(json!({"result":value,"correlation_id":corr}));
        if matches!(command, Workspace::OwnerEnter { .. }) {
            let parent = uow.current_telegram_session(&session.session_id, &session.access_token_hash)
                .await.map_err(|_| denied())?;
            ft_projects::enter_transfer(uow, &parent, tenant, &self.config.secrets_dir, &self.environment)
                .await.map_err(|_| denied())?;
            return Ok(ok(json!({"project_id":tenant})));
        }
        let actor = self.transfer_subject(session, &mut uow, tenant).await?;
        let mut locked = mfa_store::lock_op(&mut uow).await.map_err(|_| unavailable())?;
        let clock = uow.db_utc().await.map_err(|_| unavailable())?;
        if locked.state.platform_restrictions.check_entry(actor.subject_id()).is_err() {
            return Err(denied());
        }
        match &command {
            Workspace::OwnerEnter { .. } => Err(denied()),
            Workspace::OwnerRevoke { request, phase, .. } => {
                use crate::mfa::step_up::{StepUpState, TransferRevoke};
                let now = clock.value().timestamp();
                let id = request.pointer("/input/approval_id").and_then(Value::as_str).ok_or_else(denied)?;
                let row = locked.state.step_up.approvals.get(id).ok_or_else(denied)?;
                if row.intent.action != transfer_op::STAGE
                    || row.approver_subject_id.as_deref() != Some(actor.subject_id())
                    || self.transfer_reviewer(&locked.state, tenant, now)? != actor.subject_id()
                    || request["scope"] != json!({"kind":"TENANT","tenant_id":tenant})
                { return Err(denied()); }
                let handle = self.private_assurance_cookie(&row.intent.actor.subject_id,
                    &row.intent.actor.audience, None, now)?;
                let owner = self.assurance_subject(&mut uow, key, &handle.0, Some(tenant)).await?;
                let authority = self.transfer_review_authority(now)?;
                let (reviewer, trust) = self.bound_review_trust(&mut uow, key, &locked.state,
                    &clock, &owner, Some(tenant), authority).await.map_err(|_| denied())?;
                let receipt = fresh_id("transfer-revoke").map_err(|_| unavailable())?;
                let (op, step) = match phase {
                    RevokePhase::Confirm {} => ("ft.transfer.revoke.confirm.v1", TransferRevoke::Confirm),
                    RevokePhase::Prove { challenge_id, credential } => ("ft.transfer.revoke.prove.v1",
                        TransferRevoke::Prove { challenge_id, credential: credential.as_credential() }),
                    RevokePhase::Apply {} => ("CR-14.assurance.approval.revoke.v1",
                        TransferRevoke::Apply { receipt: &receipt, correlation_id: corr }),
                };
                let result = match StepUpState::transfer_revoke(&mut locked.state, &owner, &reviewer,
                    &actor, &uow, &clock, &trust, request, step) {
                    Ok(result) => result,
                    Err(error) => return Ok(response(Err(error), corr)),
                };
                let (done, _) = mfa_store::write_op(&mut uow, locked, op, receipt, actor.session_id())
                    .await.map_err(|_| unavailable())?;
                uow.commit_mfa(done).await.map_err(|_| unavailable())?;
                Ok(ok(result))
            }
            Workspace::OwnerFactors { .. } => {
                let value = crate::mfa::factors::personal::transfer_factors(
                    &locked.state, &actor, &uow, &clock, tenant).map_err(|_| denied())?;
                uow.rollback().await.map_err(|_| unavailable())?;
                Ok(ok(value))
            }
            Workspace::OwnerStatus { approval_id, intent_id, .. } => {
                let reviewer = self.transfer_reviewer(&locked.state, tenant, clock.value().timestamp())?;
                if locked.state.step_up.approvals.get(approval_id)
                    .and_then(|row| row.approver_subject_id.as_ref()) != Some(&reviewer) {
                    return Err(denied());
                }
                let status = transfer_op::review_status(&locked.state, &actor, &uow, &clock, approval_id, intent_id)
                    .map_err(|_| denied())?;
                uow.rollback().await.map_err(|_| unavailable())?;
                Ok(ok(status))
            }
            Workspace::OwnerOptions { .. } => {
                let reviewer = self.transfer_reviewer(&locked.state, tenant, clock.value().timestamp()).ok();
                let pending = if reviewer.as_deref() == Some(actor.subject_id()) {
                    transfer_op::pending_reviews(&locked.state, &actor, &uow, &clock).map_err(|_| denied())?
                } else { Vec::new() };
                let binding_reviews = if reviewer.as_deref() == Some(actor.subject_id()) {
                    management_ops::byob_transfer::reviews::pending_reviews(&locked.state, &actor, &uow, &clock)
                        .map_err(|_| denied())?
                } else { Vec::new() };
                let revocable = if reviewer.as_deref() == Some(actor.subject_id()) {
                    let (_, _, factor) = self.review_deployment_selectors()?;
                    let mut rows = transfer_op::revocable_reviews(&locked.state, &actor, &uow, &clock)
                        .map_err(|_| denied())?;
                    rows.retain(|value| value["approvalId"].as_str()
                        .and_then(|id| locked.state.step_up.approvals.get(id))
                        .and_then(|a| a.approver_factor_id.as_ref()) == Some(&factor));
                    rows
                } else { Vec::new() };
                let mut grants = uow.read_bound_owner_transfers(locked, &actor, &policy, corr)
                    .await.map_err(|_| denied())?;
                grants.as_array_mut().ok_or_else(denied)?.retain(|grant|
                    reviewer.as_deref().is_some_and(|id| grant["recipient"].as_str() != Some(id)));
                Ok(ok(json!({"project_id":tenant,"actor":actor.subject_id(),"grants":grants,
                    "pending":pending,"revocable":revocable,"binding_reviews":binding_reviews,
                    "review_available":reviewer.is_some()})))
            }
        }
    }

    pub(super) async fn transfer_mutation(&self, cmd: &str, raw: &Value,
        meta: &BrowserRequestMeta, corr: &str) -> Result<BrowserHttpOutcome, E>
    {
        let cookie = meta.session_cookie.as_deref().ok_or(E::Unauthenticated("SESSION_COOKIE_REQUIRED"))?;
        let tenant = raw.pointer("/scope/tenant_id").and_then(Value::as_str).ok_or_else(denied)?;
        if raw["scope"] != json!({"kind":"TENANT","tenant_id":tenant}) { return Err(denied()); }
        let (mut uow, key) = self.open_uow_and_mac_key().await?;
        let (session, _) = self.authenticate_cookie_in_uow(&mut uow, &key, cookie).await?;
        let policy = self.transfer_policy(&session)?;
        let actor = self.transfer_subject(&session, &mut uow, tenant).await?;
        let locked = mfa_store::lock_op(&mut uow).await.map_err(|_| unavailable())?;
        if locked.state.platform_restrictions.check_entry(actor.subject_id()).is_err() {
            return Err(denied());
        }
        let clock = uow.db_utc().await.map_err(|_| unavailable())?;
        if !transfer_op::has_receipt(&locked, &mut uow, &clock, &actor, cmd, raw).map_err(|_| denied())? {
            let reviewer = self.transfer_reviewer(&locked.state, tenant, clock.value().timestamp())?;
            let (_, binding) = transfer_op::parent_bindings(&locked, &mut uow, &clock, &actor, cmd, raw)
                .map_err(|_| denied())?;
            if binding.subject_id != reviewer { return Err(denied()); }
        }
        Ok(response(uow.execute_bound_owner_transfer(locked, &actor, &policy, cmd, raw, corr).await, corr))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_transfer_routes_are_mutations_and_never_accept_a_session_selector() {
        for command in [transfer_op::STAGE, transfer_op::ACCEPT] {
            assert!(is_dev25_contract(command));
            assert!(is_browser_cookie_mutation(command));
        }
        assert!(workspace_command(br#"{"op":"owner_options","project_id":"ft-project-a"}"#).is_some());
        assert!(workspace_command(br#"{"op":"owner_enter","project_id":"ft-project-a","subject":"peer"}"#).is_none());
        assert!(workspace_command(br#"{"op":"owner_revoke","project_id":"ft-project-a","phase":{"kind":"confirm"},"request":{}}"#).is_some());
        assert!(workspace_command(br#"{"op":"owner_revoke","project_id":"ft-project-a","phase":{"kind":"apply","reviewer":"other"},"request":{}}"#).is_none());
    }
}
