//! One volunteer, one confirmed instruction, one explicit acknowledgement.
use super::{
    ack, notice_target, reader, sha256_payload_hex, volunteers,
    model::{
        CohortItemState, FtNotice, MigrationCandidateRecord, MigrationCohortRecord,
        MigrationPhase, MigrationPlanRecord, MigrationPlanState,
    },
};
use crate::{
    authority::model::{Project, ProjectStatus, Resource, ResourceStatus},
    core_ops::{
        entry::model::{EntryPolicyRecord, EntryPolicyState},
        ft_projects,
        home_projection::{CommunityHomeConfig, HomeProjectRecord, HomeProjectState, PublicationState, ResourceSetupRecord},
    },
    event_inbox::{
        consumers::{ApplicationResult, ConsumerId, ConsumerProgress},
        facts::{self, FactConsumer},
        ingress,
        model::{InboxRecord, MembershipStatus, SyntheticUpdate},
        shared::IngressCoordinates,
    },
    mfa::MfaState,
};
use serde_json::json;

const RID: &str = "primary";
const OWNER: &str = "subj-tg-42";

fn active_group() -> (MfaState, IngressCoordinates) {
    let mut state = MfaState::default();
    let id = "ft-project-0123456789abcdef0123456789abcdef".to_owned();
    let community = "ft-community-42".to_owned();
    let owner = OWNER;
    let name = "Test";
    let description = "";
    let locale = state.platform_settings.presentation.default_locale.clone();
    state.authority.version += 1;
    state.authority.projects.insert(
        id.clone(),
        Project {
            id: id.clone(),
            owner_subject_id: owner.into(),
            ownership_epoch: 1,
            version: 1,
            status: ProjectStatus::Staged,
        },
    );
    state.ux_home.projects.insert(
        id.clone(),
        HomeProjectRecord {
            project_id: id.clone(),
            name: name.into(),
            version: 1,
            state: HomeProjectState::Staged,
            community_id: community.clone(),
            default_locale: locale.clone(),
            resource_setup: None,
        },
    );
    state.ux_home.communities.insert(
        community.clone(),
        CommunityHomeConfig {
            community_id: community,
            tenant_id: id.clone(),
            name: name.into(),
            description: description.into(),
            publication_state: PublicationState::Unconfigured,
            default_locale: locale,
            rules: None,
            primary_resource_id: None,
        },
    );
    state.ft_projects = serde_json::from_value(json!({
        "owners": {(owner): {"version":1,"selected":id,"progress":{
            (id.clone()): {"ownership_epoch":1,"step":"project"}
        }}},
        "personal": {(id.clone()): {"owner":owner,"session":"session","audience":"bot-1","created_at":10}}
    })).unwrap();
    ft_projects::activate_personal(&mut state, owner, &id, 1, 11).unwrap();
    let h = state.ux_home.projects.get_mut(&id).unwrap();
    let cid = h.community_id.clone();
    h.resource_setup = Some(ResourceSetupRecord {
        community_id: cid.clone(),
        community_version: 1,
        primary_resource_id: RID.into(),
        resource_version: 2,
    });
    state.ux_home
        .communities
        .get_mut(&cid)
        .unwrap()
        .primary_resource_id = Some(RID.into());
    state.authority.resources.insert(
        RID.into(),
        Resource {
            id: RID.into(),
            project_id: id.clone(),
            version: 2,
            status: ResourceStatus::Active,
        },
    );
    state.management_ops.resources.insert(RID.into(),serde_json::from_value(json!({
        "resource_id":RID,"tenant_id":id,"community_id":cid,"name":"Test","resource_type":"GROUP","kind":"UNVERIFIED_TELEGRAM",
        "role":"PRIMARY","state":"ACTIVE","provider_chat_id":"-123","can_invite_users":true,"is_administrator":true,
        "evidence_id":"evidence","guard_capability":"CAPABLE","guard_assignment":"UNASSIGNED",
        "version":2,"created_at_secs":12,"updated_at_secs":15
    })).unwrap());
    state.byob.bindings.insert("binding".into(),serde_json::from_value(json!({
        "id":"binding","project_id":id,"bot_id":"9","primary_resource_id":RID,"version":2,"epoch":1,
        "status":"ACTIVE","custody_receipt_id":"receipt","staged_by":OWNER,"audience":"bot-1",
        "ownership_epoch":1,"created_at":13,"activated_at":15,"control_evidence_id":"evidence"
    })).unwrap());
    state.management_ops.bindings.insert("binding".into(),serde_json::from_value(json!({
        "binding_id":"binding","project_id":id,"bot_id":"9","primary_resource_id":RID,
        "custody_receipt_id":"receipt","binding_state":"ACTIVE","binding_epoch":1,"credential_epoch":1,
        "version":2,"rights":["is_administrator","can_invite_users"],"guard_capable":true,"guard_assigned":false,
        "external_state":"OBSERVED_ONLY","created_at_secs":13,"updated_at_secs":15
    })).unwrap());
    state.byob.resources.records.insert(RID.into(),serde_json::from_value(json!({
        "target":{"project_id":id,"binding_id":"binding","binding_version":2,"binding_epoch":1,
            "bot_id":"9","resource_id":RID,"resource_version":0},
        "version":1,"provider_chat_id":"-123","provider_actor_id":"42","controller_subject_id":OWNER,
        "audience":"bot-1","rights":{"is_administrator":true,"can_invite_users":true,
            "can_restrict_members":false,"can_delete_messages":false,"can_post_messages":false},
        "observed_at":14,"control_expires_at":314
    })).unwrap());
    state.entry.policies.insert(RID.into(), EntryPolicyRecord {
        id: "policy".into(), version: 1, policy_revision: 1, tenant_id: id.clone(),
        community_id: cid, resource_id: RID.into(), state: EntryPolicyState::Published,
        created_at_secs: 16, updated_at_secs: 16, ..Default::default()
    });
    let pin = IngressCoordinates {
        project_id: id, resource_id: RID.into(), resource_version: 1, bot_id: "9".into(),
        binding_id: "binding".into(), binding_version: 2, binding_epoch: 1, credential_epoch: 1,
        custody_receipt_id: "receipt".into(), provider_chat_id: "-123".into(),
    };
    (state, pin)
}

fn volunteer(state: &mut MfaState, pin: &IngressCoordinates) -> MigrationCandidateRecord {
    let inbox = &mut state.event_inbox;
    let update = SyntheticUpdate::MembershipSnapshot {
        update_id: 7, provider_chat_id: pin.provider_chat_id.clone(), provider_user_id: "123".into(),
        membership: MembershipStatus::Present,
    };
    let digest = ingress::normalized_digest(&update).unwrap();
    let event = "event-7".to_owned();
    let record = InboxRecord {
        event_id: event.clone(), coordinates: pin.clone(), normalized_digest: digest.clone(),
        update, received_at: 17, quarantined: false,
    };
    inbox.records.insert(event.clone(), record.clone());
    inbox.dedup.entry("9".into()).or_default().insert(7, event.clone());
    for (consumer, kind) in [
        (ConsumerId::ObservationProjection, FactConsumer::Observations),
        (ConsumerId::LocalReviewProjection, FactConsumer::LocalReview),
    ] {
        let fact_ids = facts::apply(&mut inbox.facts, &record, kind, 18).unwrap();
        let id = inbox.facts.events[&event].applications[&kind].result_id.clone();
        inbox.consumers.progress.entry(event.clone()).or_default().insert(consumer, ConsumerProgress {
            event_id: event.clone(), digest: digest.clone(), consumer, result_id: id.clone(), applied_at: 18,
        });
        inbox.consumers.results.insert(id.clone(), ApplicationResult {
            id, event_id: event.clone(), digest: digest.clone(), consumer, fact_ids, applied_at: 18,
        });
    }
    volunteers::record_choice(state, pin, 123, 8, 19, 19, true);
    let candidates = volunteers::current(state, &pin.project_id, "bot-1", 20);
    assert_eq!(candidates.len(), 1);
    candidates.into_values().next().unwrap()
}

#[test]
fn ft_migration_ack_reconciles_only_the_volunteers_confirmed_reply_once() {
    let (mut state, pin) = active_group();
    let candidate = volunteer(&mut state, &pin);
    let plan = MigrationPlanRecord {
        migration_id: "plan".into(), tenant_id: pin.project_id.clone(),
        community_id: candidate.community_id, resource_id: RID.into(),
        entry_policy_id: "policy".into(), entry_policy_revision: 1,
        binding_epoch: pin.binding_epoch, version: 2, state: MigrationPlanState::Running,
        phase: Some(MigrationPhase::Grace), known_count: 1, pending_count: 1,
        progress_watermark: "1".into(), created_at_secs: 20, updated_at_secs: 21,
        notice_at: 22, grace_until: 22 + 14 * 86400, deadline_at: 22 + 30 * 86400,
        instruction_ru: "Инструкция".into(), instruction_en: "Instructions".into(),
        ..Default::default()
    };
    state.migration.plans.insert(plan.migration_id.clone(), plan);
    state.migration.cohorts.insert("row".into(), MigrationCohortRecord {
        cohort_id: "row".into(), plan_id: "plan".into(), tenant_id: pin.project_id.clone(),
        subject_id: candidate.subject_id, source_observation_id: candidate.source_observation_id,
        snapshot_ordinal: 1, state: CohortItemState::Pending,
        external_observation: "UNKNOWN".into(), updated_at_secs: 20, ..Default::default()
    });

    // Use the real /migration_notice selector and the persisted receipt shape from notice.rs.
    let (migration_id, subject_id, plan_version, _) =
        notice_target::target(&state, &pin, 123, 9, 23, 23).expect("eligible volunteer");
    let key = sha256_payload_hex("FT.migration.notice", &json!([pin.project_id, migration_id, subject_id]));
    state.migration.ft_notices.insert(key.clone(), FtNotice {
        coordinates: pin.clone(), migration_id, subject_id, plan_version,
        update_id: 9, sent_at: 23, reserved_at: 23, attempted_at: Some(24),
        confirmed_at: None, message_id: None,
    });

    let reconciled = |s: &MfaState| {
        reader::finish_reconciled(&s.migration, &s.entry, &s.migration.plans["plan"])
    };
    let grants = state.spaces.grants.clone();
    let episodes = state.entry.episodes.clone();
    assert!(!reconciled(&state));
    assert!(!ack::apply(&mut state, &pin, 123, 10, 25, 77, 25));
    let receipt = state.migration.ft_notices.get_mut(&key).unwrap();
    receipt.confirmed_at = Some(26);
    receipt.message_id = Some(77);
    assert!(!ack::apply(&mut state, &pin, 124, 11, 27, 77, 27));
    assert!(!ack::apply(&mut state, &pin, 123, 12, 28, 78, 28));
    assert!(!reconciled(&state));

    assert!(ack::apply(&mut state, &pin, 123, 13, 29, 77, 29));
    assert!(reconciled(&state));
    assert!(!ack::apply(&mut state, &pin, 123, 13, 29, 77, 29));
    assert!(!ack::apply(&mut state, &pin, 123, 14, 30, 77, 30));
    assert!(reconciled(&state));
    let plan = &state.migration.plans["plan"];
    assert_eq!((plan.completed_count, plan.pending_count, plan.failed_count), (1, 0, 0));
    assert!(!plan.enforcement_authorized);
    assert!(plan.enforcement_receipt_id.is_none());
    assert_eq!(state.spaces.grants, grants);
    assert_eq!(state.entry.episodes, episodes);
}
