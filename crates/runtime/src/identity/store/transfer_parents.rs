//! FT owner transfer only. Neither a login nor a general session lookup.
//! Peer actors never leave this module except into the fixed transfer handler.
use super::{
    AuthorityClass, CurrentTelegramSession, IdentityUnitOfWork, SessionPurpose, SessionRecord,
    SessionScopeKind, StoredSessionState, opaque,
};
use crate::{
    core_ops::{
        browser_session::platform_settings,
        ft_access::FtAccessPolicy,
        ft_projects,
        management_ops::{ManagementError, owner_transfer},
    },
    mfa::{
        shared::VerifiedActor,
        step_up::{ActorBinding, IntentScope},
        store::LockedMfa,
    },
};
use serde_json::Value;

type Checked<T> = Result<T, ManagementError>;

fn denied() -> ManagementError {
    ManagementError::forbidden("OWNER_TRANSFER_DENIED")
}

// Both navigation maps are keyed by parent. Only inspect the locked
// server projection. Reject duplicate children even across different projects.
fn parent_link<'a>(
    nav: &'a Value,
    child: &str,
    subject: &str,
    tenant: &str,
    now: i64,
) -> Option<(&'a str, i64)> {
    if !opaque(child) || !opaque(subject) || !tenant.starts_with("ft-project-") {
        return None;
    }
    let mut found = None;
    for registry in ["sessions", "transfer_sessions"] {
        // Empty maps may be omitted by Navigation serialization.
        let Some(entries) = nav.get(registry) else {
            continue;
        };
        for (id, row) in entries.as_object()? {
            if row.get("id")?.as_str()? != child {
                continue;
            }
            // Do not filter by tenant or subject before detecting duplicates.
            if found.is_some() {
                return None;
            }
            found = Some((registry, id.as_str(), row));
        }
    }
    let (registry, id, row) = found?;
    let expires = row.get("expires")?.as_i64()?;
    if !opaque(id) || id == child || row.get("project")?.as_str()? != tenant || expires <= now {
        return None;
    }
    if registry == "transfer_sessions" {
        if row.get("subject")?.as_str()? != subject {
            return None;
        }
    } else if nav.get("owners")?.get(subject)?.get("selected")?.as_str()? != tenant {
        return None;
    }
    Some((id, expires))
}

fn same_lineage(parent: &SessionRecord, child: &SessionRecord, expires: i64) -> bool {
    child.created_at >= parent.created_at
        && child.expires_at == parent.expires_at
        && child.expires_at.timestamp() == expires
        && child.hard_expires_at == parent.hard_expires_at
        && child.authority_class == parent.authority_class
        && child.audience_source_kind == parent.audience_source_kind
        && child.credential_hash_key_version == parent.credential_hash_key_version
        && child.inactivity_seconds == parent.inactivity_seconds
}

impl IdentityUnitOfWork {
    /// Only for bindings from parent_bindings or workspace_parents in this UOW.
    /// No cookie, token hash, client session ID, refresh, or session creation.
    async fn transfer_peer(
        &mut self,
        locked: &LockedMfa,
        binding: &ActorBinding,
        tenant: &str,
        nav: &Value,
        policy: &FtAccessPolicy,
    ) -> Checked<VerifiedActor> {
        let now = self.db_utc().await.map_err(|_| denied())?.value();
        if !matches!(&binding.scope, IntentScope::Tenant {tenant_id} if tenant_id == tenant)
            || locked
                .state
                .platform_restrictions
                .check_entry(&binding.subject_id)
                .is_err()
        {
            return Err(denied());
        }
        let (id, expires) = parent_link(
            nav,
            &binding.session_id,
            &binding.subject_id,
            tenant,
            now.timestamp(),
        )
        .ok_or_else(denied)?;
        let rows = self
            .lock_session(id)
            .await
            .map_err(|_| denied())?
            .ok_or_else(denied)?;
        let (record, configured_owner, claimed_owner) = self
            .telegram_admission_rows(&rows)
            .await
            .map_err(|_| denied())?;
        if record.id.as_str() != id
            || record.subject_id.as_str() != binding.subject_id
            || record.audience != binding.audience
            || configured_owner != policy.owner_id()
            || record.scope_kind != SessionScopeKind::GlobalOwner
            || record.global_owner_id.as_ref() != Some(&record.subject_id)
            || record.tenant_id.is_some()
            || record.bootstrap_nomination_id.is_some()
            || record.state != StoredSessionState::Active
            || record.purpose != SessionPurpose::Standard
            || !matches!(
                record.authority_class,
                AuthorityClass::Member | AuthorityClass::Privileged
            )
        {
            return Err(denied());
        }
        let parent = CurrentTelegramSession {
            binding: self.binding(),
            record,
            configured_owner,
            claimed_owner,
        };
        // Reuse the sealed path: lock child, compare epochs and audience,
        // require its receipt + audit, then AuthenticatedSession -> VerifiedActor.
        let (peer, child) = self
            .verified_ft_child(&parent, tenant, &binding.session_id)
            .await
            .map_err(|_| denied())?;
        if !same_lineage(parent.record(), &child, expires)
            || &ActorBinding::from_actor(&peer).map_err(|_| denied())? != binding
        {
            return Err(denied());
        }
        let clock = self.db_utc().await.map_err(|_| denied())?;
        let provider = self
            .current_telegram_provider_subject(&peer, &clock)
            .await
            .map_err(|_| denied())?;
        let uid = provider
            .telegram_user_id(&peer, self, &clock)
            .map_err(|_| denied())?;
        if peer.subject_id() != format!("subj-tg-{uid}") {
            return Err(denied());
        }
        platform_settings::admit_session(self, policy, uid)
            .await
            .map_err(|_| denied())?;
        let clock = self.db_utc().await.map_err(|_| denied())?;
        parent.ensure_uow(self, &clock).map_err(|_| denied())?;
        peer.ensure_current(clock.value()).map_err(|_| denied())?;
        Ok(peer)
    }

    // The workspace needs the same peers as a fresh acceptance. Only STAGE
    // already has the source as its authenticated caller.
    async fn transfer_parties(
        &mut self,
        locked: &LockedMfa,
        actor: &VerifiedActor,
        policy: &FtAccessPolicy,
        cmd: &str,
        source: &ActorBinding,
        reviewer: &ActorBinding,
    ) -> Checked<(Option<VerifiedActor>, VerifiedActor)> {
        let tenant = actor.tenant_id().ok_or_else(denied)?;
        if source.subject_id == reviewer.subject_id
            || reviewer.subject_id == actor.subject_id()
            || source.audience != actor.audience()
            || reviewer.audience != actor.audience()
            || (cmd == owner_transfer::STAGE) != (source.subject_id == actor.subject_id())
        {
            return Err(denied());
        }
        ft_projects::verify_personal(
            &locked.state,
            &source.subject_id,
            tenant,
            actor.audience(),
            self.db_utc()
                .await
                .map_err(|_| denied())?
                .value()
                .timestamp(),
        )
        .map_err(|_| denied())?;
        // Navigation's reverse index is private to ft_projects. Use its stored
        // representation without accepting any externally supplied projection.
        let nav = serde_json::to_value(&locked.state.ft_projects).map_err(|_| denied())?;
        let owner = if cmd == owner_transfer::ACCEPT {
            Some(
                self.transfer_peer(locked, source, tenant, &nav, policy)
                    .await?,
            )
        } else {
            None // STAGE already requires the caller to match the source exactly.
        };
        let reviewer = self
            .transfer_peer(locked, reviewer, tenant, &nav, policy)
            .await?;
        Ok((owner, reviewer))
    }

    /// Server-selected workspace only. None includes the ST-069 expiry path,
    /// which must remain available after a parent session expires.
    pub(crate) async fn read_bound_owner_transfers(
        mut self,
        locked: LockedMfa,
        actor: &VerifiedActor,
        policy: &FtAccessPolicy,
        correlation: &str,
    ) -> Checked<Value> {
        let clock = self.db_utc().await.map_err(|_| denied())?;
        let Some((source, reviewer)) =
            owner_transfer::workspace_parents(&locked, &mut self, &clock, actor)?
        else {
            return owner_transfer::read_workspace(locked, self, actor, None, correlation).await;
        };
        let (owner, reviewer) = self
            .transfer_parties(
                &locked,
                actor,
                policy,
                owner_transfer::ACCEPT,
                source,
                reviewer,
            )
            .await?;
        let owner = owner.ok_or_else(denied)?;
        owner_transfer::read_workspace(locked, self, actor, Some((&owner, &reviewer)), correlation)
            .await
    }

    /// ROOT supplies the current authenticated caller, freshly loaded FT policy
    /// and unmodified command. There is deliberately no peer selector argument.
    pub(crate) async fn execute_bound_owner_transfer(
        mut self,
        locked: LockedMfa,
        actor: &VerifiedActor,
        policy: &FtAccessPolicy,
        cmd: &str,
        raw: &Value,
        correlation: &str,
    ) -> Checked<Value> {
        let clock = self.db_utc().await.map_err(|_| denied())?;
        if !matches!(cmd, owner_transfer::STAGE | owner_transfer::ACCEPT)
            || !locked.matches_uow(&mut self)
            || !actor.matches_uow(&self)
        {
            return Err(denied());
        }
        if owner_transfer::has_receipt(&locked, &mut self, &clock, actor, cmd, raw)? {
            return owner_transfer::execute(locked, self, actor, None, None, cmd, raw, correlation)
                .await;
        }
        let (source, reviewer) =
            owner_transfer::parent_bindings(&locked, &mut self, &clock, actor, cmd, raw)?;
        let (owner, reviewer) = self
            .transfer_parties(&locked, actor, policy, cmd, source, reviewer)
            .await?;
        owner_transfer::execute(
            locked,
            self,
            actor,
            owner.as_ref(),
            Some(&reviewer),
            cmd,
            raw,
            correlation,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn transfer_parent_requires_unique_current_link() {
        let mut nav = json!({
            "owners":{"alice":{"selected":"ft-project-a"}},
            "sessions":{"parent":{"id":"child","project":"ft-project-a","expires":100}}
        });
        let find = |v: &Value| {
            parent_link(v, "child", "alice", "ft-project-a", 99)
                .map(|(id, expiry)| (id.to_owned(), expiry))
        };
        assert_eq!(find(&nav), Some(("parent".into(), 100)));
        assert!(parent_link(&nav, "child", "alice", "ft-project-a", 100).is_none());
        assert!(parent_link(&nav, "child", "bob", "ft-project-a", 99).is_none());
        assert!(parent_link(&nav, "other", "alice", "ft-project-a", 99).is_none());
        nav["sessions"]["other"] = json!({"id":"child","project":"ft-project-b","expires":101});
        assert!(find(&nav).is_none());
        nav["sessions"].as_object_mut().unwrap().remove("other");
        nav["owners"]["alice"]["selected"] = json!("ft-project-b");
        assert!(find(&nav).is_none());
        nav["sessions"] = json!({"child":{"id":"child","project":"ft-project-b","expires":100}});
        assert!(parent_link(&nav, "child", "alice", "ft-project-b", 99).is_none());
    }

    #[test]
    fn transfer_session_is_addressed_and_unique_across_registries() {
        let row = json!({"id":"child","subject":"bob","project":"ft-project-b","expires":100});
        let mut nav = json!({"transfer_sessions":{"parent":row},
            "owners":{"bob":{"selected":"ft-project-a"}}});
        let find = |v: &Value| {
            parent_link(v, "child", "bob", "ft-project-b", 99)
                .map(|(id, expiry)| (id.to_owned(), expiry))
        };
        assert_eq!(find(&nav), Some(("parent".into(), 100)));
        assert!(parent_link(&nav, "child", "bob", "ft-project-b", 100).is_none());
        assert!(parent_link(&nav, "child", "bob", "ft-project-a", 99).is_none());
        assert!(parent_link(&nav, "child", "alice", "ft-project-b", 99).is_none());
        nav["transfer_sessions"]["parent"]["subject"] = Value::Null;
        assert!(find(&nav).is_none());
        nav["transfer_sessions"]["parent"] = row.clone();
        nav["transfer_sessions"]["second"] = row;
        assert!(find(&nav).is_none());
        nav["transfer_sessions"]
            .as_object_mut()
            .unwrap()
            .remove("second");
        nav["sessions"] = json!({"parent":{"id":"child","project":"ft-project-a","expires":100}});
        assert!(find(&nav).is_none());
        assert!(parent_link(&nav, "child", "bob", "ft-project-a", 99).is_none());
        nav["sessions"]["parent"]["id"] = json!("other");
        assert_eq!(find(&nav), Some(("parent".into(), 100)));
        assert_eq!(
            parent_link(&nav, "other", "bob", "ft-project-a", 99),
            Some(("parent", 100))
        );
    }
}
