/**
 * DEV-26 Wave 1: Typed Management, Bootstrap, Assurance, Team, Custody, Resource,
 * Bot Binding, and Scoped Diagnostics API wrappers aligned strictly with
 * `docs/development/DEV-26/API_SEAMS.md`.
 *
 * Security invariants:
 * - All requests use `callContract` (`POST /v2/contracts/{childID}`,
 *   `X-Contract-Manifest: 2`, `credentials: "same-origin"`, `X-CSRF-Token` on mutations).
 * - Zero raw tokens, cookies, or proofs are ever written to `localStorage`,
 *   `sessionStorage`, or URL query strings.
 */
import { callContract, newIdempotencyKey, newRequestId } from "./client";
import type {
  AssuranceApproveResult,
  AssuranceEstablishResult,
  AssuranceReadResult,
  BindingActivateResult,
  BindingDisconnectResult,
  BindingListResult,
  BindingRotateResult,
  BindingStageResult,
  BindingTransferResult,
  BootstrapSessionEstablishResult,
  BotBindingItem,
  BrowserAssuranceCompleteResult,
  BrowserAssuranceStartResult,
  CapabilityAcceptResult,
  CapabilityInviteResult,
  CapabilityRevokeResult,
  ContractEnvelope,
  CustodyIntakeResult,
  CustodyStatusResult,
  DiagnosticsReadResult,
  FirstOwnerActivateResult,
  ManagedResourceItem,
  OperationItem,
  OperationListResult,
  ProjectCreateResult,
  ResourceControlVerifyResult,
  ResourceReadListResult,
  ResourceRegisterResult,
  ResourceUpdateResult,
  ScopeSelector,
  SecurityReferences,
  TeamListResult,
} from "./types";

/**
 * Shared panel props contract consumed by DEV-26 Wave 2/3 setup & management panels.
 */
export interface ManagementPanelContext {
  readonly tenantId: string;
  readonly communityId: string;
  readonly locale: "ru" | "en";
  readonly onAuthorityRefresh: () => Promise<void> | void;
  readonly onNavigate: (path: string) => void;
}

export interface ParsedBrowserHandoffParams {
  readonly handoff_id: string;
  readonly state_nonce: string;
  readonly browser_receipt_id: string;
}

/**
 * Extracts single-use handoff parameters from the `authorization_url` returned by
 * `CR-14.assurance.browser.start.v1` strictly in memory (never persisted to storage).
 */
export function parseHandoffQueryParams(
  authorizationUrl: string,
): ParsedBrowserHandoffParams | null {
  try {
    const parsed = new URL(authorizationUrl);
    const handoff_id = parsed.searchParams.get("handoff_id");
    const state_nonce = parsed.searchParams.get("state_nonce");
    const browser_receipt_id = parsed.searchParams.get("browser_receipt_id");
    if (!handoff_id || !state_nonce || !browser_receipt_id) {
      return null;
    }
    return { handoff_id, state_nonce, browser_receipt_id };
  } catch {
    return null;
  }
}

// ============================================================================
// 2.1 Bootstrap & Project Creation
// ============================================================================

export interface EstablishBootstrapSessionParams {
  readonly provider_assertion_receipt_id: string;
  readonly bootstrap_audience: string;
  readonly nomination_receipt_id: string;
  readonly idempotency_key?: string;
}

export async function establishBootstrapSession(
  params: EstablishBootstrapSessionParams,
): Promise<ContractEnvelope<BootstrapSessionEstablishResult>> {
  return callContract<BootstrapSessionEstablishResult>(
    "CR-02.bootstrap.session.establish.v1",
    {
      request_id: newRequestId("boot-est"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("boot-est"),
      expected_version: 1,
      scope: { kind: "GLOBAL_OWNER" },
      input: {
        provider_assertion_receipt_id: params.provider_assertion_receipt_id,
        bootstrap_audience: params.bootstrap_audience,
        nomination_receipt_id: params.nomination_receipt_id,
      },
    },
    { mutation: false },
  );
}

export interface CreateProjectParams {
  readonly name: string;
  readonly idempotency_key?: string;
}

export async function createProject(
  params: CreateProjectParams,
): Promise<ContractEnvelope<ProjectCreateResult>> {
  return callContract<ProjectCreateResult>(
    "CR-01.project.create.v1",
    {
      request_id: newRequestId("proj-create"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("proj-create"),
      expected_version: 1,
      scope: { kind: "GLOBAL_OWNER" },
      input: { name: params.name },
    },
    { mutation: true },
  );
}

export interface ActivateFirstOwnerParams {
  readonly project_id: string;
  readonly bootstrap_permit_id: string;
  readonly verified_enrollment_id: string;
  readonly expected_version: number;
  readonly proof_id: string;
  readonly idempotency_key?: string;
}

export async function activateFirstOwner(
  params: ActivateFirstOwnerParams,
): Promise<ContractEnvelope<FirstOwnerActivateResult>> {
  return callContract<FirstOwnerActivateResult>(
    "CR-01.binding.activate.v1",
    {
      request_id: newRequestId("first-owner"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("first-owner"),
      expected_version: params.expected_version,
      scope: { kind: "GLOBAL_OWNER" },
      input: {
        intent: "FIRST_OWNER",
        project_id: params.project_id,
        bootstrap_permit_id: params.bootstrap_permit_id,
        verified_enrollment_id: params.verified_enrollment_id,
      },
      security_references: {
        proof_id: params.proof_id,
      },
    },
    { mutation: true },
  );
}

// ============================================================================
// 2.2 Server StepUpProof & Dual Approval
// ============================================================================

export async function startBrowserAssurance(
  scope: ScopeSelector,
  intentId: string,
  challengeId: string,
  intentCommandId?: string,
  intentTargetId?: string,
): Promise<ContractEnvelope<BrowserAssuranceStartResult>> {
  const input: Record<string, unknown> = {
    intent_id: intentId,
    challenge_id: challengeId,
  };
  if (intentCommandId) {
    input.intent_command_id = intentCommandId;
  }
  if (intentTargetId) {
    input.intent_target_id = intentTargetId;
  }
  return callContract<BrowserAssuranceStartResult>(
    "CR-14.assurance.browser.start.v1",
    {
      request_id: newRequestId("assur-start"),
      idempotency_key: newIdempotencyKey("assur-start"),
      expected_version: 1,
      scope,
      input,
    },
    { mutation: true },
  );
}

export async function completeBrowserAssurance(
  scope: ScopeSelector,
  params: ParsedBrowserHandoffParams,
  expectedVersion = 1,
): Promise<ContractEnvelope<BrowserAssuranceCompleteResult>> {
  return callContract<BrowserAssuranceCompleteResult>(
    "CR-14.assurance.browser.complete.v1",
    {
      request_id: newRequestId("assur-comp"),
      idempotency_key: newIdempotencyKey("assur-comp"),
      expected_version: expectedVersion,
      scope,
      input: {
        handoff_id: params.handoff_id,
        browser_receipt_id: params.browser_receipt_id,
        state_nonce: params.state_nonce,
      },
    },
    { mutation: true },
  );
}

export async function readAssurance(
  scope: ScopeSelector,
  referenceId: string,
): Promise<ContractEnvelope<AssuranceReadResult>> {
  return callContract<AssuranceReadResult>(
    "CR-14.assurance.read.v1",
    {
      request_id: newRequestId("assur-read"),
      scope,
      input: { reference_id: referenceId },
    },
    { mutation: false },
  );
}

export interface EstablishAssuranceParams {
  readonly scope: ScopeSelector;
  readonly challenge_id: string;
  readonly factor_receipt_id: string;
  readonly intent_command_id?: string;
  readonly intent_target_id?: string;
  readonly require_approval?: boolean;
  readonly idempotency_key?: string;
}

export async function establishAssurance(
  params: EstablishAssuranceParams,
): Promise<ContractEnvelope<AssuranceEstablishResult>> {
  const input: Record<string, unknown> = {
    challenge_id: params.challenge_id,
    factor_receipt_id: params.factor_receipt_id,
  };
  if (params.intent_command_id) {
    input.intent_command_id = params.intent_command_id;
  }
  if (params.intent_target_id) {
    input.intent_target_id = params.intent_target_id;
  }
  if (typeof params.require_approval === "boolean") {
    input.require_approval = params.require_approval;
  }
  return callContract<AssuranceEstablishResult>(
    "CR-14.assurance.establish.v1",
    {
      request_id: newRequestId("assur-est"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("assur-est"),
      expected_version: 1,
      scope: params.scope,
      input,
    },
    { mutation: true },
  );
}

export interface ApproveAssuranceParams {
  readonly scope: ScopeSelector;
  readonly intent_id: string;
  readonly approval_id: string;
  readonly decision: "APPROVE" | "DECLINE";
  readonly expected_version?: number;
  readonly idempotency_key?: string;
}

export async function approveAssurance(
  params: ApproveAssuranceParams,
): Promise<ContractEnvelope<AssuranceApproveResult>> {
  return callContract<AssuranceApproveResult>(
    "CR-14.assurance.approve.v1",
    {
      request_id: newRequestId("assur-appr"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("assur-appr"),
      expected_version: params.expected_version ?? 1,
      scope: params.scope,
      input: {
        intent_id: params.intent_id,
        decision: params.decision,
        approval_id: params.approval_id,
      },
    },
    { mutation: true },
  );
}

// ============================================================================
// 2.3 Team Invitations & Scoped Grants
// ============================================================================

export async function listTeam(tenantId: string): Promise<ContractEnvelope<TeamListResult>> {
  return callContract<TeamListResult>(
    "CR-12.team.list.v1",
    {
      request_id: newRequestId("team-list"),
      scope: { kind: "TENANT", tenant_id: tenantId },
      input: {},
    },
    { mutation: false },
  );
}

export interface InviteCapabilityParams {
  readonly tenant_id: string;
  readonly recipient_selector: string;
  readonly capabilities: readonly string[];
  readonly role_label?: string;
  readonly resource_id?: string;
  readonly expires_in_secs?: number;
  readonly proof_id: string;
  readonly idempotency_key?: string;
}

export async function inviteCapability(
  params: InviteCapabilityParams,
): Promise<ContractEnvelope<CapabilityInviteResult>> {
  const input: Record<string, unknown> = {
    recipient_selector: params.recipient_selector,
    capabilities: [...params.capabilities],
  };
  if (params.role_label) {
    input.role_label = params.role_label;
  }
  if (params.resource_id) {
    input.resource_id = params.resource_id;
  }
  if (typeof params.expires_in_secs === "number") {
    input.expires_in_secs = params.expires_in_secs;
  }
  return callContract<CapabilityInviteResult>(
    "CR-12.capability.invite.v1",
    {
      request_id: newRequestId("cap-inv"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("cap-inv"),
      expected_version: 1,
      scope: { kind: "TENANT", tenant_id: params.tenant_id },
      input,
      security_references: { proof_id: params.proof_id },
    },
    { mutation: true },
  );
}

export interface AcceptCapabilityParams {
  readonly tenant_id: string;
  readonly invitation_id: string;
  readonly expected_version: number;
  readonly idempotency_key?: string;
}

// Both values are selectors. CR-12 authenticates the recipient and checks the
// pending invitation version. A bare ID is usable only within an existing team.
export function invitationAddress(code: string, current?: string): AcceptCapabilityParams {
  const parts = code.trim().split("/");
  const [tenant, invitation] = parts.length === 1 ? [current, parts[0]] : parts;
  if (parts.length > 2 || !tenant || !/^ft-project-[a-zA-Z0-9_-]{1,117}$/.test(tenant) ||
      !/^[a-zA-Z0-9_-]{1,128}$/.test(invitation)) throw Error();
  return { tenant_id: tenant, invitation_id: invitation, expected_version: 1 };
}

export async function acceptCapability(
  params: AcceptCapabilityParams,
): Promise<ContractEnvelope<CapabilityAcceptResult>> {
  return callContract<CapabilityAcceptResult>(
    "CR-12.capability.accept.v1",
    {
      request_id: newRequestId("cap-acc"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("cap-acc"),
      expected_version: params.expected_version,
      scope: { kind: "TENANT", tenant_id: params.tenant_id },
      input: { invitation_id: params.invitation_id },
    },
    { mutation: true },
  );
}

export interface RevokeCapabilityParams {
  readonly tenant_id: string;
  readonly target_kind: "CAPABILITY" | "INVITATION";
  readonly capability_grant_id?: string;
  readonly member_subject_id?: string;
  readonly invitation_id?: string;
  readonly reason: string;
  readonly expected_version: number;
  readonly proof_id: string;
  readonly idempotency_key?: string;
}

export async function revokeCapability(
  params: RevokeCapabilityParams,
): Promise<ContractEnvelope<CapabilityRevokeResult>> {
  const input: Record<string, unknown> = {
    target_kind: params.target_kind,
    reason: params.reason,
  };
  if (params.capability_grant_id) {
    input.capability_grant_id = params.capability_grant_id;
  }
  if (params.member_subject_id) {
    input.member_subject_id = params.member_subject_id;
  }
  if (params.invitation_id) {
    input.invitation_id = params.invitation_id;
  }
  return callContract<CapabilityRevokeResult>(
    "CR-12.capability.revoke.v1",
    {
      request_id: newRequestId("cap-rev"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("cap-rev"),
      expected_version: params.expected_version,
      scope: { kind: "TENANT", tenant_id: params.tenant_id },
      input,
      security_references: { proof_id: params.proof_id },
    },
    { mutation: true },
  );
}

// ============================================================================
// 2.4 Secret Custody
// ============================================================================

export interface IntakeCustodyParams {
  readonly tenant_id: string;
  readonly resource_id: string;
  readonly intent_id: string;
  readonly control_evidence_id: string;
  readonly expected_binding_version: number;
  readonly token: string;
  readonly purpose: "STAGE" | "ROTATE";
  readonly binding_id: string;
  readonly expected_credential_epoch: number;
  readonly proof_id: string;
  readonly idempotency_key?: string;
}

export async function intakeCustody(
  params: IntakeCustodyParams,
): Promise<ContractEnvelope<CustodyIntakeResult>> {
  return callContract<CustodyIntakeResult>(
    "CR-01.custody.intake.v1",
    {
      request_id: newRequestId("cust-int"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("cust-int"),
      expected_version: 1,
      scope: { kind: "TENANT", tenant_id: params.tenant_id },
      input: {
        resource_id: params.resource_id,
        intent_id: params.intent_id,
        control_evidence_id: params.control_evidence_id,
        expected_binding_version: params.expected_binding_version,
        token: params.token,
        purpose: params.purpose,
        binding_id: params.binding_id,
        expected_credential_epoch: params.expected_credential_epoch,
      },
      security_references: { proof_id: params.proof_id },
    },
    { mutation: true },
  );
}

export async function readCustodyStatus(
  tenantId: string,
  filter?: { readonly custody_receipt_id?: string; readonly original_request_id?: string },
): Promise<ContractEnvelope<CustodyStatusResult>> {
  const input: Record<string, unknown> = {};
  if (filter?.custody_receipt_id) {
    input.custody_receipt_id = filter.custody_receipt_id;
  }
  if (filter?.original_request_id) {
    input.original_request_id = filter.original_request_id;
  }
  return callContract<CustodyStatusResult>(
    "CR-01.custody.status.v1",
    {
      request_id: newRequestId("cust-stat"),
      scope: { kind: "TENANT", tenant_id: tenantId },
      input,
    },
    { mutation: false },
  );
}

// ============================================================================
// 2.5 Resource Registration & Verification
// ============================================================================

export interface RegisterResourceParams {
  readonly tenant_id: string;
  readonly community_id: string;
  readonly name: string;
  readonly resource_type?: "GROUP" | "CHANNEL";
  readonly provider_chat_id?: string;
  readonly proof_id: string;
  readonly idempotency_key?: string;
}

export async function registerResource(
  params: RegisterResourceParams,
): Promise<ContractEnvelope<ResourceRegisterResult>> {
  const input: Record<string, unknown> = {
    community_id: params.community_id,
    name: params.name,
  };
  if (params.resource_type) {
    input.resource_type = params.resource_type;
  }
  if (params.provider_chat_id) {
    input.provider_chat_id = params.provider_chat_id;
  }
  return callContract<ResourceRegisterResult>(
    "CR-01.resource.register.v1",
    {
      request_id: newRequestId("res-reg"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("res-reg"),
      expected_version: 1,
      scope: { kind: "TENANT", tenant_id: params.tenant_id },
      input,
      security_references: { proof_id: params.proof_id },
    },
    { mutation: true },
  );
}

export interface VerifyResourceControlParams {
  readonly tenant_id: string;
  readonly resource_id: string;
  readonly provider_chat_id: string;
  readonly expected_version: number;
  readonly proof_id: string;
  readonly source?: string;
  readonly idempotency_key?: string;
}

export async function verifyResourceControl(
  params: VerifyResourceControlParams,
): Promise<ContractEnvelope<ResourceControlVerifyResult>> {
  const input: Record<string, unknown> = {
    resource_id: params.resource_id,
    provider_chat_id: params.provider_chat_id,
  };
  if (params.source) {
    input.source = params.source;
  }
  return callContract<ResourceControlVerifyResult>(
    "CR-01.resource.control.verify.v1",
    {
      request_id: newRequestId("res-ver"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("res-ver"),
      expected_version: params.expected_version,
      scope: { kind: "TENANT", tenant_id: params.tenant_id },
      input,
      security_references: { proof_id: params.proof_id },
    },
    { mutation: true },
  );
}

export async function readResources(
  tenantId: string,
): Promise<ContractEnvelope<ResourceReadListResult>> {
  return callContract<ResourceReadListResult>(
    "CR-01.resource.read.v1",
    {
      request_id: newRequestId("res-list"),
      scope: { kind: "TENANT", tenant_id: tenantId },
      input: {},
    },
    { mutation: false },
  );
}

export async function readResource(
  tenantId: string,
  resourceId: string,
): Promise<ContractEnvelope<ManagedResourceItem>> {
  return callContract<ManagedResourceItem>(
    "CR-01.resource.read.v1",
    {
      request_id: newRequestId("res-read"),
      scope: { kind: "TENANT", tenant_id: tenantId },
      input: { resource_id: resourceId },
    },
    { mutation: false },
  );
}

export interface UpdateResourceParams {
  readonly tenant_id: string;
  readonly resource_id: string;
  readonly name: string;
  readonly expected_version: number;
  readonly proof_id: string;
  readonly idempotency_key?: string;
}

export async function updateResource(
  params: UpdateResourceParams,
): Promise<ContractEnvelope<ResourceUpdateResult>> {
  return callContract<ResourceUpdateResult>(
    "CR-01.resource.update.v1",
    {
      request_id: newRequestId("res-upd"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("res-upd"),
      expected_version: params.expected_version,
      scope: { kind: "TENANT", tenant_id: params.tenant_id },
      input: {
        intent: "CONFIGURE",
        resource_id: params.resource_id,
        name: params.name,
      },
      security_references: { proof_id: params.proof_id },
    },
    { mutation: true },
  );
}

// ============================================================================
// 2.6 Bot Binding & Lifecycle
// ============================================================================

export async function listBindings(tenantId: string): Promise<ContractEnvelope<BindingListResult>> {
  return callContract<BindingListResult>(
    "CR-01.binding.list.v1",
    {
      request_id: newRequestId("bind-list"),
      scope: { kind: "TENANT", tenant_id: tenantId },
      input: {},
    },
    { mutation: false },
  );
}

export async function readBinding(
  tenantId: string,
  bindingId: string,
): Promise<ContractEnvelope<BotBindingItem>> {
  return callContract<BotBindingItem>(
    "CR-01.binding.read.v1",
    {
      request_id: newRequestId("bind-read"),
      scope: { kind: "TENANT", tenant_id: tenantId },
      input: { binding_id: bindingId },
    },
    { mutation: false },
  );
}

export interface StageBindingParams {
  readonly tenant_id: string;
  readonly resource_id: string;
  readonly custody_receipt_id: string;
  readonly proof_id: string;
  readonly idempotency_key?: string;
}

export async function stageBinding(
  params: StageBindingParams,
): Promise<ContractEnvelope<BindingStageResult>> {
  return callContract<BindingStageResult>(
    "CR-01.binding.stage.v1",
    {
      request_id: newRequestId("bind-stage"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("bind-stage"),
      expected_version: 1,
      scope: { kind: "TENANT", tenant_id: params.tenant_id },
      input: {
        resource_id: params.resource_id,
        custody_receipt_id: params.custody_receipt_id,
      },
      security_references: { proof_id: params.proof_id },
    },
    { mutation: true },
  );
}

export interface ActivateBindingParams {
  readonly tenant_id: string;
  readonly binding_id: string;
  readonly verification_id: string;
  readonly expected_version: number;
  readonly proof_id: string;
  readonly idempotency_key?: string;
}

export async function activateBinding(
  params: ActivateBindingParams,
): Promise<ContractEnvelope<BindingActivateResult>> {
  return callContract<BindingActivateResult>(
    "CR-01.binding.activate.v1",
    {
      request_id: newRequestId("bind-act"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("bind-act"),
      expected_version: params.expected_version,
      scope: { kind: "TENANT", tenant_id: params.tenant_id },
      input: {
        intent: "BINDING",
        binding_id: params.binding_id,
        verification_id: params.verification_id,
      },
      security_references: { proof_id: params.proof_id },
    },
    { mutation: true },
  );
}

export interface RotateBindingParams {
  readonly tenant_id: string;
  readonly binding_id: string;
  readonly custody_receipt_id: string;
  readonly expected_version: number;
  readonly proof_id: string;
  readonly idempotency_key?: string;
}

export async function rotateBinding(
  params: RotateBindingParams,
): Promise<ContractEnvelope<BindingRotateResult>> {
  return callContract<BindingRotateResult>(
    "CR-01.binding.rotate.v1",
    {
      request_id: newRequestId("bind-rot"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("bind-rot"),
      expected_version: params.expected_version,
      scope: { kind: "TENANT", tenant_id: params.tenant_id },
      input: {
        binding_id: params.binding_id,
        custody_receipt_id: params.custody_receipt_id,
      },
      security_references: { proof_id: params.proof_id },
    },
    { mutation: true },
  );
}

export interface TransferBindingParams {
  readonly tenant_id: string;
  readonly binding_id: string;
  readonly target_tenant_id: string;
  readonly expected_version: number;
  readonly proof_id: string;
  readonly approval_ids: readonly string[];
  readonly idempotency_key?: string;
}

export async function transferBinding(
  params: TransferBindingParams,
): Promise<ContractEnvelope<BindingTransferResult>> {
  const secRefs: SecurityReferences = {
    proof_id: params.proof_id,
    approval_ids: [...params.approval_ids],
  };
  return callContract<BindingTransferResult>(
    "CR-01.binding.transfer.v1",
    {
      request_id: newRequestId("bind-xfer"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("bind-xfer"),
      expected_version: params.expected_version,
      scope: { kind: "TENANT", tenant_id: params.tenant_id },
      input: {
        binding_id: params.binding_id,
        target_tenant_id: params.target_tenant_id,
      },
      security_references: secRefs,
    },
    { mutation: true },
  );
}

export interface DisconnectBindingParams {
  readonly tenant_id: string;
  readonly binding_id: string;
  readonly expected_version: number;
  readonly proof_id: string;
  readonly idempotency_key?: string;
}

export async function disconnectBinding(
  params: DisconnectBindingParams,
): Promise<ContractEnvelope<BindingDisconnectResult>> {
  return callContract<BindingDisconnectResult>(
    "CR-01.binding.disconnect.v1",
    {
      request_id: newRequestId("bind-disc"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("bind-disc"),
      expected_version: params.expected_version,
      scope: { kind: "TENANT", tenant_id: params.tenant_id },
      input: { binding_id: params.binding_id },
      security_references: { proof_id: params.proof_id },
    },
    { mutation: true },
  );
}

// ============================================================================
// 2.7 Scoped Diagnostics & Operations
// ============================================================================

export async function listOperations(
  tenantId: string,
  resourceId?: string,
): Promise<ContractEnvelope<OperationListResult>> {
  const input: Record<string, unknown> = {};
  if (resourceId) {
    input.resource_id = resourceId;
  }
  return callContract<OperationListResult>(
    "CR-10.operation.list.v1",
    {
      request_id: newRequestId("op-list"),
      scope: { kind: "TENANT", tenant_id: tenantId },
      input,
    },
    { mutation: false },
  );
}

export async function readOperation(
  tenantId: string,
  operationId: string,
): Promise<ContractEnvelope<OperationItem>> {
  return callContract<OperationItem>(
    "CR-10.operation.read.v1",
    {
      request_id: newRequestId("op-read"),
      scope: { kind: "TENANT", tenant_id: tenantId },
      input: { operation_id: operationId },
    },
    { mutation: false },
  );
}

export async function readDiagnostics(
  tenantId: string,
  operationId?: string,
): Promise<ContractEnvelope<DiagnosticsReadResult>> {
  const input: Record<string, unknown> = {};
  if (operationId) {
    input.operation_id = operationId;
  }
  return callContract<DiagnosticsReadResult>(
    "CR-10.diagnostics.read.v1",
    {
      request_id: newRequestId("diag-read"),
      scope: { kind: "TENANT", tenant_id: tenantId },
      input,
    },
    { mutation: false },
  );
}

// Only offer capabilities with a direct CR-12 action mapping. Derived read
// permissions must not turn into an implicit project.read grant.
const teamActions = [
  "project.read", "team.read", "capability.delegate", "binding.manage",
  "form.publish", "access.manage", "moderation.restrict", "ticket.read",
  "ticket.self", "appeal.review", "data.export", "diagnostics.read",
];

function inviteParent(team: TeamListResult, actor: string) {
  const owner = team.members.find(m => m.subject_id === actor && m.state === "ACTIVE" && m.role_label === "OWNER");
  const parents = owner?.grants.filter(g => g.delegable && g.resource_id === null);
  return parents?.length === 1 && Number.isSafeInteger(parents[0].version) && parents[0].version > 0
    ? parents[0] : undefined;
}

const staffActions = ["ticket.assign", "ticket.review", "ticket.reply", "ticket.escalate",
  "ticket.resolve", "ticket.close", "ticket.reopen"];

export function teamInviteOptions(team: TeamListResult, actor: string, role?: string, scope?: string) {
  const member = team.members.find(m => m.subject_id === actor && m.state === "ACTIVE");
  if (!member || !inviteParent(team, actor)) return [];
  const options = team.project_id.startsWith("ft-project-") && role === "MODERATOR" && scope === "*"
    ? [...teamActions, ...staffActions] : teamActions;
  const allowed = options.filter(c =>
    member.capabilities.includes(c) && team.available_capabilities.includes(c));
  return allowed.includes("capability.delegate") ? allowed : [];
}

export function memberWorkOptions(team: TeamListResult, actor: string, recipient: string): string[] {
  if (!team.project_id.startsWith("ft-project-") || actor === recipient) return [];
  const members = team.members.filter(m => m.subject_id === recipient && m.state === "ACTIVE");
  if (members.length !== 1) return [];
  const member = members[0];
  if (member.role_label !== "MEMBER" || member.grants.length !== 1 ||
      member.capabilities.length !== 1 || member.capabilities[0] !== "ticket.self") return [];
  const grant = member.grants[0];
  if (grant.work_access !== undefined || grant.delegable !== false || grant.resource_id !== null ||
      !grant.grant_id || !Number.isSafeInteger(grant.version) || grant.version < 1) return [];
  return teamInviteOptions(team, actor, "MEMBER", "*")
    .filter(c => c === "project.read" || c === "team.read");
}

export const teamInviteCommand = "CR-12.capability.invite.v1";

export function teamInviteRequest(team: TeamListResult, actor: string, recipient: string,
  role: string, selected: string[], resource?: string) {
  const existing = team.members.some(m => m.subject_id === recipient && m.state === "ACTIVE");
  if (existing && (role !== "MEMBER" || resource !== undefined)) throw Error();
  const allowed = existing ? memberWorkOptions(team, actor, recipient)
    : teamInviteOptions(team, actor, role, resource ?? "*");
  if (selected.some(c => staffActions.includes(c)) && !selected.includes("ticket.read")) throw Error();
  const parent = inviteParent(team, actor);
  if (!/^subj-tg-[1-9][0-9]{0,15}$/.test(recipient) || actor === recipient ||
      !parent || Number(recipient.slice(8)) > 4503599627370495 ||
      !["MEMBER", "MODERATOR"].includes(role) || selected.includes("capability.delegate") ||
      new Set(selected).size !== selected.length ||
      !selected.length || selected.some(c => !allowed.includes(c)))
    throw Error();
  return {
    request_id: newRequestId("cap-inv"),
    idempotency_key: newIdempotencyKey("cap-inv"),
    expected_version: parent.version,
    scope: { kind: "TENANT", tenant_id: team.project_id },
    input: { recipient_selector: recipient, role_label: role, capabilities: [...selected].sort(),
      ...(resource ? { resource_id: resource } : {}) },
  };
}

export async function submitTeamInvite(request: ReturnType<typeof teamInviteRequest>, proof: string) {
  if (!proof.trim()) throw Error();
  const { result } = await callContract<CapabilityInviteResult>(teamInviteCommand,
    { ...request, security_references: { proof_id: proof } }, { mutation: true });
  const input = request.input;
  if (result.state !== "PENDING" || !result.id || result.version !== 1 ||
      result.recipient_subject_id !== input.recipient_selector || result.role_label !== input.role_label ||
      JSON.stringify([...result.capabilities].sort()) !== JSON.stringify(input.capabilities))
    throw Error();
}

export const cancelInvitationCommand = "CR-12.capability.revoke.v1";

export function cancelInvitationRequest(tenant: string, id: string, version: number) {
  return {
    request_id: newRequestId("cap-rev"),
    idempotency_key: newIdempotencyKey("cap-rev"),
    expected_version: version,
    scope: { kind: "TENANT", tenant_id: tenant },
    input: { target_kind: "INVITATION", invitation_id: id, reason: "Cancelled by project owner" },
  };
}

export async function cancelInvitation(request: ReturnType<typeof cancelInvitationRequest>, proof: string) {
  if (!proof.trim()) throw Error();
  const { result } = await callContract<CapabilityRevokeResult>(cancelInvitationCommand,
    { ...request, security_references: { proof_id: proof } }, { mutation: true });
  if (result.id !== request.input.invitation_id || result.state !== "REVOKED" ||
      result.target_kind !== "INVITATION" || result.version !== request.expected_version + 1)
    throw Error();
}
