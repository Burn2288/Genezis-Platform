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
        if subject == self.roster.target { Some("dev20-own-measure-a") }
        else if subject == self.roster.invited { Some("dev20-own-measure-b") }
        else { None }
    }
    pub(crate) fn display_clock(&self, actual: DateTime<Utc>) -> DateTime<Utc> {
        match self.hours {
            HoursProfile::SyntheticFridayAfterHours =>
                DateTime::parse_from_rfc3339("2026-12-04T16:00:00Z").expect("constant").with_timezone(&Utc),
            _ => actual,
        }
    }
    pub(crate) fn staff_profile_verified(&self) -> bool {
        !matches!(self.hours, HoursProfile::UnverifiedStaff)
    }
}

use super::model::{Queue, QueueKind, Basis, BasisSource, ExternalMeasureState};
use crate::mfa::shared::{MfaError, MfaResult};
impl SupportProviders {
    /// Configuration projection only. Caller supplies ACTUAL current tenant from
    /// Session/S2; every consumer still checks S2 policy. Never client authority.
    pub(crate) fn queues(&self, tenant: &str, community: &str) -> MfaResult<Vec<Queue>> {
        super::store::validate_id(tenant)?;
        if !self.community_matches(community) { return Err(MfaError::Denied); }
        Ok([(GENERAL,QueueKind::General),(ESCALATED,QueueKind::Escalated)]
            .into_iter().map(|(id,kind)| Queue {id:id.into(),tenant_id:tenant.into(),
                community_id:COMMUNITY.into(),kind,enabled:true}).collect())
    }
    /// Immutable finite source. Same own basis is stable across replays/reads.
    /// Current actor+tenant membership and capability are S2's responsibility.
    pub(crate) fn basis(&self, tenant: &str, community: &str, subject: &str,
                        restriction_id: &str) -> MfaResult<Basis> {
        super::store::validate_id(tenant)?;
        if !self.community_matches(community)
            || self.own_measure_id(subject) != Some(restriction_id) {
            return Err(MfaError::Denied);
        }
        Ok(Basis {restriction_id:restriction_id.into(),version:1,tenant_id:tenant.into(),
            community_id:COMMUNITY.into(),resource_id:None,subject_id:subject.into(),
            source:BasisSource::SyntheticOwnMeasure,external_state:ExternalMeasureState::Unknown,
            observed_at:DateTime::parse_from_rfc3339("2026-12-04T00:00:00Z")
                .expect("constant").timestamp()})
    }
}
