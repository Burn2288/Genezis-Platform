//! Immutable finite synthetic observations, not client trusted facts or authority.
use crate::event_inbox::shared::IngressCoordinates;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum InputFixture {
    MessageGreeting,
    MessageOther,
    MessageBudget,
    ModerationFact,
    MissingFields,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SavedInput {
    pub(crate) id: String,
    pub(crate) source_event_id: String,
    pub(crate) source_digest: String,
    pub(crate) coordinates: IngressCoordinates,
    pub(crate) subject_id: String,
    pub(crate) fixture: InputFixture,
    pub(crate) observed_at: i64,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct InputState {
    pub(crate) records: BTreeMap<String, SavedInput>,
}
/// No Deserialize/Clone or public constructor. S4 resolves CURRENT authenticated
/// server state + immutable saved observation before projecting this field view.
/// Pure evaluator receives ONLY this typed input, no DB/I/O/secret/actor ports.
pub(crate) struct TrustedInput {
    event_id: String,
    tenant_id: String,
    resource_id: String,
    subject_id: String,
    event_type: String,
    text: Option<String>,
    content_type: Option<String>,
    fact_kind: Option<String>,
    fact_count: Option<u64>,
    notification_eligible: Option<bool>,
    is_newcomer: Option<bool>,
    is_bot: Option<bool>,
}
impl TrustedInput {
    pub(crate) fn event_id(&self) -> &str {
        &self.event_id
    }
    pub(crate) fn tenant_id(&self) -> &str {
        &self.tenant_id
    }
    pub(crate) fn resource_id(&self) -> &str {
        &self.resource_id
    }
    pub(crate) fn subject_id(&self) -> &str {
        &self.subject_id
    }
    pub(crate) fn event_type(&self) -> &str {
        &self.event_type
    }
    pub(crate) fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }
    pub(crate) fn content_type(&self) -> Option<&str> {
        self.content_type.as_deref()
    }
    pub(crate) fn fact_kind(&self) -> Option<&str> {
        self.fact_kind.as_deref()
    }
    pub(crate) fn fact_count(&self) -> Option<u64> {
        self.fact_count
    }
    pub(crate) fn notification_eligible(&self) -> Option<bool> {
        self.notification_eligible
    }
    pub(crate) fn is_newcomer(&self) -> Option<bool> {
        self.is_newcomer
    }
    pub(crate) fn is_bot(&self) -> Option<bool> {
        self.is_bot
    }
    pub(super) fn from_saved(saved: &SavedInput) -> Self {
        let mut v = Self {
            event_id: saved.id.clone(),
            tenant_id: saved.coordinates.project_id.clone(),
            resource_id: saved.coordinates.resource_id.clone(),
            subject_id: saved.subject_id.clone(),
            event_type: "MESSAGE".into(),
            text: None,
            content_type: None,
            fact_kind: None,
            fact_count: None,
            notification_eligible: None,
            is_newcomer: None,
            is_bot: None,
        };
        match saved.fixture {
            InputFixture::MessageGreeting => {
                v.text = Some("Hello GENEZIS synthetic world".into());
                v.content_type = Some("text".into());
                v.is_bot = Some(false);
            }
            InputFixture::MessageOther => {
                v.text = Some("Different synthetic message".into());
                v.content_type = Some("text".into());
                v.is_bot = Some(false);
            }
            InputFixture::MessageBudget => {
                v.text = Some("a".repeat(4096));
                v.content_type = Some("text".into());
            }
            InputFixture::ModerationFact => {
                v.event_type = "MODERATION_FACT".into();
                v.fact_kind = Some("SYNTHETIC_REVIEW_COUNT".into());
                v.fact_count = Some(6);
                v.notification_eligible = Some(true);
                v.is_newcomer = Some(false);
                v.is_bot = Some(false);
            }
            InputFixture::MissingFields => {}
        }
        v
    }
}
