//! Project rank policy is a ceiling on Authority grants. It never issues grants.
use super::*;
use crate::authority::model::{Membership, ProjectStatus, ResourceStatus, Role, Status};
use crate::core_ops::management_ops::subject_has_capability;
use crate::mfa::MfaState;
use std::collections::{BTreeMap, BTreeSet};
pub(super) const READ: &str = "CR-08.moderation.ranks.read.v1";
pub(super) const SET: &str = "CR-08.moderation.ranks.set.v1";
const COMMANDS: [&str; 7] = ["warn", "del", "mute", "unmute", "kick", "ban", "unban"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rank {
    name: String,
    description: String,
    commands: BTreeSet<String>,
    mute_seconds: i64,
    ban_seconds: i64,
}
impl Rank {
    fn valid(&self) -> bool {
        [&self.name, &self.description]
            .into_iter()
            .all(|v| !v.trim().is_empty() && !v.chars().any(char::is_control))
            && self.name.chars().count() <= 48
            && self.description.chars().count() <= 240
            && self.commands.iter().all(|c| COMMANDS.contains(&c.as_str()))
            && [self.mute_seconds, self.ban_seconds]
                .iter()
                .all(|v| (60..=2592000).contains(v))
    }
    fn permits(&self, c: &str, seconds: Option<i64>) -> bool {
        self.commands.contains(c)
            && match c {
                "mute" => seconds.is_some_and(|s| (60..=self.mute_seconds).contains(&s)),
                "ban" => seconds.is_some_and(|s| (60..=self.ban_seconds).contains(&s)),
                _ => COMMANDS.contains(&c) && seconds.is_none(),
            }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Assignment {
    epoch: u64,
    ownership: u64,
    level: u8,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Policy {
    version: u64,
    templates: [Rank; 3],
    assigned: BTreeMap<String, Assignment>,
    history: Vec<Value>,
}
impl Default for Policy {
    fn default() -> Self {
        let rank = |name: &str, description: &str, n: usize| Rank {
            name: name.into(),
            description: description.into(),
            commands: COMMANDS[..n].iter().map(|c| c.to_string()).collect(),
            mute_seconds: 3600,
            ban_seconds: 86400,
        };
        Self {
            version: 1,
            assigned: BTreeMap::new(),
            history: vec![],
            templates: [
                rank("Помощник", "Предупреждения и удаление сообщений", 2),
                rank("Модератор", "Порядок в группе и временные ограничения", 5),
                rank(
                    "Старший модератор",
                    "Разбор сложных случаев и блокировки",
                    7,
                ),
            ],
        }
    }
}
impl Policy {
    fn level(&self, m: &Membership, ownership: u64) -> u8 {
        match m.role {
            Role::Owner => 5,
            Role::Admin => 4,
            Role::Member => 0,
            Role::Moderator => self
                .assigned
                .get(&m.id)
                .filter(|a| {
                    a.epoch == m.epoch && a.ownership == ownership && (1..=3).contains(&a.level)
                })
                .map_or(1, |a| a.level),
        }
    }
}
fn grant(s: &MfaState, p: &str, r: Option<&str>, a: &str, c: &str, now: i64) -> bool {
    subject_has_capability(&s.authority, &s.management_ops, a, p, r, c, now)
}
fn member<'a>(s: &'a MfaState, p: &str, a: &str) -> Option<&'a Membership> {
    s.authority
        .membership(p, a)
        .filter(|m| m.status == Status::Active)
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
mod live {
    use super::*;
    use crate::core_ops::{ft_commands::moderation_enabled, ft_projects};
    fn project(s: &MfaState, p: &str) -> Option<u64> {
        s.authority
            .projects
            .get(p)
            .filter(|x| {
                x.id == p && x.status == ProjectStatus::Active && !ft_projects::is_archived(s, p)
            })
            .map(|x| x.ownership_epoch)
    }
    pub(crate) fn active_group(s: &MfaState, p: &str, r: &str) -> bool {
        s.authority
            .resources
            .get(r)
            .is_some_and(|g| g.id == r && g.project_id == p && g.status == ResourceStatus::Active)
            && (!ft_projects::is_personal_project(s, p)
                || s.management_ops.resources.get(r).is_some_and(|m| {
                    m.resource_id == r
                        && m.tenant_id == p
                        && m.resource_type == "GROUP"
                        && matches!(m.state.as_str(), "ACTIVE" | "VERIFIED")
                        && s.ux_home
                            .projects
                            .get(p)
                            .is_some_and(|home| home.community_id == m.community_id)
                }))
    }
    pub(crate) fn verify_scope(s: &MfaState, p: &str, ctx: &ModerationContext<'_>) -> bool {
        project(s, p).is_some()
            && member(s, p, ctx.subject_id).is_some()
            && (!ft_projects::is_personal_project(s, p)
                || ft_projects::verify_personal(
                    s,
                    &s.authority.projects[p].owner_subject_id,
                    p,
                    ctx.audience_bot_id,
                    ctx.now_secs,
                )
                .is_ok())
    }
    /// Caller must resolve both subject IDs and check bot rights before dispatch.
    pub(crate) fn allows(
        s: &MfaState,
        p: &str,
        r: &str,
        actor: &str,
        target: &str,
        c: &str,
        seconds: Option<i64>,
        now: i64,
    ) -> bool {
        permits_command(s, p, r, actor, target, c, seconds, now, moderation_enabled)
    }

    pub(super) fn permits_command(
        s: &MfaState,
        p: &str,
        r: &str,
        actor: &str,
        target: &str,
        c: &str,
        seconds: Option<i64>,
        now: i64,
        enabled: fn(&MfaState, &str, &str) -> bool,
    ) -> bool {
        let Some(epoch) = project(s, p) else {
            return false;
        };
        let Some(a) = member(s, p, actor) else {
            return false;
        };
        if actor == target
            || target.trim().is_empty()
            || !COMMANDS.contains(&c)
            || !active_group(s, p, r)
            || !grant(s, p, Some(r), actor, "moderation.restrict", now)
            || !enabled(s, p, c)
        {
            return false;
        }
        let owner = &s.authority.projects[p].owner_subject_id;
        if owner == target || (a.role == Role::Owner && owner != actor) {
            return false;
        }
        let default;
        let policy = if let Some(v) = s.moderation.ranks.get(p) {
            v
        } else {
            default = Policy::default();
            &default
        };
        let level = policy.level(a, epoch);
        let other = match s.authority.membership(p, target) {
            Some(m) if m.status == Status::Active => policy.level(m, epoch),
            None if s
                .authority
                .memberships
                .values()
                .any(|m| m.project_id == p && m.subject_id == target) =>
            {
                return false;
            }
            _ => 0,
        };
        level > other && (level > 3 || policy.templates[level as usize - 1].permits(c, seconds))
    }

    #[derive(Deserialize)]
    #[serde(tag = "kind", deny_unknown_fields)]
    enum Change {
        Template {
            level: u8,
            rank: Rank,
            affected: usize,
        },
        Assign {
            level: u8,
            id: String,
            epoch: u64,
        },
    }
    pub(crate) fn handle(
        cid: &str,
        s: &mut MfaState,
        ctx: &ModerationContext<'_>,
        req: &Value,
    ) -> Result<ModerationOutcome, ModerationError> {
        let invalid = || ModerationError::invalid_request("INVALID_RANK_REQUEST");
        let denied = || ModerationError::forbidden("RANK_ACCESS_DENIED");
        let stale = || ModerationError::version_conflict("RANKS_CHANGED");
        let scope: ModerationWireScope =
            serde_json::from_value(req["scope"].clone()).map_err(|_| invalid())?;
        let (p, r) = scope.require_tenant_scope()?;
        let id = req["request_id"]
            .as_str()
            .filter(|v| is_valid_opaque_id(v))
            .ok_or_else(invalid)?;
        if !verify_scope(s, &p, ctx) {
            return Err(denied());
        }
        if r.is_some() {
            return Err(invalid());
        }
        let epoch = project(s, &p).ok_or_else(denied)?;
        let actor = ctx.subject_id;
        let now = ctx.now_secs;
        let me = member(s, &p, actor).ok_or_else(denied)?;
        let team = grant(s, &p, None, actor, "team.read", now);
        let edit = team
            && me.role == Role::Owner
            && s.authority.projects[&p].owner_subject_id == actor
            && grant(s, &p, None, actor, "capability.delegate", now);
        let groups: Vec<_> = s
            .authority
            .resources
            .values()
            .filter(|g| {
                g.project_id == p
                    && active_group(s, &p, &g.id)
                    && (team || grant(s, &p, Some(&g.id), actor, "moderation.restrict", now))
            })
            .collect();
        if !team && groups.is_empty() {
            return Err(denied());
        }
        let mut policy = s.moderation.ranks.get(&p).cloned().unwrap_or_default();
        let members: Vec<_> = s
            .authority
            .memberships
            .values()
            .filter(|m| {
                m.project_id == p
                    && m.status == Status::Active
                    && m.role != Role::Member
                    && (team || m.subject_id == actor)
            })
            .collect();
        let count = |l: u8| {
            members
                .iter()
                .filter(|m| policy.level(m, epoch) == l)
                .count()
        };
        if cid == SET {
            if !edit {
                return Err(denied());
            }
            let key = ctx
                .idempotency_key
                .filter(|k| is_valid_opaque_id(k))
                .ok_or_else(invalid)?;
            let digest = sha256_payload_hex(cid, &json!([p, req["input"], ctx.expected_version]));
            if let Some(v) = check_idempotency(&s.moderation, cid, actor, key, &digest)? {
                return Ok(ModerationOutcome::read_only(wrap_ok(
                    id,
                    v,
                    ctx.correlation_id,
                )));
            }
            if ctx.expected_version != Some(policy.version) {
                return Err(stale());
            }
            let change: Change =
                serde_json::from_value(req["input"].clone()).map_err(|_| invalid())?;
            let event = match change {
                Change::Template {
                    level,
                    rank,
                    affected,
                } if (1..=3).contains(&level) && rank.valid() => {
                    // A project switch must preserve the stored selection while disabled.
                    let previous = &policy.templates[level as usize - 1];
                    if count(level) != affected
                        || previous
                            .commands
                            .symmetric_difference(&rank.commands)
                            .any(|command| !moderation_enabled(s, &p, command))
                    {
                        return Err(stale());
                    }
                    policy.templates[level as usize - 1] = rank;
                    json!({"level":level,"affected":affected})
                }
                Change::Assign {
                    level,
                    id,
                    epoch: membership_epoch,
                } if (1..=3).contains(&level) => {
                    let m = members
                        .iter()
                        .find(|m| {
                            m.id == id && m.role == Role::Moderator && m.epoch == membership_epoch
                        })
                        .ok_or_else(stale)?;
                    policy.assigned.insert(
                        id,
                        Assignment {
                            epoch: m.epoch,
                            ownership: epoch,
                            level,
                        },
                    );
                    json!({"level":level,"subject":m.subject_id})
                }
                _ => return Err(invalid()),
            };
            policy.version = policy.version.checked_add(1).ok_or_else(stale)?;
            policy
                .history
                .push(json!({"at":now,"actor":actor,"event":event}));
            let result = json!({"version":policy.version});
            s.moderation.ranks.insert(p, policy);
            store_idempotency(
                &mut s.moderation,
                cid,
                actor,
                key,
                digest,
                result.clone(),
                now,
            );
            return Ok(ModerationOutcome::mutated(wrap_ok(
                id,
                result,
                ctx.correlation_id,
            )));
        }
        let enabled: Vec<_> = COMMANDS
            .into_iter()
            .filter(|c| moderation_enabled(s, &p, c))
            .collect();
        let staff: Vec<_> = members
            .iter()
            .map(|m| {
                let resources: Vec<_> = groups
                    .iter()
                    .filter(|g| {
                        grant(
                            s,
                            &p,
                            Some(&g.id),
                            &m.subject_id,
                            "moderation.restrict",
                            now,
                        )
                    })
                    .map(|g| &g.id)
                    .collect();
                json!({"id":m.id,"subject":m.subject_id,"epoch":m.epoch,
                   "level":policy.level(m,epoch),"groups":resources})
            })
            .collect();
        let resources: Vec<_> = groups
            .iter()
            .map(|g| {
                let name = s
                    .management_ops
                    .resources
                    .get(&g.id)
                    .filter(|x| x.tenant_id == p)
                    .map_or(&g.id, |x| &x.name);
                json!({"id":g.id,"name":name})
            })
            .collect();
        let result = json!({
            "edit":edit,"team":team,"version":policy.version,"templates":policy.templates,
            "enabled":enabled,"staff":staff,"groups":resources,
            "history":if team{policy.history}else{vec![]}
        });
        Ok(ModerationOutcome::read_only(wrap_ok(
            id,
            result,
            ctx.correlation_id,
        )))
    }
}
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) use live::{active_group, allows, handle, verify_scope};

#[cfg(all(test, feature = "ft-provisioning", target_os = "linux"))]
mod tests {
    use super::*;
    use crate::authority::model::{Action, CapabilityGrant, Project, Resource, Scope};
    fn fixture() -> MfaState {
        let mut s = MfaState::default();
        let a = &mut s.authority;
        a.projects.insert(
            "p".into(),
            Project {
                id: "p".into(),
                owner_subject_id: "owner".into(),
                ownership_epoch: 1,
                version: 1,
                status: ProjectStatus::Active,
            },
        );
        a.resources.insert(
            "g".into(),
            Resource {
                id: "g".into(),
                project_id: "p".into(),
                version: 1,
                status: ResourceStatus::Active,
            },
        );
        for (id, role) in [("owner", Role::Owner), ("mod", Role::Moderator)] {
            a.memberships.insert(
                id.into(),
                Membership {
                    id: id.into(),
                    project_id: "p".into(),
                    subject_id: id.into(),
                    role,
                    epoch: 1,
                    version: 1,
                    status: Status::Active,
                },
            );
        }
        a.grants.insert(
            "grant".into(),
            CapabilityGrant {
                id: "grant".into(),
                subject_id: "owner".into(),
                scope: Scope::Project {
                    project_id: "p".into(),
                },
                actions: [
                    Action::TeamRead,
                    Action::CapabilityDelegate,
                    Action::ModerationRestrict,
                ]
                .into_iter()
                .collect(),
                delegable: true,
                issuer_subject_id: "owner".into(),
                parent_grant_id: None,
                issuer_epoch: 1,
                subject_epoch: 1,
                ownership_epoch: 1,
                version: 1,
                status: Status::Active,
                expires_at: None,
            },
        );
        s
    }
    fn context() -> ModerationContext<'static> {
        ModerationContext {
            subject_id: "owner",
            session_id: "s",
            session_purpose: "STANDARD",
            session_expires_at_secs: 999,
            audience_bot_id: "bot",
            locale: "ru",
            correlation_id: "corr",
            now_secs: 100,
            idempotency_key: Some("key"),
            expected_version: Some(1),
            security_references: None,
        }
    }
    fn request(input: Value) -> Value {
        json!({"request_id":"req","scope":{"kind":"TENANT","tenant_id":"p"},"input":input})
    }
    #[test]
    fn assignment_replay_and_rejoin() {
        let mut s = fixture();
        let mut ctx = context();
        let snapshot =
            dispatch_moderation_contract(READ, &mut s, &ctx, &request(json!({}))).unwrap();
        assert!(!snapshot.mutated);
        assert_eq!(snapshot.envelope["result"]["edit"], true);
        assert_eq!(
            snapshot.envelope["result"]["staff"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert!(is_dev33_moderation_contract(READ) && is_dev33_moderation_contract(SET));
        assert!(!is_dev33_mutation_contract(READ) && is_dev33_mutation_contract(SET));
        let req = request(json!({"kind":"Assign","level":3,"id":"mod","epoch":1}));
        assert!(handle(SET, &mut s, &ctx, &req).unwrap().mutated);
        assert!(!handle(SET, &mut s, &ctx, &req).unwrap().mutated);
        ctx.idempotency_key = Some("second");
        assert!(handle(SET, &mut s, &ctx, &req).is_err());
        assert_eq!(s.moderation.ranks["p"].history.len(), 1);
        let level =
            |s: &MfaState| s.moderation.ranks["p"].level(&s.authority.memberships["mod"], 1);
        assert_eq!(level(&s), 3);
        assert!(!allows(&s, "p", "g", "mod", "member", "warn", None, 100));
        s.authority.memberships.get_mut("mod").unwrap().epoch += 1;
        assert_eq!(level(&s), 1);
        ctx.subject_id = "mod";
        assert!(handle(SET, &mut s, &ctx, &req).is_err());
    }
    #[test]
    fn template_impact_and_limits() {
        let mut s = fixture();
        let mut ranks = Policy::default().templates;
        assert!(!ranks[0].permits("mute", Some(60)));
        assert!(ranks[1].permits("mute", Some(3600)));
        assert!(!ranks[1].permits("mute", Some(3601)));
        assert!(!ranks[2].permits("ban", None));
        ranks[0].name = "Support".into();
        let req = |n| request(json!({"kind":"Template","rank":ranks[0],"level":1,"affected":n}));
        assert!(handle(SET, &mut s, &context(), &req(0)).is_err());
        assert!(handle(SET, &mut s, &context(), &req(1)).unwrap().mutated);
        assert_eq!(s.moderation.ranks["p"].templates[0].name, "Support");
        ranks[0].commands.insert("owner".into());
        assert!(!ranks[0].valid());
    }

    #[test]
    fn project_switch_and_hierarchy_never_replace_authority() {
        let mut s = fixture();
        let mut delegated = s.authority.grants["grant"].clone();
        delegated.subject_id = "mod".into();
        delegated.id = "delegated".into();
        delegated.scope = Scope::Resource {
            project_id: "p".into(),
            resource_id: "g".into(),
        };
        delegated.actions = [Action::ModerationRestrict].into_iter().collect();
        delegated.parent_grant_id = Some("grant".into());
        delegated.delegable = false;
        s.authority.grants.insert("delegated".into(), delegated);
        let check = |state: &MfaState,
                     target: &str,
                     c: &str,
                     enabled: fn(&MfaState, &str, &str) -> bool| {
            live::permits_command(state, "p", "g", "mod", target, c, None, 100, enabled)
        };
        let on = |_: &MfaState, _: &str, _: &str| true;
        assert!(check(&s, "member", "warn", on));
        assert!(!check(&s, "member", "warn", |_, _, _| false));
        assert!(check(&s, "member", "warn", on));
        assert!(!check(&s, "owner", "warn", on));
        assert!(!check(&s, "mod", "warn", on));
        assert!(!check(&s, "member", "kick", on));
        let mut peer = s.authority.memberships["mod"].clone();
        peer.subject_id = "other".into();
        peer.id = "other".into();
        s.authority.memberships.insert("other".into(), peer);
        assert!(!check(&s, "other", "warn", on));
        s.authority.resources.get_mut("g").unwrap().status = ResourceStatus::Disabled;
        assert!(!check(&s, "member", "warn", on));
        s.authority.resources.get_mut("g").unwrap().status = ResourceStatus::Active;
        s.authority.grants.get_mut("delegated").unwrap().status = Status::Revoked;
        assert!(!check(&s, "member", "warn", on));
    }

    #[test]
    fn group_read_is_scoped_and_cannot_grant_writes() {
        let mut s = fixture();
        s.management_ops.resources.insert(
            "g".into(),
            serde_json::from_value(json!({
              "tenant_id":"p","resource_id":"g","community_id":"comm","name":"Group",
              "resource_type":"GROUP","kind":"TELEGRAM_GROUP","role":"PRIMARY","state":"ACTIVE",
              "guard_capability":"UNKNOWN","guard_assignment":"UNASSIGNED","version":1,
              "created_at_secs":1,"updated_at_secs":1
            }))
            .unwrap(),
        );
        let mut req = request(json!({"resource_id":"g"}));
        req["scope"]["resource_id"] = json!("g");
        let result = projection::personal_group(&s, &context(), &req).unwrap();
        assert!(!result.mutated);
        assert_eq!(
            result.envelope["result"]["permitted_actions"],
            json!(["moderation.read", "moderation.signals.read"])
        );
        req["input"]["resource_id"] = json!("other");
        assert!(projection::personal_group(&s, &context(), &req).is_err());
        req["input"]["resource_id"] = json!("g");
        s.authority.grants.get_mut("grant").unwrap().status = Status::Revoked;
        assert!(projection::personal_group(&s, &context(), &req).is_err());
    }
}
