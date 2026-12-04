//! Current server authority checks. Stored selectors and role labels are not
//! authentication. The integration must load current state in its existing UOW
//! for every action; this module neither caches an allow nor performs effects.

use chrono::{DateTime, Utc};

/// A project-wide parent contains its resources; a resource-scoped parent
/// cannot authorize the whole project or a different resource.
pub(crate) fn scope_contains(
    parent_project: &str,
    parent_resource: Option<&str>,
    child_project: &str,
    child_resource: Option<&str>,
) -> bool {
    !parent_project.is_empty()
        && parent_project == child_project
        && parent_resource
            .is_none_or(|resource| !resource.is_empty() && child_resource == Some(resource))
}

/// An expiring parent cannot issue a perpetual or longer-lived child.
pub(crate) fn expiry_contains(
    parent_expiry: Option<DateTime<Utc>>,
    child_expiry: Option<DateTime<Utc>>,
) -> bool {
    match (parent_expiry, child_expiry) {
        (None, _) => true,
        (Some(parent), Some(child)) => child <= parent,
        (Some(_), None) => false,
    }
}
