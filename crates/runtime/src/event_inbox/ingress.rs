//! Receive mutates only the existing aggregate candidate. S4 must commit it in
//! the existing UOW BEFORE processing/ack. Quarantine is an Ok outcome to commit.
use super::{model::*, shared::ResolvedIngress};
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
    let coordinates = context.coordinates();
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
        if original.coordinates.bot_id != coordinates.bot_id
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
        received_at: clock.value().timestamp(),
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
