//! Observed routes only. Never use self-report, a browser hint or a current
//! mapping to reconstruct a historical campaign.
use super::*;
use crate::core_ops::onboarding::model::AttributionTouchHistoryRecord as Touch;

fn campaign<'a>(state: &OnboardingState, touch: &'a Touch) -> Option<(&'a str, u64)> {
    let id = touch.campaign_id.as_deref()?;
    let revision = touch.campaign_revision?;
    let route = touch.observed_invite.as_deref()?;
    if touch.provenance != "SERVER_MATCHED"
        || revision == 0
        || !is_valid_opaque_id(id)
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        || id == route
    {
        return None;
    }
    let mut matches = state
        .campaign_mappings
        .values()
        .filter(|m| {
            m.tenant_id == touch.tenant_id
                && m.community_id == touch.community_id
                && m.revision == revision
                && m.effective_at_secs <= touch.accepted_at_secs
                && m.created_at_secs <= touch.accepted_at_secs
        })
        .flat_map(|m| &m.routes)
        .filter(|r| r.observed_invite == route || r.route_fingerprint == route);
    let rule = matches.next()?;
    (matches.next().is_none() && rule.campaign_id == id).then_some((id, revision))
}

pub(super) fn breakdown(
    state: &OnboardingState,
    privacy: &PrivacyState,
    tenant: &str,
    community: &str,
    from: i64,
    to: i64,
    as_of: i64,
) -> Value {
    let hidden: BTreeSet<_> = state
        .submissions
        .values()
        .filter(|s| {
            s.tenant_id == tenant
                && s.community_id == community
                && privacy_bridge::is_submission_hidden_by_privacy(state, privacy, &s.submission_id)
        })
        .map(|s| s.subject_id.as_str())
        .collect();
    let mut ordered: Vec<_> = state
        .touch_history
        .iter()
        .filter(|t| {
            t.tenant_id == tenant
                && t.community_id == community
                && !t.observed_synthetic
                && !hidden.contains(t.subject_id.as_str())
                && !t.subject_id.is_empty()
                && !t.evidence_id.is_empty()
                && !t.dedup_key.is_empty()
                && t.entry_generation > 0
                && t.accepted_at_secs > 0
                && t.accepted_at_secs <= as_of
                && matches!(t.provenance.as_str(), "SERVER_MATCHED" | "OBSERVED_CONTEXT")
                && t.observed_invite
                    .as_deref()
                    .is_some_and(|v| !v.trim().is_empty())
                && t.submission_id.as_ref().is_none_or(|id| {
                    state.submissions.get(id).is_some_and(|s| {
                        s.tenant_id == tenant
                            && s.community_id == community
                            && s.subject_id == t.subject_id
                    })
                })
        })
        .collect();
    ordered.sort_by_key(|t| (t.accepted_at_secs, t.evidence_id.as_str()));
    let mut seen = BTreeSet::new();
    let mut first = BTreeMap::new();
    let mut latest = BTreeMap::new();
    for t in ordered {
        if seen.insert(&t.dedup_key) {
            first.entry(&t.subject_id).or_insert(t);
            latest
                .entry((&t.subject_id, t.entry_generation))
                .or_insert_with(Vec::new)
                .push(t);
        }
    }

    // One person per campaign/revision and event type. A later campaign
    // cannot replace the first known route, even across the window boundary.
    let mut buckets = BTreeMap::<_, BTreeSet<_>>::new();
    for (subject, t) in first {
        if (from..to).contains(&t.accepted_at_secs) {
            buckets
                .entry(("FIRST", campaign(state, t)))
                .or_default()
                .insert(subject);
        }
    }
    for records in state.entry_generations.values() {
        for e in records {
            if e.tenant_id != tenant
                || e.community_id != community
                || e.synthetic_adapter
                || !e.confirmed_present
                || e.entry_generation <= 1
                || e.subject_id.is_empty()
                || hidden.contains(e.subject_id.as_str())
            {
                continue;
            }
            let Some(at) = e.entered_at_secs.filter(|at| (from..to).contains(at)) else {
                continue;
            };
            let Some(left) = records
                .iter()
                .find(|prev| {
                    prev.tenant_id == tenant
                        && prev.community_id == community
                        && prev.subject_id == e.subject_id
                        && prev.entry_generation == e.entry_generation - 1
                        && !prev.synthetic_adapter
                        && prev.confirmed_present
                        && prev.status == "LEFT_ABSENT"
                })
                .and_then(|prev| {
                    prev.left_at_secs.filter(|left| {
                        *left <= at && prev.entered_at_secs.is_some_and(|start| start <= *left)
                    })
                })
            else {
                continue;
            };
            let linked = latest
                .get(&(&e.subject_id, e.entry_generation))
                .and_then(|events| {
                    events
                        .iter()
                        .rev()
                        .find(|t| t.accepted_at_secs >= left && t.accepted_at_secs <= at)
                })
                .and_then(|t| campaign(state, t));
            buckets
                .entry(("REENTRY", linked))
                .or_default()
                .insert(&e.subject_id);
        }
    }
    let floor = state.suppression_policy.min_group_size.max(3);
    let mut rows = Vec::new();
    // Do not expose the complement of a small bucket via a known total.
    let masked: BTreeSet<_> = buckets
        .iter()
        .filter(|(_, people)| (people.len() as u64) < floor)
        .map(|((kind, _), _)| *kind)
        .collect();
    let mut suppressed = false;
    for ((kind, link), people) in buckets {
        if masked.contains(kind) {
            suppressed = true;
            continue;
        }
        rows.push(json!({"kind": kind, "campaign_id": link.map(|v| v.0),
            "revision": link.map(|v| v.1), "people": people.len()}));
    }
    json!({"rows":rows, "suppressed":suppressed})
}

#[test]
fn campaign_first_and_return_are_distinct_and_scoped() {
    use crate::core_ops::onboarding::model::{
        CampaignMappingRevisionRecord, CampaignRouteRule, EntryGenerationRecord,
    };
    let mut mfa = crate::mfa::MfaState::default();
    let state = &mut mfa.onboarding;
    state.campaign_mappings.insert(
        "old".into(),
        CampaignMappingRevisionRecord {
            tenant_id: "t".into(),
            community_id: "c".into(),
            revision: 2,
            routes: ["a", "b"]
                .map(|id| CampaignRouteRule {
                    observed_invite: format!("private-{id}"),
                    campaign_id: id.into(),
                    ..Default::default()
                })
                .to_vec(),
            ..Default::default()
        },
    );
    for i in 0..4 {
        let subject = format!("s{i}");
        for (generation, id, at) in [(1, "a", 10), (2, "b", 30)] {
            let key = format!("{i}-{id}");
            state.touch_history.push(Touch {
                evidence_id: key.clone(),
                dedup_key: key,
                tenant_id: "t".into(),
                community_id: "c".into(),
                subject_id: subject.clone(),
                entry_generation: generation,
                accepted_at_secs: at,
                observed_invite: Some(format!("private-{id}")),
                campaign_id: Some(id.into()),
                campaign_revision: Some(2),
                provenance: "SERVER_MATCHED".into(),
                observed_synthetic: i == 3,
                ..Default::default()
            });
            state
                .entry_generations
                .entry(subject.clone())
                .or_default()
                .push(EntryGenerationRecord {
                    tenant_id: "t".into(),
                    community_id: "c".into(),
                    subject_id: subject.clone(),
                    entry_generation: generation,
                    confirmed_present: true,
                    entered_at_secs: Some(at + 1),
                    status: if generation == 1 {
                        "LEFT_ABSENT"
                    } else {
                        "PRESENT"
                    }
                    .into(),
                    left_at_secs: (generation == 1).then_some(20),
                    synthetic_adapter: i == 3,
                    ..Default::default()
                });
        }
    }
    let report = breakdown(state, &mfa.privacy, "t", "c", 1, 40, 40);
    assert_eq!(
        report["rows"],
        json!([
            {"kind":"FIRST","campaign_id":"a","revision":2,"people":3},
            {"kind":"REENTRY","campaign_id":"b","revision":2,"people":3}
        ])
    );
    assert_eq!(
        breakdown(state, &mfa.privacy, "t", "c", 25, 40, 40)["rows"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        breakdown(state, &mfa.privacy, "t", "other", 1, 40, 40)["rows"],
        json!([])
    );
    state.entry_generations.remove("s0");
    assert_eq!(
        breakdown(state, &mfa.privacy, "t", "c", 25, 40, 40),
        json!({"rows":[],"suppressed":true})
    );
}
