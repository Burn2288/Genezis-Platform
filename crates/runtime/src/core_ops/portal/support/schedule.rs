use super::super::model::{PortalCommitReceipt, SupportHoursRecord};
use super::*;
use crate::authority::model::ProjectStatus;
pub(super) const SAVE: &str = "FT.support.schedule.v1";
const DAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];

fn revision<'a>(p: &'a PortalState, t: &str, c: &str) -> Option<&'a PortalCommitReceipt> {
    p.commit_receipts
        .iter()
        .rev()
        .find(|r| r.command_id == SAVE && r.tenant_id == t && r.target_id == c)
}

// Canonical weekday list and local interval fit the existing persisted hours record.
// Only a matching FT receipt qualifies a record for parsing.
pub(super) fn project(
    a: &AuthorityState,
    p: &PortalState,
    h: &SupportHoursRecord,
    now: i64,
) -> Value {
    let mut v = support_hours_to_wire(h);
    let Some(r) = revision(p, &h.tenant_id, &h.community_id) else {
        return v;
    };
    v["policy_version"] = json!(r.version);
    v["available_now"] = json!(false);
    v["window_state"] = json!("UNAVAILABLE");
    v["next_window_start"] = Value::Null;
    let Some((names, range)) = h.schedule_label.split_once(' ') else {
        return v;
    };
    let Some((start, end)) = range.split_once('–') else {
        return v;
    };
    let mut days = 0u8;
    for name in names.split(',') {
        let Some(i) = DAYS.iter().position(|d| *d == name) else {
            return v;
        };
        days |= 1 << i;
    }
    let Some(next) = window::window(now, days, start, end, &h.timezone) else {
        return v;
    };
    v["days"] = json!(days);
    v["start"] = json!(start);
    v["end"] = json!(end);
    if r.recorded_at_secs == h.updated_at_secs
        && crate::core_ops::home_projection::subject_has_action(
            a,
            &r.subject_id,
            &crate::authority::model::Scope::Project {
                project_id: h.tenant_id.clone(),
            },
            crate::authority::model::Action::SupportAvailability,
            now,
        )
        && a.projects.get(&h.tenant_id).is_some_and(|project| {
            project.status == ProjectStatus::Active
                && project.ownership_epoch == 1
                && project.owner_subject_id == r.subject_id
        })
    {
        v["available_now"] = json!(next.is_none());
        v["window_state"] = json!(if next.is_none() { "OPEN" } else { "CLOSED" });
        v["next_window_start"] = json!(next);
    }
    v
}

#[cfg(all(feature = "ft-provisioning", target_os = "linux"))]
pub(super) fn save(
    p: &mut PortalState,
    ctx: &PortalContext<'_>,
    q: &Value,
    t: &str,
    c: &str,
) -> Result<PortalOutcome, PortalError> {
    let invalid = || PortalError::invalid_request("PROJECT_SCHEDULE_INVALID");
    let id = q["request_id"]
        .as_str()
        .filter(|s| is_valid_opaque_id(s))
        .ok_or_else(invalid)?;
    let key = q["idempotency_key"]
        .as_str()
        .filter(|s| is_valid_opaque_id(s))
        .ok_or_else(invalid)?;
    let expected = q["expected_version"].as_u64().ok_or_else(invalid)?;
    let i = &q["input"];
    let days = i["days"]
        .as_u64()
        .filter(|d| *d > 0 && *d < 128)
        .ok_or_else(invalid)? as u8;
    let start = i["start"].as_str().ok_or_else(invalid)?;
    let end = i["end"].as_str().ok_or_else(invalid)?;
    let zone = i["timezone"].as_str().ok_or_else(invalid)?;
    if !is_valid_opaque_id(c)
        || !is_valid_opaque_id(ctx.subject_id)
        || !is_valid_opaque_id(ctx.session_id)
        || *q
            != json!({"request_id":id,"idempotency_key":key,"expected_version":expected,
        "scope":{"kind":"TENANT","tenant_id":t},"input":{"community_id":c,"days":days,
        "start":start,"end":end,"timezone":zone,"owner_on_duty":true}})
    {
        return Err(invalid());
    }
    window::window(ctx.now_secs, days, start, end, zone).ok_or_else(invalid)?;
    let digest = sha256_payload_hex(SAVE, &json!([t, i, expected]));
    if let Some(result) = check_idempotency(p, SAVE, ctx.subject_id, key, &digest)? {
        return Ok(PortalOutcome::read_only(wrap_ok(
            id,
            result,
            ctx.correlation_id,
        )));
    }
    if revision(p, t, c).map_or(0, |r| r.version) != expected {
        return Err(PortalError::version_conflict("SCHEDULE_CHANGED"));
    }
    let mut h = p
        .support_hours
        .get(c)
        .cloned()
        .unwrap_or_else(|| SupportHoursRecord {
            tenant_id: t.into(),
            community_id: c.into(),
            ..Default::default()
        });
    if h.tenant_id != t || h.community_id != c {
        return Err(invalid());
    }
    let names = DAYS
        .iter()
        .enumerate()
        .filter_map(|(i, d)| (days & (1 << i) != 0).then_some(*d))
        .collect::<Vec<_>>()
        .join(",");
    h.schedule_label = format!("{names} {start}–{end}");
    h.timezone = zone.into();
    h.available_now = false;
    h.updated_at_secs = ctx.now_secs;
    p.support_hours.insert(c.into(), h);
    let version = p.bump_version();
    record_commit_receipt(p, SAVE, ctx, t, c, version);
    push_audit_entry(
        p,
        ctx,
        t,
        SAVE,
        c,
        "UPDATED",
        false,
        "Project support hours updated".into(),
    );
    let result = json!({"community_id":c,"policy_version":version});
    store_idempotency(
        p,
        SAVE,
        ctx.subject_id,
        key,
        digest,
        result.clone(),
        ctx.now_secs,
    );
    Ok(PortalOutcome::mutated(wrap_ok(
        id,
        result,
        ctx.correlation_id,
    )))
}
