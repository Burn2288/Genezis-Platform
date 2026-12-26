//! DEV-28 Wave 2 (S4 ownership): Confirmed `LEFT_ABSENT -> PRESENT` entry generation
//! tracking, retry/expiry vs reentry separation, and `REUSED_FORM` eligibility.
//!
//! Security & architectural invariants:
//! - `entry_generation` advances ONLY on a confirmed `LEFT_ABSENT -> REENTER_PRESENT`
//!   transition recorded by a trusted admission observation.
//! - Mini App opens (`AppOpenIgnored`), duplicate provider events (`DuplicateIgnored` /
//!   `event_dedup_keys`), and retries after `TTL_EXPIRED` / `POLICY_REPLACED` NEVER
//!   increment `entry_generation`.
//! - `LeftAbsent` requires a prior `confirmed_present == true` generation;
//!   `ReenterPresent` strictly requires prior `status == "LEFT_ABSENT"`.
//! - Zero automatic `AccessGrant` creation on any reentry observation.
//! - Rust 1.85.0 compatible (edition 2024, zero let-chains, zero ambient clock calls).

use super::model::{
    EntryGenerationEventKind, EntryGenerationRecord, OnboardingError, OnboardingState,
    is_valid_opaque_id,
};
use serde_json::{Value, json};

fn default_ignored_record(
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
    entry_generation: u64,
    status: &str,
    dedup_key: Option<&str>,
    now_secs: i64,
) -> EntryGenerationRecord {
    EntryGenerationRecord {
        generation_id: format!("gen-ignored-{entry_generation}"),
        tenant_id: tenant_id.to_owned(),
        community_id: community_id.to_owned(),
        subject_id: subject_id.to_owned(),
        entry_generation,
        status: status.to_owned(),
        confirmed_present: false,
        left_at_secs: None,
        entered_at_secs: None,
        created_at_secs: now_secs,
        synthetic_adapter: true,
        dedup_key: dedup_key.map(str::to_owned),
    }
}

/// Ensures a non-confirmed `INITIAL_PENDING` entry generation record exists when an
/// onboarding attempt starts prior to a confirmed chat presence observation.
/// Never overwrites an existing generation record and never sets `confirmed_present = true`.
pub(crate) fn ensure_generation_record(
    onboarding: &mut OnboardingState,
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
    generation: u64,
    now_secs: i64,
) {
    let key = OnboardingState::entry_generation_key(tenant_id, community_id, subject_id);
    let already_exists = onboarding
        .entry_generations
        .get(&key)
        .is_some_and(|list| list.iter().any(|r| r.entry_generation == generation));
    if already_exists {
        return;
    }
    let seq = onboarding.next_seq();
    let rec = EntryGenerationRecord {
        generation_id: format!("gen-{seq:06}"),
        tenant_id: tenant_id.to_owned(),
        community_id: community_id.to_owned(),
        subject_id: subject_id.to_owned(),
        entry_generation: generation.max(1),
        status: "INITIAL_PENDING".to_owned(),
        confirmed_present: false,
        left_at_secs: None,
        entered_at_secs: None,
        created_at_secs: now_secs,
        synthetic_adapter: false,
        dedup_key: None,
    };
    onboarding.entry_generations.entry(key).or_default().push(rec);
}

/// Records a trusted synthetic admission observation (`INITIAL_PENDING`, `INITIAL_PRESENT`,
/// `LEFT_ABSENT`, `REENTER_PRESENT`, `APP_OPEN_IGNORED`, `DUPLICATE_IGNORED`), advancing
/// `entry_generation` strictly on confirmed `LEFT_ABSENT -> REENTER_PRESENT` transitions
/// and never on app opens or duplicates.
/// Returns `Ok((mutated, record))`.
pub fn record_admission_observation(
    onboarding: &mut OnboardingState,
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
    kind: EntryGenerationEventKind,
    dedup_key: Option<&str>,
    now_secs: i64,
) -> Result<(bool, EntryGenerationRecord), OnboardingError> {
    record_observation(onboarding, tenant_id, community_id, subject_id, kind, dedup_key, now_secs, true)
}

/// Called only after inbox validation. A pending application is not evidence of presence.
#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(crate) fn record_live_transition(
    onboarding: &mut OnboardingState,
    tenant: &str,
    community: &str,
    subject: &str,
    present: bool,
    key: &str,
    at: i64,
) -> bool {
    use EntryGenerationEventKind::{InitialPresent, LeftAbsent, ReenterPresent};

    if at <= 0 || key.trim().is_empty() || onboarding.event_dedup_keys.contains(key) {
        return false;
    }
    let scope = OnboardingState::entry_generation_key(tenant, community, subject);
    let history = onboarding.entry_generations.get(&scope).map(Vec::as_slice).unwrap_or_default();
    let mut previous_left = 0;
    let mut kind = InitialPresent;
    for (i, row) in history.iter().enumerate() {
        if row.tenant_id != tenant || row.community_id != community || row.subject_id != subject
            || row.entry_generation != i as u64 + 1 || row.created_at_secs >= at
            || row.dedup_key.as_deref() == Some(key)
        {
            return false;
        }
        if !row.confirmed_present {
            if history.len() != 1 || row.status != "INITIAL_PENDING"
                || row.entered_at_secs.is_some() || row.left_at_secs.is_some()
            {
                return false;
            }
            break;
        }
        let Some(entered) = row.entered_at_secs else { return false };
        if row.synthetic_adapter || entered <= previous_left || entered >= at {
            return false;
        }
        match (row.status.as_str(), row.left_at_secs) {
            ("LEFT_ABSENT", Some(left)) if entered < left && left < at => {
                previous_left = left;
                kind = ReenterPresent;
            }
            (status, None) if i + 1 == history.len()
                && status == (if i == 0 { "PRESENT" } else { "REENTER_PRESENT" }) => {
                kind = LeftAbsent;
            }
            _ => return false,
        }
    }
    if present == matches!(kind, LeftAbsent) {
        return false;
    }
    record_observation(onboarding, tenant, community, subject, kind, Some(key), at, false)
        .is_ok_and(|(changed, _)| changed)
}

fn record_observation(
    onboarding: &mut OnboardingState,
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
    kind: EntryGenerationEventKind,
    dedup_key: Option<&str>,
    now_secs: i64,
    synthetic_adapter: bool,
) -> Result<(bool, EntryGenerationRecord), OnboardingError> {
    if !is_valid_opaque_id(tenant_id) {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_TENANT_ID",
            "tenant_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(community_id) {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_COMMUNITY_ID",
            "community_id",
            "FORMAT",
        ));
    }
    if !is_valid_opaque_id(subject_id) {
        return Err(OnboardingError::invalid_request_field(
            "INVALID_SUBJECT_ID",
            "subject_id",
            "FORMAT",
        ));
    }

    let community_ok = match onboarding.communities.get(community_id) {
        Some(comm) => comm.tenant_id == tenant_id,
        None => false,
    };
    if !community_ok {
        return Err(OnboardingError::not_found("COMMUNITY_NOT_FOUND"));
    }

    if let Some(dk) = dedup_key {
        if !is_valid_opaque_id(dk) {
            return Err(OnboardingError::invalid_request_field(
                "INVALID_DEDUP_KEY",
                "dedup_key",
                "FORMAT",
            ));
        }
    }

    let key = OnboardingState::entry_generation_key(tenant_id, community_id, subject_id);

    // Server-side deduplication via `onboarding.event_dedup_keys`.
    if let Some(dk) = dedup_key {
        if onboarding.event_dedup_keys.contains(dk) {
            let existing = onboarding
                .entry_generations
                .get(&key)
                .and_then(|list| list.last())
                .cloned()
                .unwrap_or_else(|| {
                    default_ignored_record(
                        tenant_id,
                        community_id,
                        subject_id,
                        1,
                        "DUPLICATE_IGNORED",
                        Some(dk),
                        now_secs,
                    )
                });
            return Ok((false, existing));
        }
    }

    match kind {
        EntryGenerationEventKind::AppOpenIgnored | EntryGenerationEventKind::DuplicateIgnored => {
            if let Some(dk) = dedup_key {
                onboarding.event_dedup_keys.insert(dk.to_owned());
            }
            let current = onboarding
                .entry_generations
                .get(&key)
                .and_then(|list| list.last())
                .cloned()
                .unwrap_or_else(|| {
                    default_ignored_record(
                        tenant_id,
                        community_id,
                        subject_id,
                        1,
                        kind.as_str(),
                        dedup_key,
                        now_secs,
                    )
                });
            Ok((false, current))
        }
        EntryGenerationEventKind::InitialPending => {
            let existing = onboarding
                .entry_generations
                .get(&key)
                .and_then(|list| list.last())
                .cloned();
            if let Some(rec) = existing {
                if let Some(dk) = dedup_key {
                    onboarding.event_dedup_keys.insert(dk.to_owned());
                }
                return Ok((false, rec));
            }
            let seq = onboarding.next_seq();
            let rec = EntryGenerationRecord {
                generation_id: format!("gen-{seq:06}"),
                tenant_id: tenant_id.to_owned(),
                community_id: community_id.to_owned(),
                subject_id: subject_id.to_owned(),
                entry_generation: 1,
                status: "INITIAL_PENDING".to_owned(),
                confirmed_present: false,
                left_at_secs: None,
                entered_at_secs: None,
                created_at_secs: now_secs,
                synthetic_adapter,
                dedup_key: dedup_key.map(str::to_owned),
            };
            onboarding
                .entry_generations
                .entry(key)
                .or_default()
                .push(rec.clone());
            if let Some(dk) = dedup_key {
                onboarding.event_dedup_keys.insert(dk.to_owned());
            }
            Ok((true, rec))
        }
        EntryGenerationEventKind::InitialPresent => {
            let has_entries = onboarding
                .entry_generations
                .get(&key)
                .is_some_and(|list| !list.is_empty());

            if !has_entries {
                let seq = onboarding.next_seq();
                let rec = EntryGenerationRecord {
                    generation_id: format!("gen-{seq:06}"),
                    tenant_id: tenant_id.to_owned(),
                    community_id: community_id.to_owned(),
                    subject_id: subject_id.to_owned(),
                    entry_generation: 1,
                    status: "PRESENT".to_owned(),
                    confirmed_present: true,
                    left_at_secs: None,
                    entered_at_secs: Some(now_secs),
                    created_at_secs: now_secs,
                    synthetic_adapter,
                    dedup_key: dedup_key.map(str::to_owned),
                };
                onboarding
                    .entry_generations
                    .entry(key)
                    .or_default()
                    .push(rec.clone());
                if let Some(dk) = dedup_key {
                    onboarding.event_dedup_keys.insert(dk.to_owned());
                }
                onboarding.bump_analytics_watermark(now_secs, "INITIAL_PRESENT");
                return Ok((true, rec));
            }

            let mut upgraded = false;
            let result_rec = {
                let list = onboarding
                    .entry_generations
                    .get_mut(&key)
                    .expect("entries verified non-empty");
                let latest = list.last_mut().expect("last entry exists");
                if latest.entry_generation == 1 && latest.status != "LEFT_ABSENT" {
                    if !latest.confirmed_present {
                        latest.confirmed_present = true;
                        latest.status = "PRESENT".to_owned();
                        latest.entered_at_secs = Some(now_secs);
                        latest.synthetic_adapter = synthetic_adapter;
                        if !synthetic_adapter || latest.dedup_key.is_none() {
                            latest.dedup_key = dedup_key.map(str::to_owned);
                        }
                        upgraded = true;
                    }
                }
                latest.clone()
            };
            if let Some(dk) = dedup_key {
                onboarding.event_dedup_keys.insert(dk.to_owned());
            }
            if upgraded {
                onboarding.bump_analytics_watermark(now_secs, "INITIAL_PRESENT");
            }
            Ok((upgraded, result_rec))
        }
        EntryGenerationEventKind::LeftAbsent => {
            let Some(list) = onboarding.entry_generations.get_mut(&key) else {
                return Err(OnboardingError::invalid_state(
                    "LEFT_ABSENT_REQUIRES_CONFIRMED_PRESENT",
                ));
            };
            let Some(latest) = list.last_mut() else {
                return Err(OnboardingError::invalid_state(
                    "LEFT_ABSENT_REQUIRES_CONFIRMED_PRESENT",
                ));
            };
            if !latest.confirmed_present {
                return Err(OnboardingError::invalid_state(
                    "LEFT_ABSENT_REQUIRES_CONFIRMED_PRESENT",
                ));
            }
            if latest.status == "LEFT_ABSENT" {
                let cloned = latest.clone();
                if let Some(dk) = dedup_key {
                    onboarding.event_dedup_keys.insert(dk.to_owned());
                }
                return Ok((false, cloned));
            }
            latest.status = "LEFT_ABSENT".to_owned();
            latest.left_at_secs = Some(now_secs);
            latest.synthetic_adapter |= synthetic_adapter;
            let cloned = latest.clone();
            if let Some(dk) = dedup_key {
                onboarding.event_dedup_keys.insert(dk.to_owned());
            }
            Ok((true, cloned))
        }
        EntryGenerationEventKind::ReenterPresent => {
            let prev_gen = {
                let Some(list) = onboarding.entry_generations.get(&key) else {
                    return Err(OnboardingError::invalid_state(
                        "REENTRY_REQUIRES_CONFIRMED_LEFT_ABSENT",
                    ));
                };
                let Some(latest) = list.last() else {
                    return Err(OnboardingError::invalid_state(
                        "REENTRY_REQUIRES_CONFIRMED_LEFT_ABSENT",
                    ));
                };
                if !latest.confirmed_present || latest.status != "LEFT_ABSENT" {
                    return Err(OnboardingError::invalid_state(
                        "REENTRY_REQUIRES_CONFIRMED_LEFT_ABSENT",
                    ));
                }
                latest.entry_generation
            };

            let next_gen = prev_gen.saturating_add(1);
            let seq = onboarding.next_seq();
            let rec = EntryGenerationRecord {
                generation_id: format!("gen-{seq:06}"),
                tenant_id: tenant_id.to_owned(),
                community_id: community_id.to_owned(),
                subject_id: subject_id.to_owned(),
                entry_generation: next_gen,
                status: "REENTER_PRESENT".to_owned(),
                confirmed_present: true,
                left_at_secs: None,
                entered_at_secs: Some(now_secs),
                created_at_secs: now_secs,
                synthetic_adapter,
                dedup_key: dedup_key.map(str::to_owned),
            };
            onboarding
                .entry_generations
                .entry(key)
                .or_default()
                .push(rec.clone());
            if let Some(dk) = dedup_key {
                onboarding.event_dedup_keys.insert(dk.to_owned());
            }
            onboarding.bump_analytics_watermark(now_secs, "REENTER_PRESENT");
            Ok((true, rec))
        }
    }
}

/// Returns the latest active `entry_generation` (`>= 1`) for `(tenant_id, community_id, subject_id)`.
pub fn current_entry_generation(
    onboarding: &OnboardingState,
    tenant_id: &str,
    community_id: &str,
    subject_id: &str,
) -> u64 {
    let key = OnboardingState::entry_generation_key(tenant_id, community_id, subject_id);
    onboarding
        .entry_generations
        .get(&key)
        .and_then(|list| list.iter().map(|r| r.entry_generation).max())
        .unwrap_or(1)
}

/// Computes `(confirmed_reentry_numerator, known_history_generation_denominator)` for `[from_secs, to_secs)`.
///
/// Counts `EntryGenerationRecord` entries with `confirmed_present == true` whose
/// `entered_at_secs` (or fallback `created_at_secs`) falls inside `[from_secs, to_secs)`.
/// Numerator counts those confirmed generations where `entry_generation >= 2` AND an
/// earlier confirmed generation `prev` (`prev.entry_generation < cur.entry_generation`)
/// exists for the same `(tenant_id, community_id, subject_id)`.
pub fn confirmed_reentry_stats(
    onboarding: &OnboardingState,
    tenant_id: &str,
    community_id: Option<&str>,
    from_secs: i64,
    to_secs: i64,
) -> (u64, u64) {
    let mut numerator: u64 = 0;
    let mut denominator: u64 = 0;

    for list in onboarding.entry_generations.values() {
        let min_confirmed_gen = list
            .iter()
            .filter(|r| {
                r.confirmed_present
                    && r.tenant_id == tenant_id
                    && community_id.is_none_or(|cid| r.community_id == cid)
            })
            .map(|r| r.entry_generation)
            .min();

        let Some(first_confirmed_gen) = min_confirmed_gen else {
            continue;
        };

        for rec in list {
            if !rec.confirmed_present || rec.tenant_id != tenant_id {
                continue;
            }
            if let Some(cid) = community_id {
                if rec.community_id != cid {
                    continue;
                }
            }
            let ts = rec.entered_at_secs.unwrap_or(rec.created_at_secs);
            if ts < from_secs || ts >= to_secs {
                continue;
            }
            denominator = denominator.saturating_add(1);
            if rec.entry_generation >= 2 && first_confirmed_gen < rec.entry_generation {
                numerator = numerator.saturating_add(1);
            }
        }
    }

    (numerator, denominator)
}

fn parse_event_kind(raw: &str) -> Result<EntryGenerationEventKind, OnboardingError> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "INITIAL_PENDING" => Ok(EntryGenerationEventKind::InitialPending),
        "INITIAL_PRESENT" => Ok(EntryGenerationEventKind::InitialPresent),
        "LEFT_ABSENT" => Ok(EntryGenerationEventKind::LeftAbsent),
        "REENTER_PRESENT" => Ok(EntryGenerationEventKind::ReenterPresent),
        "APP_OPEN_IGNORED" | "APP_OPEN" => Ok(EntryGenerationEventKind::AppOpenIgnored),
        "DUPLICATE_IGNORED" | "DUPLICATE" => Ok(EntryGenerationEventKind::DuplicateIgnored),
        _ => Err(OnboardingError::invalid_request_field(
            "INVALID_REENTRY_EVENT_KIND",
            "event_kind",
            "FORMAT",
        )),
    }
}

/// Handles `POST /v2/testing/attribution-event` (`kind: "REENTRY_OBSERVATION"`).
pub fn handle_testing_reentry_observation(
    onboarding: &mut OnboardingState,
    payload: &Value,
    now_secs: i64,
) -> Result<Value, OnboardingError> {
    let Some(tenant_id) = payload.get("tenant_id").and_then(Value::as_str) else {
        return Err(OnboardingError::invalid_request_field(
            "TENANT_ID_REQUIRED",
            "tenant_id",
            "REQUIRED",
        ));
    };
    let Some(community_id) = payload.get("community_id").and_then(Value::as_str) else {
        return Err(OnboardingError::invalid_request_field(
            "COMMUNITY_ID_REQUIRED",
            "community_id",
            "REQUIRED",
        ));
    };
    let Some(subject_id) = payload.get("subject_id").and_then(Value::as_str) else {
        return Err(OnboardingError::invalid_request_field(
            "SUBJECT_ID_REQUIRED",
            "subject_id",
            "REQUIRED",
        ));
    };

    // Accept `event_kind`, `observation_kind`, `reentry_kind`, `transition`, or fallback `kind`
    // (when `kind` is not the outer router tag `"REENTRY_OBSERVATION"`).
    let raw_kind = payload
        .get("event_kind")
        .or_else(|| payload.get("observation_kind"))
        .or_else(|| payload.get("reentry_kind"))
        .or_else(|| payload.get("transition"))
        .and_then(Value::as_str)
        .or_else(|| {
            payload
                .get("kind")
                .and_then(Value::as_str)
                .filter(|k| !k.eq_ignore_ascii_case("REENTRY_OBSERVATION"))
        })
        .ok_or_else(|| {
            OnboardingError::invalid_request_field("EVENT_KIND_REQUIRED", "event_kind", "REQUIRED")
        })?;

    let event_kind = if raw_kind.trim().eq_ignore_ascii_case("PRESENT") {
        let key = OnboardingState::entry_generation_key(tenant_id, community_id, subject_id);
        let prior_left = onboarding
            .entry_generations
            .get(&key)
            .and_then(|l| l.last())
            .is_some_and(|r| r.confirmed_present && r.status == "LEFT_ABSENT");
        if prior_left {
            EntryGenerationEventKind::ReenterPresent
        } else {
            EntryGenerationEventKind::InitialPresent
        }
    } else {
        parse_event_kind(raw_kind)?
    };

    let dedup_key = payload.get("dedup_key").and_then(Value::as_str);
    let effective_now = payload
        .get("now_secs")
        .or_else(|| payload.get("observed_at_secs"))
        .and_then(Value::as_i64)
        .unwrap_or(now_secs);

    let (mutated, rec) = record_admission_observation(
        onboarding,
        tenant_id,
        community_id,
        subject_id,
        event_kind,
        dedup_key,
        effective_now,
    )?;

    let mut touch_recorded = false;
    let mut touch_evidence_id: Option<String> = None;

    if mutated
        && matches!(
            event_kind,
            EntryGenerationEventKind::InitialPresent | EntryGenerationEventKind::ReenterPresent
        )
    {
        if let Some(invite) = payload
            .get("observed_invite")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let resolved = super::campaign_mapping::resolve_active_campaign(
                onboarding,
                tenant_id,
                community_id,
                invite,
            );
            let (camp_id, camp_rev, obs_cat, provenance) = match resolved {
                Some((cid, crev, ctag)) => (Some(cid), Some(crev), Some(ctag), "SERVER_MATCHED"),
                None => (None, None, None, "OBSERVED_CONTEXT"),
            };
            let provider = payload
                .get("provider")
                .and_then(Value::as_str)
                .unwrap_or("telegram_synthetic");
            let binding_id = payload
                .get("binding_id")
                .and_then(Value::as_str)
                .unwrap_or("bind-synth-reentry");
            let update_key = payload
                .get("update_key")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("reentry-touch-{}", rec.generation_id));
            let observed_synthetic = payload
                .get("observed_synthetic")
                .and_then(Value::as_bool)
                .unwrap_or(true);

            match super::touch_history::record_observed_route(
                onboarding,
                tenant_id,
                community_id,
                subject_id,
                rec.entry_generation,
                provider,
                binding_id,
                &update_key,
                Some(invite),
                camp_id.as_deref(),
                camp_rev,
                obs_cat.as_deref(),
                observed_synthetic,
                provenance,
                Some(effective_now),
                effective_now,
            ) {
                Ok((inserted, touch_opt)) => {
                    touch_recorded = inserted;
                    touch_evidence_id = touch_opt.map(|t| t.evidence_id);
                }
                Err(err) if err.detail_code == "DEV28_WAVE2_S2_STUB" => {
                    // Wave 2 isolated branch fallback prior to S2 merge.
                    touch_recorded = false;
                }
                Err(err) => return Err(err),
            }
        }
    }

    Ok(json!({
        "mutated": mutated,
        "deduplicated": !mutated && dedup_key.is_some(),
        "generation_id": rec.generation_id,
        "entry_generation": rec.entry_generation,
        "status": rec.status,
        "confirmed_present": rec.confirmed_present,
        "entered_at_secs": rec.entered_at_secs,
        "left_at_secs": rec.left_at_secs,
        "synthetic_adapter": rec.synthetic_adapter,
        "touch_recorded": touch_recorded,
        "touch_evidence_id": touch_evidence_id,
        "access_grant_issued": false,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core_ops::onboarding::model::{DEV27_SEED_TS_SECS, ensure_synthetic_dev27_fixtures},
        mfa::MfaState,
    };

    fn seeded() -> OnboardingState {
        let mut mfa = MfaState::default();
        ensure_synthetic_dev27_fixtures(&mut mfa);
        mfa.onboarding
    }

    #[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
    #[test]
    fn live_transition_requires_ordered_real_presence() {
        let mut ob = seeded();
        let (t, c, s) = ("proj-alpha", "comm-gamma", "live-member");
        let now = DEV27_SEED_TS_SECS + 100;
        let observe = |ob: &mut OnboardingState, present, key: &str, dt| {
            record_live_transition(ob, t, c, s, present, key, now + dt)
        };
        ensure_generation_record(&mut ob, t, c, s, 1, now);
        assert!(!observe(&mut ob, false, "early", 1));
        assert!(observe(&mut ob, true, "join", 2));
        assert!(!observe(&mut ob, true, "again", 3));
        assert!(!observe(&mut ob, false, "join", 4));
        assert!(observe(&mut ob, false, "left", 5));
        assert!(!observe(&mut ob, true, "stale", 4));
        assert!(observe(&mut ob, true, "return", 6));
        let scope = OnboardingState::entry_generation_key(t, c, s);
        let rows = &ob.entry_generations[&scope];
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].left_at_secs, Some(now + 5));
        assert_eq!(rows[1].entered_at_secs, Some(now + 6));
        assert!(rows.iter().all(|r| r.confirmed_present && !r.synthetic_adapter));
        ob.entry_generations.get_mut(&scope).unwrap()[0].synthetic_adapter = true;
        assert!(!observe(&mut ob, false, "mixed", 7));
    }

    #[test]
    fn duplicate_events_and_app_opens_never_advance_entry_generation() {
        let mut ob = seeded();
        let now = DEV27_SEED_TS_SECS + 100;

        // 5x identical InitialPresent event with same dedup_key -> 1 mutation, gen = 1
        for i in 0..5 {
            let (mutated, rec) = record_admission_observation(
                &mut ob,
                "proj-alpha",
                "comm-gamma",
                "subj-dev25-applicant",
                EntryGenerationEventKind::InitialPresent,
                Some("dedup-init-1"),
                now + i,
            )
            .expect("initial present");
            assert_eq!(mutated, i == 0);
            assert_eq!(rec.entry_generation, 1);
            assert!(rec.confirmed_present);
        }

        // App opens and duplicate ignored events never advance generation
        for i in 0..3 {
            let (mutated, rec) = record_admission_observation(
                &mut ob,
                "proj-alpha",
                "comm-gamma",
                "subj-dev25-applicant",
                EntryGenerationEventKind::AppOpenIgnored,
                Some(&format!("dedup-open-{i}")),
                now + 50 + i,
            )
            .expect("app open ignored");
            assert!(!mutated);
            assert_eq!(rec.entry_generation, 1);
        }

        assert_eq!(
            current_entry_generation(&ob, "proj-alpha", "comm-gamma", "subj-dev25-applicant"),
            1
        );
        let (num, den) = confirmed_reentry_stats(
            &ob,
            "proj-alpha",
            Some("comm-gamma"),
            now - 10,
            now + 500,
        );
        assert_eq!((num, den), (0, 1));
    }

    #[test]
    fn reenter_present_requires_confirmed_left_absent_and_advances_generation() {
        let mut ob = seeded();
        let now = DEV27_SEED_TS_SECS + 100;

        // ReenterPresent without any prior generation -> 409 INVALID_STATE
        let err_none = record_admission_observation(
            &mut ob,
            "proj-alpha",
            "comm-gamma",
            "subj-dev25-applicant",
            EntryGenerationEventKind::ReenterPresent,
            Some("dedup-bad-reenter-0"),
            now,
        )
        .expect_err("reenter without prior history must fail");
        assert_eq!(err_none.status, 409);
        assert_eq!(err_none.detail_code, "REENTRY_REQUIRES_CONFIRMED_LEFT_ABSENT");

        // LeftAbsent without confirmed present -> 409 INVALID_STATE
        let err_left = record_admission_observation(
            &mut ob,
            "proj-alpha",
            "comm-gamma",
            "subj-dev25-applicant",
            EntryGenerationEventKind::LeftAbsent,
            Some("dedup-bad-left-0"),
            now,
        )
        .expect_err("left_absent without confirmed_present must fail");
        assert_eq!(err_left.status, 409);
        assert_eq!(err_left.detail_code, "LEFT_ABSENT_REQUIRES_CONFIRMED_PRESENT");

        // Confirm gen 1 present
        let (m1, r1) = record_admission_observation(
            &mut ob,
            "proj-alpha",
            "comm-gamma",
            "subj-dev25-applicant",
            EntryGenerationEventKind::InitialPresent,
            Some("dedup-present-1"),
            now,
        )
        .expect("initial present");
        assert!(m1);
        assert_eq!(r1.entry_generation, 1);

        // ReenterPresent directly from PRESENT (without LEFT_ABSENT) MUST fail!
        let err_no_left = record_admission_observation(
            &mut ob,
            "proj-alpha",
            "comm-gamma",
            "subj-dev25-applicant",
            EntryGenerationEventKind::ReenterPresent,
            Some("dedup-bad-reenter-1"),
            now + 10,
        )
        .expect_err("reenter without LEFT_ABSENT must fail");
        assert_eq!(err_no_left.status, 409);
        assert_eq!(
            err_no_left.detail_code,
            "REENTRY_REQUIRES_CONFIRMED_LEFT_ABSENT"
        );

        // Confirmed LEFT_ABSENT -> REENTER_PRESENT advances entry_generation to 2
        let (ml, rl) = record_admission_observation(
            &mut ob,
            "proj-alpha",
            "comm-gamma",
            "subj-dev25-applicant",
            EntryGenerationEventKind::LeftAbsent,
            Some("dedup-left-1"),
            now + 20,
        )
        .expect("left absent");
        assert!(ml);
        assert_eq!(rl.status, "LEFT_ABSENT");
        assert_eq!(rl.left_at_secs, Some(now + 20));

        let (m2, r2) = record_admission_observation(
            &mut ob,
            "proj-alpha",
            "comm-gamma",
            "subj-dev25-applicant",
            EntryGenerationEventKind::ReenterPresent,
            Some("dedup-reenter-2"),
            now + 30,
        )
        .expect("reenter present");
        assert!(m2);
        assert_eq!(r2.entry_generation, 2);
        assert_eq!(r2.status, "REENTER_PRESENT");
        assert!(r2.confirmed_present);
        assert_eq!(r2.entered_at_secs, Some(now + 30));

        // 5x replay of dedup-reenter-2 stays at gen 2
        for _ in 0..4 {
            let (dup_m, dup_r) = record_admission_observation(
                &mut ob,
                "proj-alpha",
                "comm-gamma",
                "subj-dev25-applicant",
                EntryGenerationEventKind::ReenterPresent,
                Some("dedup-reenter-2"),
                now + 35,
            )
            .expect("dedup replay");
            assert!(!dup_m);
            assert_eq!(dup_r.entry_generation, 2);
        }

        // Confirmed reentry stats: 1 confirmed reentry (gen 2) out of 2 confirmed generations (gen 1, gen 2)
        let (num, den) = confirmed_reentry_stats(
            &ob,
            "proj-alpha",
            Some("comm-gamma"),
            now,
            now + 100,
        );
        assert_eq!((num, den), (1, 2));
    }

    #[test]
    fn testing_handler_routes_transitions_cleanly() {
        let mut ob = seeded();
        let now = DEV27_SEED_TS_SECS + 500;

        let res1 = handle_testing_reentry_observation(
            &mut ob,
            &json!({
                "kind": "REENTRY_OBSERVATION",
                "tenant_id": "proj-alpha",
                "community_id": "comm-alpha",
                "subject_id": "subj-dev25-applicant",
                "event_kind": "INITIAL_PRESENT",
                "dedup_key": "test-ev-1",
            }),
            now,
        )
        .expect("init present via handler");
        assert_eq!(res1["entry_generation"], 1);
        assert_eq!(res1["access_grant_issued"], false);

        let res2 = handle_testing_reentry_observation(
            &mut ob,
            &json!({
                "kind": "REENTRY_OBSERVATION",
                "tenant_id": "proj-alpha",
                "community_id": "comm-alpha",
                "subject_id": "subj-dev25-applicant",
                "event_kind": "LEFT_ABSENT",
                "dedup_key": "test-ev-2",
            }),
            now + 10,
        )
        .expect("left absent via handler");
        assert_eq!(res2["status"], "LEFT_ABSENT");

        let res3 = handle_testing_reentry_observation(
            &mut ob,
            &json!({
                "kind": "REENTRY_OBSERVATION",
                "tenant_id": "proj-alpha",
                "community_id": "comm-alpha",
                "subject_id": "subj-dev25-applicant",
                "event_kind": "REENTER_PRESENT",
                "dedup_key": "test-ev-3",
            }),
            now + 20,
        )
        .expect("reenter via handler");
        assert_eq!(res3["entry_generation"], 2);
        assert_eq!(res3["status"], "REENTER_PRESENT");
    }
}
