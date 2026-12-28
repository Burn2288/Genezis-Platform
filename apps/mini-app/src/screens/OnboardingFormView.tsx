import "../components/S4R6.css";
import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import { isApiError } from "../api/client";
import {
  MAX_OTHER_TEXT_SCALARS,
  containsHtmlOrForbiddenControl,
  normalizeNfcTrim,
  parseFormText,
  readCommunityHome,
  readFrozenForm,
  readOnboardingProjection,
  saveOnboardingDraft,
  scalarLength,
  submitOnboardingSource,
} from "../api/onboarding";
import type {
  ApiError,
  FormChoiceView,
  FormReadResult,
  HomeReadResult,
  OnboardingSelfProjection,
  ScopeSelector,
  SourceAnswer,
  SourceSubmitResult,
} from "../api/types";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import {
  EmptyState,
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
  UnknownOutcomeBanner,
} from "../components/StateViews";
import { StatusBadge } from "../components/StatusBadge";
import { useI18n, type Locale } from "../i18n";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";

export interface OnboardingFormViewProps {
  readonly communityId: string;
  readonly submissionId: string;
  readonly tenantId?: string;
  readonly onSubmitted?: (result: SourceSubmitResult) => void;
  readonly onSaved?: () => void;
  readonly onBack?: () => void;
}

interface ValidationIssue {
  readonly fieldId: "choice" | "other_text" | "accepted_rules";
  readonly message: string;
}

interface OnboardingFormCopy {
  readonly backBtn: string;
  readonly refreshBtn: string;
  readonly loadingLabel: string;
  readonly frozenBadgePrefix: string;
  readonly rulesVersionPrefix: string;
  readonly localeBadgePrefix: string;
  readonly localeFallbackNotice: string;
  readonly choiceGroupHint: string;
  readonly otherInputLabel: string;
  readonly otherInputPlaceholder: string;
  readonly otherCounterHint: string;
  readonly rulesSectionHeading: string;
  readonly rulesCheckboxLabel: string;
  readonly rulesCheckboxVersionPrefix: string;
  readonly saveBtn: string;
  readonly savingBtn: string;
  readonly submitBtn: string;
  readonly submittingBtn: string;
  readonly statusUnsaved: string;
  readonly statusSaving: string;
  readonly statusSavedPrefix: string;
  readonly statusExpiresPrefix: string;
  readonly statusNotSavedYet: string;
  readonly errorSummaryTitle: string;
  readonly jumpToFieldLabel: string;
  readonly valChoiceRequired: string;
  readonly valOtherTooLong: string;
  readonly valOtherForbiddenChars: string;
  readonly valRulesRequired: string;
  readonly submittedReadOnlyTitle: string;
  readonly submittedReadOnlyBody: string;
  readonly goStatusBtn: string;
  readonly expiredTitle: string;
  readonly expiredPolicyReplaced: string;
  readonly expiredTtl: string;
  readonly expiredGeneric: string;
  readonly returnLandingBtn: string;
  readonly offlineFormNotice: string;
  readonly versionConflictDetail: string;
  readonly submitUnknownLabel: string;
  readonly savedAnnouncement: string;
  readonly submittedAnnouncement: string;
  readonly notFoundTitle: string;
  readonly notFoundBody: string;
}

const COPY: Record<Locale, OnboardingFormCopy> = {
  ru: {
    backBtn: "Назад",
    refreshBtn: "Обновить с сервера",
    loadingLabel: "Загрузка зафиксированной формы вступления…",
    frozenBadgePrefix: "Версия формы",
    rulesVersionPrefix: "Версия правил",
    localeBadgePrefix: "Язык формы",
    localeFallbackNotice:
      "Показана доступная языковая версия зафиксированной анкеты сообщества.",
    choiceGroupHint: "Выберите один вариант ответа из зафиксированного списка.",
    otherInputLabel: "Уточните источник (необязательно, 1–120 символов)",
    otherInputPlaceholder: "Например: рекомендация коллеги или поиск",
    otherCounterHint: "символов (макс. 120)",
    rulesSectionHeading: "Зафиксированные правила сообщества",
    rulesCheckboxLabel: "Я ознакомился(ась) с правилами сообщества и принимаю их",
    rulesCheckboxVersionPrefix: "привязано к RulesRef",
    saveBtn: "Сохранить черновик",
    savingBtn: "Сохранение…",
    submitBtn: "Отправить анкету",
    submittingBtn: "Отправка…",
    statusUnsaved: "Есть несохранённые локальные изменения",
    statusSaving: "Сохранение черновика на сервере…",
    statusSavedPrefix: "Сохранено на сервере",
    statusExpiresPrefix: "действует до",
    statusNotSavedYet: "Черновик создан на сервере",
    errorSummaryTitle: "Проверьте заполнение анкеты",
    jumpToFieldLabel: "Перейти к полю",
    valChoiceRequired: "Выберите один из вариантов ответа перед отправкой анкеты.",
    valOtherTooLong: "Поле «Другой источник» не должно превышать 120 символов.",
    valOtherForbiddenChars:
      "Поле «Другой источник» содержит запрещённые HTML-символы (<, >) или управляющие символы.",
    valRulesRequired: "Подтвердите согласие с правилами сообщества перед отправкой.",
    submittedReadOnlyTitle: "Анкета уже отправлена",
    submittedReadOnlyBody:
      "Эта попытка вступления переведена в статус SUBMITTED и доступна только для просмотра. Откройте экран статуса, чтобы увидеть подробности.",
    goStatusBtn: "Перейти к статусу",
    expiredTitle: "Срок действия черновика истёк",
    expiredPolicyReplaced:
      "Правила сообщества были обновлены с обязательной заменой политики (POLICY_REPLACED). Вернитесь на стартовый экран, чтобы начать актуальную версию.",
    expiredTtl:
      "Черновик истёк по сроку неактивности (TTL_EXPIRED). Вернитесь на стартовый экран, чтобы начать новую попытку.",
    expiredGeneric:
      "Текущая попытка анкеты завершена по истечении срока действия. Начните новую попытку с актуальной версией формы.",
    returnLandingBtn: "К стартовому экрану вступления",
    offlineFormNotice:
      "Нет подключения к сети. Ответы не сохраняются в локальном хранилище браузера и не ставятся в офлайн-очередь — восстановите соединение для сохранения на сервере.",
    versionConflictDetail:
      "Версия черновика изменилась на сервере (409 VERSION_CONFLICT). Обновите данные с сервера и повторите сохранение.",
    submitUnknownLabel: "Отправка анкеты вступления",
    savedAnnouncement: "Черновик анкеты сохранён на сервере.",
    submittedAnnouncement: "Анкета успешно отправлена на сервер.",
    notFoundTitle: "Попытка вступления не найдена",
    notFoundBody: "Запрошенный черновик анкеты недоступен в текущем контексте.",
  },
  en: {
    backBtn: "Back",
    refreshBtn: "Reload from Server",
    loadingLabel: "Loading frozen onboarding form…",
    frozenBadgePrefix: "Form Version",
    rulesVersionPrefix: "Rules Version",
    localeBadgePrefix: "Form Locale",
    localeFallbackNotice:
      "Displaying the available language version of this frozen onboarding form.",
    choiceGroupHint: "Select one option from the frozen choices list.",
    otherInputLabel: "Specify source (optional, 1–120 characters)",
    otherInputPlaceholder: "e.g. Colleague referral or web search",
    otherCounterHint: "characters (max 120)",
    rulesSectionHeading: "Frozen Community Rules",
    rulesCheckboxLabel: "I have read and accept the community rules",
    rulesCheckboxVersionPrefix: "bound to RulesRef",
    saveBtn: "Save Draft",
    savingBtn: "Saving…",
    submitBtn: "Submit Form",
    submittingBtn: "Submitting…",
    statusUnsaved: "Unsaved local edits",
    statusSaving: "Saving draft on server…",
    statusSavedPrefix: "Saved on server",
    statusExpiresPrefix: "expires",
    statusNotSavedYet: "Draft initialized on server",
    errorSummaryTitle: "Please review form errors",
    jumpToFieldLabel: "Go to field",
    valChoiceRequired: "Select one answer choice before submitting the form.",
    valOtherTooLong: "The 'Other' details field must be at most 120 characters.",
    valOtherForbiddenChars:
      "The 'Other' details field contains forbidden HTML angle brackets (<, >) or control characters.",
    valRulesRequired: "You must accept the community rules before submitting.",
    submittedReadOnlyTitle: "Submission already completed",
    submittedReadOnlyBody:
      "This onboarding attempt is already in SUBMITTED state and is read-only. Open the status view to review your submission.",
    goStatusBtn: "View Submitted Status",
    expiredTitle: "Onboarding draft expired",
    expiredPolicyReplaced:
      "Community rules were updated under mandatory policy replacement (POLICY_REPLACED). Return to the landing view to start the current version.",
    expiredTtl:
      "This draft expired due to inactivity (TTL_EXPIRED). Return to the landing view to start a fresh attempt.",
    expiredGeneric:
      "This onboarding attempt has expired. Return to the landing view to start a new attempt on the current form version.",
    returnLandingBtn: "Return to Onboarding Landing",
    offlineFormNotice:
      "You are offline. Answers are never persisted in browser storage or queued offline — reconnect to save or submit on the server.",
    versionConflictDetail:
      "The draft version changed on the server (409 VERSION_CONFLICT). Reload from the server and try again.",
    submitUnknownLabel: "Onboarding form submission",
    savedAnnouncement: "Onboarding draft saved on the server.",
    submittedAnnouncement: "Onboarding form submitted on the server.",
    notFoundTitle: "Onboarding attempt not found",
    notFoundBody: "The requested onboarding draft is unavailable in this scope.",
  },
};

function normalizeError(err: unknown): ApiError {
  if (isApiError(err)) {
    return err;
  }
  return {
    code: "UNKNOWN",
    retryable: false,
  };
}

/**
 * Applicant Onboarding Form & Durable Draft Save view (`ONB-FORM`, DEV-27 S6).
 *
 * Security, truthfulness & accessibility invariants:
 * - Zero persistence of `choice_id`, `other_text`, or `accepted_rules` in browser
 *   storage, URL query strings, or console logs.
 * - Renders strictly the frozen `(form_id, form_version)` and `RulesRef` bound to
 *   `submissionId`; resets `accepted_rules` to `false` if a fresh attempt carries a
 *   different `rules_version`.
 * - Tracks client dirty state visibly (`Unsaved local edits` vs server ACK with
 *   `version` and UTC `expires_at`).
 * - Accessible error summary with programmatic focus movement (`ref.focus()`) and
 *   live screen-reader announcements (`useLiveAnnouncer`).
 */
export function OnboardingFormView({
  communityId,
  submissionId,
  tenantId,
  onSubmitted,
  onSaved,
  onBack,
}: OnboardingFormViewProps) {
  const { locale, formatUtcDateTime, translateErrorCode } = useI18n();
  const { announce } = useLiveAnnouncer();
  const home = useHome();
  const session = useSession();
  const copy = COPY[locale];

  const effectiveTenantId =
    tenantId ?? home.activeProjectId ?? session.defaultTenantId ?? "proj-alpha";

  const [browserOffline, setBrowserOffline] = useState<boolean>(
    typeof navigator !== "undefined" ? !navigator.onLine : false,
  );
  const isOffline = home.isOffline || browserOffline;

  const [loading, setLoading] = useState<boolean>(true);
  const [loadError, setLoadError] = useState<ApiError | null>(null);
  const [formRead, setFormRead] = useState<FormReadResult | null>(null);
  const [selfProj, setSelfProj] = useState<OnboardingSelfProjection | null>(null);
  const [homeRead, setHomeRead] = useState<HomeReadResult | null>(null);

  const [selectedChoiceId, setSelectedChoiceId] = useState<string>("");
  const [otherText, setOtherText] = useState<string>("");
  const [acceptedRules, setAcceptedRules] = useState<boolean>(false);
  const [serverVersion, setServerVersion] = useState<number>(1);
  const [lastSavedAt, setLastSavedAt] = useState<string | null>(null);
  const [expiresAt, setExpiresAt] = useState<string | null>(null);
  const [isDirty, setIsDirty] = useState<boolean>(false);

  const [saving, setSaving] = useState<boolean>(false);
  const [submitting, setSubmitting] = useState<boolean>(false);
  const [mutationError, setMutationError] = useState<ApiError | null>(null);
  const [unknownOutcomeCorrelation, setUnknownOutcomeCorrelation] = useState<string | null>(null);
  const [validationIssues, setValidationIssues] = useState<readonly ValidationIssue[]>([]);

  const boundRulesVersionRef = useRef<number | null>(null);
  const errorSummaryRef = useRef<HTMLDivElement | null>(null);
  const firstChoiceRef = useRef<HTMLInputElement | null>(null);
  const otherInputRef = useRef<HTMLInputElement | null>(null);
  const rulesCheckboxRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (typeof window === "undefined") {
      return;
    }
    const onOffline = () => setBrowserOffline(true);
    const onOnline = () => setBrowserOffline(false);
    window.addEventListener("offline", onOffline);
    window.addEventListener("online", onOnline);
    return () => {
      window.removeEventListener("offline", onOffline);
      window.removeEventListener("online", onOnline);
    };
  }, []);

  const loadFormState = useCallback(async () => {
    if (!effectiveTenantId || !communityId || !submissionId) {
      setLoading(false);
      return;
    }
    if (typeof navigator !== "undefined" && !navigator.onLine) {
      setBrowserOffline(true);
      setLoading(false);
      return;
    }

    const scope: ScopeSelector = { kind: "TENANT", tenant_id: effectiveTenantId };
    setLoading(true);
    setLoadError(null);
    setMutationError(null);
    setUnknownOutcomeCorrelation(null);
    setValidationIssues([]);

    try {
      const [formEnv, projEnv, homeEnv] = await Promise.all([
        readFrozenForm({ scope, submission_id: submissionId }),
        readOnboardingProjection({
          scope,
          view: "SELF",
          community_id: communityId,
          submission_id: submissionId,
        }),
        readCommunityHome(scope, communityId).catch(() => null),
      ]);

      const proj = projEnv.result.self ?? null;
      setFormRead(formEnv.result);
      setSelfProj(proj);
      setHomeRead(homeEnv ? homeEnv.result : null);

      const nextRulesVersion = proj?.rules_version ?? null;
      const rulesVersionChanged =
        boundRulesVersionRef.current !== null &&
        nextRulesVersion !== null &&
        boundRulesVersionRef.current !== nextRulesVersion;
      boundRulesVersionRef.current = nextRulesVersion;

      setSelectedChoiceId(proj?.answer?.choice_id ?? "");
      setOtherText(proj?.answer?.other_text ?? "");
      setAcceptedRules(rulesVersionChanged ? false : Boolean(proj?.accepted_rules));
      setServerVersion(proj?.version ?? 1);
      setLastSavedAt(proj?.last_activity_at ?? null);
      setExpiresAt(proj?.expires_at ?? null);
      setIsDirty(false);
    } catch (rawErr) {
      setLoadError(normalizeError(rawErr));
    } finally {
      setLoading(false);
    }
  }, [communityId, effectiveTenantId, submissionId]);

  useEffect(() => {
    void loadFormState();
  }, [loadFormState, locale]);

  const selectedChoice: FormChoiceView | null =
    formRead?.choices.find((c) => c.choice_id === selectedChoiceId) ?? null;
  const isOtherSelected = selectedChoice?.kind === "OTHER";

  const normalizedOther = normalizeNfcTrim(otherText);
  const otherScalarCount = scalarLength(normalizedOther);

  const focusField = (fieldId: ValidationIssue["fieldId"]) => {
    if (fieldId === "choice") {
      firstChoiceRef.current?.focus();
    } else if (fieldId === "other_text") {
      otherInputRef.current?.focus();
    } else if (fieldId === "accepted_rules") {
      rulesCheckboxRef.current?.focus();
    }
  };

  const focusErrorSummary = useCallback(() => {
    const move = () => {
      errorSummaryRef.current?.focus();
    };
    if (typeof window !== "undefined" && typeof window.requestAnimationFrame === "function") {
      window.requestAnimationFrame(move);
    } else {
      move();
    }
  }, []);

  const validateForMode = (requireCompleteForSubmit: boolean): ValidationIssue[] => {
    const issues: ValidationIssue[] = [];
    if (requireCompleteForSubmit && !selectedChoice) {
      issues.push({ fieldId: "choice", message: copy.valChoiceRequired });
    }
    if (isOtherSelected && otherText.length > 0) {
      if (containsHtmlOrForbiddenControl(otherText)) {
        issues.push({ fieldId: "other_text", message: copy.valOtherForbiddenChars });
      } else if (otherScalarCount > MAX_OTHER_TEXT_SCALARS) {
        issues.push({ fieldId: "other_text", message: copy.valOtherTooLong });
      }
    }
    if (requireCompleteForSubmit && !acceptedRules) {
      issues.push({ fieldId: "accepted_rules", message: copy.valRulesRequired });
    }
    return issues;
  };

  const buildDraftAnswerPayload = (): SourceAnswer | undefined => {
    if (!selectedChoice) {
      return undefined;
    }
    if (selectedChoice.kind === "OTHER" && normalizedOther.length > 0) {
      return {
        choice_id: selectedChoice.choice_id,
        other_text: normalizedOther,
      };
    }
    return {
      choice_id: selectedChoice.choice_id,
    };
  };

  const handleSaveDraft = async () => {
    if (isOffline || saving || submitting || !formRead) {
      return;
    }
    setMutationError(null);
    setUnknownOutcomeCorrelation(null);

    const issues = validateForMode(false);
    setValidationIssues(issues);
    if (issues.length > 0) {
      announce(issues.map((i) => i.message).join(" "), "assertive");
      focusErrorSummary();
      return;
    }

    const scope: ScopeSelector = { kind: "TENANT", tenant_id: effectiveTenantId };
    setSaving(true);
    try {
      const env = await saveOnboardingDraft({
        scope,
        submission_id: submissionId,
        form_version: formRead.version,
        answer: buildDraftAnswerPayload(),
        accepted_rules: acceptedRules,
        expected_version: serverVersion,
      });
      setServerVersion(env.result.version);
      setLastSavedAt(env.result.last_activity_at);
      setExpiresAt(env.result.expires_at);
      setIsDirty(false);
      setValidationIssues([]);
      announce(copy.savedAnnouncement, "polite");
      onSaved?.();
    } catch (rawErr) {
      const apiErr = normalizeError(rawErr);
      if (apiErr.unknown) {
        setUnknownOutcomeCorrelation(apiErr.correlation_id ?? null);
      } else {
        setMutationError(apiErr);
      }
      announce(translateErrorCode(apiErr.code), "assertive");
    } finally {
      setSaving(false);
    }
  };

  const handleSubmit = async (ev: FormEvent) => {
    ev.preventDefault();
    if (isOffline || saving || submitting || !formRead) {
      return;
    }
    setMutationError(null);
    setUnknownOutcomeCorrelation(null);

    const issues = validateForMode(true);
    setValidationIssues(issues);
    if (issues.length > 0) {
      announce(issues.map((i) => i.message).join(" "), "assertive");
      focusErrorSummary();
      return;
    }

    const answer = buildDraftAnswerPayload();
    if (!answer) {
      const fallbackIssues: ValidationIssue[] = [
        { fieldId: "choice", message: copy.valChoiceRequired },
      ];
      setValidationIssues(fallbackIssues);
      focusErrorSummary();
      return;
    }

    const effectiveRulesVersion = selfProj?.rules_version ?? homeRead?.rules_version ?? 1;
    const scope: ScopeSelector = { kind: "TENANT", tenant_id: effectiveTenantId };
    setSubmitting(true);
    try {
      const env = await submitOnboardingSource({
        scope,
        submission_id: submissionId,
        form_version: formRead.version,
        answer,
        rules_version: effectiveRulesVersion,
        accepted_rules: true,
        expected_version: serverVersion,
      });
      setServerVersion(env.result.version);
      setIsDirty(false);
      setValidationIssues([]);
      setSelfProj((prev) =>
        prev
          ? {
              ...prev,
              state: "SUBMITTED",
              version: env.result.version,
              answer,
              accepted_rules: true,
            }
          : prev,
      );
      announce(copy.submittedAnnouncement, "polite");
      onSubmitted?.(env.result);
    } catch (rawErr) {
      const apiErr = normalizeError(rawErr);
      if (apiErr.unknown) {
        setUnknownOutcomeCorrelation(apiErr.correlation_id ?? null);
      } else {
        setMutationError(apiErr);
      }
      announce(translateErrorCode(apiErr.code), "assertive");
    } finally {
      setSubmitting(false);
    }
  };

  const parsedForm = formRead ? parseFormText(formRead.rules_text) : null;
  const headingText = parsedForm?.heading ?? homeRead?.name ?? communityId;
  const introText = parsedForm?.intro ?? homeRead?.description ?? "";
  const questionText = parsedForm?.question ?? "";
  const rulesBodyText = parsedForm?.rules_body ?? formRead?.rules_text ?? "";

  const formLocaleTag = (formRead?.locale ?? locale).toUpperCase();
  const frozenRulesVersion = selfProj?.rules_version ?? homeRead?.rules_version ?? null;
  const isSubmitted = selfProj?.state === "SUBMITTED";
  const isExpired = selfProj?.state === "EXPIRED";

  const hasChoiceError = validationIssues.some((i) => i.fieldId === "choice");
  const hasOtherError = validationIssues.some((i) => i.fieldId === "other_text");
  const hasRulesError = validationIssues.some((i) => i.fieldId === "accepted_rules");

  const saveStatusTone = saving ? "info" : isDirty ? "warn" : "ok";
  const saveStatusIcon = saving ? "…" : isDirty ? "!" : "✓";
  const saveStatusLabel = saving
    ? copy.statusSaving
    : isDirty
      ? copy.statusUnsaved
      : expiresAt
        ? `${copy.statusSavedPrefix} v${serverVersion}, ${copy.statusExpiresPrefix} ${formatUtcDateTime(expiresAt)}`
        : lastSavedAt
          ? `${copy.statusSavedPrefix} v${serverVersion}`
          : `${copy.statusNotSavedYet} (v${serverVersion})`;

  const expiryMessage =
    selfProj?.expiry_reason === "POLICY_REPLACED"
      ? copy.expiredPolicyReplaced
      : selfProj?.expiry_reason === "TTL_EXPIRED"
        ? copy.expiredTtl
        : copy.expiredGeneric;

  return (
    <section data-s4r6=""
      className="stack-md"
      data-testid="onb-form-view"
      aria-labelledby="onb-form-heading-el"
    >
      {/* Top Bar */}
      <div className="card stack-sm">
        <div className="row-between">
          <div className="row-wrap">
            {formRead && (
              <StatusBadge
                tone="info"
                icon="i"
                label={`${copy.frozenBadgePrefix}: v${formRead.version}`}
                testId="onb-form-version-badge"
              />
            )}
            {frozenRulesVersion !== null && (
              <StatusBadge
                tone="neutral"
                icon="•"
                label={`${copy.rulesVersionPrefix}: v${frozenRulesVersion}`}
                testId="onb-form-rules-version-badge"
              />
            )}
            {formRead && (
              <StatusBadge
                tone="neutral"
                icon="i"
                label={`${copy.localeBadgePrefix}: ${formLocaleTag}`}
                testId="onb-form-locale-badge"
              />
            )}
          </div>

          <div className="row-wrap">
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="onb-form-refresh-btn"
              disabled={loading || saving || submitting}
              onClick={() => void loadFormState()}
            >
              {copy.refreshBtn}
            </button>
            {onBack && (
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="onb-form-back-btn"
                onClick={onBack}
              >
                {copy.backBtn}
              </button>
            )}
          </div>
        </div>

        {homeRead && (
          <div className="stack-xs">
            <strong className="text-sm">{homeRead.name}</strong>
            <p className="text-xs text-muted" style={{ margin: 0 }}>
              {homeRead.description}
            </p>
          </div>
        )}
      </div>

      {/* Offline Banner */}
      {isOffline && (
        <div className="stack-xs">
          <OfflineLimitedBanner
            scopeLabel={homeRead?.name ?? communityId}
            onRetry={() => void loadFormState()}
          />
          <div className="card-subtle text-xs text-muted" data-testid="onb-form-offline-notice">
            {copy.offlineFormNotice}
          </div>
        </div>
      )}

      {/* Loading / Load Error / Missing */}
      {loading && <LoadingState message={copy.loadingLabel} testId="onb-form-loading" />}

      {!loading && loadError && (
        <ErrorState
          code={loadError.code}
          correlationId={loadError.correlation_id}
          retryable={loadError.retryable}
          onRetry={() => void loadFormState()}
          testId="onb-form-load-error"
        />
      )}

      {!loading && !loadError && !formRead && (
        <EmptyState
          title={copy.notFoundTitle}
          message={copy.notFoundBody}
          actionLabel={onBack ? copy.backBtn : copy.refreshBtn}
          onAction={onBack ?? (() => void loadFormState())}
          testId="onb-form-empty"
        />
      )}

      {/* Already SUBMITTED: Read-Only Notice */}
      {!loading && !loadError && formRead && isSubmitted && (
        <div
          className="card state-panel state-panel--ok stack-sm"
          data-testid="onb-form-submitted-readonly"
          role="status"
          aria-live="polite"
        >
          <h1
            id="onb-form-heading-el"
            data-route-heading="true"
            data-testid="onb-form-heading"
            style={{ margin: 0, fontSize: "1.25rem" }}
          >
            {copy.submittedReadOnlyTitle}
          </h1>
          <p className="text-sm" style={{ margin: 0 }}>
            {copy.submittedReadOnlyBody}
          </p>
          <div className="row-wrap">
            {onSubmitted ? (
              <button
                type="button"
                className="btn btn-primary touch-target"
                data-testid="onb-form-goto-status-btn"
                onClick={() =>
                  onSubmitted({
                    submission_id: submissionId,
                    version: serverVersion,
                    state: "SUBMITTED",
                  })
                }
              >
                {copy.goStatusBtn}
              </button>
            ) : (
              onBack && (
                <button
                  type="button"
                  className="btn btn-primary touch-target"
                  data-testid="onb-form-goto-status-btn"
                  onClick={onBack}
                >
                  {copy.goStatusBtn}
                </button>
              )
            )}
          </div>
        </div>
      )}

      {/* EXPIRED: Recovery Banner (POLICY_REPLACED / TTL_EXPIRED) */}
      {!loading && !loadError && formRead && isExpired && (
        <div
          className="card state-panel state-panel--warn stack-sm"
          data-testid="onb-form-expired-banner"
          role="alert"
        >
          <h1
            id="onb-form-heading-el"
            data-route-heading="true"
            data-testid="onb-form-heading"
            style={{ margin: 0, fontSize: "1.25rem" }}
          >
            {copy.expiredTitle}
          </h1>
          <p className="text-sm" style={{ margin: 0 }}>
            {expiryMessage}
          </p>
          {selfProj?.expiry_reason && (
            <code className="mono-id">{selfProj.expiry_reason}</code>
          )}
          {onBack && (
            <div>
              <button
                type="button"
                className="btn btn-primary touch-target"
                data-testid="onb-form-return-landing-btn"
                onClick={onBack}
              >
                {copy.returnLandingBtn}
              </button>
            </div>
          )}
        </div>
      )}

      {/* Editable IN_PROGRESS Onboarding Form */}
      {!loading && !loadError && formRead && !isSubmitted && !isExpired && (
        <form
          className="stack-md"
          onSubmit={(ev) => void handleSubmit(ev)}
          noValidate
        >
          {/* Structured Heading & Intro */}
          <div className="card stack-sm">
            <h1
              id="onb-form-heading-el"
              data-route-heading="true"
              data-testid="onb-form-heading"
              style={{ margin: 0, fontSize: "1.25rem" }}
            >
              {headingText}
            </h1>
            {introText && (
              <p
                className="text-muted text-sm"
                data-testid="onb-form-intro"
                style={{ margin: 0, whiteSpace: "pre-wrap" }}
              >
                {introText}
              </p>
            )}
            {formRead.locale_fallback && (
              <p className="text-xs text-muted" style={{ margin: 0 }}>
                {copy.localeFallbackNotice}
              </p>
            )}
          </div>

          {/* Accessible Validation Error Summary */}
          {validationIssues.length > 0 && (
            <div
              ref={errorSummaryRef}
              tabIndex={-1}
              role="alert"
              aria-live="assertive"
              className="card state-panel state-panel--danger stack-sm"
              data-testid="onb-form-error-summary"
            >
              <strong className="text-sm">{copy.errorSummaryTitle}</strong>
              <ul
                className="stack-xs"
                style={{ margin: 0, paddingLeft: "18px" }}
              >
                {validationIssues.map((issue) => (
                  <li key={`${issue.fieldId}:${issue.message}`} className="text-sm">
                    <span>{issue.message}</span>{" "}
                    <button
                      type="button"
                      className="btn btn-ghost text-xs"
                      style={{ padding: "4px 8px", minHeight: "44px" }}
                      onClick={() => focusField(issue.fieldId)}
                    >
                      {copy.jumpToFieldLabel}
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          )}

          {/* Server Mutation Error / Unknown Outcome */}
          {unknownOutcomeCorrelation !== null && (
            <UnknownOutcomeBanner
              operationLabel={copy.submitUnknownLabel}
              correlationId={unknownOutcomeCorrelation}
              onCheckState={() => void loadFormState()}
            />
          )}

          {mutationError && (
            <ErrorState
              code={mutationError.code}
              detail={
                mutationError.code === "VERSION_CONFLICT"
                  ? copy.versionConflictDetail
                  : undefined
              }
              correlationId={mutationError.correlation_id}
              retryable={true}
              onRetry={() => void loadFormState()}
              retryLabel={copy.refreshBtn}
              testId="onb-form-mutation-error"
            />
          )}

          {/* Question & Ordered Radio Choices */}
          <fieldset
            className="card stack-sm"
            style={{ margin: 0 }}
            aria-invalid={hasChoiceError}
          >
            <legend
              data-testid="onb-form-question"
              style={{ fontWeight: 700, fontSize: "1rem", padding: "0 4px" }}
            >
              {questionText || copy.choiceGroupHint}
            </legend>
            <p className="text-xs text-muted" style={{ margin: 0 }}>
              {copy.choiceGroupHint}
            </p>

            {hasChoiceError && <p className="s4r6-error">{validationIssues.find(i => i.fieldId === "choice")?.message}</p>}
            <div className="s4r6-list s4r6-options" role="radiogroup" aria-label={questionText || copy.choiceGroupHint}>
              {formRead.choices.map((choice, idx) => {
                const inputId = `onb-choice-${choice.choice_id}`;
                const checked = selectedChoiceId === choice.choice_id;
                return (
                  <label
                    key={choice.choice_id}
                    htmlFor={inputId}
                    className="card-subtle"
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: "10px",
                      minHeight: "44px",
                      cursor: saving || submitting ? "not-allowed" : "pointer",
                      borderColor: checked ? "var(--accent-primary, #0F766E)" : undefined,
                    }}
                  >
                    <input
                      ref={idx === 0 ? firstChoiceRef : undefined}
                      id={inputId}
                      type="radio"
                      name="onb-source-choice"
                      value={choice.choice_id}
                      data-testid={`onb-form-choice-${choice.choice_id}`}
                      checked={checked}
                      disabled={saving || submitting || isOffline}
                      style={{ width: "20px", height: "20px", flexShrink: 0 }}
                      onChange={() => {
                        setSelectedChoiceId(choice.choice_id);
                        if (choice.kind !== "OTHER") {
                          setOtherText("");
                        }
                        setIsDirty(true);
                        setValidationIssues((prev) =>
                          prev.filter((item) => item.fieldId !== "choice"),
                        );
                      }}
                    />
                    <span className="text-sm" style={{ minWidth: 0, overflowWrap: "anywhere" }}>
                      {choice.label}
                    </span>
                  </label>
                );
              })}
            </div>

            {/* Conditional OTHER Free-Text Input (1–120 Unicode scalars) */}
            {isOtherSelected && (
              <div className="stack-xs" style={{ marginTop: "6px" }}>
                <label className="field-label" htmlFor="onb-other-text-field">
                  {copy.otherInputLabel}
                </label>
                <input
                  ref={otherInputRef}
                  id="onb-other-text-field"
                  type="text"
                  className="field-input"
                  data-testid="onb-form-other-input"
                  value={otherText}
                  placeholder={copy.otherInputPlaceholder}
                  disabled={saving || submitting || isOffline}
                  aria-invalid={hasOtherError || otherScalarCount > MAX_OTHER_TEXT_SCALARS}
                  aria-describedby="onb-other-text-counter"
                  onChange={(ev) => {
                    setOtherText(ev.target.value);
                    setIsDirty(true);
                    setValidationIssues((prev) =>
                      prev.filter((item) => item.fieldId !== "other_text"),
                    );
                  }}
                />
                <p
                  id="onb-other-text-counter"
                  className="text-xs text-muted"
                  style={{ margin: 0 }}
                >
                  {otherScalarCount} / {MAX_OTHER_TEXT_SCALARS} {copy.otherCounterHint}
                  {hasOtherError && <span className="s4r6-error">{validationIssues.find(i => i.fieldId === "other_text")?.message}</span>}
                </p>
              </div>
            )}
          </fieldset>

          {/* Frozen Community Rules & Explicit RulesRef Acceptance */}
          <div className="card stack-sm" data-testid="onb-form-rules-box">
            <div className="row-between">
              <strong className="text-sm">{copy.rulesSectionHeading}</strong>
              <span className="mono-id">
                {formLocaleTag}
                {frozenRulesVersion !== null ? ` · RulesRef v${frozenRulesVersion}` : ""}
              </span>
            </div>
            <div
              className="card-subtle text-sm"
              style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}
            >
              {rulesBodyText}
            </div>

            <label
              htmlFor="onb-rules-checkbox-field"
              style={{
                display: "flex",
                alignItems: "flex-start",
                gap: "10px",
                minHeight: "44px",
                paddingTop: "6px",
                cursor: saving || submitting ? "not-allowed" : "pointer",
              }}
            >
              <input
                ref={rulesCheckboxRef}
                id="onb-rules-checkbox-field"
                type="checkbox"
                data-testid="onb-form-rules-checkbox"
                checked={acceptedRules}
                disabled={saving || submitting || isOffline}
                aria-invalid={hasRulesError}
                style={{ width: "22px", height: "22px", flexShrink: 0, marginTop: "2px" }}
                onChange={(ev) => {
                  setAcceptedRules(ev.target.checked);
                  setIsDirty(true);
                  setValidationIssues((prev) =>
                    prev.filter((item) => item.fieldId !== "accepted_rules"),
                  );
                }}
              />
              <span className="stack-xs" style={{ minWidth: 0 }}>
                <span className="text-sm" style={{ fontWeight: 600 }}>
                  {copy.rulesCheckboxLabel}
                  {hasRulesError && <span className="s4r6-error">{validationIssues.find(i => i.fieldId === "accepted_rules")?.message}</span>}
                </span>
                {frozenRulesVersion !== null && (
                  <span className="text-xs text-muted">
                    {copy.rulesCheckboxVersionPrefix} v{frozenRulesVersion}
                  </span>
                )}
              </span>
            </label>
          </div>

          {/* Save Status & Action Controls */}
          <div className="card stack-sm">
            <div className="row-between">
              <StatusBadge
                tone={saveStatusTone}
                icon={saveStatusIcon}
                label={saveStatusLabel}
                testId="onb-form-save-status"
                role="status"
              />
              <code className="mono-id">{submissionId}</code>
            </div>

            <div className="row-wrap">
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="onb-form-save-btn"
                disabled={saving || submitting || isOffline}
                onClick={() => void handleSaveDraft()}
              >
                {saving ? copy.savingBtn : copy.saveBtn}
              </button>
              <button
                type="submit"
                className="btn btn-primary touch-target"
                data-testid="onb-form-submit-btn"
                disabled={saving || submitting || isOffline}
              >
                {submitting ? copy.submittingBtn : copy.submitBtn}
              </button>
            </div>
          </div>
        </form>
      )}
    </section>
  );
}

export default OnboardingFormView;
