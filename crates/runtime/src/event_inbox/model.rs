//! Bounded synthetic event data. Saved coordinates are provenance, never authority.
use super::{consumers::ConsumerState, facts::FactState, shared::IngressCoordinates};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) const MAX_UPDATE_BYTES: usize = 4096;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum MembershipStatus {
    Unknown,
    Present,
    Absent,
    Restricted,
}
/// Closed synthetic profile: no message text, token, caller tenant or authority.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub(crate) enum SyntheticUpdate {
    MembershipSnapshot {
        update_id: u64,
        provider_chat_id: String,
        provider_user_id: String,
        membership: MembershipStatus,
    },
}
impl SyntheticUpdate {
    pub(crate) fn update_id(&self) -> u64 {
        match self {
            Self::MembershipSnapshot { update_id, .. } => *update_id,
        }
    }
    pub(crate) fn provider_chat_id(&self) -> &str {
        match self {
            Self::MembershipSnapshot {
                provider_chat_id, ..
            } => provider_chat_id,
        }
    }
    pub(crate) fn validate(&self) -> bool {
        fn id(s: &str) -> bool {
            !s.is_empty()
                && s.len() <= 32
                && s.bytes()
                    .enumerate()
                    .all(|(i, b)| b.is_ascii_digit() || (i == 0 && b == b'-'))
                && s != "-"
        }
        match self {
            Self::MembershipSnapshot {
                update_id,
                provider_chat_id,
                provider_user_id,
                ..
            } => {
                *update_id <= i64::MAX as u64
                    && id(provider_chat_id)
                    && id(provider_user_id)
                    && !provider_user_id.starts_with('-')
            }
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InboxRecord {
    pub(crate) event_id: String,
    pub(crate) normalized_digest: String,
    pub(crate) coordinates: IngressCoordinates,
    pub(crate) update: SyntheticUpdate,
    pub(crate) received_at: i64,
    /// A conflicting replay permanently blocks any NEW application. Original
    /// content, coordinates, marker and previously committed results survive.
    pub(crate) quarantined: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct InboxState {
    pub(crate) records: BTreeMap<String, InboxRecord>,
    /// GLOBAL bot -> update id -> original marker; not tenant/binding scoped.
    pub(crate) dedup: BTreeMap<String, BTreeMap<u64, String>>,
    #[serde(default)]
    pub(crate) consumers: ConsumerState,
    #[serde(default)]
    pub(crate) facts: FactState,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum ReceiveDisposition {
    Received,
    Duplicate,
    Quarantined,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct ReceiveOutcome {
    pub(crate) event_id: String,
    pub(crate) disposition: ReceiveDisposition,
    pub(crate) quarantined: bool,
}
