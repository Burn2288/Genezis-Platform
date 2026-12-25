/**
 * DEV-31 S3 Spaces, InitialSpacePolicy, MemberInterests & AccessGrant API Client.
 *
 * Calls `POST /v2/contracts/{childID}` via `callContract` (`X-Contract-Manifest: 2`,
 * `credentials: "same-origin"`, `X-CSRF-Token` on mutations).
 * Strictly conforms to `#[serde(deny_unknown_fields)]` wire DTOs in:
 * - `crates/runtime/src/core_ops/spaces/{policy.rs, catalog.rs, grants.rs}`
 * - `crates/runtime/src/core_ops/access_queue/queue.rs` (`CR-06.access.request.v1`)
 */
import {
  callContract,
  newIdempotencyKey,
  newRequestId,
} from "./client";
import type { ContractEnvelope } from "./types";

export type SpaceKind = "APP_SECTION" | "FORUM_TOPIC" | "PRIVATE_CHAT" | "CHANNEL";

export type SpaceGrantState = "GRANTED" | "REVOKED" | "EXPIRED";

export type SpaceCatalogGrantState =
  | "NONE"
  | "PENDING"
  | "GRANTED"
  | "EXPIRED"
  | "REVOKED";

export type SpaceObservationState = "PRESENT" | "ABSENT" | "UNKNOWN";

export type PolicyRevisionState = "PUBLISHED" | "SUPERSEDED";

export interface SpacePolicyProjectionItem {
  readonly policy_id: string;
  readonly tenant_id: string;
  readonly community_id: string;
  readonly policy_revision: number;
  readonly version: number;
  readonly state: PolicyRevisionState | string;
  readonly initial_space_ids: readonly string[];
  readonly published_by: string;
  readonly created_at: string;
  readonly updated_at: string;
  readonly superseded_at: string | null;
}

export interface SpaceMemberInterestsProjection {
  readonly interest_tags: readonly string[];
  readonly version: number;
  readonly updated_at: string | null;
}

export interface SpaceCatalogItem {
  readonly resource_id: string;
  readonly tenant_id: string;
  readonly community_id: string;
  readonly name: string;
  readonly description: string;
  readonly kind: SpaceKind;
  readonly acl_scope: string;
  readonly navigation_only: boolean;
  readonly interest_tags: readonly string[];
  readonly parent_resource_id: string | null;
  readonly topic_thread_id: number | null;
  readonly topic_link: string | null;
  readonly starter_included: boolean;
  readonly starter_default: boolean;
  readonly matched_interests: readonly string[];
  readonly recommended: boolean;
  readonly grant_state: SpaceCatalogGrantState;
  readonly external_state: SpaceObservationState;
  readonly effective_grant_state: SpaceGrantState | null;
  readonly effective_grant_id: string | null;
  readonly observation_state: SpaceObservationState;
  readonly eligible_for_request: boolean;
}

export interface SpaceGrantProjectionItem {
  readonly grant_id: string;
  readonly version: number;
  readonly tenant_id: string;
  readonly community_id: string;
  readonly resource_id: string;
  readonly resource_name: string;
  readonly resource_kind: SpaceKind | string;
  readonly subject_id: string;
  readonly state: SpaceGrantState | string;
  readonly reason: string;
  readonly source_policy_id: string | null;
  readonly source_policy_revision: number | null;
  readonly source_request_id: string | null;
  readonly last_operation_id: string | null;
  readonly operation_state: string | null;
  readonly observation_state: SpaceObservationState;
  readonly observed_at: string | null;
  readonly granted_by: string;
  readonly created_at: string;
  readonly updated_at: string;
}

export interface PendingSpaceAccessRequest {
  readonly request_id: string;
  readonly resource_id: string;
  readonly kind: string;
  readonly state: string;
  readonly version: number;
}

export interface PinnedStarterProjection {
  readonly tenant_id: string;
  readonly community_id: string;
  readonly subject_id: string;
  readonly access_request_id: string;
  readonly policy_id: string;
  readonly policy_revision: number;
  readonly granted_resource_ids: readonly string[];
  readonly grant_ids: readonly string[];
  readonly pinned_at: string;
}

export type SpaceTarget = { resource_id: string; subject_id: string; version: number };
export type SpaceAssignment = SpaceTarget & { grant_id: string; observation_state: SpaceObservationState };
export type AdditionalReview = SpaceTarget & { request_id: string };

export interface SpacesProjectionResult {
  readonly active_assignments?: readonly SpaceAssignment[] | null;
  readonly additional_reviews?: readonly AdditionalReview[] | null;
  readonly community_version?: number | null;
  readonly tenant_id: string;
  readonly community_id: string;
  readonly target_subject_id: string;
  readonly starter_policy: SpacePolicyProjectionItem | null;
  readonly policies: readonly SpacePolicyProjectionItem[];
  readonly selected_interests: readonly string[];
  readonly member_interests: SpaceMemberInterestsProjection;
  readonly available_interest_tags: readonly string[];
  readonly spaces: readonly SpaceCatalogItem[];
  readonly grants: readonly SpaceGrantProjectionItem[];
  readonly pending_access_requests: readonly PendingSpaceAccessRequest[];
  readonly pinned_starter: PinnedStarterProjection | null;
  readonly pinned_admission: PinnedStarterProjection | null;
  readonly has_blocking_sanction: boolean;
  readonly onboarding_submission: {
    readonly submission_id: string;
    readonly state: string;
  } | null;
  readonly permitted_actions: readonly string[];
  readonly metadata: {
    readonly TELEGRAM_LIVE_GUI_NOT_RUN: boolean;
  };
}

export interface SpacesListResult {
  readonly items: readonly SpaceCatalogItem[];
  readonly spaces: readonly SpaceCatalogItem[];
  readonly next_cursor: string | null;
  readonly total: number;
}

export interface RecommendedTopicMatch {
  readonly resource_id: string;
  readonly name: string;
  readonly parent_resource_id: string | null;
  readonly topic_thread_id: number | null;
  readonly topic_link: string | null;
  readonly navigation_only: boolean;
  readonly matched_interests: readonly string[];
}

export interface SaveSpaceInterestsResult {
  readonly tenant_id: string;
  readonly community_id: string;
  readonly subject_id: string;
  readonly interest_tags: readonly string[];
  readonly version: number;
  readonly recommended_space_ids: readonly string[];
  readonly recommended_topics: readonly RecommendedTopicMatch[];
  readonly commit_receipt_id: string;
  readonly updated_at: string;
}

export interface InitialSpacesReadResult {
  readonly community_id: string;
  readonly policy_id: string;
  readonly policy_revision: number;
  readonly community_version: number;
  readonly state: PolicyRevisionState | string;
  readonly initial_space_ids: readonly string[];
  readonly resource_id: string;
  readonly resource_name: string;
  readonly entry_policy_id: string;
  readonly entry_policy_revision: number;
  readonly entry_mode: "STRICT" | "FLEXIBLE" | string;
  readonly protection_mode: string | null;
}

export interface InitialSpacesPublishResult {
  readonly community_id: string;
  readonly policy_id: string;
  readonly policy_revision: number;
  readonly version: number;
  readonly state: PolicyRevisionState | string;
  readonly initial_space_ids: readonly string[];
}

export interface SpaceGrantMutationResult {
  readonly grant_id: string;
  readonly version: number;
  readonly state: SpaceGrantState;
  readonly operation_id: string;
}

export interface SpaceGrantReadResult {
  readonly grant_id: string;
  readonly resource_id: string;
  readonly state: SpaceGrantState;
  readonly version: number;
  readonly observation_state: SpaceObservationState;
  readonly observed_at: string | null;
}

export interface SpaceGrantListResult {
  readonly grant_ids: readonly string[];
  readonly next_cursor: string | null;
}

export interface AdditionalSpaceAccessRequestResult {
  readonly id: string;
  readonly version: number;
  readonly state: string;
}

export interface FetchSpacesProjectionOptions {
  readonly communityId?: string;
  readonly resourceId?: string;
  readonly subjectId?: string;
  readonly kind?: SpaceKind;
  readonly interestTag?: string;
  readonly query?: string;
  readonly signal?: AbortSignal;
}

export interface ListSpacesFilters {
  readonly communityId?: string;
  readonly resourceId?: string;
  readonly kind?: SpaceKind;
  readonly interestTag?: string;
  readonly query?: string;
  readonly limit?: number;
  readonly cursor?: string;
  readonly signal?: AbortSignal;
}

export interface ListSpaceGrantsFilters {
  readonly resourceId?: string;
  readonly subjectId?: string;
  readonly state?: SpaceGrantState;
  readonly communityId?: string;
  readonly limit?: number;
  readonly cursor?: string;
  readonly signal?: AbortSignal;
}

function buildTenantScope(
  tenantId: string,
  resourceId?: string,
): Record<string, string> {
  const scope: Record<string, string> = {
    kind: "TENANT",
    tenant_id: tenantId,
  };
  if (resourceId && resourceId.trim().length > 0) {
    scope.resource_id = resourceId.trim();
  }
  return scope;
}

export async function fetchSpacesProjection(
  tenantId: string,
  opts?: FetchSpacesProjectionOptions,
): Promise<ContractEnvelope<SpacesProjectionResult>> {
  const input: Record<string, unknown> = {};
  if (opts?.communityId && opts.communityId.trim().length > 0) {
    input.community_id = opts.communityId.trim();
  }
  if (opts?.resourceId && opts.resourceId.trim().length > 0) {
    input.resource_id = opts.resourceId.trim();
  }
  if (opts?.subjectId && opts.subjectId.trim().length > 0) {
    input.subject_id = opts.subjectId.trim();
  }
  if (opts?.kind) {
    input.kind = opts.kind;
  }
  if (opts?.interestTag && opts.interestTag.trim().length > 0) {
    input.interest_tag = opts.interestTag.trim();
  }
  if (opts?.query && opts.query.trim().length > 0) {
    input.query = opts.query.trim();
  }

  return callContract<SpacesProjectionResult>(
    "CR-03.spaces.projection.v1",
    {
      request_id: newRequestId("req-spaces-proj"),
      scope: buildTenantScope(tenantId, opts?.resourceId),
      input,
    },
    { mutation: false, signal: opts?.signal },
  );
}

export async function listSpaces(
  tenantId: string,
  filters?: ListSpacesFilters,
): Promise<ContractEnvelope<SpacesListResult>> {
  const input: Record<string, unknown> = {};
  if (filters?.communityId && filters.communityId.trim().length > 0) {
    input.community_id = filters.communityId.trim();
  }
  if (filters?.kind) {
    input.kind = filters.kind;
  }
  if (filters?.interestTag && filters.interestTag.trim().length > 0) {
    input.interest_tag = filters.interestTag.trim();
  }
  if (filters?.query && filters.query.trim().length > 0) {
    input.query = filters.query.trim();
  }
  const page: Record<string, unknown> = {};
  if (typeof filters?.limit === "number") {
    page.limit = filters.limit;
  }
  if (filters?.cursor && filters.cursor.trim().length > 0) {
    page.cursor = filters.cursor.trim();
  }
  if (Object.keys(page).length > 0) {
    input.page = page;
  }

  return callContract<SpacesListResult>(
    "CR-03.spaces.list.v1",
    {
      request_id: newRequestId("req-spaces-list"),
      scope: buildTenantScope(tenantId, filters?.resourceId),
      input,
    },
    { mutation: false, signal: filters?.signal },
  );
}

export async function saveSpaceInterests(
  tenantId: string,
  communityId: string,
  interestTags: readonly string[],
  expectedVersion?: number,
  idempotencyKey?: string,
  signal?: AbortSignal,
): Promise<ContractEnvelope<SaveSpaceInterestsResult>> {
  const input: Record<string, unknown> = {
    interest_tags: [...interestTags],
  };
  if (communityId && communityId.trim().length > 0) {
    input.community_id = communityId.trim();
  }

  const body: Record<string, unknown> = {
    request_id: newRequestId("req-spaces-int"),
    scope: buildTenantScope(tenantId),
    input,
    idempotency_key: idempotencyKey ?? newIdempotencyKey("idem-spaces-int"),
  };
  if (typeof expectedVersion === "number" && expectedVersion >= 0) {
    body.expected_version = expectedVersion;
  }

  return callContract<SaveSpaceInterestsResult>(
    "CR-03.spaces.interest.v1",
    body,
    { mutation: true, signal },
  );
}

export async function readInitialSpacesPolicy(
  tenantId: string,
  communityId: string,
  opts?: {
    readonly policyId?: string;
    readonly policyRevision?: number;
    readonly signal?: AbortSignal;
  },
): Promise<ContractEnvelope<InitialSpacesReadResult>> {
  const input: Record<string, unknown> = {};
  if (communityId && communityId.trim().length > 0) {
    input.community_id = communityId.trim();
  }
  if (
    opts?.policyId &&
    opts.policyId.trim().length > 0 &&
    typeof opts.policyRevision === "number" &&
    opts.policyRevision >= 1
  ) {
    input.initial_space_policy_id = opts.policyId.trim();
    input.initial_space_policy_revision = opts.policyRevision;
  }

  return callContract<InitialSpacesReadResult>(
    "CR-01.initial_spaces.read.v1",
    {
      request_id: newRequestId("req-isp-read"),
      scope: buildTenantScope(tenantId),
      input,
    },
    { mutation: false, signal: opts?.signal },
  );
}

export const initialSpacesCommand = "CR-01.initial_spaces.publish.v1";

export function initialSpacesRequest(
  tenantId: string,
  communityId: string,
  initialSpaceIds: readonly string[],
  communityVersion: number,
) {
  if (!Number.isSafeInteger(communityVersion) || communityVersion < 1 ||
      !communityId.trim() || !initialSpaceIds.length ||
      initialSpaceIds.length > 100 || new Set(initialSpaceIds).size !== initialSpaceIds.length) {
    throw Error("Invalid initial spaces publication");
  }
  return {
    request_id: newRequestId("req-isp-pub"),
    scope: buildTenantScope(tenantId),
    input: {
      community_id: communityId,
      initial_space_ids: [...initialSpaceIds],
      expected_policy_revision: communityVersion,
    },
    expected_version: communityVersion,
    idempotency_key: newIdempotencyKey("idem-isp-pub"),
  };
}

export async function publishInitialSpacesPolicy(
  request: ReturnType<typeof initialSpacesRequest>,
  proof: string,
): Promise<ContractEnvelope<InitialSpacesPublishResult>> {
  if (!proof.trim()) throw Error("Missing confirmation");
  return callContract<InitialSpacesPublishResult>(
    initialSpacesCommand,
    { ...request, security_references: { proof_id: proof } },
    { mutation: true },
  );
}

export async function grantSpaceAccess(
  tenantId: string,
  resourceId: string,
  subjectId: string,
  reason: string,
  idempotencyKey?: string,
  signal?: AbortSignal,
): Promise<ContractEnvelope<SpaceGrantMutationResult>> {
  return callContract<SpaceGrantMutationResult>(
    "CR-08.grant.grant.v1",
    {
      request_id: newRequestId("req-grant-add"),
      scope: buildTenantScope(tenantId, resourceId),
      input: {
        resource_id: resourceId.trim(),
        subject_selector: subjectId.trim(),
        reason: reason.trim(),
      },
      idempotency_key: idempotencyKey ?? newIdempotencyKey("idem-grant-add"),
    },
    { mutation: true, signal },
  );
}

export async function revokeSpaceAccess(
  tenantId: string,
  grantId: string,
  expectedVersion: number,
  reason: string,
  idempotencyKey?: string,
  signal?: AbortSignal,
  target?: SpaceTarget,
): Promise<ContractEnvelope<SpaceGrantMutationResult>> {
  return callContract<SpaceGrantMutationResult>(
    "CR-08.grant.revoke.v1",
    {
      request_id: newRequestId("req-grant-rev"),
      scope: buildTenantScope(tenantId, target?.resource_id),
      input: {
        grant_id: grantId.trim(),
        ...(target && { resource_id: target.resource_id, subject_selector: target.subject_id }),
        reason: reason.trim(),
      },
      idempotency_key: idempotencyKey ?? newIdempotencyKey("idem-grant-rev"),
      expected_version: expectedVersion,
    },
    { mutation: true, signal },
  );
}

export async function expireSpaceAccess(
  tenantId: string,
  grantId: string,
  expectedVersion: number,
  reason: string,
  idempotencyKey?: string,
  signal?: AbortSignal,
  target?: SpaceTarget,
): Promise<ContractEnvelope<SpaceGrantMutationResult>> {
  return callContract<SpaceGrantMutationResult>(
    "CR-08.grant.expire.v1",
    {
      request_id: newRequestId("req-grant-exp"),
      scope: buildTenantScope(tenantId, target?.resource_id),
      input: {
        grant_id: grantId.trim(),
        ...(target && { resource_id: target.resource_id, subject_selector: target.subject_id }),
        reason: reason.trim(),
      },
      idempotency_key: idempotencyKey ?? newIdempotencyKey("idem-grant-exp"),
      expected_version: expectedVersion,
    },
    { mutation: true, signal },
  );
}

export async function readSpaceGrant(
  tenantId: string,
  grantId: string,
  signal?: AbortSignal,
): Promise<ContractEnvelope<SpaceGrantReadResult>> {
  return callContract<SpaceGrantReadResult>(
    "CR-08.grant.read.v1",
    {
      request_id: newRequestId("req-grant-read"),
      scope: buildTenantScope(tenantId),
      input: {
        grant_id: grantId.trim(),
      },
    },
    { mutation: false, signal },
  );
}

export async function listSpaceGrants(
  tenantId: string,
  filters?: ListSpaceGrantsFilters,
): Promise<ContractEnvelope<SpaceGrantListResult>> {
  const input: Record<string, unknown> = {};
  if (filters?.resourceId && filters.resourceId.trim().length > 0) {
    input.resource_id = filters.resourceId.trim();
  }
  if (filters?.subjectId && filters.subjectId.trim().length > 0) {
    input.subject_id = filters.subjectId.trim();
  }
  if (filters?.state) {
    input.state = filters.state;
  }
  if (filters?.communityId && filters.communityId.trim().length > 0) {
    input.community_id = filters.communityId.trim();
  }
  const page: Record<string, unknown> = {};
  if (typeof filters?.limit === "number") {
    page.limit = filters.limit;
  }
  if (filters?.cursor && filters.cursor.trim().length > 0) {
    page.cursor = filters.cursor.trim();
  }
  if (Object.keys(page).length > 0) {
    input.page = page;
  }

  return callContract<SpaceGrantListResult>(
    "CR-08.grant.list.v1",
    {
      request_id: newRequestId("req-grant-list"),
      scope: buildTenantScope(tenantId, filters?.resourceId),
      input,
    },
    { mutation: false, signal: filters?.signal },
  );
}

/**
 * Creates a real `ADDITIONAL` access request in the Decision Queue via
 * `CR-06.access.request.v1` (`crates/runtime/src/core_ops/access_queue/queue.rs`).
 *
 * Strictly conforms to `WireAccessRequest` (`#[serde(deny_unknown_fields)]`):
 * `{ request_id, scope: { kind: "TENANT", tenant_id, resource_id }, input: { resource_id, kind: "ADDITIONAL" }, idempotency_key, expected_version: 1 }`.
 */
export async function requestAdditionalSpaceAccess(
  tenantId: string,
  _communityId: string,
  resourceId: string,
  _reason?: string,
  idempotencyKey?: string,
  signal?: AbortSignal,
): Promise<ContractEnvelope<AdditionalSpaceAccessRequestResult>> {
  const cleanResourceId = resourceId.trim();
  return callContract<AdditionalSpaceAccessRequestResult>(
    "CR-06.access.request.v1",
    {
      request_id: newRequestId("req-space-req"),
      scope: buildTenantScope(tenantId, cleanResourceId),
      input: {
        resource_id: cleanResourceId,
        kind: "ADDITIONAL",
      },
      idempotency_key: idempotencyKey ?? newIdempotencyKey("idem-space-req"),
      expected_version: 1,
    },
    { mutation: true, signal },
  );
}
