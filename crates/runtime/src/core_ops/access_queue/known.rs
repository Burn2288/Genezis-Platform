//! Read-only FT observation history, independent of admission decisions.
use super::{AccessContext, AccessQueueError, authz, model::AccessCapability};
use crate::{
    authority::model::{ResourceStatus, Status},
    core_ops::{entry::model::EntryEpisodeRecord, ft_projects, telegram_auth},
    identity::{
        session::{SessionPurpose, SessionScopeKind},
        store::{DbUtc, IdentityUnitOfWork},
    },
    mfa::{MfaState, shared::VerifiedActor},
};
use crate::{
    byob::model::BindingStatus,
    event_inbox::{
        consumers, facts::{ExternalObservation, ObservedMembership},
        ingress, model::{InboxRecord, InboxState, SyntheticUpdate}, shared::IngressCoordinates,
    },
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(crate) fn known_participants(
    state: &MfaState,
    actor: &VerifiedActor,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
    community: &str,
) -> Result<Value, AccessQueueError> {
    let denied = || AccessQueueError::not_found("TENANT_NOT_VISIBLE");
    let tenant = actor.tenant_id().ok_or_else(denied)?;
    let now = clock.value();
    if !actor.matches_uow(uow)
        || !uow.matches_binding(clock.binding())
        || actor.ensure_current(now).is_err()
        || actor.purpose() != SessionPurpose::Standard
        || actor.scope_kind() != SessionScopeKind::Tenant
        || actor.bootstrap_nomination_id().is_some()
        || !state.authority.membership(tenant, actor.subject_id())
            .is_some_and(|m| m.status == Status::Active)
    {
        return Err(denied());
    }
    let ctx = AccessContext {
        subject_id: actor.subject_id(),
        session_id: actor.session_id(),
        session_purpose: "STANDARD",
        session_expires_at_secs: actor.not_after().timestamp(),
        audience_bot_id: actor.audience(),
        locale: "",
        correlation_id: "",
        now_secs: now.timestamp(),
        idempotency_key: None,
        expected_version: None,
        security_references: None,
    };
    authz::require_session_access_capability(
        &state.authority, &state.access_queue, &ctx, tenant, AccessCapability::AccessRead,
    )?;
    // Validate the project's current owner and audience separately from reader rights.
    let project = state.authority.projects.get(tenant).ok_or_else(denied)?;
    ft_projects::verify_personal(state, &project.owner_subject_id, tenant, actor.audience(), ctx.now_secs)
        .map_err(|_| denied())?;
    let home = state.ux_home.projects.get(tenant).ok_or_else(denied)?;
    if community.is_empty() || home.community_id != community {
        return Err(denied());
    }
    Ok(json!({
        "tenant_id": tenant, "community_id": home.community_id,
        "observations": observations(state, tenant, community, actor.audience(), ctx.now_secs),
    }))
}

fn observations(state: &MfaState, tenant: &str, community: &str, audience: &str, now: i64) -> Vec<Value> {
    let mut latest = BTreeMap::new();
    // Same ordering as latest_episode_for_subject, in one pass over the snapshot.
    let rank = |e: &EntryEpisodeRecord| (e.entry_generation, e.updated_at_secs);
    for (key, e) in &state.entry.episodes {
        if e.tenant_id != tenant || e.community_id != community
            || key != &e.episode_id || key.is_empty()
            || !e.subject_id.strip_prefix("subj-tg-")
                .and_then(|s| s.parse::<u64>().ok())
                .is_some_and(|id| id > 0 && telegram_auth::telegram_subject_id(id) == e.subject_id)
        {
            continue;
        }
        let id = &e.resource_id;
        if id.is_empty() || !state.authority.resources.get(id).is_some_and(|r| {
            r.id == *id && r.project_id == tenant && r.status == ResourceStatus::Active
        }) || !state.management_ops.resources.get(id).is_some_and(|r| {
            r.resource_id == *id && r.tenant_id == tenant && r.community_id == community
                && matches!(r.state.as_str(), "ACTIVE" | "VERIFIED")
        }) {
            continue;
        }
        latest.entry((&e.subject_id, id))
            .and_modify(|old: &mut &EntryEpisodeRecord| {
                if (rank(e), key) > (rank(old), &old.episode_id) {
                    *old = e;
                }
            })
            .or_insert(e);
    }
    let mut rows: Rows = latest.into_values().map(|e| (
        (e.subject_id.clone(), e.resource_id.clone()),
        (e.updated_at_secs, e.telegram_observation.as_str()),
    )).collect();
    if state.byob.validate_bindings().is_ok() {
        let pins = current_resources(state, tenant, community, audience, now);
        merge_inbox(&mut rows, &state.event_inbox, &pins, now);
    }
    rows.into_iter().map(|((subject, resource), (_, presence))| json!({
        "subject_id": subject, "resource_id": resource, "presence": presence,
    })).collect()
}

type Rows = BTreeMap<(String, String), (i64, &'static str)>;
type Pins = BTreeMap<String, (IngressCoordinates, i64)>;

// Reconstruct the receive coordinates from current server records only.
fn current_resources(s: &MfaState, tenant: &str, community: &str, audience: &str, now: i64) -> Pins {
    let Some(project) = s.authority.projects.get(tenant) else { return Pins::new() };
    let mut pins = Pins::new();
    for (id, r) in &s.byob.resources.records {
        let t = &r.target;
        if t.project_id != tenant || t.resource_id != *id || r.audience != audience
            || !r.rights.is_administrator || r.observed_at > now || now >= r.control_expires_at
            || !s.authority.resources.get(id).is_some_and(|a| {
                a.id == *id && a.project_id == tenant && a.status == ResourceStatus::Active
            })
            || !s.management_ops.resources.get(id).is_some_and(|m| {
                m.resource_id == *id && m.tenant_id == tenant && m.community_id == community
                    && matches!(m.state.as_str(), "ACTIVE" | "VERIFIED")
                    && m.provider_chat_id.as_ref() == Some(&r.provider_chat_id)
            })
        {
            continue;
        }
        let Some(b) = s.byob.bindings.get(&t.binding_id) else { continue };
        let Some(start) = b.activated_at else { continue };
        if b.status != BindingStatus::Active || b.project_id != tenant || b.audience != audience
            || b.ownership_epoch != project.ownership_epoch || t.bot_id != b.bot_id
            || t.binding_version != b.version || t.binding_epoch != b.epoch
        {
            continue;
        }
        pins.insert(id.clone(), (IngressCoordinates {
            project_id: tenant.into(), resource_id: id.clone(), resource_version: r.version,
            bot_id: b.bot_id.clone(), binding_id: b.id.clone(), binding_version: b.version,
            binding_epoch: b.epoch, credential_epoch: b.credential_epoch,
            custody_receipt_id: b.custody_receipt_id.clone(),
            provider_chat_id: r.provider_chat_id.clone(),
        }, start.max(r.observed_at)));
    }
    pins
}

fn merge_inbox(rows: &mut Rows, inbox: &InboxState, pins: &Pins, now: i64) {
    if pins.is_empty() { return; }
    // Select before validating the projection. An incomplete or quarantined latest
    // update must not resurrect an earlier positive result.
    let mut latest: BTreeMap<_, (&InboxRecord, bool, u64)> = BTreeMap::new();
    for row in inbox.records.values() {
        let c = &row.coordinates;
        let Some((pin, start)) = pins.get(&c.resource_id) else { continue };
        if pin != c || row.received_at < *start { continue; }
        let SyntheticUpdate::MembershipSnapshot { provider_user_id, .. } = &row.update;
        let key = (provider_user_id, &c.resource_id);
        let seq = row.update.update_id();
        latest.entry(key).and_modify(|(prev, tied, high)| {
            *high = (*high).max(seq);
            if row.received_at > prev.received_at {
                *prev = row;
                *tied = false;
            } else if row.received_at == prev.received_at {
                *tied = true;
            }
        }).or_insert((row, false, seq));
    }
    for ((user, resource), (row, tied, high)) in latest {
        let Ok(uid) = user.parse::<u64>() else { continue };
        if tied || uid == 0 || uid > 9_007_199_254_740_991 || uid.to_string() != *user
            || row.received_at > now || row.update.update_id() != high
            || inbox.records.get(&row.event_id) != Some(row)
            || ingress::normalized_digest(&row.update).ok().as_ref() != Some(&row.normalized_digest)
            || consumers::require_facts(inbox, row).is_err()
        {
            continue;
        }
        let Some(fact) = inbox.facts.events.get(&row.event_id) else { continue };
        let ExternalObservation::MembershipSnapshot { provider_user_id, membership } =
            &fact.external_observation else { continue };
        if provider_user_id != user || fact.applications.values().any(|a| a.applied_at > now) {
            continue;
        }
        // Live ingress normalizes restricted only when is_member is true.
        let presence = match membership {
            ObservedMembership::Present | ObservedMembership::Restricted => "PRESENT",
            ObservedMembership::Absent => "ABSENT",
            ObservedMembership::Unknown => continue,
        };
        let key = (telegram_auth::telegram_subject_id(uid), resource.clone());
        // Provider date is not persisted. Compare server timestamps, never the
        // consumer replay time. Keep the episode on a tie.
        if rows.get(&key).is_none_or(|(at, _)| *at < row.received_at) {
            rows.insert(key, (row.received_at, presence));
        }
    }
}

#[test]
fn known_latest_without_application_is_scoped_and_minimal() {
    use crate::{authority::model::Resource, core_ops::entry::model::ObservationPresence::*};
    let mut s = MfaState::default();
    s.authority.resources.insert("r".into(), Resource {
        id: "r".into(), project_id: "p".into(), status: ResourceStatus::Active, version: 1,
    });
    s.management_ops.resources.insert("r".into(), serde_json::from_value(json!({
        "resource_id":"r","tenant_id":"p","community_id":"c","name":"private",
        "resource_type":"GROUP","kind":"TELEGRAM_GROUP","role":"PRIMARY","state":"ACTIVE",
        "guard_capability":"UNKNOWN","guard_assignment":"UNASSIGNED","version":1,
        "created_at_secs":1,"updated_at_secs":1
    })).unwrap());
    for (id, subject, generation, presence, community) in [
        ("z", "subj-tg-1", 1, Present, "c"),
        ("a", "subj-tg-1", 2, Absent, "c"),
        ("b", "subj-tg-1", 3, Present, "other"),
        ("d", "subj-tg-2", 1, Unknown, "c"),
        ("e", "subj-tg-03", 1, Present, "c"),
        ("f", "unconfirmed", 1, Present, "c"),
        ("g", "subj-tg-3", 1, Present, "c"),
    ] {
        s.entry.episodes.insert(id.into(), EntryEpisodeRecord {
            episode_id: id.into(), tenant_id: "p".into(), community_id: community.into(),
            resource_id: "r".into(), subject_id: subject.into(), entry_generation: generation,
            telegram_observation: presence, ..Default::default()
        });
    }
    assert_eq!(json!(observations(&s, "p", "c", "aud", 10)), json!([
        {"subject_id":"subj-tg-1","resource_id":"r","presence":"ABSENT"},
        {"subject_id":"subj-tg-2","resource_id":"r","presence":"UNKNOWN"},
        {"subject_id":"subj-tg-3","resource_id":"r","presence":"PRESENT"}
    ]));
    s.authority.resources.get_mut("r").unwrap().project_id = "foreign".into();
    assert!(observations(&s, "p", "c", "aud", 10).is_empty());
}

#[test]
fn known_inbox_requires_complete_current_target_and_newer_observation() {
    use crate::event_inbox::{
        consumers::{ApplicationResult, ConsumerId, ConsumerProgress},
        facts::{self, FactConsumer}, model::MembershipStatus,
    };
    let pin = IngressCoordinates {
        bot_id: "9".into(), project_id: "p".into(), binding_id: "b".into(),
        binding_version: 2, binding_epoch: 3, credential_epoch: 4,
        custody_receipt_id: "receipt".into(), resource_id: "r".into(),
        resource_version: 5, provider_chat_id: "-42".into(),
    };
    let mut pins = Pins::from([("r".into(), (pin.clone(), 1))]);
    let mut inbox = InboxState::default();
    let update = SyntheticUpdate::MembershipSnapshot {
        update_id: 7, provider_chat_id: "-42".into(), provider_user_id: "123".into(),
        membership: MembershipStatus::Present,
    };
    let digest = ingress::normalized_digest(&update).unwrap();
    let event = "event-7".to_owned();
    let record = InboxRecord {
        event_id: event.clone(), coordinates: pin, normalized_digest: digest.clone(),
        update, received_at: 10, quarantined: false,
    };
    inbox.records.insert(event.clone(), record.clone());
    inbox.dedup.entry("9".into()).or_default().insert(7, event.clone());
    let mut rows = Rows::new();
    for (consumer, kind) in [
        (ConsumerId::ObservationProjection, FactConsumer::Observations),
        (ConsumerId::LocalReviewProjection, FactConsumer::LocalReview),
    ] {
        merge_inbox(&mut rows, &inbox, &pins, 20);
        assert!(rows.is_empty());
        let fact_ids = facts::apply(&mut inbox.facts, &record, kind, 15).unwrap();
        let id = inbox.facts.events[&event].applications[&kind].result_id.clone();
        inbox.consumers.progress.entry(event.clone()).or_default().insert(consumer, ConsumerProgress {
            event_id: event.clone(), digest: digest.clone(), consumer, result_id: id.clone(), applied_at: 15,
        });
        inbox.consumers.results.insert(id.clone(), ApplicationResult {
            id, event_id: event.clone(), digest: digest.clone(), consumer, fact_ids, applied_at: 15,
        });
    }
    merge_inbox(&mut rows, &inbox, &pins, 20);
    let key = ("subj-tg-123".to_owned(), "r".to_owned());
    assert_eq!(rows, Rows::from([(key.clone(), (10, "PRESENT"))]));
    rows.insert(key.clone(), (11, "ABSENT"));
    merge_inbox(&mut rows, &inbox, &pins, 20);
    assert_eq!(rows[&key], (11, "ABSENT"));
    rows.clear();
    pins.get_mut("r").unwrap().0.credential_epoch += 1;
    merge_inbox(&mut rows, &inbox, &pins, 20);
    assert!(rows.is_empty());
    pins.get_mut("r").unwrap().0.credential_epoch -= 1;
    inbox.records.get_mut(&event).unwrap().quarantined = true;
    merge_inbox(&mut rows, &inbox, &pins, 20);
    assert!(rows.is_empty());
}
