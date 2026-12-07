//! DEV-29 Wave 2 (S3): `FC-ENTRY-STRICT` — Closed managed-route strict entry,
//! `CHAT_JOIN_REQUEST` generation binding, independent guard query deadline vs 7d form TTL,
//! and strict no-implicit-access admission guardrails.
//!
//! Security & domain invariants:
//! - Valid managed `STRICT` join requests ALWAYS allocate a fresh monotonic `entry_generation`
//!   and never repurpose an existing active/expired episode or `GuardQueryRecord`.
//! - Freezes `(policy.id, policy.policy_revision, policy.mode)` onto each `EntryEpisodeRecord`
//!   at creation time so subsequent policy updates never rewrite historical episodes.
//! - Keeps `GuardQuery` timing (`webapp_deadline_secs = ts + 10`, `query_expires_at_secs = ts + 300`)
//!   strictly independent from 7-day onboarding submission TTL (`+ 604_800s`).
//! - Fails closed with ZERO `GuardQuery` and ZERO implicit access whenever bot rights are lost,
//!   guard capability/assignment is missing or degraded, resource kind is unsupported, or route
//!   bypassed managed `STRICT` entry.
//! - NEVER sets `telegram_observation = ObservationPresence::Present` without verified Telegram
//!   observation.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero ambient clock calls).

use super::{
    format_utc_rfc3339, fresh_id,
    model::{
        EntryControlState, EntryEpisodeRecord, EntryError, EntryLocalDecision, EntryMode,
        EntryOperationRecord, EntryOperationState, GUARD_QUERY_TTL_SECS, GUARD_WEBAPP_WINDOW_SECS,
        GuardQueryRecord, GuardQueryState, ObservationPresence, RecoveryAction, ResourceKind,
        RouteClassification, TriState, is_valid_opaque_id,
    },
};
use crate::core_ops::onboarding::model::{DEFAULT_SUBMISSION_TTL_SECS, OnboardingState};
use serde::Deserialize;
use serde_json::{Value, json};

const CMD_TG_M01_WEBAPP: &str = "TG-M01 sendChatJoinRequestWebApp";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TestingChatJoinRequestPayload {
    #[serde(default)]
    kind: Option<String>,
    resource_id: String,
    community_id: String,
    subject_id: String,
    via_managed_route: bool,
    #[serde(default)]
    submission_id: Option<String>,
    #[serde(default)]
    now_secs: Option<i64>,
}

fn next_entry_generation_for_subject(
    entry: &EntryControlState,
    tenant_id: &str,
    resource_id: &str,
    subject_id: &str,
) -> u64 {
    let max_existing = entry
        .episodes
        .values()
        .filter(|ep| {
            ep.tenant_id == tenant_id
                && ep.resource_id == resource_id
                && ep.subject_id == subject_id
        })
        .map(|ep| ep.entry_generation)
        .max()
        .unwrap_or(0);
    max_existing.saturating_add(1)
}

fn resolve_linked_submission(
    onboarding: &OnboardingState,
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
    explicit_submission_id: Option<&str>,
    ts: i64,
) -> Result<(Option<String>, Option<String>, Option<i64>), EntryError> {
    if let Some(sid) = explicit_submission_id {
        if let Some(sub) = onboarding.submissions.get(sid) {
            if sub.tenant_id != tenant_id
                || sub.community_id != community_id
                || sub.subject_id != subject_id
            {
                return Err(EntryError::not_found("SUBMISSION_NOT_FOUND"));
            }
            let state_str = onboarding.effective_submission_state_str(sub, ts).to_owned();
            return Ok((
                Some(sub.submission_id.clone()),
                Some(state_str),
                Some(sub.expires_at_secs),
            ));
        }
        return Ok((
            Some(sid.to_owned()),
            Some("IN_PROGRESS".to_owned()),
            Some(ts.saturating_add(DEFAULT_SUBMISSION_TTL_SECS)),
        ));
    }

    if let Some(latest) = onboarding.latest_submission_for_subject(community_id, subject_id) {
        if latest.tenant_id == tenant_id && !onboarding.is_submission_deleted(&latest.submission_id)
        {
            let state_str = onboarding
                .effective_submission_state_str(latest, ts)
                .to_owned();
            return Ok((
                Some(latest.submission_id.clone()),
                Some(state_str),
                Some(latest.expires_at_secs),
            ));
        }
    }

    Ok((
        None,
        None,
        Some(ts.saturating_add(DEFAULT_SUBMISSION_TTL_SECS)),
    ))
}

/// Handles `POST /v2/testing/entry-event` (`kind: "CHAT_JOIN_REQUEST"`).
pub fn handle_testing_chat_join_request(
    entry: &mut EntryControlState,
    onboarding: &OnboardingState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, EntryError> {
    let parsed: TestingChatJoinRequestPayload = serde_json::from_value(payload.clone())
        .map_err(|_| EntryError::invalid_request("INVALID_CHAT_JOIN_REQUEST_PAYLOAD"))?;

    if let Some(ref kind) = parsed.kind {
        if kind != "CHAT_JOIN_REQUEST" {
            return Err(EntryError::invalid_request_field(
                "INVALID_EVENT_KIND",
                "kind",
                "FORMAT",
            ));
        }
    }
    if !is_valid_opaque_id(&parsed.resource_id) {
        return Err(EntryError::invalid_request_field(
            "INVALID_RESOURCE_ID",
            "resource_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&parsed.community_id) {
        return Err(EntryError::invalid_request_field(
            "INVALID_COMMUNITY_ID",
            "community_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(&parsed.subject_id) {
        return Err(EntryError::invalid_request_field(
            "INVALID_SUBJECT_ID",
            "subject_id",
            "FORMAT",
        ));
    }
    if let Some(ref sid) = parsed.submission_id {
        if !is_valid_opaque_id(sid) {
            return Err(EntryError::invalid_request_field(
                "INVALID_SUBMISSION_ID",
                "submission_id",
                "FORMAT",
            ));
        }
    }

    let ts = parsed.now_secs.unwrap_or(now_secs);
    if ts <= 0 {
        return Err(EntryError::invalid_request_field(
            "INVALID_TIMESTAMP",
            "now_secs",
            "RANGE",
        ));
    }

    let Some(meta) = entry.resource_meta.get(&parsed.resource_id).cloned() else {
        return Err(EntryError::not_found("RESOURCE_META_NOT_FOUND"));
    };
    let Some(policy) = entry.policies.get(&parsed.resource_id).cloned() else {
        return Err(EntryError::not_found("ENTRY_POLICY_NOT_FOUND"));
    };

    if policy.tenant_id != meta.tenant_id || policy.community_id != parsed.community_id {
        return Err(EntryError::not_found("RESOURCE_COMMUNITY_MISMATCH"));
    }
    if let Some(ref meta_comm) = meta.community_id {
        if meta_comm != &parsed.community_id {
            return Err(EntryError::not_found("RESOURCE_COMMUNITY_MISMATCH"));
        }
    }

    let (submission_id, submission_state, submission_ttl_expires_at_secs) =
        resolve_linked_submission(
            onboarding,
            &policy.tenant_id,
            &parsed.community_id,
            &parsed.subject_id,
            parsed.submission_id.as_deref(),
            ts,
        )?;

    let entry_generation = next_entry_generation_for_subject(
        entry,
        &policy.tenant_id,
        &parsed.resource_id,
        &parsed.subject_id,
    );
    let episode_id = fresh_id(entry, "ep");

    let guard_ready = meta.guard_capable == TriState::True
        && meta.guard_assigned == TriState::True
        && !meta.degraded
        && meta.resource_kind != ResourceKind::BasicGroup
        && meta.resource_kind != ResourceKind::Channel;

    let mut created_query: Option<GuardQueryRecord> = None;
    let mut created_operation_id: Option<String> = None;

    let episode = if !meta.bot_is_admin || !meta.can_invite_users {
        // Bot rights lost: strictly block with RightsLost / EntryUnavailable / Support,
        // ZERO GuardQuery and ZERO silent access.
        EntryEpisodeRecord {
            episode_id: episode_id.clone(),
            tenant_id: policy.tenant_id.clone(),
            community_id: parsed.community_id.clone(),
            resource_id: parsed.resource_id.clone(),
            subject_id: parsed.subject_id.clone(),
            entry_generation,
            frozen_policy_id: policy.id.clone(),
            frozen_policy_revision: policy.policy_revision,
            frozen_entry_mode: policy.mode,
            submission_id,
            submission_state,
            submission_ttl_expires_at_secs,
            local_decision: EntryLocalDecision::EntryUnavailable,
            route_classification: RouteClassification::RightsLost,
            recovery_action: Some(RecoveryAction::Support),
            telegram_observation: ObservationPresence::Unknown,
            channel_read_observed: false,
            discussion_member_observed: ObservationPresence::Unknown,
            created_at_secs: ts,
            updated_at_secs: ts,
        }
    } else if meta.resource_kind == ResourceKind::Channel {
        // Broadcast channel read-only: no guard query, no silent admission.
        EntryEpisodeRecord {
            episode_id: episode_id.clone(),
            tenant_id: policy.tenant_id.clone(),
            community_id: parsed.community_id.clone(),
            resource_id: parsed.resource_id.clone(),
            subject_id: parsed.subject_id.clone(),
            entry_generation,
            frozen_policy_id: policy.id.clone(),
            frozen_policy_revision: policy.policy_revision,
            frozen_entry_mode: policy.mode,
            submission_id,
            submission_state,
            submission_ttl_expires_at_secs,
            local_decision: EntryLocalDecision::EntryUnavailable,
            route_classification: RouteClassification::ChannelReadOnly,
            recovery_action: Some(RecoveryAction::Unavailable),
            telegram_observation: ObservationPresence::Unknown,
            channel_read_observed: false,
            discussion_member_observed: ObservationPresence::Unknown,
            created_at_secs: ts,
            updated_at_secs: ts,
        }
    } else if policy.mode == EntryMode::Strict && (!parsed.via_managed_route || !guard_ready) {
        // STRICT mode degraded or bypassed route: NO guard query, NEVER grant silent access.
        let (classification, recovery) = if !guard_ready {
            (RouteClassification::MissingGuard, RecoveryAction::Support)
        } else {
            (RouteClassification::OldInviteLink, RecoveryAction::Complete)
        };
        EntryEpisodeRecord {
            episode_id: episode_id.clone(),
            tenant_id: policy.tenant_id.clone(),
            community_id: parsed.community_id.clone(),
            resource_id: parsed.resource_id.clone(),
            subject_id: parsed.subject_id.clone(),
            entry_generation,
            frozen_policy_id: policy.id.clone(),
            frozen_policy_revision: policy.policy_revision,
            frozen_entry_mode: policy.mode,
            submission_id,
            submission_state,
            submission_ttl_expires_at_secs,
            local_decision: EntryLocalDecision::FallbackRequired,
            route_classification: classification,
            recovery_action: Some(recovery),
            telegram_observation: ObservationPresence::Unknown,
            channel_read_observed: false,
            discussion_member_observed: ObservationPresence::Unknown,
            created_at_secs: ts,
            updated_at_secs: ts,
        }
    } else if policy.mode == EntryMode::Strict && parsed.via_managed_route && guard_ready {
        // Valid managed STRICT route: fresh generation, frozen STRICT snapshot, active GuardQuery
        // (10s WebApp window, 300s query TTL independent of 7d form TTL), durable TG-M01 Operation,
        // and telegram_observation strictly Absent (no implicit access).
        let query_id = fresh_id(entry, "gq");
        let operation_id = fresh_id(entry, "op-entry");
        let webapp_deadline_secs = ts.saturating_add(GUARD_WEBAPP_WINDOW_SECS);
        let query_expires_at_secs = ts.saturating_add(GUARD_QUERY_TTL_SECS);

        let guard_query = GuardQueryRecord {
            query_id: query_id.clone(),
            tenant_id: policy.tenant_id.clone(),
            resource_id: parsed.resource_id.clone(),
            community_id: parsed.community_id.clone(),
            subject_id: parsed.subject_id.clone(),
            episode_id: episode_id.clone(),
            entry_generation,
            state: GuardQueryState::Active,
            created_at_secs: ts,
            webapp_deadline_secs,
            query_expires_at_secs,
            answered_at_secs: None,
            answer_action: None,
            operation_id: Some(operation_id.clone()),
        };

        let op_record = EntryOperationRecord {
            id: operation_id.clone(),
            version: 1,
            created_at_secs: ts,
            updated_at_secs: ts,
            tenant_id: policy.tenant_id.clone(),
            resource_id: parsed.resource_id.clone(),
            actor_id: parsed.subject_id.clone(),
            intent_id: query_id.clone(),
            command_id: CMD_TG_M01_WEBAPP.to_owned(),
            decision_version: policy.policy_revision,
            binding_epoch: 1,
            proof_id: None,
            cause_root_id: Some(episode_id.clone()),
            deadline_secs: Some(webapp_deadline_secs),
            reason_code: Some("GUARD_WEBAPP_DISPATCHED".to_owned()),
            state: EntryOperationState::Running,
            dispatched_at_secs: Some(ts),
            observed_at_secs: ts,
            telegram_observation: ObservationPresence::Absent,
            local_decision_ref: Some(episode_id.clone()),
            summary: "TG-M01 sendChatJoinRequestWebApp dispatched for managed STRICT entry (10s WebApp window; awaiting explicit guard decision).".to_owned(),
        };

        entry.guard_queries.insert(query_id, guard_query.clone());
        entry.operations.insert(operation_id.clone(), op_record);
        created_query = Some(guard_query);
        created_operation_id = Some(operation_id);

        EntryEpisodeRecord {
            episode_id: episode_id.clone(),
            tenant_id: policy.tenant_id.clone(),
            community_id: parsed.community_id.clone(),
            resource_id: parsed.resource_id.clone(),
            subject_id: parsed.subject_id.clone(),
            entry_generation,
            frozen_policy_id: policy.id.clone(),
            frozen_policy_revision: policy.policy_revision,
            frozen_entry_mode: EntryMode::Strict,
            submission_id,
            submission_state,
            submission_ttl_expires_at_secs,
            local_decision: EntryLocalDecision::Pending,
            route_classification: RouteClassification::ManagedStrict,
            recovery_action: None,
            telegram_observation: ObservationPresence::Absent,
            channel_read_observed: false,
            discussion_member_observed: ObservationPresence::Unknown,
            created_at_secs: ts,
            updated_at_secs: ts,
        }
    } else {
        // Non-STRICT (`FLEXIBLE`) policy: no GuardQuery; direct to explicit flexible completion.
        let classification = if parsed.via_managed_route {
            RouteClassification::FlexibleDirect
        } else {
            RouteClassification::OldInviteLink
        };
        EntryEpisodeRecord {
            episode_id: episode_id.clone(),
            tenant_id: policy.tenant_id.clone(),
            community_id: parsed.community_id.clone(),
            resource_id: parsed.resource_id.clone(),
            subject_id: parsed.subject_id.clone(),
            entry_generation,
            frozen_policy_id: policy.id.clone(),
            frozen_policy_revision: policy.policy_revision,
            frozen_entry_mode: policy.mode,
            submission_id,
            submission_state,
            submission_ttl_expires_at_secs,
            local_decision: EntryLocalDecision::FallbackRequired,
            route_classification: classification,
            recovery_action: Some(RecoveryAction::Complete),
            telegram_observation: ObservationPresence::Unknown,
            channel_read_observed: false,
            discussion_member_observed: ObservationPresence::Unknown,
            created_at_secs: ts,
            updated_at_secs: ts,
        }
    };

    entry.episodes.insert(episode_id, episode.clone());

    Ok(json!({
        "episode_id": episode.episode_id,
        "tenant_id": episode.tenant_id,
        "community_id": episode.community_id,
        "resource_id": episode.resource_id,
        "subject_id": episode.subject_id,
        "entry_generation": episode.entry_generation,
        "frozen_policy_id": episode.frozen_policy_id,
        "frozen_policy_revision": episode.frozen_policy_revision,
        "frozen_entry_mode": episode.frozen_entry_mode.as_str(),
        "submission_id": episode.submission_id,
        "submission_state": episode.submission_state,
        "submission_ttl_expires_at": episode.submission_ttl_expires_at_secs.map(format_utc_rfc3339),
        "submission_ttl_expires_at_secs": episode.submission_ttl_expires_at_secs,
        "local_decision": episode.local_decision.as_str(),
        "route_classification": episode.route_classification.as_str(),
        "recovery_action": episode.recovery_action.map(RecoveryAction::as_str),
        "telegram_observation": episode.telegram_observation.as_str(),
        "guard_query_id": created_query.as_ref().map(|q| q.query_id.clone()),
        "guard_query_state": created_query.as_ref().map(|q| q.state.as_str()),
        "webapp_deadline_at": created_query
            .as_ref()
            .map(|q| format_utc_rfc3339(q.webapp_deadline_secs)),
        "webapp_deadline_secs": created_query.as_ref().map(|q| q.webapp_deadline_secs),
        "query_expires_at": created_query
            .as_ref()
            .map(|q| format_utc_rfc3339(q.query_expires_at_secs)),
        "query_expires_at_secs": created_query.as_ref().map(|q| q.query_expires_at_secs),
        "operation_id": created_operation_id,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_ops::{
        entry::model::{
            DEV29_SEED_TS_SECS, RESOURCE_ALPHA_BASIC, RESOURCE_ALPHA_PRIMARY, seed_dev29_fixtures,
        },
        management_ops::ManagementOpsState,
        onboarding::model::{
            OnboardingSubmissionRecord, SubmissionState, ensure_synthetic_dev27_fixtures,
        },
    };
    use crate::mfa::MfaState;

    fn seeded_states() -> (EntryControlState, OnboardingState) {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        let mut mgmt = ManagementOpsState::default();
        let mut entry = EntryControlState::default();
        seed_dev29_fixtures(&mut entry, &mut mgmt, &mut mfa.onboarding, DEV29_SEED_TS_SECS);
        (entry, mfa.onboarding)
    }

    fn seed_submission(
        onboarding: &mut OnboardingState,
        submission_id: &str,
        subject_id: &str,
        state: SubmissionState,
        created_at_secs: i64,
    ) {
        onboarding.submissions.insert(
            submission_id.to_owned(),
            OnboardingSubmissionRecord {
                submission_id: submission_id.to_owned(),
                tenant_id: "proj-alpha".to_owned(),
                community_id: "comm-alpha".to_owned(),
                subject_id: subject_id.to_owned(),
                form_id: "form-alpha-v1".to_owned(),
                form_version: 1,
                rules_version: 1,
                entry_generation: 1,
                state,
                version: 2,
                answer: None,
                accepted_rules: state == SubmissionState::Submitted,
                rules_accepted_at_secs: if state == SubmissionState::Submitted {
                    Some(created_at_secs + 5)
                } else {
                    None
                },
                initial_space_policy_id: "isp-alpha".to_owned(),
                initial_space_policy_revision: 1,
                expiry_reason: None,
                created_at_secs,
                last_activity_at_secs: created_at_secs,
                expires_at_secs: created_at_secs + DEFAULT_SUBMISSION_TTL_SECS,
                submitted_at_secs: if state == SubmissionState::Submitted {
                    Some(created_at_secs + 5)
                } else {
                    None
                },
            },
        );
    }

    #[test]
    fn managed_strict_join_request_binds_fresh_generation_frozen_snapshot_and_independent_deadlines()
    {
        let (mut entry, mut onboarding) = seeded_states();
        let ts = DEV29_SEED_TS_SECS + 120;
        seed_submission(
            &mut onboarding,
            "sub-strict-1",
            "subj-dev25-applicant",
            SubmissionState::Submitted,
            ts - 30,
        );

        let res1 = handle_testing_chat_join_request(
            &mut entry,
            &onboarding,
            &json!({
                "kind": "CHAT_JOIN_REQUEST",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "community_id": "comm-alpha",
                "subject_id": "subj-dev25-applicant",
                "via_managed_route": true,
                "now_secs": ts,
            }),
            ts,
        )
        .expect("managed STRICT join request must succeed");

        let ep1_id = res1["episode_id"].as_str().expect("episode_id").to_owned();
        let gq1_id = res1["guard_query_id"]
            .as_str()
            .expect("guard_query_id")
            .to_owned();
        let op1_id = res1["operation_id"]
            .as_str()
            .expect("operation_id")
            .to_owned();

        assert_eq!(res1["entry_generation"], 1);
        assert_eq!(res1["frozen_policy_id"], "pol-alpha-1");
        assert_eq!(res1["frozen_policy_revision"], 1);
        assert_eq!(res1["frozen_entry_mode"], "STRICT");
        assert_eq!(res1["local_decision"], "PENDING");
        assert_eq!(res1["route_classification"], "MANAGED_STRICT");
        // No implicit access: telegram_observation is ABSENT, never PRESENT
        assert_eq!(res1["telegram_observation"], "ABSENT");
        assert_eq!(res1["guard_query_state"], "ACTIVE");

        // Independent 10s WebApp window vs 300s query TTL vs 7-day form TTL
        assert_eq!(res1["webapp_deadline_secs"], ts + GUARD_WEBAPP_WINDOW_SECS);
        assert_eq!(res1["query_expires_at_secs"], ts + GUARD_QUERY_TTL_SECS);
        assert_eq!(res1["submission_id"], "sub-strict-1");
        assert_eq!(res1["submission_state"], "SUBMITTED");
        assert_eq!(
            res1["submission_ttl_expires_at_secs"],
            (ts - 30) + DEFAULT_SUBMISSION_TTL_SECS
        );
        assert!(
            res1["submission_ttl_expires_at_secs"].as_i64().unwrap()
                > res1["query_expires_at_secs"].as_i64().unwrap()
        );

        let op1 = &entry.operations[&op1_id];
        assert_eq!(op1.command_id, CMD_TG_M01_WEBAPP);
        assert_eq!(op1.state, EntryOperationState::Running);
        assert_eq!(op1.telegram_observation, ObservationPresence::Absent);
        assert_eq!(op1.local_decision_ref.as_deref(), Some(ep1_id.as_str()));

        // Mutating live policy revision afterwards MUST NOT alter frozen snapshot on ep1
        if let Some(pol) = entry.policies.get_mut(RESOURCE_ALPHA_PRIMARY) {
            pol.policy_revision = 2;
            pol.mode = EntryMode::Flexible;
        }
        assert_eq!(entry.episodes[&ep1_id].frozen_policy_revision, 1);
        assert_eq!(entry.episodes[&ep1_id].frozen_entry_mode, EntryMode::Strict);

        // Restore STRICT v2 and trigger second join request -> allocates fresh generation 2 & new query
        if let Some(pol) = entry.policies.get_mut(RESOURCE_ALPHA_PRIMARY) {
            pol.mode = EntryMode::Strict;
        }
        let res2 = handle_testing_chat_join_request(
            &mut entry,
            &onboarding,
            &json!({
                "kind": "CHAT_JOIN_REQUEST",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "community_id": "comm-alpha",
                "subject_id": "subj-dev25-applicant",
                "via_managed_route": true,
                "now_secs": ts + 500,
            }),
            ts + 500,
        )
        .expect("second join request allocates fresh generation");

        assert_eq!(res2["entry_generation"], 2);
        assert_eq!(res2["frozen_policy_revision"], 2);
        assert_ne!(res2["episode_id"].as_str(), Some(ep1_id.as_str()));
        assert_ne!(res2["guard_query_id"].as_str(), Some(gq1_id.as_str()));
        assert_eq!(entry.guard_queries[&gq1_id].entry_generation, 1);
    }

    #[test]
    fn missing_guard_and_unmanaged_bypass_deny_guard_query_and_silent_access() {
        let (mut entry, onboarding) = seeded_states();
        let ts = DEV29_SEED_TS_SECS + 200;

        // 1. Unmanaged bypass (`via_managed_route: false`) under STRICT -> OldInviteLink + FallbackRequired, NO GuardQuery
        let bypass_res = handle_testing_chat_join_request(
            &mut entry,
            &onboarding,
            &json!({
                "kind": "CHAT_JOIN_REQUEST",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "community_id": "comm-alpha",
                "subject_id": "subj-dev25-applicant",
                "via_managed_route": false,
            }),
            ts,
        )
        .expect("unmanaged bypass records fallback episode");

        assert_eq!(bypass_res["route_classification"], "OLD_INVITE_LINK");
        assert_eq!(bypass_res["local_decision"], "FALLBACK_REQUIRED");
        assert_eq!(bypass_res["recovery_action"], "COMPLETE");
        assert_eq!(bypass_res["telegram_observation"], "UNKNOWN");
        assert!(bypass_res["guard_query_id"].is_null());
        assert!(entry.guard_queries.is_empty());

        // 2. Missing guard (`guard_assigned: False`) under STRICT -> MissingGuard + FallbackRequired + Support, NO GuardQuery
        if let Some(meta) = entry.resource_meta.get_mut(RESOURCE_ALPHA_PRIMARY) {
            meta.guard_assigned = TriState::False;
        }
        let missing_guard_res = handle_testing_chat_join_request(
            &mut entry,
            &onboarding,
            &json!({
                "kind": "CHAT_JOIN_REQUEST",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "community_id": "comm-alpha",
                "subject_id": "subj-dev25-applicant",
                "via_managed_route": true,
            }),
            ts + 10,
        )
        .expect("missing guard records degraded fallback episode");

        assert_eq!(missing_guard_res["route_classification"], "MISSING_GUARD");
        assert_eq!(missing_guard_res["local_decision"], "FALLBACK_REQUIRED");
        assert_eq!(missing_guard_res["recovery_action"], "SUPPORT");
        assert_eq!(missing_guard_res["telegram_observation"], "UNKNOWN");
        assert!(missing_guard_res["guard_query_id"].is_null());
        assert!(entry.guard_queries.is_empty());
    }

    #[test]
    fn bot_rights_loss_blocks_strict_entry_with_entry_unavailable_and_support() {
        let (mut entry, onboarding) = seeded_states();
        let ts = DEV29_SEED_TS_SECS + 300;

        if let Some(meta) = entry.resource_meta.get_mut(RESOURCE_ALPHA_PRIMARY) {
            meta.can_invite_users = false;
        }

        let res = handle_testing_chat_join_request(
            &mut entry,
            &onboarding,
            &json!({
                "kind": "CHAT_JOIN_REQUEST",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "community_id": "comm-alpha",
                "subject_id": "subj-dev25-applicant",
                "via_managed_route": true,
            }),
            ts,
        )
        .expect("rights loss must record EntryUnavailable episode");

        assert_eq!(res["route_classification"], "RIGHTS_LOST");
        assert_eq!(res["local_decision"], "ENTRY_UNAVAILABLE");
        assert_eq!(res["recovery_action"], "SUPPORT");
        assert_eq!(res["telegram_observation"], "UNKNOWN");
        assert!(res["guard_query_id"].is_null());
        assert!(res["operation_id"].is_null());
        assert!(entry.guard_queries.is_empty());

        // BasicGroup resource in FLEXIBLE mode never spawns a GuardQuery or implicit access
        let basic_res = handle_testing_chat_join_request(
            &mut entry,
            &onboarding,
            &json!({
                "kind": "CHAT_JOIN_REQUEST",
                "resource_id": RESOURCE_ALPHA_BASIC,
                "community_id": "comm-alpha",
                "subject_id": "subj-dev25-applicant",
                "via_managed_route": true,
            }),
            ts + 5,
        )
        .expect("basic group records flexible fallback without guard query");
        assert_eq!(basic_res["local_decision"], "FALLBACK_REQUIRED");
        assert_eq!(basic_res["recovery_action"], "COMPLETE");
        assert_eq!(basic_res["telegram_observation"], "UNKNOWN");
        assert!(basic_res["guard_query_id"].is_null());
    }

    #[test]
    fn unknown_resource_or_community_mismatch_returns_not_found() {
        let (mut entry, onboarding) = seeded_states();
        let ts = DEV29_SEED_TS_SECS + 400;

        let missing = handle_testing_chat_join_request(
            &mut entry,
            &onboarding,
            &json!({
                "kind": "CHAT_JOIN_REQUEST",
                "resource_id": "res-does-not-exist",
                "community_id": "comm-alpha",
                "subject_id": "subj-dev25-applicant",
                "via_managed_route": true,
            }),
            ts,
        )
        .expect_err("unknown resource must fail with 404");
        assert_eq!(missing.status, 404);

        let mismatch = handle_testing_chat_join_request(
            &mut entry,
            &onboarding,
            &json!({
                "kind": "CHAT_JOIN_REQUEST",
                "resource_id": RESOURCE_ALPHA_PRIMARY,
                "community_id": "comm-beta",
                "subject_id": "subj-dev25-applicant",
                "via_managed_route": true,
            }),
            ts,
        )
        .expect_err("cross-community mismatch must fail with 404");
        assert_eq!(mismatch.status, 404);
    }
}
