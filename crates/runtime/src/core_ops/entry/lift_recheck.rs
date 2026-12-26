//! FT readback only. The caller authorizes and enqueues in the same locked UOW.
use super::{
    check_idempotency, fresh_id,
    model::{
        is_valid_opaque_id, EntryOperationRecord, EntryOperationState as State,
        ObservationPresence, RestrictionState,
    },
    sha256_payload_hex, store_idempotency,
};
use crate::mfa::MfaState;
use serde_json::{json, Value};

const INVALID: &str = "FT_COMMAND_INVALID";
const DENIED: &str = "FT_COMMAND_DENIED";
const CONFLICT: &str = "FT_COMMAND_CONFLICT";
const CMD: &str = "ft.recheck_lift.v1";

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Request {
    op: String,
    project_id: String,
    resource_id: String,
    restriction_id: String,
    operation_id: String,
    expected_version: u64,
    idempotency_key: String,
}

pub(crate) fn prepare(
    state: &mut MfaState,
    subject: &str,
    now: i64,
    body: &[u8],
) -> Result<(Value, bool), &'static str> {
    let req: Request = serde_json::from_slice(body).map_err(|_| INVALID)?;
    // Manual requests only schedule a new provider observation. The operator
    // cannot attest that a restriction has actually been removed.
    let manual = req.op == "recheck_manual_lift";
    if (!manual && req.op != "recheck_lift")
        || req.expected_version == 0
        || [
            &req.project_id,
            &req.resource_id,
            &req.restriction_id,
            &req.operation_id,
            &req.idempotency_key,
        ]
        .iter()
        .any(|id| !is_valid_opaque_id(id) || id.trim() != **id)
    {
        return Err(INVALID);
    }
    let entry = &mut state.entry;
    let r = entry.restrictions.get(&req.restriction_id).ok_or(DENIED)?;
    if r.id != req.restriction_id
        || r.tenant_id != req.project_id
        || r.resource_id != req.resource_id
        || !is_valid_opaque_id(subject)
    {
        return Err(DENIED);
    }
    if r.state != RestrictionState::Lifted
        || r.version != req.expected_version
        || !r.expires_at_secs.is_some_and(|end| end > 0 && (manual || end <= now))
    {
        return Err(CONFLICT);
    }

    let lift = entry.operations.get(&req.operation_id).ok_or(CONFLICT)?;
    let apply = entry
        .operations
        .get(&r.apply_operation_id)
        .ok_or(CONFLICT)?;
    if lift.actor_id != subject {
        return Err(DENIED);
    }
    for (op, id) in [(lift, &req.operation_id), (apply, &r.apply_operation_id)] {
        if op.id != *id
            || op.tenant_id != r.tenant_id
            || op.resource_id != r.resource_id
            || op.intent_id != r.id
            || op.local_decision_ref.as_ref() != Some(&r.id)
            || op.cause_root_id.as_ref() != Some(&r.id)
            || !op
                .dispatched_at_secs
                .is_some_and(|t| t >= op.created_at_secs && t <= now)
        {
            return Err(CONFLICT);
        }
    }
    if lift.command_id != "restrictChatMember.lift"
        || lift.decision_version != r.version
        || lift.state != State::Unknown
        || lift.reason_code.as_deref() != Some("TG_M04_UNVERIFIED")
        || lift.telegram_observation != ObservationPresence::Unknown
        || apply.command_id != "restrictChatMember"
        || apply.decision_version == 0
        || apply.decision_version.checked_add(1) != Some(r.version)
        || apply.deadline_secs != r.expires_at_secs
        || apply.state != State::Confirmed
        || apply.reason_code.as_deref() != Some("TG_M04_MUTE_OBSERVED")
    {
        return Err(CONFLICT);
    }
    // A successful request moves the pointer, so recognize its replay first.
    let digest = sha256_payload_hex(CMD, &json!([subject, req]));
    if let Some(saved) = check_idempotency(entry, CMD, subject, &req.idempotency_key, &digest)
        .map_err(|_| CONFLICT)?
    {
        return Ok((saved, false));
    }
    if r.lift_operation_id.as_ref() != Some(&req.operation_id) {
        return Err(CONFLICT);
    }

    let mut next = EntryOperationRecord {
        version: 1,
        created_at_secs: now,
        updated_at_secs: now,
        observed_at_secs: now,
        state: State::Queued,
        dispatched_at_secs: None,
        proof_id: None,
        deadline_secs: None,
        reason_code: Some("RESTRICTION_LIFT_PLANNED".into()),
        summary: "Read back Telegram member status after unverified lift".into(),
        ..lift.clone()
    };
    let id = fresh_id(entry, "op-entry");
    if entry.operations.contains_key(&id) {
        return Err(CONFLICT);
    }
    next.id = id.clone();
    entry
        .restrictions
        .get_mut(&req.restriction_id)
        .ok_or(CONFLICT)?
        .lift_operation_id = Some(id.clone());
    entry.operations.insert(id.clone(), next);
    let result = json!({"operation_id":id,"restriction_id":req.restriction_id,"version":req.expected_version});
    store_idempotency(
        entry,
        CMD,
        subject,
        &req.idempotency_key,
        digest,
        result.clone(),
        now,
    );
    Ok((result, true))
}

#[test]
fn ft2012_manual_and_expired_lift_recheck_is_read_only_and_idempotent() {
    use super::model::ModerationRestrictionRecord;
    let mut s = MfaState::default();
    s.entry.restrictions.insert(
        "r".into(),
        ModerationRestrictionRecord {
            id: "r".into(),
            tenant_id: "p".into(),
            resource_id: "g".into(),
            subject_id: "member".into(),
            version: 2,
            state: RestrictionState::Lifted,
            expires_at_secs: Some(100),
            apply_operation_id: "a".into(),
            lift_operation_id: Some("l".into()),
            ..Default::default()
        },
    );
    let lift = EntryOperationRecord {
        id: "l".into(),
        tenant_id: "p".into(),
        resource_id: "g".into(),
        actor_id: "owner".into(),
        intent_id: "r".into(),
        cause_root_id: Some("r".into()),
        local_decision_ref: Some("r".into()),
        command_id: "restrictChatMember.lift".into(),
        decision_version: 2,
        version: 3,
        dispatched_at_secs: Some(80),
        state: State::Unknown,
        reason_code: Some("TG_M04_UNVERIFIED".into()),
        ..Default::default()
    };
    s.entry.operations.insert("l".into(), lift.clone());
    s.entry.operations.insert(
        "a".into(),
        EntryOperationRecord {
            id: "a".into(),
            command_id: "restrictChatMember".into(),
            decision_version: 1,
            deadline_secs: Some(100),
            dispatched_at_secs: Some(10),
            state: State::Confirmed,
            reason_code: Some("TG_M04_MUTE_OBSERVED".into()),
            ..lift.clone()
        },
    );
    let body = br#"{"op":"recheck_lift","project_id":"p","resource_id":"g","restriction_id":"r","operation_id":"l","expected_version":2,"idempotency_key":"key"}"#;
    assert_eq!(prepare(&mut s, "owner", 99, body), Err(CONFLICT));
    let mut early = s.clone();
    let mut request: Value = serde_json::from_slice(body).unwrap();
    request["op"] = json!("recheck_manual_lift");
    let manual = serde_json::to_vec(&request).unwrap();
    assert_eq!(prepare(&mut early, "other", 99, &manual), Err(DENIED));
    let (receipt, changed) = prepare(&mut early, "owner", 99, &manual).unwrap();
    assert!(changed);
    let read = &early.entry.operations[receipt["operation_id"].as_str().unwrap()];
    assert_eq!(read.state, State::Queued);
    assert_eq!(read.command_id, "restrictChatMember.lift");
    assert_eq!(read.telegram_observation, ObservationPresence::Unknown);
    assert_eq!(early.entry.operations["l"], lift);
    assert_eq!(prepare(&mut early, "owner", 99, &manual), Ok((receipt, false)));
    assert_eq!(prepare(&mut s, "other", 100, body), Err(DENIED));
    let (result, changed) = prepare(&mut s, "owner", 100, body).unwrap();
    assert!(changed);
    let id = result["operation_id"].as_str().unwrap();
    assert_eq!(
        s.entry.restrictions["r"].lift_operation_id.as_deref(),
        Some(id)
    );
    assert_eq!(s.entry.restrictions["r"].version, 2);
    assert_eq!(s.entry.operations[id].state, State::Queued);
    assert_eq!(s.entry.operations["l"], lift);
    assert_eq!(prepare(&mut s, "owner", 101, body), Ok((result, false)));
    assert_eq!(s.entry.operations.len(), 3);
}
