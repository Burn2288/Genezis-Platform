//! Versioned FUNCTIONAL_TEST exception. Uses the existing Telegram registry,
//! native session planner/writer and kernel transaction; no grants or fake MFA.
use super::*;

pub(super) struct PendingOwner {
    subject: String,
    replay: String,
    obligation: CompletionObligation,
}

impl IdentityUnitOfWork {
    /// S1 calls only after current protected allowlist admission and pinned-owner
    /// comparison. This independently requires the sealed verified provider and
    /// server profile. Completion is the actual Session/receipt/audit write in
    /// this UOW; an uncompleted assignment prevents COMMIT. Re-login after claim
    /// is idempotent and never resets the permanent owner marker on revocation.
    pub(crate) async fn ft_assign_initial_owner(
        &mut self,
        source: &TelegramProviderAdmission,
    ) -> Result<()> {
        let clock = self.db_utc().await?;
        if std::env::var("GENEZIS_FT_PROFILE").as_deref() != Ok("operator-v1")
            || source.ensure_current(clock.value()).is_err()
            || source.user_id() != source.configured_owner()
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        // Real provider/identity rows, current application config and its row
        // lock are established by the existing verified-admission lifecycle.
        let identity = self.admit_telegram_identity(source).await?;
        let subject = identity.subject_id().to_owned();
        if let Some(claimed) = self.telegram_owner_claimed().await? {
            return if claimed == subject {
                Ok(())
            } else {
                self.reject(TransactionErrorKind::AuthorityUnavailable)
            };
        }
        if let Some(pending) = &self.ft_owner {
            return if pending.subject == subject && pending.replay == source.replay_key() {
                Ok(())
            } else {
                self.reject(TransactionErrorKind::AuthorityUnavailable)
            };
        }
        // This exception applies to an empty installation, never an existing
        // project/authority deployment or an already privileged native session.
        let text: String = self.kernel.run(|conn| Box::pin(async move {
            sqlx::query_scalar("SELECT payload::text FROM dev11_mfa.state WHERE id='isolated-functional' FOR UPDATE")
                .fetch_one(conn).await
        })).await?;
        let state: crate::mfa::MfaState = match serde_json::from_str(&text) {
            Ok(state) => state,
            Err(_) => return self.reject(TransactionErrorKind::InvalidState),
        };
        let privileged: bool = self.kernel.run(|conn| Box::pin(async move {
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM dev10_identity.session WHERE authority_class='PRIVILEGED')")
                .fetch_one(conn).await
        })).await?;
        if privileged || !state.project_team.projects.is_empty()
            || !state.authority.projects.is_empty()
            || !state.authority.memberships.is_empty()
            || !state.authority.grants.is_empty()
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        self.ft_owner = Some(PendingOwner {
            subject,
            replay: source.replay_key().to_owned(),
            obligation: self.kernel.register_obligation()?,
        });
        Ok(())
    }

    pub(crate) fn ft_initial_owner_matches(&self, source: &TelegramProviderAdmission) -> bool {
        self.ft_owner.as_ref().is_some_and(|pending|
            pending.subject == source.subject_id() && pending.replay == source.replay_key())
    }

    pub(super) async fn ft_complete_initial_owner(
        &mut self,
        source: &TelegramProviderAdmission,
        session: &SessionRecord,
        receipt: &str,
    ) -> Result<()> {
        if self.ft_owner.is_none() { return Ok(()); }
        let clock = self.db_utc().await?;
        if !self.ft_initial_owner_matches(source)
            || source.ensure_current(clock.value()).is_err()
            || session.subject_id.as_str() != source.subject_id()
            || session.authority_class != AuthorityClass::Privileged
            || session.purpose != SessionPurpose::Standard
            || session.scope_kind != SessionScopeKind::GlobalOwner
        {
            return self.reject(TransactionErrorKind::AuthorityUnavailable);
        }
        let subject = source.subject_id();
        let sid = session.id.as_str().to_owned();
        let receipt = receipt.to_owned();
        let configured = source.configured_owner().to_string();
        // This is the EXISTING application lifecycle's permanent claim, backed
        // by actual native Session/receipt/audit. No authority rows are inserted.
        let changed = self.kernel.run(move |conn| Box::pin(async move {
            sqlx::query("UPDATE dev10_identity.telegram_application t SET claimed_owner_subject_id=$1,claimed_session_id=$2,owner_receipt_id=$3 WHERE t.id=$4 AND t.configured_owner_id=$5 AND t.claimed_owner_subject_id IS NULL AND t.enabled AND t.version=1 AND EXISTS(SELECT 1 FROM dev10_identity.session s JOIN dev10_identity.session_receipt r ON r.session_id=s.id JOIN dev10_identity.session_audit a ON a.receipt_id=r.id WHERE s.id=$2 AND s.subject_id=$1 AND s.state='ACTIVE' AND s.purpose='STANDARD' AND s.authority_class='PRIVILEGED' AND r.id=$3 AND r.operation='telegram.webapp.establish.v1' AND r.actor_id=$1 AND a.actor_id=$1 AND a.session_id=s.id AND a.operation=r.operation)")
                .bind(subject).bind(sid).bind(receipt).bind(TELEGRAM_PLATFORM_BINDING_ID).bind(configured)
                .execute(conn).await.map(|r| r.rows_affected())
        })).await?;
        if changed != 1 { return self.reject(TransactionErrorKind::AuthorityUnavailable); }
        let pending = self.ft_owner.take().ok_or_else(|| TransactionError::new(TransactionErrorKind::InvalidState))?;
        self.kernel.resolve_obligation(pending.obligation)?;
        Ok(())
    }
}
