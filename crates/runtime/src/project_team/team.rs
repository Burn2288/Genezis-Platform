//! DEV13 S2: addressed invitation/team workflow in the existing locked UOW.
//! S1 owns the durable aggregate/model; S3 owns actual membership/grant bridge.
//! S4 must bind plan.intent_payload() to real DEV11 proof/independent approval,
//! consume them and persist team/authority/session/audit/receipt in ONE UOW.
//! No request confirmation boolean or invitation possession grants membership.
//! Early seam: IssueInvitation below uses actual DEV12 Scope/Role/Action types;
//! invitation expiry bounds acceptance; grant_expires_at bounds delegated rights.
//! A zero-factor addressed recipient can obtain enrollment admission only; the
//! current invitation remains PENDING until guarded acceptance creates membership.
use crate::authority::model::{Action, Role, Scope};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IssueInvitation {
    pub(crate) recipient_subject_id: String,
    pub(crate) project_id: String,
    pub(crate) role: Role,
    pub(crate) scope: Scope,
    pub(crate) actions: BTreeSet<Action>,
    pub(crate) delegable: bool,
    pub(crate) parent_grant_id: String,
    pub(crate) expected_parent_version: u64,
    pub(crate) expires_at: i64,
    pub(crate) grant_expires_at: Option<i64>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum TeamMutation {
    Invite { invitation: IssueInvitation },
    Accept { invitation_id: String, expected_version: u64 },
    RevokeInvitation { invitation_id: String, expected_version: u64 },
    Exclude { membership_id: String, expected_version: u64 },
}
