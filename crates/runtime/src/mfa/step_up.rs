//! DEV11 FUNCTIONAL_TEST step-up and approval state, edited personally by S2.
//! Early shared API checkpoint: StepUpState (empty by default), IntentBinding,
//! ActorBinding/EpochBinding, ProofRecord/ProofStatus and ApprovalRecord/ApprovalStatus.
//! These serialized records are storage DATA, never authenticated context. S4 must
//! load them from its trusted store, use existing authenticated Identity/Session,
//! and commit proof binding and the actual sensitive mutation in ONE existing UOW.
//! No production adapter, SQL/COMMIT or external operation is implemented here.
//! S1's verified active-factor receipt and S4's current actor types will be consumed
//! from their actual published API; no substitute peer types or success stub.
use chrono::{DateTime, Utc};
use genezis_contracts::PositiveInteger;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod positive_json {
    use super::*;
    use serde_json::value::RawValue;
    pub fn serialize<S: serde::Serializer>(v: &PositiveInteger, s: S) -> Result<S::Ok, S::Error> {
        RawValue::from_string(v.to_string())
            .map_err(serde::ser::Error::custom)?
            .serialize(s)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        d: D,
    ) -> Result<PositiveInteger, D::Error> {
        let raw = Box::<RawValue>::deserialize(d)?;
        raw.get().parse().map_err(serde::de::Error::custom)
    }
}
mod optional_positive_json {
    use super::*;
    use serde_json::value::RawValue;
    pub fn serialize<S: serde::Serializer>(
        v: &Option<PositiveInteger>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        match v {
            Some(v) => positive_json::serialize(v, s),
            None => s.serialize_none(),
        }
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        d: D,
    ) -> Result<Option<PositiveInteger>, D::Error> {
        let raw = Option::<Box<RawValue>>::deserialize(d)?;
        raw.map(|r| r.get().parse().map_err(serde::de::Error::custom))
            .transpose()
    }
}
mod utc_json {
    use super::*;
    pub fn serialize<S: serde::Serializer>(v: &DateTime<Utc>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&v.to_rfc3339_opts(chrono::SecondsFormat::Micros, true))
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<DateTime<Utc>, D::Error> {
        let v = String::deserialize(d)?;
        if !v.ends_with('Z') {
            return Err(serde::de::Error::custom("UTC Z required"));
        }
        DateTime::parse_from_rfc3339(&v)
            .map(|t| t.with_timezone(&Utc))
            .map_err(serde::de::Error::custom)
    }
}
mod optional_utc_json {
    use super::*;
    pub fn serialize<S: serde::Serializer>(
        v: &Option<DateTime<Utc>>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        match v {
            Some(t) => utc_json::serialize(t, s),
            None => s.serialize_none(),
        }
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        d: D,
    ) -> Result<Option<DateTime<Utc>>, D::Error> {
        let v = Option::<String>::deserialize(d)?;
        v.map(|v| {
            if !v.ends_with('Z') {
                return Err(serde::de::Error::custom("UTC Z required"));
            }
            DateTime::parse_from_rfc3339(&v)
                .map(|t| t.with_timezone(&Utc))
                .map_err(serde::de::Error::custom)
        })
        .transpose()
    }
}

/// Canonical scope metadata; it never grants authority by itself.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum IntentScope {
    Tenant { tenant_id: String },
    GlobalOwner { owner_subject_id: String },
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct EpochBinding {
    #[serde(with = "positive_json")]
    pub identity: PositiveInteger,
    #[serde(with = "positive_json")]
    pub session: PositiveInteger,
    #[serde(with = "optional_positive_json")]
    pub membership: Option<PositiveInteger>,
    #[serde(with = "optional_positive_json")]
    pub binding: Option<PositiveInteger>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ActorBinding {
    pub subject_id: String,
    pub session_id: String,
    pub audience: String,
    pub scope: IntentScope,
    pub epochs: EpochBinding,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct IntentBinding {
    pub actor: ActorBinding,
    pub action: String,
    pub target_id: String,
    #[serde(with = "positive_json")]
    pub target_version: PositiveInteger,
    pub payload_digest: [u8; 32],
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProofStatus {
    Active,
    Bound,
    Expired,
    Revoked,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Declined,
    Expired,
    Revoked,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionConfirmation {
    pub id: String,
    pub intent: IntentBinding,
    #[serde(with = "utc_json")]
    pub confirmed_at: DateTime<Utc>,
    #[serde(with = "utc_json")]
    pub expires_at: DateTime<Utc>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepUpChallenge {
    pub id: String,
    pub confirmation_id: String,
    pub intent: IntentBinding,
    #[serde(with = "utc_json")]
    pub issued_at: DateTime<Utc>,
    #[serde(with = "utc_json")]
    pub expires_at: DateTime<Utc>,
    pub consumed: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProofRecord {
    pub id: String,
    pub challenge_id: String,
    pub confirmation_id: String,
    pub factor_id: String,
    pub intent: IntentBinding,
    pub state: ProofStatus,
    #[serde(with = "utc_json")]
    pub issued_at: DateTime<Utc>,
    #[serde(with = "utc_json")]
    pub expires_at: DateTime<Utc>,
    pub mutation_receipt_id: Option<String>,
    #[serde(with = "optional_utc_json")]
    pub bound_at: Option<DateTime<Utc>>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApprovalRecord {
    pub id: String,
    pub intent: IntentBinding,
    pub approver_subject_id: Option<String>,
    pub state: ApprovalStatus,
    #[serde(with = "utc_json")]
    pub issued_at: DateTime<Utc>,
    #[serde(with = "utc_json")]
    pub expires_at: DateTime<Utc>,
    #[serde(with = "optional_utc_json")]
    pub decided_at: Option<DateTime<Utc>>,
}
/// S4 mutates a transaction-local copy; persistence and the target mutation are atomic.
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepUpState {
    pub confirmations: BTreeMap<String, ActionConfirmation>,
    pub challenges: BTreeMap<String, StepUpChallenge>,
    pub proofs: BTreeMap<String, ProofRecord>,
    pub approvals: BTreeMap<String, ApprovalRecord>,
}
