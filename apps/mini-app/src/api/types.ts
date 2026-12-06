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
  | "foreign_owner";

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
