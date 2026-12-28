import "../components/S4R6.css";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { isApiError } from "../api/client";
import {
  parseFormText,
  readCommunityHome,
  readOnboardingProjection,
  resumeOnboarding,
  startOnboarding,
} from "../api/onboarding";
import type {
  ApiError,
  HomeReadResult,
  OnboardingAttemptResult,
  OnboardingSelfProjection,
  ScopeSelector,
} from "../api/types";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import {
  EmptyState,
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
  UnknownOutcomeBanner,
} from "../components/StateViews";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import { useI18n, type Locale } from "../i18n";
import { useHome } from "../state/homeContext";

export interface OnboardingLandingViewProps {
  readonly communityId: string;
  readonly tenantId?: string | null;
  readonly onStartedOrResumed?: (submissionId: string) => void;
  readonly onBackToHome?: () => void;
}

interface LandingCopy {
  readonly headingFallback: string;
  readonly refreshBtn: string;
  readonly backHomeBtn: string;
  readonly loadingLabel: string;
  readonly unconfiguredTitle: string;
  readonly unconfiguredMessage: string;
  readonly rulesPreviewTitle: string;
  readonly rulesLocaleLabel: string;
  readonly rulesFallbackNotice: string;
  readonly rulesVersionLabel: string;
  readonly headingLabel: string;
  readonly introLabel: string;
  readonly questionLabel: string;
  readonly rulesBodyLabel: string;
  readonly frozenSectionTitle: string;
  readonly stateLabel: string;
  readonly submissionIdLabel: string;
  readonly formVersionLabel: string;
  readonly attemptVersionLabel: string;
  readonly policyRefLabel: string;
  readonly lastActivityLabel: string;
  readonly expiresAtLabel: string;
  readonly submittedAtLabel: string;
  readonly grantStateLabel: string;
  readonly observationLabel: string;
  readonly noGrantYetNotice: string;
  readonly startBtn: string;
  readonly startingBtn: string;
  readonly resumeBtn: string;
  readonly resumingBtn: string;
  readonly restartCurrentBtn: string;
  readonly viewSubmittedBtn: string;
  readonly expiredPolicyReplacedTitle: string;
  readonly expiredPolicyReplacedBody: string;
  readonly expiredTtlTitle: string;
  readonly expiredTtlBody: string;
  readonly submittedTitle: string;
  readonly submittedBody: string;
  readonly inProgressHint: string;
  readonly notStartedHint: string;
  readonly noLocalStorageNotice: string;
  readonly states: Record<string, string>;
  readonly publicationStates: Record<string, string>;
}

const COPY: Record<Locale, LandingCopy> = {
  ru: {
    headingFallback: "Вступление в сообщество",
    refreshBtn: "Обновить",
    backHomeBtn: "К обзору сообщества",
    loadingLabel: "Загрузка правил и статуса вступления…",
    unconfiguredTitle: "Анкета вступления ещё не опубликована",
    unconfiguredMessage:
      "Владелец сообщества ещё не опубликовал правила и форму вступления. Начать заполнение сейчас нельзя.",
    rulesPreviewTitle: "Опубликованные правила сообщества",
    rulesLocaleLabel: "Язык текста",
    rulesFallbackNotice: "Показана основная версия (RU), так как перевод EN не заполнен.",
    rulesVersionLabel: "Версия правил",
    headingLabel: "Заголовок",
    introLabel: "Описание",
    questionLabel: "Вопрос анкеты",
    rulesBodyLabel: "Правила сообщества",
    frozenSectionTitle: "Зафиксированные параметры попытки",
    stateLabel: "Статус вступления",
    submissionIdLabel: "Идентификатор попытки",
    formVersionLabel: "Версия формы",
    attemptVersionLabel: "Версия черновика",
    policyRefLabel: "Политика стартового доступа",
    lastActivityLabel: "Последняя активность",
    expiresAtLabel: "Срок действия черновика",
    submittedAtLabel: "Отправлено",
    grantStateLabel: "Статус доступа (Grant)",
    observationLabel: "Наблюдение в чате",
    noGrantYetNotice:
      "Начало или отправка анкеты не выдаёт доступ автоматически — решение о допуске выносится отдельно.",
    startBtn: "Начать вступление",
    startingBtn: "Создание попытки…",
    resumeBtn: "Продолжить черновик",
    resumingBtn: "Возобновление…",
    restartCurrentBtn: "Начать актуальную версию",
    viewSubmittedBtn: "Открыть статус заявки",
    expiredPolicyReplacedTitle: "Предыдущий черновик истёк: правила сообщества обновлены",
    expiredPolicyReplacedBody:
      "Опубликована обязательная замена правил (POLICY_REPLACED). Запустите новую попытку на актуальной версии формы и правил.",
    expiredTtlTitle: "Срок действия черновика истёк",
    expiredTtlBody:
      "Незавершённый черновик истёк по сроку неактивности. Вы можете начать новую попытку с актуальной версией формы.",
    submittedTitle: "Анкета уже отправлена",
    submittedBody:
      "Ваша заявка зафиксирована сервером и ожидает дальнейшего рассмотрения.",
    inProgressHint:
      "Возобновление открывает сохранённый серверный черновик без изменения его версии и срока действия.",
    notStartedHint:
      "После старта сервер зафиксирует текущую версию формы, правил и политики стартового доступа.",
    noLocalStorageNotice:
      "Ответы и черновики хранятся только на сервере и не записываются в локальное хранилище браузера.",
    states: {
      NOT_STARTED: "Не начато",
      IN_PROGRESS: "Черновик в работе",
      SUBMITTED: "Отправлено",
      EXPIRED: "Истекло",
    },
    publicationStates: {
      PUBLISHED: "Опубликовано",
      UNCONFIGURED: "Не настроено",
    },
  },
  en: {
    headingFallback: "Community Onboarding",
    refreshBtn: "Refresh",
    backHomeBtn: "Back to Community Home",
    loadingLabel: "Loading community rules and onboarding status…",
    unconfiguredTitle: "Onboarding form is not published yet",
    unconfiguredMessage:
      "This community has no published onboarding form or rules yet. Starting onboarding is currently unavailable.",
    rulesPreviewTitle: "Published Community Rules Preview",
    rulesLocaleLabel: "Text locale",
    rulesFallbackNotice: "Showing primary (RU) text because EN translation is not provided.",
    rulesVersionLabel: "Rules Version",
    headingLabel: "Heading",
    introLabel: "Introduction",
    questionLabel: "Onboarding Question",
    rulesBodyLabel: "Community Rules",
    frozenSectionTitle: "Frozen Attempt References & Policy",
    stateLabel: "Onboarding State",
    submissionIdLabel: "Submission ID",
    formVersionLabel: "Form Version",
    attemptVersionLabel: "Draft Version",
    policyRefLabel: "Initial Space Policy",
    lastActivityLabel: "Last Activity",
    expiresAtLabel: "Draft Expires At",
    submittedAtLabel: "Submitted At",
    grantStateLabel: "Access Grant",
    observationLabel: "Chat Observation",
    noGrantYetNotice:
      "Starting or submitting onboarding never grants community access automatically — admission decisions happen separately.",
    startBtn: "Start onboarding",
    startingBtn: "Starting…",
    resumeBtn: "Resume saved draft",
    resumingBtn: "Resuming…",
    restartCurrentBtn: "Start current version",
    viewSubmittedBtn: "View submitted status",
    expiredPolicyReplacedTitle: "Previous draft expired: community rules were replaced",
    expiredPolicyReplacedBody:
      "A mandatory rules update (POLICY_REPLACED) expired your prior draft. Start a new attempt bound to the current published form and rules.",
    expiredTtlTitle: "Saved draft has expired",
    expiredTtlBody:
      "Your unfinished draft expired after its inactivity window. Start a fresh attempt using the current published form version.",
    submittedTitle: "Onboarding already submitted",
    submittedBody:
      "Your submission is recorded on the server and awaits further review.",
    inProgressHint:
      "Resuming opens your server-saved draft without changing its version, entry generation, or expiry timestamp.",
    notStartedHint:
      "Starting freezes the current published form version, rules version, and initial space policy reference on the server.",
    noLocalStorageNotice:
      "Answers and draft progress are persisted strictly on the server — never stored in browser storage.",
    states: {
      NOT_STARTED: "Not started",
      IN_PROGRESS: "Draft in progress",
      SUBMITTED: "Submitted",
      EXPIRED: "Expired",
    },
    publicationStates: {
      PUBLISHED: "Published",
      UNCONFIGURED: "Unconfigured",
    },
  },
};

function onboardingStateTone(state: string): StatusTone {
  switch (state) {
    case "SUBMITTED":
      return "ok";
    case "IN_PROGRESS":
      return "info";
    case "EXPIRED":
      return "warn";
    default:
      return "neutral";
  }
}

/**
 * DEV-27 S5: Onboarding Landing Screen (`ONB-LANDING`, `FC-FORM-START`, `FC-FORM-RESUME`).
 * - Root `data-testid="onb-landing-view"`.
 * - Fetches live `CR-03.home.read.v1` + `CR-04.onboarding.projection.v1` (`view: "SELF"`).
 * - Supports `NOT_STARTED` -> Start, `IN_PROGRESS` -> Resume (without version/expiry bump),
 *   `EXPIRED` (`POLICY_REPLACED` / `TTL_EXPIRED`) -> Start current version, and `SUBMITTED` -> View status.
 * - Zero client-side storage of answers or drafts.
 */
export function OnboardingLandingView({
  communityId,
  tenantId,
  onStartedOrResumed,
  onBackToHome,
}: OnboardingLandingViewProps) {
  const { locale, formatUtcDateTime, translateErrorCode } = useI18n();
  const home = useHome();
  const { announce } = useLiveAnnouncer();
  const copy = COPY[locale];

  const effectiveTenantId = tenantId ?? home.activeProjectId ?? "proj-alpha";
  const scope: ScopeSelector = useMemo(
    () => ({ kind: "TENANT", tenant_id: effectiveTenantId }),
    [effectiveTenantId],
  );

  const [loading, setLoading] = useState<boolean>(true);
  const [loadError, setLoadError] = useState<ApiError | null>(null);
  const [actionError, setActionError] = useState<ApiError | null>(null);
  const [busyAction, setBusyAction] = useState<"start" | "resume" | null>(null);

  const [homeRead, setHomeRead] = useState<HomeReadResult | null>(null);
  const [selfProjection, setSelfProjection] = useState<OnboardingSelfProjection | null>(null);
  const [lastAttempt, setLastAttempt] = useState<OnboardingAttemptResult | null>(null);

  const seqRef = useRef<number>(0);

  const loadLanding = useCallback(async () => {
    if (!communityId) {
      setLoading(false);
      return;
    }
    const seq = ++seqRef.current;
    setLoading(true);
    setLoadError(null);

    try {
      const [homeEnv, projEnv] = await Promise.all([
        readCommunityHome(scope, communityId),
        readOnboardingProjection({
          scope,
          community_id: communityId,
          view: "SELF",
        }).catch(() => null),
      ]);
      if (seq !== seqRef.current) {
        return;
      }
      setHomeRead(homeEnv.result);
      setSelfProjection(projEnv?.result.self ?? null);
    } catch (err: unknown) {
      if (seq !== seqRef.current) {
        return;
      }
      if (isApiError(err)) {
        setLoadError(err);
      } else {
        setLoadError({ code: "UNKNOWN", retryable: true, unknown: true });
      }
    } finally {
      if (seq === seqRef.current) {
        setLoading(false);
      }
    }
  }, [scope, communityId]);

  useEffect(() => {
    setActionError(null);
    setLastAttempt(null);
    void loadLanding();
  }, [loadLanding]);

  const effectiveState =
    lastAttempt?.state ??
    selfProjection?.state ??
    homeRead?.onboarding.state ??
    "NOT_STARTED";

  const activeSubmissionId =
    lastAttempt?.submission_id ??
    selfProjection?.submission_id ??
    homeRead?.onboarding.submission_id ??
    null;

  const parsedRules = useMemo(() => {
    const raw = homeRead?.rules?.rules_text;
    if (!raw) {
      return null;
    }
    return parseFormText(raw);
  }, [homeRead]);

  const handleStart = useCallback(async () => {
    if (!communityId || busyAction !== null) {
      return;
    }
    setBusyAction("start");
    setActionError(null);
    try {
      const env = await startOnboarding({
        scope,
        community_id: communityId,
        expected_version: 1,
      });
      setLastAttempt(env.result);
      announce(`${copy.states[env.result.state] ?? env.result.state}`, "polite");
      onStartedOrResumed?.(env.result.submission_id);
    } catch (err: unknown) {
      const apiErr: ApiError = isApiError(err)
        ? err
        : { code: "UNKNOWN", retryable: false, unknown: true };
      setActionError(apiErr);
      announce(translateErrorCode(apiErr.code), "assertive");
    } finally {
      setBusyAction(null);
    }
  }, [
    communityId,
    busyAction,
    scope,
    announce,
    copy.states,
    onStartedOrResumed,
    translateErrorCode,
  ]);

  const handleResume = useCallback(async () => {
    if (!communityId || busyAction !== null) {
      return;
    }
    setBusyAction("resume");
    setActionError(null);
    try {
      const env = await resumeOnboarding({
        scope,
        community_id: communityId,
        expected_version: selfProjection?.version ?? lastAttempt?.version ?? 1,
      });
      setLastAttempt(env.result);
      announce(`${copy.states[env.result.state] ?? env.result.state}`, "polite");
      if (env.result.state === "EXPIRED") {
        await loadLanding();
        return;
      }
      onStartedOrResumed?.(env.result.submission_id);
    } catch (err: unknown) {
      const apiErr: ApiError = isApiError(err)
        ? err
        : { code: "UNKNOWN", retryable: false, unknown: true };
      setActionError(apiErr);
      announce(translateErrorCode(apiErr.code), "assertive");
    } finally {
      setBusyAction(null);
    }
  }, [
    communityId,
    busyAction,
    scope,
    selfProjection,
    lastAttempt,
    announce,
    copy.states,
    loadLanding,
    onStartedOrResumed,
    translateErrorCode,
  ]);

  if (loading) {
    return (
      <section data-s4r6=""
        className="stack-md"
        data-testid="onb-landing-view"
        aria-labelledby="onb-landing-heading"
      >
        <h1
          id="onb-landing-heading"
          data-route-heading="true"
          tabIndex={-1}
          style={{ margin: 0, fontSize: "1.25rem" }}
        >
          {copy.headingFallback}
        </h1>
        <LoadingState message={copy.loadingLabel} />
      </section>
    );
  }

  if (loadError) {
    return (
      <section data-s4r6=""
        className="stack-md"
        data-testid="onb-landing-view"
        aria-labelledby="onb-landing-heading"
      >
        <h1
          id="onb-landing-heading"
          data-route-heading="true"
          tabIndex={-1}
          style={{ margin: 0, fontSize: "1.25rem" }}
        >
          {copy.headingFallback}
        </h1>
        {loadError.offline || loadError.code === "NETWORK_OFFLINE" ? (
          <OfflineLimitedBanner onRetry={() => void loadLanding()} />
        ) : loadError.unknown || loadError.code === "UNKNOWN" ? (
          <UnknownOutcomeBanner
            correlationId={loadError.correlation_id}
            onCheckState={() => void loadLanding()}
          />
        ) : (
          <ErrorState
            code={loadError.code}
            correlationId={loadError.correlation_id}
            retryable={loadError.retryable}
            onRetry={() => void loadLanding()}
          />
        )}
        {onBackToHome && (
          <div>
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="onb-landing-back-btn"
              onClick={onBackToHome}
            >
              {copy.backHomeBtn}
            </button>
          </div>
        )}
      </section>
    );
  }

  const isPublished = homeRead?.publication_state === "PUBLISHED";
  const isPolicyReplaced = selfProjection?.expiry_reason === "POLICY_REPLACED";
  const frozenFormVersion = lastAttempt?.form_version ?? selfProjection?.form_version ?? null;
  const frozenRulesVersion = selfProjection?.rules_version ?? homeRead?.rules_version ?? null;
  const draftVersion = lastAttempt?.version ?? selfProjection?.version ?? null;
  const lastActivityAt = lastAttempt?.last_activity_at ?? selfProjection?.last_activity_at ?? null;
  const expiresAt = lastAttempt?.expires_at ?? selfProjection?.expires_at ?? null;
  const policyId = lastAttempt?.initial_space_policy_id ?? null;
  const policyRev = lastAttempt?.initial_space_policy_revision ?? null;

  return (
    <section data-s4r6=""
      className="stack-md"
      data-testid="onb-landing-view"
      aria-labelledby="onb-landing-heading"
    >
      <header className="card stack-sm">
        <div className="row-between">
          <div className="stack-xs">
            <h1
              id="onb-landing-heading"
              data-route-heading="true"
              tabIndex={-1}
              style={{ margin: 0, fontSize: "1.25rem", lineHeight: 1.3 }}
            >
              {homeRead?.name ?? copy.headingFallback}
            </h1>
            {homeRead?.description && (
              <p className="text-muted text-sm" style={{ margin: 0 }}>
                {homeRead.description}
              </p>
            )}
          </div>
          <div className="row-wrap">
            {homeRead && (
              <StatusBadge
                tone={isPublished ? "ok" : "warn"}
                label={
                  copy.publicationStates[homeRead.publication_state] ??
                  homeRead.publication_state
                }
                testId="onb-landing-pub-badge"
              />
            )}
            <StatusBadge
              tone={onboardingStateTone(effectiveState)}
              label={copy.states[effectiveState] ?? effectiveState}
              testId="onb-landing-state-badge"
            />
          </div>
        </div>

        <div className="row-wrap">
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="onb-landing-refresh-btn"
            disabled={busyAction !== null}
            onClick={() => void loadLanding()}
          >
            {copy.refreshBtn}
          </button>
          {onBackToHome && (
            <button
              type="button"
              className="btn btn-ghost touch-target"
              data-testid="onb-landing-back-btn"
              onClick={onBackToHome}
            >
              {copy.backHomeBtn}
            </button>
          )}
        </div>
      </header>

      {actionError && (
        actionError.offline || actionError.code === "NETWORK_OFFLINE" ? (
          <OfflineLimitedBanner onRetry={() => void loadLanding()} />
        ) : actionError.unknown || actionError.code === "UNKNOWN" ? (
          <UnknownOutcomeBanner
            correlationId={actionError.correlation_id}
            onCheckState={() => void loadLanding()}
          />
        ) : (
          <ErrorState
            testId="onb-landing-action-error"
            code={actionError.code}
            correlationId={actionError.correlation_id}
            retryable={false}
          />
        )
      )}

      {!isPublished ? (
        <EmptyState
          testId="onb-landing-unconfigured"
          title={copy.unconfiguredTitle}
          message={copy.unconfiguredMessage}
          actionLabel={onBackToHome ? copy.backHomeBtn : undefined}
          onAction={onBackToHome}
        />
      ) : (
        <>
          {effectiveState === "EXPIRED" && (
            <div
              className="card state-panel state-panel--warn stack-xs"
              role="status"
              aria-live="polite"
              data-testid="onb-landing-expired-banner"
            >
              <strong className="text-sm">
                {isPolicyReplaced
                  ? copy.expiredPolicyReplacedTitle
                  : copy.expiredTtlTitle}
              </strong>
              <p className="text-sm text-muted" style={{ margin: 0 }}>
                {isPolicyReplaced
                  ? copy.expiredPolicyReplacedBody
                  : copy.expiredTtlBody}
              </p>
              {selfProjection?.expiry_reason && (
                <div>
                  <StatusBadge
                    tone="warn"
                    label={selfProjection.expiry_reason}
                    testId="onb-landing-expiry-reason"
                  />
                </div>
              )}
            </div>
          )}

          {homeRead?.rules && (
            <section data-s4r6=""
              className="card stack-sm"
              data-testid="onb-landing-rules-preview"
              aria-labelledby="onb-landing-rules-heading"
            >
              <div className="row-between">
                <h2
                  id="onb-landing-rules-heading"
                  style={{ margin: 0, fontSize: "1.05rem" }}
                >
                  {copy.rulesPreviewTitle}
                </h2>
                <div className="row-wrap">
                  <StatusBadge
                    tone="info"
                    label={`${copy.rulesLocaleLabel}: ${homeRead.rules.locale.toUpperCase()}`}
                  />
                  <StatusBadge
                    tone="neutral"
                    label={`${copy.rulesVersionLabel}: v${homeRead.rules.rules_version}`}
                  />
                </div>
              </div>

              {homeRead.rules.locale_fallback && (
                <p className="card-subtle text-xs text-muted" style={{ margin: 0 }}>
                  {copy.rulesFallbackNotice}
                </p>
              )}

              {parsedRules ? (
                <div className="stack-xs">
                  <div className="card-subtle stack-xs">
                    <span className="text-xs text-muted">{copy.headingLabel}</span>
                    <strong className="text-sm">{parsedRules.heading}</strong>
                  </div>
                  <div className="card-subtle stack-xs">
                    <span className="text-xs text-muted">{copy.introLabel}</span>
                    <p className="text-sm" style={{ margin: 0 }}>
                      {parsedRules.intro}
                    </p>
                  </div>
                  <div className="card-subtle stack-xs">
                    <span className="text-xs text-muted">{copy.questionLabel}</span>
                    <p className="text-sm" style={{ margin: 0, fontWeight: 600 }}>
                      {parsedRules.question}
                    </p>
                  </div>
                  <div className="card-subtle stack-xs">
                    <span className="text-xs text-muted">{copy.rulesBodyLabel}</span>
                    <p
                      className="text-sm"
                      style={{ margin: 0, whiteSpace: "pre-line" }}
                    >
                      {parsedRules.rules_body}
                    </p>
                  </div>
                </div>
              ) : (
                <p
                  className="card-subtle text-sm"
                  style={{ margin: 0, whiteSpace: "pre-line" }}
                >
                  {homeRead.rules.rules_text}
                </p>
              )}
            </section>
          )}

          <section data-s4r6=""
            className="card stack-sm"
            data-testid="onb-landing-frozen-refs"
            aria-labelledby="onb-landing-refs-heading"
          >
            <h2 id="onb-landing-refs-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
              {copy.frozenSectionTitle}
            </h2>

            <dl className="status-dl">
              <div className="status-dl-row">
                <dt>{copy.stateLabel}</dt>
                <dd>{copy.states[effectiveState] ?? effectiveState}</dd>
              </div>
              {activeSubmissionId && (
                <div className="status-dl-row">
                  <dt>{copy.submissionIdLabel}</dt>
                  <dd>
                    <details><summary>{locale === "ru" ? "Показать номер" : "Show ID"}</summary>
                      <code className="mono-id">{activeSubmissionId}</code></details>
                  </dd>
                </div>
              )}
              {frozenFormVersion !== null && (
                <div className="status-dl-row">
                  <dt>{copy.formVersionLabel}</dt>
                  <dd>v{frozenFormVersion}</dd>
                </div>
              )}
              {frozenRulesVersion !== null && (
                <div className="status-dl-row">
                  <dt>{copy.rulesVersionLabel}</dt>
                  <dd>v{frozenRulesVersion}</dd>
                </div>
              )}
              {draftVersion !== null && (
                <div className="status-dl-row">
                  <dt>{copy.attemptVersionLabel}</dt>
                  <dd>v{draftVersion}</dd>
                </div>
              )}
              {policyId && policyRev !== null && (
                <div className="status-dl-row">
                  <dt>{copy.policyRefLabel}</dt>
                  <dd>
                    <StatusBadge
                      tone="info"
                      label={`${policyId} · rev ${policyRev}`}
                      testId="onb-landing-policy-badge"
                    />
                  </dd>
                </div>
              )}
              {lastActivityAt && (
                <div className="status-dl-row">
                  <dt>{copy.lastActivityLabel}</dt>
                  <dd>{formatUtcDateTime(lastActivityAt)}</dd>
                </div>
              )}
              {expiresAt && (
                <div className="status-dl-row">
                  <dt>{copy.expiresAtLabel}</dt>
                  <dd>{formatUtcDateTime(expiresAt)}</dd>
                </div>
              )}
              {selfProjection?.submitted_at && (
                <div className="status-dl-row">
                  <dt>{copy.submittedAtLabel}</dt>
                  <dd>{formatUtcDateTime(selfProjection.submitted_at)}</dd>
                </div>
              )}
              <div className="status-dl-row">
                <dt>{copy.grantStateLabel}</dt>
                <dd>{selfProjection?.grant_state ?? homeRead?.grant.state ?? "NONE"}</dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.observationLabel}</dt>
                <dd>
                  {selfProjection?.membership_observation ??
                    homeRead?.observation ??
                    "UNKNOWN"}
                </dd>
              </div>
            </dl>

            <p className="text-xs text-muted" style={{ margin: 0 }}>
              {copy.noGrantYetNotice}
            </p>
            <p className="text-xs text-muted" style={{ margin: 0 }}>
              {copy.noLocalStorageNotice}
            </p>
          </section>

          <section data-s4r6="" className="card stack-sm" data-testid="onb-landing-actions">
            {effectiveState === "NOT_STARTED" && (
              <>
                <p className="text-sm text-muted" style={{ margin: 0 }}>
                  {copy.notStartedHint}
                </p>
                <div className="row-wrap">
                  <button
                    type="button"
                    className="btn btn-primary touch-target"
                    data-testid="onb-landing-start-btn"
                    disabled={busyAction !== null}
                    onClick={() => void handleStart()}
                  >
                    {busyAction === "start" ? copy.startingBtn : copy.startBtn}
                  </button>
                </div>
              </>
            )}

            {effectiveState === "IN_PROGRESS" && (
              <>
                <p className="text-sm text-muted" style={{ margin: 0 }}>
                  {copy.inProgressHint}
                </p>
                <div className="row-wrap">
                  <button
                    type="button"
                    className="btn btn-primary touch-target"
                    data-testid="onb-landing-resume-btn"
                    disabled={busyAction !== null}
                    onClick={() => void handleResume()}
                  >
                    {busyAction === "resume" ? copy.resumingBtn : copy.resumeBtn}
                  </button>
                </div>
              </>
            )}

            {effectiveState === "EXPIRED" && (
              <div className="row-wrap">
                <button
                  type="button"
                  className="btn btn-primary touch-target"
                  data-testid="onb-landing-start-btn"
                  disabled={busyAction !== null}
                  onClick={() => void handleStart()}
                >
                  {busyAction === "start"
                    ? copy.startingBtn
                    : copy.restartCurrentBtn}
                </button>
              </div>
            )}

            {effectiveState === "SUBMITTED" && (
              <>
                <strong className="text-sm">{copy.submittedTitle}</strong>
                <p className="text-sm text-muted" style={{ margin: 0 }}>
                  {copy.submittedBody}
                </p>
                {activeSubmissionId && onStartedOrResumed && (
                  <div className="row-wrap">
                    <button
                      type="button"
                      className="btn btn-primary touch-target"
                      data-testid="onb-landing-view-status-btn"
                      onClick={() => onStartedOrResumed(activeSubmissionId)}
                    >
                      {copy.viewSubmittedBtn}
                    </button>
                  </div>
                )}
              </>
            )}
          </section>
        </>
      )}
    </section>
  );
}

export default OnboardingLandingView;
