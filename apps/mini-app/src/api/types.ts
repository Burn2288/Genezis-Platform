/**
 * DEV-25 S2: Shared API contract types strictly aligned with Frozen D2
 * contract manifest 2 schemas and Core Rust backend projections.
 */

export type UiViewState =
  | "LOADING"
  | "EMPTY"
  | "READY"
  | "ERROR"
  | "OFFLINE_LIMITED"
  | "UNKNOWN";

export type PresentationRole =
  | "OWNER"
  | "ADMIN"
  | "MODERATOR"
  | "MEMBER"
  | "APPLICANT";

export type SyntheticPersona =
  | "owner"
  | "owner_with_diag"
  | "admin"
  | "moderator"
  | "member"
  | "applicant"
  | "applicant_2"
  | "foreign_owner"
  | "bootstrap_owner"
  | "invitee"
  | "approver"
  | "analytics_only_admin"
  | "privacy_agent";

export type ScopeSelector =
  | {
      readonly kind: "TENANT";
      readonly tenant_id: string;
      readonly resource_id?: string;
    }
  | {
      readonly kind: "GLOBAL_OWNER";
    };

export interface ApiFieldError {
  readonly field: string;
  readonly reason: string;
}

export interface ApiError {
  readonly maintenanceNotice?: string;
  readonly code: string;
  readonly correlation_id?: string | null;
  readonly retryable: boolean;
  readonly httpStatus?: number;
  readonly offline?: boolean;
  readonly unknown?: boolean;
  readonly field_errors?: readonly ApiFieldError[];
}

export interface ContractEnvelope<TResult> {
  readonly request_id: string;
  readonly result: TResult;
  readonly correlation_id: string;
}

export interface PermittedAction {
  readonly command_id: string;
  readonly resource_id: string | null;
}

export interface HomeProjectSummary {
  readonly project_id: string;
  readonly name: string;
  readonly version: number;
  readonly state: "STAGED" | "ACTIVE" | "DISABLED" | "SUSPENDED" | "ARCHIVED";
  readonly community_id: string;
  readonly presentation_role: PresentationRole;
  readonly default_locale: "ru" | "en";
}

export interface FutureRoutesStatus {
  readonly project_setup: string;
  readonly team_management: string;
  readonly onboarding_forms: string;
  readonly moderation_console: string;
}

export interface HomeContextResult {
  readonly subject_id: string;
  readonly audience_bot_id: string;
  readonly projects: readonly HomeProjectSummary[];
  readonly active_project_id: string | null;
  readonly active_community_id: string | null;
  readonly diagnostics_permitted: boolean;
  readonly future_routes_status: FutureRoutesStatus;
}

export interface CommunityRulesProjection {
  readonly form_id: string;
  readonly rules_version: number;
  readonly rules_text: string;
  readonly locale: "ru" | "en";
  readonly locale_fallback: boolean;
}

export type OnboardingStateValue =
  | "NOT_STARTED"
  | "IN_PROGRESS"
  | "SUBMITTED"
  | "EXPIRED";

export type GrantStateValue =
  | "NONE"
  | "PENDING"
  | "GRANTED"
  | "EXPIRED"
  | "REVOKED";

export type ObservationStateValue = "PRESENT" | "ABSENT" | "UNKNOWN";

export interface HomeReadResult {
  readonly community_id: string;
  readonly name: string;
  readonly description: string;
  readonly rules_version: number | null;
  readonly onboarding: {
    readonly state: OnboardingStateValue;
    readonly submission_id: string | null;
  };
  readonly grant: {
    readonly state: GrantStateValue;
    readonly version: number | null;
  };
  readonly observation: ObservationStateValue;
  readonly observed_at: string | null;
  readonly actions: readonly string[];
  readonly permitted_actions: readonly PermittedAction[];
  readonly publication_state: "PUBLISHED" | "UNCONFIGURED";
  readonly rules: CommunityRulesProjection | null;
}

export interface ProjectListItem {
  readonly project_id: string;
  readonly name: string;
  readonly version: number;
}

export interface ProjectListResult {
  readonly items: readonly ProjectListItem[];
  readonly next_cursor: string | null;
}

export interface ProjectResourceSetup {
  readonly community_id: string;
  readonly community_version: number;
  readonly primary_resource_id: string;
  readonly resource_version: number;
  readonly state: string;
  readonly kind: string;
}

export interface ProjectReadResult {
  readonly project_id: string;
  readonly name: string;
  readonly version: number;
  readonly state: string;
  readonly resource_setup?: ProjectResourceSetup | null;
}

export interface DiagnosticEntryItem {
  readonly entry_id: string;
  readonly category: string;
  readonly state: string;
  readonly recorded_at: string;
  readonly safe_summary: string;
}

export interface DiagnosticsReadResult {
  readonly scope: ScopeSelector;
  readonly diagnostic_entries: readonly DiagnosticEntryItem[];
  readonly status: string;
  readonly operation?: OperationItem | null;
}

export interface SessionEstablishResult {
  readonly session_id: string;
  readonly subject_id: string;
  readonly expires_at: string;
  readonly audience_bot_id: string;
  readonly version: number;
}

export interface SessionReadResult {
  readonly subject_id: string;
  readonly audience_bot_id: string;
  readonly expires_at: string;
  readonly capability_version: number;
  readonly version?: number;
  readonly purpose?: "STANDARD" | "BOOTSTRAP_RESTRICTED" | string;
}

export interface SessionRefreshResult {
  readonly session_id: string;
  readonly state: "ACTIVE";
  readonly expires_at: string;
  readonly version: number;
}

export interface SessionRevokeResult {
  readonly session_id: string;
  readonly state: "REVOKED";
  readonly expires_at: string;
  readonly version: number;
}

export interface BrowserAssuranceStartResult {
  readonly reference_id: string;
  readonly state: "PENDING";
  readonly expires_at: string;
  readonly version: number;
  readonly authorization_url: string;
}

export interface BrowserAssuranceCompleteResult {
  readonly reference_id: string;
  readonly state: "CONFIRMED_ADAPTER_RESPONSE";
  readonly expires_at: string;
  readonly handoff_version: number;
  readonly handoff_state: "CONSUMED";
  readonly challenge_id: string;
  readonly factor_receipt_id: string;
}

export interface SyntheticEntryResult {
  readonly status: string;
  readonly persona: SyntheticPersona;
  readonly launch_context: string;
  readonly bot_id: string;
  readonly resource_id: string;
  readonly default_tenant_id: string;
  readonly default_community_id: string;
  readonly external_effects_enabled: boolean;
}

// ============================================================================
// DEV-26 Management, Bootstrap, Step-Up Assurance, Team, Custody, Binding, Ops
// ============================================================================

export interface SecurityReferences {
  readonly proof_id?: string;
  readonly approval_ids?: readonly string[];
  readonly jit_id?: string;
}

export interface BootstrapSessionEstablishResult {
  readonly session_id: string;
  readonly subject_id: string;
  readonly scope_kind: "GLOBAL_OWNER";
  readonly version: number;
  readonly state: "ACTIVE";
  readonly expires_at: string;
  readonly purpose: "BOOTSTRAP_RESTRICTED";
  readonly bootstrap_nomination_id: string;
  readonly telegram_identity_verified: boolean;
}

export interface ProjectCreateResult {
  readonly id: string;
  readonly name: string;
  readonly version: number;
  readonly state: "STAGED";
  readonly bootstrap_permit_id: string;
  readonly verified_enrollment_id: string;
  readonly resource_setup: ProjectResourceSetup;
}

export interface FirstOwnerActivateResult {
  readonly project_id: string;
  readonly version: number;
  readonly state: "ACTIVE";
  readonly intent: "FIRST_OWNER";
  readonly operation_id: string;
  readonly granted_capabilities: readonly string[];
  readonly session_upgraded: boolean;
}

export interface AssuranceReadResult {
  readonly reference_id: string;
  readonly state: string;
  readonly expires_at: string;
  readonly version: number;
  readonly record_kind: "STEP_UP_PROOF" | "APPROVAL" | string;
  readonly binding: Readonly<Record<string, unknown>>;
}

export interface AssuranceEstablishResult {
  readonly reference_id: string;
  readonly state: "ACTIVE" | string;
  readonly expires_at: string;
  readonly proof_status: "ACTIVE" | string;
  readonly approval_status: "NOT_REQUIRED" | "PENDING" | "APPROVED" | "DECLINED" | string;
  readonly next_action: "PROCEED" | "APPROVE" | string;
  readonly challenge_version: number;
  readonly version: number;
  readonly intent_id: string;
  readonly approval_id: string | null;
}

export interface AssuranceApproveResult {
  readonly reference_id: string;
  readonly state: "APPROVED" | "DECLINED";
  readonly expires_at: string;
  readonly version: number;
}

export interface TeamMemberGrantItem {
  readonly work_access?: true;
  readonly grant_id: string;
  readonly version: number;
  readonly delegable: boolean;
  readonly resource_id: string | null;
}

export interface TeamMemberItem {
  readonly subject_id: string;
  readonly role_label: PresentationRole | string;
  readonly state: string;
  readonly version: number;
  readonly capability_grant_id: string | null;
  readonly capabilities: readonly string[];
  readonly grants: readonly TeamMemberGrantItem[];
}

export interface TeamInvitationItem {
  readonly id: string;
  readonly version: number;
  readonly state: "PENDING" | "ACCEPTED" | "REVOKED" | "EXPIRED" | string;
  readonly recipient_subject_id: string;
  readonly recipient_selector: string;
  readonly inviter_subject_id: string;
  readonly role_label: PresentationRole | string;
  readonly capabilities: readonly string[];
  readonly resource_id: string | null;
  readonly expires_at: string;
}

export interface TeamListResult {
  readonly project_id: string;
  readonly members: readonly TeamMemberItem[];
  readonly invitations: readonly TeamInvitationItem[];
  readonly available_capabilities: readonly string[];
  readonly next_cursor: string | null;
}

export interface CapabilityInviteResult {
  readonly id: string;
  readonly version: number;
  readonly state: "PENDING";
  readonly recipient_subject_id: string;
  readonly role_label: string;
  readonly capabilities: readonly string[];
  readonly expires_at: string;
}

export interface CapabilityAcceptResult {
  readonly id: string;
  readonly version: number;
  readonly state: "ACTIVE";
  readonly invitation_version: number;
  readonly capabilities: readonly string[];
  readonly role_label: string;
}

export interface CapabilityRevokeResult {
  readonly id: string;
  readonly version: number;
  readonly state: "REVOKED";
  readonly target_kind: "CAPABILITY" | "INVITATION";
}

export interface CustodyIntakeResult {
  readonly intake_request_id: string;
  readonly intake_version: number;
  readonly custody_receipt_id: string;
  readonly receipt_version: number;
  readonly receipt_state: "STORED" | string;
  readonly state: "VERIFIED" | string;
  readonly bot_identity: string;
  readonly bot_id: string;
  readonly credential_version: number;
  readonly expires_at: string;
  readonly receipt_usable: boolean;
  readonly readiness: "READY" | string;
}

export interface CustodyReceiptStatusItem {
  readonly custody_receipt_id: string;
  readonly intake_request_id: string;
  readonly resource_id: string;
  readonly binding_id: string;
  readonly purpose: "STAGE" | "ROTATE" | string;
  readonly bot_id: string;
  readonly bot_identity: string;
  readonly credential_version: number;
  readonly receipt_version: number;
  readonly receipt_state: string;
  readonly state: string;
  readonly readiness: string;
  readonly receipt_usable: boolean;
  readonly expires_at: string;
}

export interface CustodyStatusResult {
  readonly receipts: readonly CustodyReceiptStatusItem[];
  readonly latest: CustodyReceiptStatusItem | null;
}

export interface ManagedResourceItem {
  readonly resource_id: string;
  readonly community_id: string;
  readonly name: string;
  readonly resource_type: "GROUP" | "CHANNEL" | string;
  readonly kind: string;
  readonly role: "PRIMARY" | "SECONDARY" | string;
  readonly state: "STAGED" | "VERIFIED" | "REJECTED" | "UNKNOWN" | "ACTIVE" | string;
  readonly provider_chat_id: string | null;
  readonly can_invite_users: boolean | null;
  readonly is_administrator: boolean | null;
  readonly evidence_id: string | null;
  readonly reason_code: string | null;
  readonly observed_at: string | null;
  readonly guard_capability: string;
  readonly guard_assignment: string;
  readonly version: number;
}

export interface ResourceRegisterResult {
  readonly resource_id: string;
  readonly version: number;
  readonly community_id: string;
  readonly community_version: number;
  readonly state: "STAGED" | string;
  readonly kind: string;
  readonly resource_type: "GROUP" | "CHANNEL" | string;
  readonly role: "PRIMARY" | "SECONDARY" | string;
}

export interface ResourceControlVerifyResult {
  readonly attempt_id: string;
  readonly resource_id: string;
  readonly state: "VERIFIED" | "REJECTED" | "UNKNOWN";
  readonly reason_code: string;
  readonly evidence_id: string | null;
  readonly observed_at: string;
  readonly can_invite_users: boolean | null;
  readonly bot_rights: {
    readonly is_administrator: boolean | null;
    readonly can_invite_users: boolean | null;
  };
  readonly guard_capability: string;
  readonly guard_assignment: string;
}

export interface ResourceReadListResult {
  readonly items: readonly ManagedResourceItem[];
  readonly next_cursor: string | null;
}

export interface ResourceUpdateResult {
  readonly id: string;
  readonly version: number;
  readonly state: string;
  readonly intent: "CONFIGURE";
  readonly name: string;
}

export interface BotBindingItem {
  readonly binding_id: string;
  readonly project_id: string;
  readonly bot_id: string;
  readonly primary_resource_id: string;
  readonly custody_receipt_id: string;
  readonly binding_state: "STAGED" | "ACTIVE" | "DISABLED" | string;
  readonly binding_epoch: number;
  readonly credential_epoch: number;
  readonly version: number;
  readonly rights: readonly string[];
  readonly guard_capable: boolean;
  readonly guard_assigned: boolean;
  readonly checked_at: string | null;
  readonly external_state: "CONFIRMED" | "UNKNOWN" | "UNVERIFIED" | string;
}

export interface BindingListResult {
  readonly items: readonly BotBindingItem[];
  readonly next_cursor: string | null;
}

export interface BindingStageResult {
  readonly binding_id: string;
  readonly version: number;
  readonly state: "STAGED";
  readonly bot_id: string;
  readonly binding_epoch: number;
  readonly credential_epoch: number;
  readonly operation_id: string;
}

export interface BindingActivateResult {
  readonly binding_id: string;
  readonly version: number;
  readonly state: "ACTIVE";
  readonly operation_id: string;
  readonly intent: "BINDING";
}

export interface BindingRotateResult {
  readonly binding_id: string;
  readonly version: number;
  readonly credential_epoch: number;
  readonly state: "ACTIVE";
  readonly operation_id: string;
}

export interface BindingTransferResult {
  readonly binding_id: string;
  readonly target_binding_id: string;
  readonly version: number;
  readonly state: "ACTIVE";
  readonly target_tenant_id: string;
  readonly operation_id: string;
  readonly source_version: number;
  readonly local_state: "TRANSFERRED" | string;
  readonly external_state: "UNKNOWN" | string;
}

export interface BindingDisconnectResult {
  readonly binding_id: string;
  readonly version: number;
  readonly state: "DISABLED";
  readonly operation_id: string;
  readonly external_state: "UNKNOWN" | string;
}

export interface OperationItem {
  readonly operation_id: string;
  readonly command_id: string;
  readonly state: string;
  readonly local_state: string;
  readonly external_state: string;
  readonly last_confirmed_observation: string | null;
  readonly scoped_reason: string;
  readonly correlation_id: string;
  readonly reason_code: string;
  readonly observed_at: string;
}

export interface OperationListResult {
  readonly operation_ids: readonly string[];
  readonly operations: readonly OperationItem[];
  readonly next_cursor: string | null;
}

// ============================================================================
// DEV-27 Onboarding, Forms, Community Settings & Attribution Contracts
// ============================================================================

export interface LocalizedText {
  readonly ru: string;
  readonly en?: string | null;
}

export type ChoiceKind = "KNOWN" | "OTHER" | "UNKNOWN";

export type FormVersionState = "DRAFT" | "PUBLISHED" | "RETIRED";

export type FormWriteMode = "CREATE" | "UPDATE";

export interface FormChoiceInput {
  readonly choice_id: string;
  readonly label: string;
  readonly kind: ChoiceKind;
  readonly label_i18n?: LocalizedText;
}

export interface FormChoiceView {
  readonly choice_id: string;
  readonly label: string;
  readonly kind: ChoiceKind;
  readonly label_i18n?: LocalizedText;
}

export interface ParsedFormText {
  readonly heading: string;
  readonly intro: string;
  readonly question: string;
  readonly rules_body: string;
}

export interface SourceAnswer {
  readonly choice_id: string;
  readonly other_text?: string | null;
}

export interface CommunitySettingsSummary {
  readonly community_id: string;
  readonly version: number;
  readonly description: string;
}

export interface SettingsReadResult {
  readonly locale: "ru" | "en";
  readonly timezone: string;
  readonly version: number;
  readonly community: CommunitySettingsSummary | null;
  readonly view: "SETTINGS";
}

export interface SettingsUpdateResult {
  readonly locale: "ru" | "en";
  readonly version: number;
}

export interface FormDraftSaveResult {
  readonly form_id: string;
  readonly version: number;
  readonly state: "DRAFT";
  readonly write_mode: FormWriteMode;
}

export interface FormPreviewResult {
  readonly form_id: string;
  readonly version: number;
  readonly rules_text: string;
  readonly choices: readonly FormChoiceView[];
  readonly locale: "ru" | "en";
  readonly locale_fallback: boolean;
  readonly rules_i18n?: LocalizedText;
}

export interface FormPublishResult {
  readonly form_id: string;
  readonly version: number;
}

export interface FormVersionListItem {
  readonly version: number;
  readonly state: FormVersionState;
  readonly published_at: string | null;
}

export interface FormVersionsListResult {
  readonly form_id: string;
  readonly versions: readonly FormVersionListItem[];
  readonly next_after_version: number | null;
}

export interface FormReadResult {
  readonly form_id: string;
  readonly version: number;
  readonly rules_text: string;
  readonly choices: readonly FormChoiceView[];
  readonly locale: "ru" | "en";
  readonly locale_fallback: boolean;
}

export interface OnboardingAttemptResult {
  readonly submission_id: string;
  readonly form_version: number;
  readonly version: number;
  readonly state: "IN_PROGRESS" | "SUBMITTED" | "EXPIRED";
  readonly next_action: string;
  readonly initial_space_policy_id: string;
  readonly initial_space_policy_revision: number;
  readonly last_activity_at: string;
  readonly expires_at: string;
}

export type OnboardingStartResult = OnboardingAttemptResult;
export type OnboardingResumeResult = OnboardingAttemptResult;

export interface OnboardingDraftSaveResult {
  readonly submission_id: string;
  readonly version: number;
  readonly state: "IN_PROGRESS";
  readonly last_activity_at: string;
  readonly expires_at: string;
}

export interface SourceSubmitResult {
  readonly submission_id: string;
  readonly version: number;
  readonly state: "SUBMITTED";
}

export interface AttributionSummary {
  readonly observed_kind: string;
  readonly observed_synthetic: boolean;
  readonly observed_invite: string | null;
  readonly campaign_id: string | null;
  readonly campaign_revision?: number | null;
  readonly observed_at?: string | null;
  readonly self_report: SourceAnswer | null;
  readonly evidence_quality: string;
}

export interface TouchHistoryItem {
  readonly evidence_id: string;
  readonly entry_generation: number;
  readonly submission_id: string | null;
  readonly observed_invite: string | null;
  readonly campaign_id: string | null;
  readonly campaign_revision: number | null;
  readonly observed_category_tag: string | null;
  readonly observed_synthetic: boolean;
  readonly provenance: string;
  readonly observed_at: string | null;
  readonly accepted_at: string;
  readonly self_report: SourceAnswer | null;
  readonly is_reused_form: boolean;
}

export interface OnboardingSelfProjection {
  readonly submission_id: string | null;
  readonly state: OnboardingStateValue;
  readonly version: number | null;
  readonly form_id: string | null;
  readonly form_version: number | null;
  readonly rules_version: number | null;
  readonly answer: SourceAnswer | null;
  readonly accepted_rules: boolean;
  readonly expiry_reason: string | null;
  readonly last_activity_at: string | null;
  readonly expires_at: string | null;
  readonly submitted_at: string | null;
  readonly attribution: AttributionSummary | null;
  readonly grant_state: string;
  readonly decision_state: string;
  readonly membership_observation: string;
  readonly operation_state: string;
  readonly touch_history?: readonly TouchHistoryItem[];
  readonly first_touch?: TouchHistoryItem | null;
  readonly last_touch?: TouchHistoryItem | null;
  readonly confirmed_entry_generation?: number | null;
  readonly reused_from_submission_id?: string | null;
  readonly correction_id?: string | null;
  readonly correction_state?: string | null;
  readonly deletion_state?: string | null;
}

export interface OnboardingEditorCapabilities {
  readonly can_configure_settings: boolean;
  readonly can_draft: boolean;
  readonly can_preview: boolean;
  readonly can_publish: boolean;
  readonly can_list_versions: boolean;
  readonly can_start_onboarding: boolean;
  readonly can_submit: boolean;
}

export interface OnboardingEditorProjection {
  readonly community_id: string;
  readonly community_version: number;
  readonly active_form_id: string | null;
  readonly active_draft_version: number | null;
  readonly current_published_version: number | null;
  readonly current_rules_version: number | null;
  readonly mandatory_rules_replacement: boolean;
  readonly capabilities: OnboardingEditorCapabilities;
}

export interface OnboardingProjectionResult {
  readonly view: "SELF" | "EDITOR" | string;
  readonly self?: OnboardingSelfProjection | null;
  readonly editor?: OnboardingEditorProjection | null;
}
