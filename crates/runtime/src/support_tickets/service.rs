//! Closed isolated facade. Domain operations remain exclusively in S1/S2/S3.
use super::{create::CreateRequest,lifecycle::MutationRequest};
use serde::Deserialize;
use serde_json::Value;
#[derive(Deserialize)]
#[serde(tag="op",rename_all="snake_case",deny_unknown_fields)]
pub(crate) enum Request { Support { command: Command } }
#[derive(Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub(crate) enum Command {
    Create { input: CreateRequest },
    Mutate { input: MutationRequest },
    Availability { community_id: String },
    // S2 owned read/reply request types will be connected verbatim when published.
}
pub(crate) struct Outcome { pub(crate) detail: Value, pub(crate) mutated: bool }
