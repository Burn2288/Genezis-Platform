use super::{FieldClass, SnapshotError, policy::field_class, version};
use crate::effective_config::EffectiveConfig;
use std::cmp::Ordering;

/// Redacted field names only, never values, references or authority receipts.
#[derive(Debug)]
pub struct HotChanges {
    fields: Vec<&'static str>,
}
impl HotChanges {
    pub fn fields(&self) -> &[&'static str] {
        &self.fields
    }
}
/// Complete effective comparison; absent optional fields and explicit defaults
/// are already materialized by the accepted loader before reaching this point.
pub fn classify_changes(
    previous: &EffectiveConfig,
    candidate: &EffectiveConfig,
) -> Result<HotChanges, SnapshotError> {
    if version::compare(candidate.config_version(), previous.config_version()) != Ordering::Greater
    {
        return Err(SnapshotError::VersionNotIncreasing);
    }
    let mut changed = Vec::new();
    for changed_field in previous.changed_fields(candidate) {
        let field = changed_field.as_str();
        if field == "config_version" {
            continue;
        }
        match field_class(field) {
            Some(FieldClass::Hot) => changed.push(field),
            Some(FieldClass::Static) => return Err(SnapshotError::RestartRequired),
            Some(FieldClass::Fixed) => return Err(SnapshotError::FixedField),
            _ => return Err(SnapshotError::InvalidConfig),
        }
    }
    Ok(HotChanges { fields: changed })
}
