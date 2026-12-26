//! A personal invitation authorizes only the recipient's own application.
use super::*;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Admissions {
    pending: BTreeMap<String, Invite>,
    accepted: BTreeMap<String, BTreeMap<String, Scope>>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scope {
    project: String,
    community: String,
    owner: String,
    epoch: u64,
    audience: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Invite {
    scope: Scope,
    subject: String,
    issued: i64,
    expires: i64,
}

fn digest(code: &str) -> String {
    format!("{:x}", Sha256::digest(code.as_bytes()))
}

impl Admissions {
    pub(super) fn is_empty(&self) -> bool {
        self.pending.is_empty() && self.accepted.is_empty()
    }

    fn issue(&mut self, scope: Scope, subject: String, now: i64) -> Result<Value> {
        let expires = now.checked_add(1800).ok_or(DENIED)?;
        let code = fresh("app")?;
        let key = digest(&code);
        if self.pending.contains_key(&key) {
            return Err(CONFLICT);
        }
        self.pending.retain(|_, i| {
            i.expires > now && !(i.subject == subject && i.scope.project == scope.project)
        });
        self.pending.insert(
            key,
            Invite {
                scope,
                subject,
                issued: now,
                expires,
            },
        );
        Ok(json!({"code":code,"expires_at":expires}))
    }

    fn lookup(&self, key: &str, subject: &str, now: i64) -> Result<&Scope> {
        let i = self.pending.get(key).ok_or(DENIED)?;
        if i.subject != subject
            || now < i.issued
            || now >= i.expires
            || i.issued.checked_add(1800) != Some(i.expires)
        {
            return Err(DENIED);
        }
        Ok(&i.scope)
    }
}

// Re-resolve every time, including list and redemption. Never follow a transfer.
fn scope(state: &MfaState, project: &str, audience: &str, now: i64) -> Result<Scope> {
    let p = state.authority.projects.get(project).ok_or(DENIED)?;
    let owner = &p.owner_subject_id;
    verify_personal(state, owner, project, audience, now)?;
    let home = owned(state, owner, project, now)?;
    let community = &home.community_id;
    let config = state.onboarding.communities.get(community).ok_or(DENIED)?;
    if community.is_empty() || config.tenant_id != project || config.community_id != *community {
        return Err(DENIED);
    }
    let mut forms = state.onboarding.forms.values().filter(|f| {
        f.tenant_id == project
            && f.community_id == *community
            && config.current_form_version == Some(f.version)
            && f.state == crate::core_ops::onboarding::model::FormVersionState::Published
    });
    if forms.next().is_none() || forms.next().is_some() {
        return Err(DENIED);
    }
    Ok(Scope {
        project: project.into(),
        owner: owner.clone(),
        epoch: p.ownership_epoch,
        community: community.clone(),
        audience: audience.into(),
    })
}

fn list(state: &MfaState, subject: &str, audience: &str, now: i64) -> Value {
    let communities: Vec<_> = state
        .ft_projects
        .applicants
        .accepted
        .get(subject)
        .into_iter()
        .flatten()
        .filter_map(|(id, saved)| {
            if scope(state, id, audience, now).ok().as_ref() != Some(saved) {
                return None;
            }
            Some(json!({"project_id":id, "community_id":saved.community,
                "name":state.onboarding.communities[&saved.community].name}))
        })
        .collect();
    json!({"communities":communities})
}

pub(super) fn dispatch(
    state: &mut MfaState,
    subject: &str,
    audience: &str,
    now: i64,
    cmd: Command,
) -> Result<(Value, Option<&'static str>)> {
    match cmd {
        Command::InviteApplicant {
            project_id,
            target_telegram_id,
        } => {
            let uid = target_telegram_id.parse::<u64>().map_err(|_| INVALID)?;
            if uid == 0 || uid >= (1u64 << 52) || uid.to_string() != target_telegram_id {
                return Err(INVALID);
            }
            let recipient = crate::core_ops::telegram_auth::telegram_subject_id(uid);
            let current = scope(state, &project_id, audience, now)?;
            if current.owner != subject || recipient == subject {
                return Err(DENIED);
            }
            let result = state
                .ft_projects
                .applicants
                .issue(current, recipient, now)?;
            Ok((result, Some("ft.projects.invite_applicant.v1")))
        }
        Command::AcceptApplicant { code } => {
            let key = digest(&code);
            let saved = state.ft_projects.applicants.lookup(&key, subject, now)?;
            let current = scope(state, &saved.project, audience, now)?;
            if &current != saved {
                return Err(DENIED);
            }
            let admissions = &mut state.ft_projects.applicants;
            admissions.pending.remove(&key);
            admissions
                .accepted
                .entry(subject.into())
                .or_default()
                .insert(current.project.clone(), current);
            Ok((
                list(state, subject, audience, now),
                Some("ft.projects.accept_applicant.v1"),
            ))
        }
        Command::MyApplications {} => Ok((list(state, subject, audience, now), None)),
        Command::Application {
            project_id,
            command,
            request,
        } => {
            let saved = state
                .ft_projects
                .applicants
                .accepted
                .get(subject)
                .and_then(|m| m.get(&project_id))
                .ok_or(DENIED)?;
            let current = scope(state, &project_id, audience, now)?;
            if &current != saved {
                return Err(DENIED);
            }
            let value = crate::core_ops::onboarding::lifecycle::applicant_action(
                state,
                subject,
                &project_id,
                &current.community,
                now,
                &command,
                &request,
            )
            .map_err(|_| DENIED)?;
            Ok((value, Some("ft.projects.application.v1")))
        }
        _ => Err(INVALID),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipient_expiry_replacement_and_hash_only_storage() {
        let mut a = Admissions::default();
        let scope = Scope {
            project: "p".into(),
            community: "c".into(),
            owner: "o".into(),
            epoch: 1,
            audience: "bot".into(),
        };
        let result = a.issue(scope.clone(), "user".into(), 10).unwrap();
        let code = result["code"].as_str().unwrap();
        assert_eq!(result["expires_at"], 1810);
        assert!(!serde_json::to_string(&a).unwrap().contains(code));
        let key = digest(code);
        assert!(a.lookup(&key, "other", 11).is_err());
        assert!(a.lookup(&key, "user", 9).is_err());
        assert!(a.lookup(&key, "user", 1809).is_ok());
        assert!(a.lookup(&key, "user", 1810).is_err());
        a.issue(scope, "user".into(), 20).unwrap();
        assert!(a.lookup(&key, "user", 21).is_err());
        assert_eq!(a.pending.len(), 1);
        assert!(
            serde_json::from_value::<Command>(json!({
                "op":"accept_applicant", "code":code, "subject_id":"other"
            }))
            .is_err()
        );
    }
}
