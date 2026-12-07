/**
 * DEV-27 Wave 1 (S1): Typed Onboarding, Forms, Community Settings & Attribution
 * API client strictly aligned with `docs/development/DEV-27/API_SEAMS.md`.
 *
 * Security invariants:
 * - All requests use `callContract` (`POST /v2/contracts/{childID}`,
 *   `X-Contract-Manifest: 2`, `credentials: "same-origin"`, `X-CSRF-Token` on mutations).
 * - Intent-bound Step-Up proofs are obtained via `CR-14.assurance.*` strictly in memory
 *   and NEVER written to `localStorage`, `sessionStorage`, or URL query strings.
 * - Client-side form text / choice helpers provide instant UX feedback only;
 *   server-side Rust validation remains strictly authoritative.
 */
import { callContract, newIdempotencyKey, newRequestId } from "./client";
import {
  completeBrowserAssurance,
  establishAssurance,
  parseHandoffQueryParams,
  startBrowserAssurance,
} from "./management";
import type {
  AssuranceEstablishResult,
  ContractEnvelope,
  FormChoiceInput,
  FormDraftSaveResult,
  FormPreviewResult,
  FormPublishResult,
  FormReadResult,
  FormVersionsListResult,
  FormWriteMode,
  HomeReadResult,
  LocalizedText,
  OnboardingDraftSaveResult,
  OnboardingProjectionResult,
  OnboardingResumeResult,
  OnboardingStartResult,
  ParsedFormText,
  ScopeSelector,
  SettingsReadResult,
  SettingsUpdateResult,
  SourceAnswer,
  SourceSubmitResult,
} from "./types";

/**
 * Shared panel props contract consumed by DEV-27 Wave 2 onboarding & form UI screens.
 */
export interface OnboardingPanelContext {
  readonly tenantId: string;
  readonly communityId: string;
  readonly locale: "ru" | "en";
  readonly onAuthorityRefresh: () => Promise<void> | void;
  readonly onNavigate: (path: string) => void;
}

// ============================================================================
// Pure Client-Side NFC, Sanitization & 4-Paragraph Form Text Helpers
// ============================================================================

export const MAX_HEADING_SCALARS = 100;
export const MAX_INTRO_SCALARS = 500;
export const MAX_QUESTION_SCALARS = 200;
export const MAX_FORM_TEXT_SCALARS = 2048;
export const MAX_CHOICE_LABEL_SCALARS = 100;
export const MAX_OTHER_TEXT_SCALARS = 120;
export const MIN_CHOICES_COUNT = 2;
export const MAX_CHOICES_COUNT = 12;

export function normalizeNfcTrim(raw: string): string {
  return raw.replace(/\r\n/g, "\n").normalize("NFC").trim();
}

export function scalarLength(value: string): number {
  return Array.from(value).length;
}

export function containsHtmlOrForbiddenControl(raw: string): boolean {
  const normalized = raw.replace(/\r\n/g, "\n");
  for (const ch of normalized) {
    if (ch === "<" || ch === ">") {
      return true;
    }
    const code = ch.codePointAt(0) ?? 0;
    const isControl = (code >= 0x00 && code <= 0x1f) || (code >= 0x7f && code <= 0x9f);
    if (isControl && ch !== "\n") {
      return true;
    }
  }
  return false;
}

/**
 * Serializes the 4 structured sections into canonical `\n\n`-delimited wire text
 * compatible with Frozen D2 `rules_text` / `rules_i18n.{ru,en}` (`additionalProperties: false`).
 */
export function serializeFormText(parts: ParsedFormText): string {
  return [
    normalizeNfcTrim(parts.heading),
    normalizeNfcTrim(parts.intro),
    normalizeNfcTrim(parts.question),
    normalizeNfcTrim(parts.rules_body),
  ].join("\n\n");
}

/**
 * Parses `\n\n`-delimited canonical wire text into its 4 structured sections.
 * Returns `null` if fewer than 4 segments are present.
 */
export function parseFormText(raw: string): ParsedFormText | null {
  const normalized = normalizeNfcTrim(raw);
  if (!normalized) {
    return null;
  }
  const firstBreak = normalized.indexOf("\n\n");
  if (firstBreak < 0) {
    return null;
  }
  const secondBreak = normalized.indexOf("\n\n", firstBreak + 2);
  if (secondBreak < 0) {
    return null;
  }
  const thirdBreak = normalized.indexOf("\n\n", secondBreak + 2);
  if (thirdBreak < 0) {
    return null;
  }

  const heading = normalizeNfcTrim(normalized.slice(0, firstBreak));
  const intro = normalizeNfcTrim(normalized.slice(firstBreak + 2, secondBreak));
  const question = normalizeNfcTrim(normalized.slice(secondBreak + 2, thirdBreak));
  const rules_body = normalizeNfcTrim(normalized.slice(thirdBreak + 2));

  if (!heading || !intro || !question || !rules_body) {
    return null;
  }
  return { heading, intro, question, rules_body };
}

/**
 * Performs client-side validation on a single locale's 4-paragraph form text.
 * Returns a list of machine-readable error codes (empty list = valid locally).
 */
export function validateFormTextClient(parts: ParsedFormText): string[] {
  const errors: string[] = [];
  const fields: readonly [keyof ParsedFormText, string, number | null][] = [
    ["heading", parts.heading, MAX_HEADING_SCALARS],
    ["intro", parts.intro, MAX_INTRO_SCALARS],
    ["question", parts.question, MAX_QUESTION_SCALARS],
    ["rules_body", parts.rules_body, null],
  ];

  for (const [name, rawVal, maxLen] of fields) {
    if (containsHtmlOrForbiddenControl(rawVal)) {
      errors.push(`${name}:HTML_OR_CONTROL_CHAR_FORBIDDEN`);
    }
    const norm = normalizeNfcTrim(rawVal);
    const len = scalarLength(norm);
    if (len === 0) {
      errors.push(`${name}:REQUIRED`);
    } else if (maxLen !== null && len > maxLen) {
      errors.push(`${name}:MAX_LENGTH_${maxLen}`);
    }
  }

  const serialized = serializeFormText(parts);
  if (scalarLength(serialized) > MAX_FORM_TEXT_SCALARS) {
    errors.push("rules_text:MAX_LENGTH_2048");
  }
  return errors;
}

/**
 * Performs client-side validation on onboarding source choices.
 */
export function validateChoicesClient(choices: readonly FormChoiceInput[]): string[] {
  const errors: string[] = [];
  if (choices.length < MIN_CHOICES_COUNT || choices.length > MAX_CHOICES_COUNT) {
    errors.push("choices:COUNT_2_TO_12");
  }

  let unknownCount = 0;
  let otherCount = 0;
  const seenIds = new Set<string>();
  const seenRu = new Set<string>();
  const seenEn = new Set<string>();

  for (const choice of choices) {
    if (!choice.choice_id.trim() || containsHtmlOrForbiddenControl(choice.choice_id)) {
      errors.push(`choice:${choice.choice_id}:INVALID_ID`);
    } else if (seenIds.has(choice.choice_id)) {
      errors.push(`choice:${choice.choice_id}:DUPLICATE_ID`);
    } else {
      seenIds.add(choice.choice_id);
    }

    if (choice.kind === "UNKNOWN") {
      unknownCount += 1;
    } else if (choice.kind === "OTHER") {
      otherCount += 1;
    }

    const ruRaw = choice.label_i18n?.ru ?? choice.label;
    if (containsHtmlOrForbiddenControl(ruRaw)) {
      errors.push(`choice:${choice.choice_id}:RU_FORBIDDEN_CHARS`);
    }
    const ruNorm = normalizeNfcTrim(ruRaw);
    const ruLen = scalarLength(ruNorm);
    if (ruLen === 0 || ruLen > MAX_CHOICE_LABEL_SCALARS) {
      errors.push(`choice:${choice.choice_id}:RU_LENGTH_1_TO_100`);
    } else {
      const ruKey = ruNorm.toLowerCase();
      if (seenRu.has(ruKey)) {
        errors.push(`choice:${choice.choice_id}:RU_DUPLICATE_LABEL`);
      } else {
        seenRu.add(ruKey);
      }
    }

    const enRaw = choice.label_i18n?.en;
    if (typeof enRaw === "string" && enRaw.length > 0) {
      if (containsHtmlOrForbiddenControl(enRaw)) {
        errors.push(`choice:${choice.choice_id}:EN_FORBIDDEN_CHARS`);
      }
      const enNorm = normalizeNfcTrim(enRaw);
      if (enNorm.length > 0) {
        if (scalarLength(enNorm) > MAX_CHOICE_LABEL_SCALARS) {
          errors.push(`choice:${choice.choice_id}:EN_LENGTH_1_TO_100`);
        } else {
          const enKey = enNorm.toLowerCase();
          if (seenEn.has(enKey)) {
            errors.push(`choice:${choice.choice_id}:EN_DUPLICATE_LABEL`);
          } else {
            seenEn.add(enKey);
          }
        }
      }
    }
  }

  if (unknownCount !== 1) {
    errors.push("choices:EXACT_ONE_UNKNOWN_REQUIRED");
  }
  if (otherCount !== 1) {
    errors.push("choices:EXACT_ONE_OTHER_REQUIRED");
  }
  return errors;
}

// ============================================================================
// Intent-Bound Step-Up Helper (`CR-01.settings.update.v1` & `CR-04.form.publish.v1`)
// ============================================================================

export type OnboardingStepUpCommand =
  | "CR-01.settings.update.v1"
  | "CR-04.form.publish.v1";

/**
 * Establishes a fresh single-use intent-bound Step-Up proof via `CR-14.assurance.*`
 * strictly in memory (never written to browser storage or URLs).
 */
export async function establishOnboardingStepUp(
  scope: ScopeSelector,
  intentCommandId: OnboardingStepUpCommand,
  intentTargetId: string,
): Promise<ContractEnvelope<AssuranceEstablishResult>> {
  const intentId = newRequestId("onb-intent");
  const challengeId = newRequestId("onb-chg");
  const started = await startBrowserAssurance(
    scope,
    intentId,
    challengeId,
    intentCommandId,
    intentTargetId,
  );
  const handoff = parseHandoffQueryParams(started.result.authorization_url);
  if (!handoff) {
    throw {
      code: "INVALID_STATE",
      correlation_id: started.correlation_id,
      retryable: false,
    };
  }
  const completed = await completeBrowserAssurance(scope, handoff, started.result.version);
  return establishAssurance({
    scope,
    challenge_id: completed.result.challenge_id,
    factor_receipt_id: completed.result.factor_receipt_id,
    intent_command_id: intentCommandId,
    intent_target_id: intentTargetId,
  });
}

// ============================================================================
// 1. Community Home & Settings Contracts
// ============================================================================

export async function readCommunityHome(
  scope: ScopeSelector,
  communityId: string,
): Promise<ContractEnvelope<HomeReadResult>> {
  return callContract<HomeReadResult>(
    "CR-03.home.read.v1",
    {
      request_id: newRequestId("home-read"),
      scope,
      input: { community_id: communityId },
    },
    { mutation: false },
  );
}

export async function readSettings(
  scope: ScopeSelector,
  communityId?: string,
): Promise<ContractEnvelope<SettingsReadResult>> {
  const input: Record<string, unknown> = { view: "SETTINGS" };
  if (communityId) {
    input.community_id = communityId;
  }
  return callContract<SettingsReadResult>(
    "CR-01.settings.read.v1",
    {
      request_id: newRequestId("set-read"),
      scope,
      input,
    },
    { mutation: false },
  );
}

export interface UpdateCommunityDescriptionParams {
  readonly scope: ScopeSelector;
  readonly community_id: string;
  readonly description: string;
  readonly expected_version: number;
  readonly proof_id: string;
  readonly idempotency_key?: string;
}

export async function updateCommunityDescription(
  params: UpdateCommunityDescriptionParams,
): Promise<ContractEnvelope<SettingsUpdateResult>> {
  return callContract<SettingsUpdateResult>(
    "CR-01.settings.update.v1",
    {
      request_id: newRequestId("set-comm"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("set-comm"),
      expected_version: params.expected_version,
      scope: params.scope,
      input: {
        intent: "COMMUNITY_HOME",
        community_id: params.community_id,
        description: params.description,
      },
      security_references: {
        proof_id: params.proof_id,
      },
    },
    { mutation: true },
  );
}

export interface UpdateTenantLocaleParams {
  readonly scope: ScopeSelector;
  readonly locale: "ru" | "en";
  readonly expected_version: number;
  readonly proof_id: string;
  readonly idempotency_key?: string;
}

export async function updateTenantLocale(
  params: UpdateTenantLocaleParams,
): Promise<ContractEnvelope<SettingsUpdateResult>> {
  return callContract<SettingsUpdateResult>(
    "CR-01.settings.update.v1",
    {
      request_id: newRequestId("set-loc"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("set-loc"),
      expected_version: params.expected_version,
      scope: params.scope,
      input: {
        intent: "TENANT_PRESENTATION",
        locale: params.locale,
      },
      security_references: {
        proof_id: params.proof_id,
      },
    },
    { mutation: true },
  );
}

// ============================================================================
// 2. Form Draft, Preview, Publish & Version History Contracts
// ============================================================================

export interface SaveFormDraftParams {
  readonly scope: ScopeSelector;
  readonly community_id: string;
  readonly write_mode: FormWriteMode;
  readonly choices: readonly FormChoiceInput[];
  readonly rules_text: string;
  readonly rules_i18n?: LocalizedText;
  readonly expected_version: number;
  readonly idempotency_key?: string;
}

export async function saveFormDraft(
  params: SaveFormDraftParams,
): Promise<ContractEnvelope<FormDraftSaveResult>> {
  const input: Record<string, unknown> = {
    community_id: params.community_id,
    write_mode: params.write_mode,
    choices: params.choices,
    rules_text: params.rules_text,
  };
  if (params.rules_i18n) {
    input.rules_i18n = params.rules_i18n;
  }
  return callContract<FormDraftSaveResult>(
    "CR-04.form.draft.save.v1",
    {
      request_id: newRequestId("form-draft"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("form-draft"),
      expected_version: params.expected_version,
      scope: params.scope,
      input,
    },
    { mutation: true },
  );
}

export interface PreviewFormParams {
  readonly scope: ScopeSelector;
  readonly form_id: string;
  readonly form_version: number;
}

export async function previewFormVersion(
  params: PreviewFormParams,
): Promise<ContractEnvelope<FormPreviewResult>> {
  return callContract<FormPreviewResult>(
    "CR-04.form.preview.v1",
    {
      request_id: newRequestId("form-prev"),
      scope: params.scope,
      input: {
        form_id: params.form_id,
        form_version: params.form_version,
      },
    },
    { mutation: false },
  );
}

export interface PublishFormParams {
  readonly scope: ScopeSelector;
  readonly community_id: string;
  readonly form_id: string;
  readonly choices: readonly FormChoiceInput[];
  readonly rules_text: string;
  readonly rules_i18n?: LocalizedText;
  readonly expected_version: number;
  readonly proof_id: string;
  readonly idempotency_key?: string;
}

export async function publishFormVersion(
  params: PublishFormParams,
): Promise<ContractEnvelope<FormPublishResult>> {
  const input: Record<string, unknown> = {
    community_id: params.community_id,
    form_id: params.form_id,
    choices: params.choices,
    rules_text: params.rules_text,
  };
  if (params.rules_i18n) {
    input.rules_i18n = params.rules_i18n;
  }
  return callContract<FormPublishResult>(
    "CR-04.form.publish.v1",
    {
      request_id: newRequestId("form-pub"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("form-pub"),
      expected_version: params.expected_version,
      scope: params.scope,
      input,
      security_references: {
        proof_id: params.proof_id,
      },
    },
    { mutation: true },
  );
}

export interface ListFormVersionsParams {
  readonly scope: ScopeSelector;
  readonly form_id: string;
  readonly after_version?: number;
  readonly limit?: number;
}

export async function listFormVersions(
  params: ListFormVersionsParams,
): Promise<ContractEnvelope<FormVersionsListResult>> {
  const input: Record<string, unknown> = { form_id: params.form_id };
  if (typeof params.after_version === "number") {
    input.after_version = params.after_version;
  }
  if (typeof params.limit === "number") {
    input.limit = params.limit;
  }
  return callContract<FormVersionsListResult>(
    "CR-04.form.versions.list.v1",
    {
      request_id: newRequestId("form-vers"),
      scope: params.scope,
      input,
    },
    { mutation: false },
  );
}

// ============================================================================
// 3. Applicant Onboarding Lifecycle, Draft Save, Submit & Read-Only Projection
// ============================================================================

export interface ReadFrozenFormParams {
  readonly scope: ScopeSelector;
  readonly submission_id: string;
}

export async function readFrozenForm(
  params: ReadFrozenFormParams,
): Promise<ContractEnvelope<FormReadResult>> {
  return callContract<FormReadResult>(
    "CR-04.form.read.v1",
    {
      request_id: newRequestId("form-read"),
      scope: params.scope,
      input: { submission_id: params.submission_id },
    },
    { mutation: false },
  );
}

export interface StartOnboardingParams {
  readonly scope: ScopeSelector;
  readonly community_id: string;
  readonly expected_version?: number;
  readonly idempotency_key?: string;
}

export async function startOnboarding(
  params: StartOnboardingParams,
): Promise<ContractEnvelope<OnboardingStartResult>> {
  return callContract<OnboardingStartResult>(
    "CR-04.onboarding.start.v1",
    {
      request_id: newRequestId("onb-start"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("onb-start"),
      expected_version: params.expected_version ?? 1,
      scope: params.scope,
      input: { community_id: params.community_id },
    },
    { mutation: true },
  );
}

export interface ResumeOnboardingParams {
  readonly scope: ScopeSelector;
  readonly community_id: string;
  readonly expected_version: number;
  readonly idempotency_key?: string;
}

export async function resumeOnboarding(
  params: ResumeOnboardingParams,
): Promise<ContractEnvelope<OnboardingResumeResult>> {
  return callContract<OnboardingResumeResult>(
    "CR-04.onboarding.resume.v1",
    {
      request_id: newRequestId("onb-resume"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("onb-resume"),
      expected_version: params.expected_version,
      scope: params.scope,
      input: { community_id: params.community_id },
    },
    { mutation: true },
  );
}

export interface SaveOnboardingDraftParams {
  readonly scope: ScopeSelector;
  readonly submission_id: string;
  readonly form_version: number;
  readonly answer?: SourceAnswer | null;
  readonly accepted_rules: boolean;
  readonly expected_version: number;
  readonly idempotency_key?: string;
}

export async function saveOnboardingDraft(
  params: SaveOnboardingDraftParams,
): Promise<ContractEnvelope<OnboardingDraftSaveResult>> {
  const input: Record<string, unknown> = {
    submission_id: params.submission_id,
    form_version: params.form_version,
    accepted_rules: params.accepted_rules,
  };
  if (params.answer) {
    input.answer = params.answer;
  }
  return callContract<OnboardingDraftSaveResult>(
    "CR-04.onboarding.draft.save.v1",
    {
      request_id: newRequestId("onb-draft"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("onb-draft"),
      expected_version: params.expected_version,
      scope: params.scope,
      input,
    },
    { mutation: true },
  );
}

export interface SubmitOnboardingSourceParams {
  readonly scope: ScopeSelector;
  readonly submission_id: string;
  readonly form_version: number;
  readonly answer: SourceAnswer;
  readonly rules_version: number;
  readonly accepted_rules: true;
  readonly expected_version: number;
  readonly idempotency_key?: string;
}

export async function submitOnboardingSource(
  params: SubmitOnboardingSourceParams,
): Promise<ContractEnvelope<SourceSubmitResult>> {
  return callContract<SourceSubmitResult>(
    "CR-05.source.submit.v1",
    {
      request_id: newRequestId("onb-submit"),
      idempotency_key: params.idempotency_key ?? newIdempotencyKey("onb-submit"),
      expected_version: params.expected_version,
      scope: params.scope,
      input: {
        submission_id: params.submission_id,
        form_version: params.form_version,
        answer: params.answer,
        rules_version: params.rules_version,
        accepted_rules: params.accepted_rules,
      },
    },
    { mutation: true },
  );
}

export interface ReadOnboardingProjectionParams {
  readonly scope: ScopeSelector;
  readonly community_id?: string;
  readonly submission_id?: string;
  readonly view?: "SELF" | "EDITOR" | "ANALYTICS";
  readonly from?: string;
  readonly to?: string;
  readonly as_of?: string;
}

export async function readOnboardingProjection(
  params: ReadOnboardingProjectionParams,
): Promise<ContractEnvelope<OnboardingProjectionResult>> {
  const input: Record<string, unknown> = {};
  if (params.community_id) {
    input.community_id = params.community_id;
  }
  if (params.submission_id) {
    input.submission_id = params.submission_id;
  }
  if (params.view) {
    input.view = params.view;
  }
  if (params.from) {
    input.from = params.from;
  }
  if (params.to) {
    input.to = params.to;
  }
  if (params.as_of) {
    input.as_of = params.as_of;
  }
  return callContract<OnboardingProjectionResult>(
    "CR-04.onboarding.projection.v1",
    {
      request_id: newRequestId("onb-proj"),
      scope: params.scope,
      input,
    },
    { mutation: false },
  );
}
