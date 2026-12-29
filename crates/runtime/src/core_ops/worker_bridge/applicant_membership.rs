//! Explicit owner read. No Telegram updates, messages, grants or entry transitions.
use super::*;
use crate::core_ops::{ft_access, ft_commands, ft_projects::GroupCheck, onboarding};
const DENY: WorkerBridgeError = WorkerBridgeError::Forbidden("FT_MEMBER_CHECK_DENIED");
const REMOTE: WorkerBridgeError = WorkerBridgeError::Unavailable("FT_MEMBER_CHECK_UNAVAILABLE");

impl DurableWorkerService {
    pub(crate) async fn check_applicant_membership(
        &self, cookie: &str, project: &str, submission: &str, version: u64,
    ) -> Result<(&'static str, i64), WorkerBridgeError> {
        for id in [project, submission] {
            validate_opaque_id(Some(id), "INVALID_APPLICATION")?;
        }
        let WorkerExecutor::Pilot(executor) = &self.executor else { return Err(DENY) };
        self.pilot_ports()?;
        let client = executor.provider_client();
        // Reauthenticate and resolve exactly the same application and bot after I/O.
        let mut observation = None;
        for _ in 0..2 {
            let (mut uow, actor) = self.begin_authenticated_uow(cookie, 0).await?;
            let mut locked = mfa_store::lock(&mut uow, &actor).await.map_err(map_mfa_error)?;
            let clock = uow.db_utc().await.map_err(|_| WorkerBridgeError::Unavailable("DB_CLOCK_FAILED"))?;
            let now = clock.value().timestamp();
            let state = &locked.state;
            if crate::core_ops::ft_projects::is_archived(state,project) { return Err(DENY); }
            let (resource, uid) = onboarding::approved_group_member(
                state, actor.subject_id(), project, submission, version, now,
            ).ok_or(DENY)?;
            let owner = uow.current_telegram_provider_subject(&actor, &clock).await.map_err(|_| DENY)?
                .telegram_user_id(&actor, &uow, &clock).map_err(|_| DENY)?;
            let policy = ft_access::load(&self.config.secrets_dir, "pilot").map_err(|_| DENY)?.ok_or(DENY)?;
            policy.authorize(owner).map_err(|_| DENY)?;
            policy.authorize(uid).map_err(|_| DENY)?;
            let expected = ft_commands::rule_target(state, &actor, &mut uow, &clock, project, &resource)
                .await.map_err(|_| DENY)?;
            let binding = state.byob.bindings.get(&expected.binding_id).ok_or(DENY)?;
            let group = state.byob.resources.records.get(&resource).ok_or(DENY)?;
            let bot = binding.bot_id.parse::<u64>().map_err(|_| DENY)?;
            let chat = group.provider_chat_id.parse::<i64>().map_err(|_| DENY)?;
            if uid == owner || bot == uid || bot == owner || bot == 0 || chat >= 0 { return Err(DENY); }
            let pin = (expected.clone(), uid, bot, chat, group.version, binding.ownership_epoch,
                actor.subject_id().to_owned(), actor.session_id().to_owned(), resource.clone());
            if let Some((prior, at, present)) = observation.take() {
                if prior != pin || !(0..30).contains(&now.saturating_sub(at))
                    || state.ft_projects.group_checks.get(submission).is_some_and(|s| s.checked_at >= at)
                { return Err(DENY); }
                let check = GroupCheck {
                    project: project.to_owned(), resource, binding: binding.id.clone(),
                    epoch: binding.epoch, ownership: binding.ownership_epoch,
                    credential: binding.credential_epoch, version, checked_at: at, present,
                };
                let checks = &mut locked.state.ft_projects.group_checks;
                checks.retain(|_, c| c.checked_at > now.saturating_sub(300));
                checks.insert(submission.to_owned(), check);
                self.persist_live_phase(uow, &actor, locked, "FT.membership.checked.v1").await?;
                return Ok((if present { "PRESENT" } else { "ABSENT" }, at));
            }
            let pending = rotation::prepare_live_credential(
                &self.custody, &state.byob, &state.authority, &actor, &uow, &expected, &clock,
            ).map_err(|_| DENY)?;
            pending.ensure_for(binding, &uow).map_err(|_| DENY)?;
            let (receipt, _) = self.persist_live_phase(uow, &actor, locked, "FT.membership.prepare.v1").await?;
            let present = pending.release(&receipt).map_err(|_| DENY)?.expose(|token| {
                let me = client.get_me(token).ok()?;
                if me["id"].as_u64() != Some(bot) || me["is_bot"] != true { return None; }
                let admin = client.get_chat_member(token, chat, bot).ok()?;
                if admin["status"] != "administrator" || admin["user"]["id"].as_u64() != Some(bot)
                    || admin["user"]["is_bot"] != true { return None; }
                ft_commands::applicant_presence(&client.get_chat_member(token, chat, uid).ok()?, uid)
            }).map_err(|_| DENY)?.ok_or(REMOTE)?;
            observation = Some((pin, now, present));
        }
        Err(DENY)
    }
}
