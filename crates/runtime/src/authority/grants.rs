//! DEV12 S2 FUNCTIONAL_TEST grant/change/revoke/delegation. Sole editor S2.
//! Input below is selector/request DATA, never issuer authority or confirmation.
//! Actual model::AuthorityState is owned by S1; every mutation must use the SAME
//! S3 current authorize + delegation subset/ancestry path, not role shortcuts.
//! S4 must consume actual DEV11 exact proof/independent approval and persist this
//! state change with audit/receipt in its existing locked UOW. No SQL, raw COMMIT,
//! caller `confirmed` bool, production authority or first-project creation here.
//! Matrix CR12 capability invite/revoke = capability.delegate + STEP_UP_AND_
//! APPLICABLE_APPROVAL. D2 12_AUTH_PRIVACY:120 requires subset action/scope/expiry
//! and parent revocation invalidation. Before-external-effect hookup is deferred.
//! Early API checkpoint: request types only; actual S1/S3 API binding follows.
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct GrantProposal {
    pub(crate) subject_id: String,
    pub(crate) parent_grant_id: String,
    pub(crate) expected_parent_version: u64,
    pub(crate) project_id: String,
    pub(crate) resource_id: Option<String>,
    pub(crate) actions: BTreeSet<String>,
    pub(crate) delegable: bool,
    pub(crate) expires_at: Option<DateTime<Utc>>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum GrantMutation {
    Issue {
        proposal: GrantProposal,
    },
    Change {
        grant_id: String,
        expected_version: u64,
        proposal: GrantProposal,
    },
    Revoke {
        grant_id: String,
        expected_version: u64,
    },
}
