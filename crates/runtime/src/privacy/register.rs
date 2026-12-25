//! FC-DATA-REGISTER: canonical data categories, purpose binding, visibility,
//! recipient bounds, retention windows, and active runtime usage enforcement.
#![cfg_attr(
    not(all(feature = "dev07-isolated-harness", debug_assertions)),
    allow(dead_code)
)]

use crate::authority::model::Action;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum DataCategory {
    AnswerSubmission,
    Profile,
    Credential,
    SecurityAudit,
    Draft,
    Attribution,
    Diagnostics,
    TicketRestriction,
    Backup,
    ClosedOperation,
    PrivacyLedger,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum DataPurpose {
    SubmissionProcessing,
    OptionalProfile,
    AuthenticationCustody,
    SecurityAuditability,
    FormDraft,
    AnalyticsAttribution,
    ScopedDiagnostics,
    SupportModeration,
    RecoveryBackup,
    OperationTracking,
    PrivacyGovernance,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum DataVisibility {
    PrivateOwner,
    TenantScoped,
    ExplicitPublishedContext,
    CustodyOnly,
    SecurityAuditOnly,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum AllowedScopeKind {
    TenantOnly,
    GlobalOwnerOnly,
    TenantOrGlobalOwner,
    DeploymentCustody,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum AllowedRecipient {
    SubjectOwner,
    ScopedTenantReader,
    ExplicitPublishedContext,
    SecurityAuditor,
    NeverExported,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum ConsumerLane {
    Source,
    Projection,
    Jobs,
    Cache,
    Restore,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct RetentionPolicy {
    pub(crate) days: u32,
    pub(crate) requires_restore_horizon_floor: bool,
    pub(crate) after_appeal_or_exit: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct CategoryPolicy {
    pub(crate) category: DataCategory,
    pub(crate) owner_model: &'static str,
    pub(crate) allowed_scope: AllowedScopeKind,
    pub(crate) purpose: DataPurpose,
    pub(crate) default_visibility: DataVisibility,
    pub(crate) allowed_recipient: AllowedRecipient,
    pub(crate) retention: RetentionPolicy,
    pub(crate) exportable: bool,
    pub(crate) correctable: bool,
    pub(crate) deletable: bool,
    pub(crate) required_action: Option<Action>,
    pub(crate) consumer_lanes: &'static [ConsumerLane; 5],
    pub(crate) requires_restore_barrier: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RegisterUsage {
    Read,
    Export,
    Correct,
    Delete,
    Restore,
}

pub(crate) const CANONICAL_LANES: [ConsumerLane; 5] = [
    ConsumerLane::Source,
    ConsumerLane::Projection,
    ConsumerLane::Jobs,
    ConsumerLane::Cache,
    ConsumerLane::Restore,
];

// Normative retention constants (seconds):
pub(crate) const RETENTION_DRAFT_SECS: i64 = 7 * 86_400;
pub(crate) const RETENTION_DIAGNOSTICS_SECS: i64 = 14 * 86_400;
pub(crate) const RETENTION_BACKUP_SECS: i64 = 30 * 86_400;
pub(crate) const RETENTION_CLOSED_OP_SECS: i64 = 30 * 86_400;
pub(crate) const RETENTION_PRIVACY_LEDGER_MIN_SECS: i64 = 37 * 86_400;
pub(crate) const RETENTION_ATTRIBUTION_SECS: i64 = 90 * 86_400;
pub(crate) const RETENTION_TICKET_RESTRICTION_SECS: i64 = 90 * 86_400;
pub(crate) const RETENTION_SECURITY_AUDIT_SECS: i64 = 90 * 86_400;
pub(crate) const EXPORT_ARTIFACT_TTL_SECS: i64 = 24 * 3600;
pub(crate) const DOWNLOAD_RECEIPT_TTL_SECS: i64 = 300;
pub(crate) const MAX_LIVE_RECEIPTS_PER_JOB_SESSION: usize = 5;

static POLICIES: [CategoryPolicy; 11] = [
    CategoryPolicy {
        category: DataCategory::AnswerSubmission,
        owner_model: "TENANT_SUBJECT",
        allowed_scope: AllowedScopeKind::TenantOnly,
        purpose: DataPurpose::SubmissionProcessing,
        default_visibility: DataVisibility::TenantScoped,
        allowed_recipient: AllowedRecipient::ScopedTenantReader,
        retention: RetentionPolicy {
            days: 90,
            requires_restore_horizon_floor: false,
            after_appeal_or_exit: false,
        },
        exportable: true,
        correctable: true,
        deletable: true,
        required_action: Some(Action::SubmissionPrivacy),
        consumer_lanes: &CANONICAL_LANES,
        requires_restore_barrier: true,
    },
    CategoryPolicy {
        category: DataCategory::Profile,
        owner_model: "GLOBAL_OWNER_SUBJECT",
        allowed_scope: AllowedScopeKind::GlobalOwnerOnly,
        purpose: DataPurpose::OptionalProfile,
        default_visibility: DataVisibility::PrivateOwner,
        allowed_recipient: AllowedRecipient::SubjectOwner,
        retention: RetentionPolicy {
            days: 30,
            requires_restore_horizon_floor: false,
            after_appeal_or_exit: true,
        },
        exportable: true,
        correctable: true,
        deletable: true,
        required_action: None,
        consumer_lanes: &CANONICAL_LANES,
        requires_restore_barrier: true,
    },
    CategoryPolicy {
        category: DataCategory::Credential,
        owner_model: "PLATFORM_CUSTODY",
        allowed_scope: AllowedScopeKind::DeploymentCustody,
        purpose: DataPurpose::AuthenticationCustody,
        default_visibility: DataVisibility::CustodyOnly,
        allowed_recipient: AllowedRecipient::NeverExported,
        retention: RetentionPolicy {
            days: 30,
            requires_restore_horizon_floor: false,
            after_appeal_or_exit: true,
        },
        exportable: false,
        correctable: false,
        deletable: true,
        required_action: None,
        consumer_lanes: &CANONICAL_LANES,
        requires_restore_barrier: true,
    },
    CategoryPolicy {
        category: DataCategory::SecurityAudit,
        owner_model: "PLATFORM_SECURITY_AUDIT",
        allowed_scope: AllowedScopeKind::TenantOrGlobalOwner,
        purpose: DataPurpose::SecurityAuditability,
        default_visibility: DataVisibility::SecurityAuditOnly,
        allowed_recipient: AllowedRecipient::SecurityAuditor,
        retention: RetentionPolicy {
            days: 90,
            requires_restore_horizon_floor: false,
            after_appeal_or_exit: false,
        },
        exportable: false,
        correctable: false,
        deletable: false,
        required_action: None,
        consumer_lanes: &CANONICAL_LANES,
        requires_restore_barrier: true,
    },
    CategoryPolicy {
        category: DataCategory::Draft,
        owner_model: "TENANT_SUBJECT",
        allowed_scope: AllowedScopeKind::TenantOnly,
        purpose: DataPurpose::FormDraft,
        default_visibility: DataVisibility::PrivateOwner,
        allowed_recipient: AllowedRecipient::SubjectOwner,
        retention: RetentionPolicy {
            days: 7,
            requires_restore_horizon_floor: false,
            after_appeal_or_exit: false,
        },
        exportable: false,
        correctable: true,
        deletable: true,
        required_action: Some(Action::SubmissionPrivacy),
        consumer_lanes: &CANONICAL_LANES,
        requires_restore_barrier: true,
    },
    CategoryPolicy {
        category: DataCategory::Attribution,
        owner_model: "TENANT_ANALYTICS",
        allowed_scope: AllowedScopeKind::TenantOnly,
        purpose: DataPurpose::AnalyticsAttribution,
        default_visibility: DataVisibility::TenantScoped,
        allowed_recipient: AllowedRecipient::ScopedTenantReader,
        retention: RetentionPolicy {
            days: 90,
            requires_restore_horizon_floor: false,
            after_appeal_or_exit: false,
        },
        exportable: false,
        correctable: false,
        deletable: true,
        required_action: None,
        consumer_lanes: &CANONICAL_LANES,
        requires_restore_barrier: true,
    },
    CategoryPolicy {
        category: DataCategory::Diagnostics,
        owner_model: "OP_SCOPED_DIAGNOSTICS",
        allowed_scope: AllowedScopeKind::TenantOnly,
        purpose: DataPurpose::ScopedDiagnostics,
        default_visibility: DataVisibility::TenantScoped,
        allowed_recipient: AllowedRecipient::ScopedTenantReader,
        retention: RetentionPolicy {
            days: 14,
            requires_restore_horizon_floor: false,
            after_appeal_or_exit: false,
        },
        exportable: false,
        correctable: false,
        deletable: true,
        required_action: None,
        consumer_lanes: &CANONICAL_LANES,
        requires_restore_barrier: false,
    },
    CategoryPolicy {
        category: DataCategory::TicketRestriction,
        owner_model: "TENANT_SUPPORT_MODERATION",
        allowed_scope: AllowedScopeKind::TenantOnly,
        purpose: DataPurpose::SupportModeration,
        default_visibility: DataVisibility::TenantScoped,
        allowed_recipient: AllowedRecipient::ScopedTenantReader,
        retention: RetentionPolicy {
            days: 90,
            requires_restore_horizon_floor: false,
            after_appeal_or_exit: true,
        },
        exportable: false,
        correctable: false,
        deletable: false,
        required_action: None,
        consumer_lanes: &CANONICAL_LANES,
        requires_restore_barrier: true,
    },
    CategoryPolicy {
        category: DataCategory::Backup,
        owner_model: "DEPLOYMENT_RECOVERY",
        allowed_scope: AllowedScopeKind::DeploymentCustody,
        purpose: DataPurpose::RecoveryBackup,
        default_visibility: DataVisibility::CustodyOnly,
        allowed_recipient: AllowedRecipient::NeverExported,
        retention: RetentionPolicy {
            days: 30,
            requires_restore_horizon_floor: false,
            after_appeal_or_exit: false,
        },
        exportable: false,
        correctable: false,
        deletable: true,
        required_action: None,
        consumer_lanes: &CANONICAL_LANES,
        requires_restore_barrier: true,
    },
    CategoryPolicy {
        category: DataCategory::ClosedOperation,
        owner_model: "TENANT_OR_OWNER_OPERATION",
        allowed_scope: AllowedScopeKind::TenantOrGlobalOwner,
        purpose: DataPurpose::OperationTracking,
        default_visibility: DataVisibility::TenantScoped,
        allowed_recipient: AllowedRecipient::SubjectOwner,
        retention: RetentionPolicy {
            days: 30,
            requires_restore_horizon_floor: false,
            after_appeal_or_exit: false,
        },
        exportable: false,
        correctable: false,
        deletable: true,
        required_action: None,
        consumer_lanes: &CANONICAL_LANES,
        requires_restore_barrier: true,
    },
    CategoryPolicy {
        category: DataCategory::PrivacyLedger,
        owner_model: "PRIVACY_GOVERNANCE_LEDGER",
        allowed_scope: AllowedScopeKind::TenantOrGlobalOwner,
        purpose: DataPurpose::PrivacyGovernance,
        default_visibility: DataVisibility::SecurityAuditOnly,
        allowed_recipient: AllowedRecipient::SecurityAuditor,
        retention: RetentionPolicy {
            days: 37,
            requires_restore_horizon_floor: true,
            after_appeal_or_exit: false,
        },
        exportable: false,
        correctable: false,
        deletable: false,
        required_action: None,
        consumer_lanes: &CANONICAL_LANES,
        requires_restore_barrier: true,
    },
];

pub(crate) struct DataRegister;

impl DataRegister {
    pub(crate) fn policy_for(category: DataCategory) -> &'static CategoryPolicy {
        match category {
            DataCategory::AnswerSubmission => &POLICIES[0],
            DataCategory::Profile => &POLICIES[1],
            DataCategory::Credential => &POLICIES[2],
            DataCategory::SecurityAudit => &POLICIES[3],
            DataCategory::Draft => &POLICIES[4],
            DataCategory::Attribution => &POLICIES[5],
            DataCategory::Diagnostics => &POLICIES[6],
            DataCategory::TicketRestriction => &POLICIES[7],
            DataCategory::Backup => &POLICIES[8],
            DataCategory::ClosedOperation => &POLICIES[9],
            DataCategory::PrivacyLedger => &POLICIES[10],
        }
    }

    pub(crate) fn all_policies() -> &'static [CategoryPolicy] {
        &POLICIES
    }

    pub(crate) fn check_usage(
        category: DataCategory,
        usage: RegisterUsage,
        scope_kind: &str,
        purpose: DataPurpose,
    ) -> Result<&'static CategoryPolicy, &'static str> {
        let policy = Self::policy_for(category);

        if purpose != policy.purpose {
            return Err("purpose_mismatch");
        }

        let scope_ok = match policy.allowed_scope {
            AllowedScopeKind::TenantOnly => scope_kind == "TENANT",
            AllowedScopeKind::GlobalOwnerOnly => scope_kind == "GLOBAL_OWNER",
            AllowedScopeKind::TenantOrGlobalOwner => {
                scope_kind == "TENANT" || scope_kind == "GLOBAL_OWNER"
            }
            AllowedScopeKind::DeploymentCustody => scope_kind == "DEPLOYMENT_CUSTODY",
        };
        if !scope_ok {
            return Err("scope_not_allowed");
        }

        match usage {
            RegisterUsage::Read | RegisterUsage::Restore => Ok(policy),
            RegisterUsage::Export => {
                if !policy.exportable
                    || policy.allowed_recipient == AllowedRecipient::NeverExported
                {
                    Err("export_not_allowed")
                } else {
                    Ok(policy)
                }
            }
            RegisterUsage::Correct => {
                if !policy.correctable {
                    Err("correction_not_allowed")
                } else {
                    Ok(policy)
                }
            }
            RegisterUsage::Delete => {
                if !policy.deletable {
                    Err("deletion_not_allowed")
                } else {
                    Ok(policy)
                }
            }
        }
    }

    pub(crate) fn backup_deadline(captured_at: i64) -> Option<i64> {
        let policy = Self::check_usage(
            DataCategory::Backup,
            RegisterUsage::Restore,
            "DEPLOYMENT_CUSTODY",
            DataPurpose::RecoveryBackup,
        ).ok()?;
        captured_at.checked_add(i64::from(policy.retention.days) * 86_400)
    }

    pub(crate) fn is_retention_expired(
        category: DataCategory,
        reference_ts: i64,
        now: i64,
        max_restore_horizon_ts: Option<i64>,
    ) -> bool {
        let policy = Self::policy_for(category);
        let retention_secs = i64::from(policy.retention.days).saturating_mul(86_400);
        let base_deadline = reference_ts.saturating_add(retention_secs);
        let effective_deadline = if policy.retention.requires_restore_horizon_floor {
            match max_restore_horizon_ts {
                Some(horizon) => base_deadline.max(horizon),
                None => base_deadline,
            }
        } else {
            base_deadline
        };
        now >= effective_deadline
    }

    pub(crate) fn ledger_retention_valid(
        created_at: i64,
        purge_requested_at: i64,
        max_restore_horizon_ts: Option<i64>,
    ) -> bool {
        if purge_requested_at < created_at {
            return false;
        }
        Self::is_retention_expired(
            DataCategory::PrivacyLedger,
            created_at,
            purge_requested_at,
            max_restore_horizon_ts,
        )
    }

    pub(crate) fn summary_json() -> Value {
        let policies: Vec<Value> = Self::all_policies()
            .iter()
            .map(|policy| {
                json!({
                    "category": policy.category,
                    "owner_model": policy.owner_model,
                    "allowed_scope": policy.allowed_scope,
                    "purpose": policy.purpose,
                    "default_visibility": policy.default_visibility,
                    "allowed_recipient": policy.allowed_recipient,
                    "retention_days": policy.retention.days,
                    "requires_restore_horizon_floor": policy.retention.requires_restore_horizon_floor,
                    "after_appeal_or_exit": policy.retention.after_appeal_or_exit,
                    "exportable": policy.exportable,
                    "correctable": policy.correctable,
                    "deletable": policy.deletable,
                    "required_action": policy.required_action.map(Action::as_str),
                    "consumer_lanes": policy.consumer_lanes,
                    "requires_restore_barrier": policy.requires_restore_barrier,
                })
            })
            .collect();

        json!({
            "schema": "GENEZIS_DATA_REGISTER_V1",
            "category_count": policies.len(),
            "canonical_lanes": CANONICAL_LANES,
            "export_artifact_ttl_secs": EXPORT_ARTIFACT_TTL_SECS,
            "download_receipt_ttl_secs": DOWNLOAD_RECEIPT_TTL_SECS,
            "max_live_receipts_per_job_session": MAX_LIVE_RECEIPTS_PER_JOB_SESSION,
            "policies": policies,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn all_eleven_categories_registered_with_exact_retention_windows() {
        let all = DataRegister::all_policies();
        assert_eq!(all.len(), 11);

        let mut seen = BTreeSet::new();
        for policy in all {
            assert!(seen.insert(policy.category));
            assert_eq!(DataRegister::policy_for(policy.category), policy);
            assert_eq!(policy.consumer_lanes, &CANONICAL_LANES);
        }

        assert_eq!(
            i64::from(DataRegister::policy_for(DataCategory::Draft).retention.days) * 86_400,
            RETENTION_DRAFT_SECS
        );
        assert_eq!(
            i64::from(DataRegister::policy_for(DataCategory::Diagnostics).retention.days) * 86_400,
            RETENTION_DIAGNOSTICS_SECS
        );
        assert_eq!(
            i64::from(DataRegister::policy_for(DataCategory::Backup).retention.days) * 86_400,
            RETENTION_BACKUP_SECS
        );
        assert_eq!(
            i64::from(DataRegister::policy_for(DataCategory::ClosedOperation).retention.days)
                * 86_400,
            RETENTION_CLOSED_OP_SECS
        );
        assert_eq!(
            i64::from(DataRegister::policy_for(DataCategory::PrivacyLedger).retention.days)
                * 86_400,
            RETENTION_PRIVACY_LEDGER_MIN_SECS
        );
        assert_eq!(
            i64::from(DataRegister::policy_for(DataCategory::Attribution).retention.days) * 86_400,
            RETENTION_ATTRIBUTION_SECS
        );
        assert_eq!(
            i64::from(DataRegister::policy_for(DataCategory::TicketRestriction).retention.days)
                * 86_400,
            RETENTION_TICKET_RESTRICTION_SECS
        );
        assert_eq!(
            i64::from(DataRegister::policy_for(DataCategory::SecurityAudit).retention.days)
                * 86_400,
            RETENTION_SECURITY_AUDIT_SECS
        );
        assert_eq!(
            DataRegister::policy_for(DataCategory::AnswerSubmission)
                .retention
                .days,
            90
        );
        assert_eq!(
            DataRegister::policy_for(DataCategory::Profile).retention.days,
            30
        );
    }

    #[test]
    fn enforces_scope_purpose_and_submission_vs_profile_separation() {
        let sub = DataRegister::check_usage(
            DataCategory::AnswerSubmission,
            RegisterUsage::Export,
            "TENANT",
            DataPurpose::SubmissionProcessing,
        )
        .expect("tenant submission export allowed");
        assert_eq!(sub.required_action, Some(Action::SubmissionPrivacy));

        assert_eq!(
            DataRegister::check_usage(
                DataCategory::AnswerSubmission,
                RegisterUsage::Export,
                "GLOBAL_OWNER",
                DataPurpose::SubmissionProcessing,
            ),
            Err("scope_not_allowed")
        );
        assert_eq!(
            DataRegister::check_usage(
                DataCategory::AnswerSubmission,
                RegisterUsage::Read,
                "TENANT",
                DataPurpose::OptionalProfile,
            ),
            Err("purpose_mismatch")
        );

        let prof = DataRegister::check_usage(
            DataCategory::Profile,
            RegisterUsage::Correct,
            "GLOBAL_OWNER",
            DataPurpose::OptionalProfile,
        )
        .expect("global owner profile correction allowed");
        assert_eq!(prof.default_visibility, DataVisibility::PrivateOwner);

        assert_eq!(
            DataRegister::check_usage(
                DataCategory::Profile,
                RegisterUsage::Read,
                "TENANT",
                DataPurpose::OptionalProfile,
            ),
            Err("scope_not_allowed")
        );
    }

    #[test]
    fn credentials_and_security_audits_are_never_exported_or_mutated() {
        let cred = DataRegister::policy_for(DataCategory::Credential);
        assert!(!cred.exportable);
        assert!(!cred.correctable);
        assert_eq!(cred.default_visibility, DataVisibility::CustodyOnly);
        assert_eq!(cred.allowed_recipient, AllowedRecipient::NeverExported);

        for scope in ["TENANT", "GLOBAL_OWNER", "DEPLOYMENT_CUSTODY"] {
            assert!(
                DataRegister::check_usage(
                    DataCategory::Credential,
                    RegisterUsage::Export,
                    scope,
                    DataPurpose::AuthenticationCustody,
                )
                .is_err()
            );
            assert!(
                DataRegister::check_usage(
                    DataCategory::Credential,
                    RegisterUsage::Correct,
                    scope,
                    DataPurpose::AuthenticationCustody,
                )
                .is_err()
            );
        }

        let audit = DataRegister::policy_for(DataCategory::SecurityAudit);
        assert_eq!(audit.retention.days, 90);
        assert!(!audit.exportable);
        assert!(!audit.deletable);

        assert_eq!(
            DataRegister::check_usage(
                DataCategory::SecurityAudit,
                RegisterUsage::Export,
                "TENANT",
                DataPurpose::SecurityAuditability,
            ),
            Err("export_not_allowed")
        );
        assert_eq!(
            DataRegister::check_usage(
                DataCategory::SecurityAudit,
                RegisterUsage::Delete,
                "GLOBAL_OWNER",
                DataPurpose::SecurityAuditability,
            ),
            Err("deletion_not_allowed")
        );
    }

    #[test]
    fn retention_and_privacy_ledger_restore_horizon_floor_enforced() {
        let t0 = 1_700_000_000_i64;
        assert!(!DataRegister::is_retention_expired(
            DataCategory::Draft,
            t0,
            t0 + RETENTION_DRAFT_SECS - 1,
            None,
        ));
        assert!(DataRegister::is_retention_expired(
            DataCategory::Draft,
            t0,
            t0 + RETENTION_DRAFT_SECS,
            None,
        ));

        // 37-day minimum floor for PrivacyLedger without restore horizon.
        assert!(!DataRegister::ledger_retention_valid(
            t0,
            t0 + RETENTION_PRIVACY_LEDGER_MIN_SECS - 1,
            None,
        ));
        assert!(DataRegister::ledger_retention_valid(
            t0,
            t0 + RETENTION_PRIVACY_LEDGER_MIN_SECS,
            None,
        ));

        // Restore horizon beyond 37 days blocks premature purge.
        let horizon = t0 + 45 * 86_400;
        assert!(!DataRegister::ledger_retention_valid(
            t0,
            t0 + RETENTION_PRIVACY_LEDGER_MIN_SECS,
            Some(horizon),
        ));
        assert!(!DataRegister::ledger_retention_valid(
            t0,
            horizon - 1,
            Some(horizon),
        ));
        assert!(DataRegister::ledger_retention_valid(
            t0,
            horizon,
            Some(horizon),
        ));
        assert!(!DataRegister::ledger_retention_valid(t0, t0 - 1, None));
    }

    #[test]
    fn summary_json_covers_all_eleven_categories() {
        let summary = DataRegister::summary_json();
        assert_eq!(summary["schema"], "GENEZIS_DATA_REGISTER_V1");
        assert_eq!(summary["category_count"], 11);
        assert_eq!(summary["policies"].as_array().map(Vec::len), Some(11));
    }
}
