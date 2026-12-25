//! Receive mutates only the existing aggregate candidate. S4 must commit it in
//! the existing UOW BEFORE processing/ack. Quarantine is an Ok outcome to commit.
use super::{
    model::*,
    shared::{IngressCoordinates, ResolvedIngress},
};
use crate::{
    identity::store::{DbUtc, IdentityUnitOfWork},
    mfa::shared::{MfaError, MfaResult},
};
use sha2::{Digest, Sha256};

pub(crate) fn parse_update(bytes: &[u8]) -> MfaResult<SyntheticUpdate> {
    if bytes.is_empty() || bytes.len() > MAX_UPDATE_BYTES {
        return Err(MfaError::InvalidInput);
    }
    let update: SyntheticUpdate =
        serde_json::from_slice(bytes).map_err(|_| MfaError::InvalidInput)?;
    if !update.validate() {
        return Err(MfaError::InvalidInput);
    }
    Ok(update)
}
pub(crate) fn normalized_digest(update: &SyntheticUpdate) -> MfaResult<String> {
    if !update.validate() {
        return Err(MfaError::InvalidInput);
    }
    let bytes = serde_json::to_vec(update).map_err(|_| MfaError::InvalidInput)?;
    Ok(Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}
pub(crate) fn receive(
    state: &mut InboxState,
    context: &ResolvedIngress<'_>,
    update: SyntheticUpdate,
    uow: &IdentityUnitOfWork,
    clock: &DbUtc,
) -> MfaResult<ReceiveOutcome> {
    context.ensure_current(uow, clock)?;
    context.ensure_update(&update)?;
    store_received(
        state,
        context.coordinates(),
        update,
        clock.value().timestamp(),
    )
}
// Private data transition; only receive can reach it after the sealed check.
fn store_received(
    state: &mut InboxState,
    coordinates: &IngressCoordinates,
    update: SyntheticUpdate,
    received_at: i64,
) -> MfaResult<ReceiveOutcome> {
    if update.provider_chat_id() != coordinates.provider_chat_id {
        return Err(MfaError::Denied);
    }
    let digest = normalized_digest(&update)?;
    if let Some(marker) = state
        .dedup
        .get(&coordinates.bot_id)
        .and_then(|ids| ids.get(&update.update_id()))
    {
        let original = state.records.get_mut(marker).ok_or(MfaError::Conflict)?;
        if original.event_id != *marker
            || original.normalized_digest != normalized_digest(&original.update)?
            || original.coordinates.bot_id != coordinates.bot_id
            || original.update.update_id() != update.update_id()
        {
            return Err(MfaError::Conflict);
        }
        let same = original.normalized_digest == digest;
        if !same {
            original.quarantined = true;
        }
        return Ok(ReceiveOutcome {
            event_id: original.event_id.clone(),
            disposition: if same {
                ReceiveDisposition::Duplicate
            } else {
                ReceiveDisposition::Quarantined
            },
            quarantined: original.quarantined,
        });
    }
    let mut random = [0u8; 16];
    getrandom::getrandom(&mut random).map_err(|_| MfaError::StorageUnavailable)?;
    let event_id = format!(
        "dev16.event.{}",
        random
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    if state.records.contains_key(&event_id) {
        return Err(MfaError::Conflict);
    }
    let record = InboxRecord {
        event_id: event_id.clone(),
        normalized_digest: digest,
        coordinates: coordinates.clone(),
        update,
        received_at,
        quarantined: false,
    };
    state
        .dedup
        .entry(coordinates.bot_id.clone())
        .or_default()
        .insert(record.update.update_id(), event_id.clone());
    state.records.insert(event_id.clone(), record);
    Ok(ReceiveOutcome {
        event_id,
        disposition: ReceiveDisposition::Received,
        quarantined: false,
    })
}
/// Caller must perform current read authorization; historical provenance does
/// not grant visibility. This view contains only the bounded semantic projection.
pub(crate) fn read(state: &InboxState, event_id: &str, project_id: &str) -> Option<InboxRecord> {
    state
        .records
        .get(event_id)
        .filter(|r| r.coordinates.project_id == project_id)
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn update(membership: MembershipStatus) -> SyntheticUpdate {
        SyntheticUpdate::MembershipSnapshot {
            update_id: 7,
            provider_chat_id: "-42".into(),
            provider_user_id: "10".into(),
            membership,
        }
    }
    fn coordinates() -> IngressCoordinates {
        IngressCoordinates {
            bot_id: "900001".into(),
            project_id: "original".into(),
            binding_id: "binding".into(),
            binding_version: 1,
            binding_epoch: 1,
            credential_epoch: 1,
            custody_receipt_id: "receipt".into(),
            resource_id: "resource".into(),
            resource_version: 1,
            provider_chat_id: "-42".into(),
        }
    }
    #[test]
    fn normalized_closed_bounded_input() {
        let a = parse_update(br#"{"kind":"MEMBERSHIP_SNAPSHOT","update_id":7,"provider_chat_id":"-42","provider_user_id":"10","membership":"PRESENT"}"#).unwrap();
        let b = parse_update(br#"{ "membership":"PRESENT", "provider_user_id":"10", "provider_chat_id":"-42", "update_id":7, "kind":"MEMBERSHIP_SNAPSHOT" }"#).unwrap();
        assert_eq!(
            normalized_digest(&a).unwrap(),
            normalized_digest(&b).unwrap()
        );
        assert!(parse_update(&vec![b' '; MAX_UPDATE_BYTES + 1]).is_err());
        assert!(parse_update(br#"{"kind":"MESSAGE","update_id":7}"#).is_err());
        assert!(parse_update(br#"{"kind":"MEMBERSHIP_SNAPSHOT","update_id":7,"update_id":8,"provider_chat_id":"-42","provider_user_id":"10","membership":"PRESENT"}"#).is_err());
    }
    #[test]
    fn ft28b_observations_require_complete_facts_and_one_original_event() {
        use crate::event_inbox::consumers::{ConsumerId, project_fixture, require_facts};
        let mut state = InboxState::default();
        let scope = coordinates();
        let first = store_received(&mut state, &scope, update(MembershipStatus::Present), 100).unwrap();
        let original = state.records[&first.event_id].clone();
        project_fixture(&mut state, &original, ConsumerId::ObservationProjection);
        assert!(require_facts(&state, &original).is_err());
        project_fixture(&mut state, &original, ConsumerId::LocalReviewProjection);
        let mut state: InboxState = serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        require_facts(&state, &original).unwrap();
        let facts = state.facts.clone();
        let replay = store_received(&mut state, &scope, update(MembershipStatus::Present), 200).unwrap();
        assert_eq!(replay.disposition, ReceiveDisposition::Duplicate);
        assert_eq!(replay.event_id, original.event_id);
        assert_eq!(state.records.len(), 1);
        assert_eq!(state.facts, facts);
        let mut damaged = state.clone();
        damaged.facts.events.get_mut(&first.event_id).unwrap().provenance.binding_epoch += 1;
        assert!(require_facts(&damaged, &original).is_err());
        damaged.records.get_mut(&first.event_id).unwrap().event_id = "other".into();
        assert!(store_received(&mut damaged, &scope, update(MembershipStatus::Present), 201).is_err());
        let conflict = store_received(&mut state, &scope, update(MembershipStatus::Absent), 202).unwrap();
        assert!(conflict.quarantined);
        assert!(require_facts(&state, &state.records[&first.event_id]).is_err());
        assert_eq!(state.facts, facts);
    }

    #[test]
    fn global_replay_preserves_original_and_durable_quarantine() {
        let mut state = InboxState::default();
        let original = coordinates();
        let first = store_received(
            &mut state,
            &original,
            update(MembershipStatus::Present),
            100,
        )
        .unwrap();
        let mut transferred = original.clone();
        transferred.project_id = "new-project".into();
        transferred.binding_epoch = 2;
        let replay = store_received(
            &mut state,
            &transferred,
            update(MembershipStatus::Present),
            200,
        )
        .unwrap();
        assert_eq!(first.event_id, replay.event_id);
        assert_eq!(replay.disposition, ReceiveDisposition::Duplicate);
        let conflict = store_received(
            &mut state,
            &transferred,
            update(MembershipStatus::Absent),
            201,
        )
        .unwrap();
        assert_eq!(conflict.disposition, ReceiveDisposition::Quarantined);
        let mut restored: InboxState =
            serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        let replay = store_received(
            &mut restored,
            &original,
            update(MembershipStatus::Present),
            202,
        )
        .unwrap();
        assert!(replay.quarantined);
        let saved = &restored.records[&first.event_id];
        assert_eq!(saved.coordinates, original);
        assert_eq!(saved.received_at, 100);
        assert_eq!(saved.update, update(MembershipStatus::Present));
        assert_eq!(restored.records.len(), 1);
        assert!(read(&restored, &first.event_id, "new-project").is_none());
    }
}

/// Only the sibling closed post-commit provider boundary invokes this decoder.
/// TelegramBotApiClient already checked HTTP success/ok and extracted result.
pub(super) fn normalize_live_membership(
    result: &serde_json::Value,
) -> MfaResult<Option<SyntheticUpdate>> {
    if serde_json::to_vec(result)
        .map_err(|_| MfaError::InvalidInput)?
        .len()
        > MAX_UPDATE_BYTES
    {
        return Err(MfaError::InvalidInput);
    }
    let rows = result.as_array().ok_or(MfaError::InvalidInput)?;
    if rows.len() > 1 {
        return Err(MfaError::InvalidInput);
    }
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    const MAX_ID: i64 = 9_007_199_254_740_991;
    let number = |value: Option<&serde_json::Value>, positive: bool| -> MfaResult<i64> {
        let n = value
            .and_then(serde_json::Value::as_i64)
            .ok_or(MfaError::InvalidInput)?;
        if n == 0 || n < -MAX_ID || n > MAX_ID || (positive && n < 1) {
            return Err(MfaError::InvalidInput);
        }
        Ok(n)
    };
    let update_id = number(row.get("update_id"), true)? as u64;
    let event = row
        .get("chat_member")
        .and_then(serde_json::Value::as_object)
        .ok_or(MfaError::InvalidInput)?;
    let date = event
        .get("date")
        .and_then(serde_json::Value::as_i64)
        .ok_or(MfaError::InvalidInput)?;
    if date < 1 {
        return Err(MfaError::InvalidInput);
    }
    let chat = number(event.get("chat").and_then(|v| v.get("id")), false)?;
    let member = event.get("new_chat_member").ok_or(MfaError::InvalidInput)?;
    let user = number(member.get("user").and_then(|v| v.get("id")), true)?;
    let membership = match member.get("status").and_then(serde_json::Value::as_str) {
        Some("creator" | "administrator" | "member") => MembershipStatus::Present,
        Some("left" | "kicked") => MembershipStatus::Absent,
        Some("restricted") => match member.get("is_member").and_then(serde_json::Value::as_bool) {
            Some(true) => MembershipStatus::Restricted,
            Some(false) => MembershipStatus::Absent,
            None => return Err(MfaError::InvalidInput),
        },
        _ => return Err(MfaError::InvalidInput),
    };
    let update = SyntheticUpdate::MembershipSnapshot {
        update_id,
        provider_chat_id: chat.to_string(),
        provider_user_id: user.to_string(),
        membership,
    };
    if !update.validate() {
        return Err(MfaError::InvalidInput);
    }
    Ok(Some(update))
}
