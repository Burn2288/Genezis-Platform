//! Finite server configuration, NOT a ticket model or an authority decision.
//! Caller must resolve the CURRENT genuine tenant/member through S2 policy first.
use crate::command_dispatch::mfa::SyntheticRoster;
use chrono::{DateTime, Utc};

pub const COMMUNITY: &str = "dev20-community";
pub const GENERAL: &str = "GENERAL";
pub const ESCALATED: &str = "ESCALATED";
/// Explicit fixture choice installed by the server, never deserialized from a request.
#[derive(Clone, Copy)]
pub enum HoursProfile {
    CurrentUtc,
    /// Friday 2026-12-04 16:00 UTC; display only, not auth/CAS/reopen time.
    SyntheticFridayAfterHours,
    UnverifiedStaff,
}
#[derive(Clone)]
pub struct SupportProviders {
    roster: SyntheticRoster,
    hours: HoursProfile,
}
impl SupportProviders {
    pub fn fixture(roster: SyntheticRoster, hours: HoursProfile) -> Self {
        Self { roster, hours }
    }
    pub(crate) fn community_matches(&self, community: &str) -> bool {
        community == COMMUNITY
    }
    pub(crate) fn queue_matches(&self, queue: &str) -> bool {
        matches!(queue, GENERAL | ESCALATED)
    }
    /// Finite immutable measure selectors. Issuer is NEVER relabelled as target.
    /// The persisted S1 basis must also bind actual current tenant/community/subject.
    pub(crate) fn own_measure_id(&self, subject: &str) -> Option<&'static str> {
        if subject == self.roster.target {
            Some("dev20-own-measure-a")
        } else if subject == self.roster.invited {
            Some("dev20-own-measure-b")
        } else {
            None
        }
    }
    pub(crate) fn display_clock(&self, actual: DateTime<Utc>) -> DateTime<Utc> {
        match self.hours {
            HoursProfile::SyntheticFridayAfterHours => {
                DateTime::parse_from_rfc3339("2026-12-04T16:00:00Z")
                    .expect("constant")
                    .with_timezone(&Utc)
            }
            _ => actual,
        }
    }
    pub(crate) fn staff_profile_verified(&self) -> bool {
        !matches!(self.hours, HoursProfile::UnverifiedStaff)
    }
}
