//! A private BYOB command authorizes inclusion in the volunteer list only.
//! It is not an admission decision, DM permission or delivery receipt.
use super::{model::{CandidateVerification, FtMigrationChoice, MigrationCandidateRecord}, sha256_payload_hex};
use crate::{
    core_ops::{access_queue::migration_presence, entry::model::EntryLocalDecision, telegram_auth},
    event_inbox::shared::IngressCoordinates, mfa::MfaState,
};
use serde_json::json;
use std::collections::BTreeMap;

fn choice_key(project: &str, resource: &str, subject: &str) -> String {
    sha256_payload_hex("ft-migration-choice", &json!([project,resource,subject]))
}

pub(crate) fn record_choice(
    state: &mut MfaState, pin: &IngressCoordinates, chat: i64,
    update_id: i64, sent_at: i64, now: i64, join: bool,
) {
    if !pin.project_id.starts_with("ft-project-") || chat <= 0 || update_id <= 0
        || sent_at <= 0 || sent_at > now { return; }
    let subject = telegram_auth::telegram_subject_id(chat as u64);
    let key = choice_key(&pin.project_id, &pin.resource_id, &subject);
    let previous = state.migration.ft_choices.get(&key);
    if previous.is_some_and(|v| v.sent_at > sent_at ||
        (v.coordinates.bot_id == pin.bot_id && v.update_id == update_id) ||
        (v.sent_at == sent_at && v.update_id > update_id))
    {
        return;
    }
    if !join {
        if let Some(old) = state.migration.ft_choices.get_mut(&key) {
            old.opted_in = false;
            old.sent_at = sent_at;
            old.update_id = update_id;
            old.coordinates = pin.clone();
            old.event_id.clear();
        }
        return;
    }
    let Some(binding) = state.byob.bindings.get(&pin.binding_id) else { return };
    let Some(group) = state.management_ops.resources.get(&pin.resource_id) else { return };
    let observed = migration_presence(state, &pin.project_id, &group.community_id, &binding.audience, now);
    let Some((_, _, event_id, _, _)) = observed.into_iter().find(|(s,r,event,seq,_)|
        s == &subject && r == &pin.resource_id && *seq < update_id as u64
        && state.event_inbox.records.get(event).is_some_and(|e| &e.coordinates == pin))
        else { return };
    if previous.is_some_and(|v| v.opted_in && v.coordinates == *pin && v.event_id == event_id) {
        return;
    }
    state.migration.ft_choices.insert(key, FtMigrationChoice {
        coordinates:pin.clone(), subject_id:subject, event_id, update_id, sent_at, opted_in:true,
    });
}

// Rebuild under the same lock used by preview, commit and activation. Never
// persist the projection. The watermark covers both observation and choice.
pub(super) fn current(state: &MfaState, tenant: &str, audience: &str, now: i64)
    -> BTreeMap<String, MigrationCandidateRecord>
{
    let Some(project) = state.ux_home.projects.get(tenant) else { return BTreeMap::new() };
    let community = &project.community_id;
    let observations = migration_presence(state, tenant, community, audience, now);
    matching(state, tenant, community, now, observations)
}

fn matching(state: &MfaState, tenant: &str, community: &str, now: i64,
    observations: Vec<(String,String,String,u64,i64)>) -> BTreeMap<String, MigrationCandidateRecord>
{
    let mut result = BTreeMap::new();
    for (subject, resource, event, seq, observed) in observations {
        let key = choice_key(tenant, &resource, &subject);
        let Some(opt) = state.migration.ft_choices.get(&key) else { continue };
        if !opt.opted_in || opt.subject_id != subject || opt.event_id != event
            || opt.sent_at <= 0 || opt.sent_at > now || opt.update_id <= 0 || opt.update_id as u64 <= seq
            || !state.event_inbox.records.get(&event).is_some_and(|e| e.coordinates == opt.coordinates)
        { continue; }
        let episode = state.entry.episodes.values().filter(|e|
            e.tenant_id == tenant && e.community_id == community &&
            e.subject_id == subject && e.resource_id == resource)
            .max_by_key(|e| (e.entry_generation, e.updated_at_secs));
        let exempt = episode.is_some_and(|e| e.local_decision == EntryLocalDecision::Approved);
        let source = sha256_payload_hex("ft-migration-observation", &json!([
            event,opt.update_id,opt.sent_at,episode.map(|e| e.entry_generation)
        ]));
        result.insert(key.clone(), MigrationCandidateRecord {
            candidate_id:key, tenant_id:tenant.to_owned(), community_id:community.to_owned(),
            resource_id:resource, display_label:subject.clone(), subject_id:subject,
            source_observation_id:source, observed_at_secs:observed,
            verification: if exempt { CandidateVerification::ExcludedOrExempt }
                else { CandidateVerification::VerifiedEligible },
            exempt_reason:exempt.then(|| "ALREADY_APPROVED".to_string()),
        });
    }
    result
}

#[test]
fn ft_migration_rechecks_presence_and_honors_withdrawal() {
    use crate::event_inbox::model::{InboxRecord, MembershipStatus, SyntheticUpdate};
    let mut state = MfaState::default();
    let project = "ft-project-1";
    let subject = telegram_auth::telegram_subject_id(42);
    let pin = IngressCoordinates {
        bot_id:"1".into(), project_id:project.into(), binding_id:"b".into(),
        binding_version:1,binding_epoch:1,credential_epoch:1,custody_receipt_id:"custody".into(),
        resource_id:"r".into(),resource_version:1,provider_chat_id:"-1".into(),
    };
    let key = choice_key(project, "r", &subject);
    state.event_inbox.records.insert("e".into(), InboxRecord {
        event_id:"e".into(), coordinates:pin.clone(), received_at:1, quarantined:false,
        normalized_digest:"a".repeat(64),update:SyntheticUpdate::MembershipSnapshot {
            update_id:5,provider_chat_id:"-1".into(),provider_user_id:"42".into(),
            membership:MembershipStatus::Present,
        },
    });
    let read = |s:&MfaState| matching(s,project,"c",10,vec![(subject.clone(),"r".into(),"e".into(),5,1)]);
    assert!(read(&state).is_empty());
    state.migration.ft_choices.insert(key.clone(), FtMigrationChoice {
        coordinates:pin.clone(),subject_id:subject.clone(),event_id:"e".into(),
        update_id:6,sent_at:2,opted_in:true,
    });
    assert_eq!(read(&state)[&key].verification, CandidateVerification::VerifiedEligible);
    assert!(matching(&state, project, "c", 10, vec![]).is_empty());
    state.migration.ft_choices.get_mut(&key).unwrap().coordinates.binding_epoch += 1;
    assert!(read(&state).is_empty());
    state.migration.ft_choices.get_mut(&key).unwrap().coordinates = pin.clone();
    record_choice(&mut state,&pin,42,7,3,10,false);
    assert!(read(&state).is_empty());
    record_choice(&mut state,&pin,42,6,2,10,true);
    assert!(read(&state).is_empty());
}
