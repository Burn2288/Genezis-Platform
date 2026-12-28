import "../components/S4R6.css";
import { OwnRestrictions } from "./OwnRestrictions";
import { useState } from "react";
import type { MemberApplicantHomeProps } from "../App";
import type {
  GrantStateValue,
  ObservationStateValue,
  OnboardingStateValue,
  PermittedAction,
} from "../api/types";
import { ActionCard } from "../components/ActionCard";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import { SafeDialog } from "../components/SafeDialog";
import {
  EmptyState,
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
  ReadyStateBadge,
  UnknownOutcomeBanner,
} from "../components/StateViews";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import { useI18n, type Locale, type Translations } from "../i18n";
import { useHome, type GuardedPreflightOutcome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";

type GuardedCommandId = "CR-09.rule.publish.v1" | "CR-01.binding.rotate.v1";

function isGuardedCommandId(commandId: string): commandId is GuardedCommandId {
  return commandId === "CR-09.rule.publish.v1" || commandId === "CR-01.binding.rotate.v1";
}

function onboardingStateMeta(
  state: OnboardingStateValue,
  locale: Locale,
  t: Translations,
): { tone: StatusTone; icon: string; label: string } {
  switch (state) {
    case "NOT_STARTED":
      return { tone: "neutral", icon: "○", label: t.states.onboarding.NOT_STARTED };
    case "IN_PROGRESS":
      return {
        tone: "info",
        icon: "…",
        label: locale === "ru" ? "В процессе" : "In progress",
      };
    case "SUBMITTED":
      return { tone: "info", icon: "i", label: t.states.onboarding.SUBMITTED };
    case "EXPIRED":
      return {
        tone: "danger",
        icon: "×",
        label: locale === "ru" ? "Срок истёк" : "Expired",
      };
  }
}

function grantStateMeta(
  state: GrantStateValue,
  locale: Locale,
  t: Translations,
): { tone: StatusTone; icon: string; label: string } {
  switch (state) {
    case "NONE":
      return { tone: "neutral", icon: "•", label: t.states.grant.NONE };
    case "PENDING":
      return { tone: "warn", icon: "!", label: t.states.grant.PENDING };
    case "GRANTED":
      return {
        tone: "ok",
        icon: "✓",
        label: locale === "ru" ? "Выдан" : "Granted",
      };
    case "EXPIRED":
      return { tone: "danger", icon: "×", label: t.states.grant.EXPIRED };
    case "REVOKED":
      return { tone: "danger", icon: "×", label: t.states.grant.REVOKED };
  }
}

function observationStateMeta(
  state: ObservationStateValue,
  t: Translations,
): { tone: StatusTone; icon: string; label: string } {
  switch (state) {
    case "PRESENT":
      return { tone: "ok", icon: "✓", label: t.states.observation.PRESENT };
    case "ABSENT":
      return { tone: "warn", icon: "!", label: t.states.observation.ABSENT };
    case "UNKNOWN":
      return { tone: "warn", icon: "?", label: t.states.observation.UNKNOWN };
  }
}

function mapCommandToFeature(commandId: string): string | null {
  switch (commandId) {
    case "CR-01.project.read.v1":
    case "CR-01.project.list.v1":
    case "CR-01.binding.stage.v1":
    case "CR-01.binding.activate.v1":
    case "CR-01.binding.rotate.v1":
      return "project_setup";
    case "CR-12.team.list.v1":
    case "CR-12.capability.invite.v1":
    case "CR-12.capability.revoke.v1":
      return "team_management";
    case "CR-04.form.publish.v1":
    case "CR-07.request.decide.v1":
      return "onboarding_forms";
    case "CR-08.grant.grant.v1":
    case "CR-08.restriction.apply.v1":
    case "CR-09.rule.publish.v1":
    case "CR-11.ticket.list.v1":
    case "CR-11.ticket.create.v1":
    case "CR-11.appeal.review.v1":
      return "moderation_console";
    default:
      return null;
  }
}

interface CommunityProjectionView {
  readonly community_id: string;
  readonly name: string;
  readonly description: string;
  readonly publication_state: "PUBLISHED" | "UNCONFIGURED";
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
  readonly isCachedOffline: boolean;
}

interface ActionDialogState {
  readonly commandId: string;
  readonly resourceId: string | null;
  readonly preflight: GuardedPreflightOutcome | null;
}

/**
 * Member / Applicant / Public Visitor Home screen (DEV-25 S6).
 *
 * Truthfulness & authority invariants:
 * - Renders owner-authored community `name` and `description` verbatim.
 * - Strictly separates `publication_state` (`PUBLISHED` vs `UNCONFIGURED`),
 *   `onboarding.state` (`SUBMITTED` != confirmed membership),
 *   `grant.state` (`GRANTED` != confirmed Telegram membership),
 *   and `observation` (`PRESENT` | `ABSENT` | `UNKNOWN`, where `UNKNOWN` != success),
 *   plus explicit UTC `observed_at` timestamp (or localized `neverObserved`).
 * - Public Visitor & zero-grant Applicant see ZERO private data and ZERO permitted actions.
 * - Renders ONLY server-permitted actions in `permitted-actions-list`, and honest
 *   navigation to `onboarding_forms` or entry without faking submission or membership.
 */
export function MemberApplicantHome({
  mode,
  onNavigateFeature,
  onNavigateReentry,
  onNavigateSettings,
  onNavigateEntry,
  onNavigateCommunity,
  onNavigateOnboarding,
}: MemberApplicantHomeProps) {
  const { locale, t, formatUtcDateTime, translateErrorCode } = useI18n();
  const { announce } = useLiveAnnouncer();
  const session = useSession();
  const home = useHome();

  const [preflightBusyId, setPreflightBusyId] = useState<string | null>(null);
  const [dialogState, setDialogState] = useState<ActionDialogState | null>(null);

  const isReadOnlyOffline = home.isOffline || home.viewState === "OFFLINE_LIMITED";
  const diagnosticsPermitted =
    session.authenticated &&
    !isReadOnlyOffline &&
    home.hasPermittedAction("CR-10.diagnostics.read.v1");
  const rootTestId = mode === "member" ? "home-member" : "home-applicant";

  const roleCopy = !session.authenticated
    ? t.roles.VISITOR
    : mode === "member"
      ? t.roles.MEMBER
      : t.roles.APPLICANT;

  const projection: CommunityProjectionView | null =
    !isReadOnlyOffline && home.homeRead
      ? {
          community_id: home.homeRead.community_id,
          name: home.homeRead.name,
          description: home.homeRead.description,
          publication_state: home.homeRead.publication_state,
          rules_version: home.homeRead.rules_version,
          onboarding: home.homeRead.onboarding,
          grant: home.homeRead.grant,
          observation: home.homeRead.observation,
          observed_at: home.homeRead.observed_at,
          isCachedOffline: false,
        }
      : home.offlineSnapshot
        ? {
            community_id: home.offlineSnapshot.community_id,
            name: home.offlineSnapshot.name,
            description: home.offlineSnapshot.description,
            publication_state: home.offlineSnapshot.publication_state,
            rules_version: home.offlineSnapshot.rules_version,
            onboarding: home.offlineSnapshot.onboarding,
            grant: home.offlineSnapshot.grant,
            observation: home.offlineSnapshot.observation,
            observed_at: home.offlineSnapshot.observed_at,
            isCachedOffline: true,
          }
        : null;

  const publishedRules =
    !isReadOnlyOffline &&
    home.homeRead?.publication_state === "PUBLISHED" &&
    home.homeRead.rules
      ? home.homeRead.rules
      : null;

  const handleRefresh = async () => {
    announce(t.a11y.loadingData, "polite");
    await home.refreshHome();
    announce(t.states.ui.ready, "polite");
  };

  const handlePermittedAction = async (action: PermittedAction) => {
    if (isReadOnlyOffline) {
      announce(t.states.ui.offlineLimited, "assertive");
      return;
    }

    if (
      action.command_id === "CR-02.preferences.read.v1" ||
      action.command_id === "CR-02.preferences.update.v1"
    ) {
      onNavigateSettings();
      return;
    }

    if (action.command_id === "CR-10.diagnostics.read.v1") {
      await home.loadDiagnostics(home.activeProjectId ?? undefined);
      return;
    }

    if (isGuardedCommandId(action.command_id)) {
      setPreflightBusyId(action.command_id);
      try {
        const outcome = await home.preflightGuardedAction(
          action.command_id,
          home.activeProjectId ?? undefined,
        );
        setDialogState({
          commandId: action.command_id,
          resourceId: action.resource_id,
          preflight: outcome,
        });
        announce(translateErrorCode(outcome.code), outcome.forbidden ? "assertive" : "polite");
      } finally {
        setPreflightBusyId(null);
      }
      return;
    }

    const mappedFeature = mapCommandToFeature(action.command_id);
    if (mappedFeature) {
      onNavigateFeature(mappedFeature);
      return;
    }

    setDialogState({
      commandId: action.command_id,
      resourceId: action.resource_id,
      preflight: null,
    });
  };

  const onboardingNote =
    locale === "ru"
      ? "Отправка анкеты (SUBMITTED) не подтверждает фактическое членство в Telegram-чате."
      : "Submitting an onboarding form (SUBMITTED) does not confirm Telegram chat membership.";
  const grantNote =
    locale === "ru"
      ? "Выданный серверный грант (GRANTED) отражает разрешение в платформе и не равен подтверждённому присутствию в Telegram-чате."
      : "A server access grant (GRANTED) reflects platform authorization and does not confirm live Telegram chat membership.";
  const unknownObservationNote =
    locale === "ru"
      ? "Статус UNKNOWN означает отсутствие подтверждённого внешнего наблюдения и не считается успешным вступлением."
      : "UNKNOWN means external chat presence is unconfirmed and must not be treated as confirmed membership.";
  const visitorNotice =
    locale === "ru"
      ? "Публичный режим просмотра без активной сессии. Показываются только открытые сведения сообщества без приватных данных и действий."
      : "Public read-only view without an authenticated session. Only public community information is shown, with zero private data or actions.";
  const rulesTextHeading =
    locale === "ru" ? "Опубликованные правила сообщества" : "Published Community Rules";
  const localeFallbackHint =
    locale === "ru"
      ? "Показана доступная языковая версия правил, заданная владельцем."
      : "Showing the available rules locale published by the community owner.";
  const onboardingModuleBtnLabel =
    locale === "ru" ? "Раздел анкеты вступления" : "Onboarding Forms Section";
  const cachedReadOnlyNote =
    locale === "ru"
      ? "Отображается последняя сохранённая проекция (только чтение)."
      : "Displaying last cached read-only projection.";

  const onboardingBadge = projection
    ? onboardingStateMeta(projection.onboarding.state, locale, t)
    : null;
  const grantBadge = projection ? grantStateMeta(projection.grant.state, locale, t) : null;
  const observationBadge = projection
    ? observationStateMeta(projection.observation, t)
    : null;

  const dialogFeature = dialogState ? mapCommandToFeature(dialogState.commandId) : null;

  return (
    <section data-s4r6=""
      className="stack-md"
      data-testid={rootTestId}
      aria-labelledby="member-applicant-home-heading"
    >
      {/* Role Header Card */}
      <div className="card stack-sm">
        <div className="row-between">
          <div className="row-wrap">
            <StatusBadge
              tone={session.authenticated ? "info" : "neutral"}
              icon={session.authenticated ? "i" : "•"}
              label={roleCopy.title}
              testId="member-role-badge"
            />
            {home.viewState === "READY" && <ReadyStateBadge />}
          </div>
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="member-refresh-btn"
            disabled={home.viewState === "LOADING"}
            onClick={() => void handleRefresh()}
          >
            {t.settings.refreshBtn}
          </button>
        </div>

        <h1
          id="member-applicant-home-heading"
          data-route-heading="true"
          style={{ margin: 0, fontSize: "1.25rem" }}
        >
          {roleCopy.title}
        </h1>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {roleCopy.description}
        </p>
        <p
          className="text-muted text-xs"
          data-testid="role-label-only-notice"
          style={{ margin: 0 }}
        >
          {t.home.roleLabelOnlyNotice}
        </p>
      </div>

      {/* Public Visitor Read-Only Notice */}
      {!session.authenticated && (
        <div
          className="card state-panel stack-sm"
          data-testid="public-visitor-notice"
          role="status"
          aria-live="polite"
        >
          <p className="text-sm" style={{ margin: 0 }}>
            {visitorNotice}
          </p>
          <div>
            <button
              type="button"
              className="btn btn-primary touch-target"
              data-testid="visitor-signin-btn"
              onClick={onNavigateEntry}
            >
              {t.entry.submitBtn}
            </button>
          </div>
        </div>
      )}

      {/* Consistent UI States */}
      {home.viewState === "LOADING" && <LoadingState detail={t.a11y.loadingData} />}

      {home.viewState === "OFFLINE_LIMITED" && (
        <OfflineLimitedBanner
          cachedAt={home.offlineSnapshot?.cachedAt}
          scopeLabel={home.offlineSnapshot?.name ?? home.activeCommunityId ?? undefined}
          onRetry={() => void handleRefresh()}
        />
      )}

      {home.viewState === "UNKNOWN" && (
        <UnknownOutcomeBanner
          operationLabel={roleCopy.title}
          correlationId={home.lastCorrelationId}
          onCheckState={() => void handleRefresh()}
        />
      )}

      {home.viewState === "ERROR" && (
        <ErrorState
          code={home.lastError?.code}
          correlationId={home.lastCorrelationId}
          retryable={home.lastError?.retryable ?? true}
          onRetry={() => void handleRefresh()}
        />
      )}

      {home.viewState === "EMPTY" && !projection && (
        <EmptyState
          title={t.home.communityStatusTitle}
          message={t.states.ui.empty}
          actionLabel={t.settings.refreshBtn}
          onAction={() => void handleRefresh()}
        />
      )}

      {/* Community Status Card (Strict Separation of Publication, Onboarding, Grant & Observation) */}
      {projection && onboardingBadge && grantBadge && observationBadge && (
        <section
          className="card stack-sm"
          data-testid="community-status-card"
          aria-labelledby="community-status-heading"
        >
          <div className="row-between">
            <h2 id="community-status-heading" style={{ margin: 0, fontSize: "1.0625rem" }}>
              {t.home.communityStatusTitle}
            </h2>
            {projection.publication_state === "PUBLISHED" ? (
              <StatusBadge
                tone="ok"
                icon="✓"
                label={t.states.publication.PUBLISHED}
                testId="publication-state-badge"
              />
            ) : (
              <StatusBadge
                tone="warn"
                icon="!"
                label={t.states.publication.UNCONFIGURED}
                testId="publication-state-badge"
              />
            )}
          </div>

          {projection.isCachedOffline && (
            <p className="text-muted text-xs" style={{ margin: 0 }}>
              {cachedReadOnlyNote}
            </p>
          )}

          {/* Verbatim owner-authored name & description */}
          <div className="stack-xs">
            <h3 data-testid="community-name" style={{ margin: 0, fontSize: "1rem" }}>
              {projection.name}
            </h3>
            <p data-testid="community-description" className="text-sm" style={{ margin: 0 }}>
              {projection.description}
            </p>
            <code className="mono-id">{projection.community_id}</code>
          </div>

          {/* Publication / Rules Block */}
          {projection.publication_state === "PUBLISHED" ? (
            <div className="card-subtle stack-xs" data-testid="community-rules-box">
              <div className="row-between">
                <strong className="text-sm">{rulesTextHeading}</strong>
                {projection.rules_version !== null && (
                  <span className="mono-id" data-testid="rules-version-text">
                    {t.home.rulesVersionLabel}: v{projection.rules_version}
                  </span>
                )}
              </div>
              {publishedRules && (
                <>
                  <p
                    data-testid="community-rules-text"
                    className="text-sm"
                    style={{ margin: 0, whiteSpace: "pre-wrap" }}
                  >
                    {publishedRules.rules_text}
                  </p>
                  {publishedRules.locale_fallback && (
                    <p className="text-muted text-xs" style={{ margin: 0 }}>
                      {localeFallbackHint}
                    </p>
                  )}
                </>
              )}
            </div>
          ) : (
            <div
              className="card-subtle state-panel--warn stack-xs"
              data-testid="unconfigured-rules-notice"
              role="status"
            >
              <p className="text-sm" style={{ margin: 0 }}>
                {t.home.unconfiguredRulesNotice}
              </p>
            </div>
          )}

          {/* Separated Status Projections */}
          <dl className="status-dl">
            {/* 1. Onboarding Status */}
            <div className="status-dl-row">
              <dt>
                <div>{t.home.onboardingLabel}</div>
                <div className="text-xs text-muted">{onboardingNote}</div>
                {projection.onboarding.submission_id && (
                  <code className="mono-id">{projection.onboarding.submission_id}</code>
                )}
              </dt>
              <dd>
                <StatusBadge
                  tone={onboardingBadge.tone}
                  icon={onboardingBadge.icon}
                  label={onboardingBadge.label}
                  testId="onboarding-state-badge"
                />
              </dd>
            </div>

            {/* 2. Access Grant Status */}
            <div className="status-dl-row">
              <dt>
                <div>{t.home.grantLabel}</div>
                <div className="text-xs text-muted">{grantNote}</div>
                {projection.grant.version !== null && (
                  <span className="mono-id">v{projection.grant.version}</span>
                )}
              </dt>
              <dd>
                <StatusBadge
                  tone={grantBadge.tone}
                  icon={grantBadge.icon}
                  label={grantBadge.label}
                  testId="grant-state-badge"
                />
              </dd>
            </div>

            {/* 3. Live Telegram Chat Observation */}
            <div className="status-dl-row">
              <dt>
                <div>{t.home.observationLabel}</div>
                {projection.observation === "UNKNOWN" && (
                  <div className="text-xs text-muted" data-testid="observation-unknown-notice">
                    {unknownObservationNote}
                  </div>
                )}
              </dt>
              <dd>
                <StatusBadge
                  tone={observationBadge.tone}
                  icon={observationBadge.icon}
                  label={observationBadge.label}
                  testId="observation-state-badge"
                />
              </dd>
            </div>

            {/* 4. Last Observed At (Explicit UTC or Never Observed) */}
            <div className="status-dl-row">
              <dt>{t.home.observedAtLabel}</dt>
              <dd>
                <span data-testid="observed-at-text">
                  {formatUtcDateTime(projection.observed_at)}
                </span>
              </dd>
            </div>
          </dl>
        </section>
      )}

      {mode === "member" && session.authenticated && session.subjectId &&
        home.viewState === "READY" && !isReadOnlyOffline && !home.lastError &&
        home.activeProjectId && home.activeCommunityId && home.homeRead?.community_id === home.activeCommunityId &&
        <OwnRestrictions key={JSON.stringify([session.subjectId, home.activeProjectId, home.activeCommunityId])}
          locale={locale} subject={session.subjectId} tenant={home.activeProjectId}
          community={home.activeCommunityId} snapshot={"own_restrictions" in home.homeRead
            ? home.homeRead.own_restrictions : undefined} />}

      {/* Server-Permitted Actions (Strictly Server-Driven, Empty for Public Visitor & Offline) */}
      <section className="card stack-sm" aria-labelledby="member-actions-heading">
        <div className="row-between">
          <h2 id="member-actions-heading" style={{ margin: 0, fontSize: "1.0625rem" }}>
            {t.home.permittedActionsTitle}
          </h2>
          <StatusBadge
            tone={home.permittedActions.length > 0 ? "ok" : "neutral"}
            icon={home.permittedActions.length > 0 ? "✓" : "•"}
            label={String(home.permittedActions.length)}
            testId="permitted-actions-count"
          />
        </div>

        <div
          className={home.permittedActions.length > 0 ? "s4r6-list" : "stack-sm"}
          data-testid="permitted-actions-list"
        >
          {home.permittedActions.length === 0 ? (
            <EmptyState
              message={
                isReadOnlyOffline
                  ? t.states.ui.offlineLimited
                  : t.home.noPermittedActions
              }
              testId="permitted-actions-empty"
            />
          ) : (
            home.permittedActions.map((action) => {
              const isPreflight = isGuardedCommandId(action.command_id);
              const isBusy = preflightBusyId === action.command_id;
              return (
                <ActionCard
                  key={`${action.command_id}:${action.resource_id ?? "tenant"}`}
                  commandId={action.command_id}
                  resourceId={action.resource_id}
                  disabled={isReadOnlyOffline || isBusy}
                  disabledReason={
                    isReadOnlyOffline ? t.states.ui.offlineLimited : undefined
                  }
                  buttonLabel={
                    isPreflight ? t.home.runPreflightBtn : t.home.openActionBtn
                  }
                  onAction={() => void handlePermittedAction(action)}
                />
              );
            })
          )}
        </div>
      </section>

      {/* Conditional Diagnostics Panel ONLY when explicitly granted individually */}
      {diagnosticsPermitted && (
        <section
          className="card stack-sm"
          data-testid="diagnostics-panel"
          aria-labelledby="member-diagnostics-heading"
        >
          <div className="row-between">
            <h2 id="member-diagnostics-heading" style={{ margin: 0, fontSize: "1.0625rem" }}>
              {t.home.diagnosticsTitle}
            </h2>
            <StatusBadge
              tone="ok"
              icon="✓"
              label={t.home.diagnosticsGrantedNotice}
              testId="diagnostics-status-badge"
            />
          </div>

          <div className="row-wrap">
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="diagnostics-load-btn"
              disabled={home.diagnosticsLoading || isReadOnlyOffline}
              onClick={() => void home.loadDiagnostics(home.activeProjectId ?? undefined)}
            >
              {locale === "ru" ? "Загрузить диагностику" : "Load Diagnostics"}
            </button>
          </div>

          {home.diagnosticsLoading && <LoadingState compact testId="diagnostics-loading" />}

          {home.diagnosticsError && (
            <ErrorState
              code={home.diagnosticsError.code}
              correlationId={home.diagnosticsError.correlation_id}
              retryable={home.diagnosticsError.retryable}
              onRetry={() => void home.loadDiagnostics(home.activeProjectId ?? undefined)}
              testId="diagnostics-error"
            />
          )}

          {home.diagnostics &&
            (home.diagnostics.diagnostic_entries.length === 0 ? (
              <EmptyState testId="diagnostics-empty" />
            ) : (
              <div className="stack-xs" data-testid="diagnostics-entries">
                {home.diagnostics.diagnostic_entries.map((entry) => (
                  <article key={entry.entry_id} className="card-subtle stack-xs">
                    <div className="row-between">
                      <strong className="text-sm">{entry.category}</strong>
                      <StatusBadge tone="info" icon="i" label={entry.state} />
                    </div>
                    <p className="text-sm" style={{ margin: 0 }}>
                      {entry.safe_summary}
                    </p>
                    <div className="row-between text-xs text-muted">
                      <code className="mono-id">{entry.entry_id}</code>
                      <span>{formatUtcDateTime(entry.recorded_at)}</span>
                    </div>
                  </article>
                ))}
              </div>
            ))}
        </section>
      )}

      {/* Honest Navigation Controls (Never Faking Submission or Membership) */}
      <div className="card row-wrap" data-testid="member-navigation-card">
        {projection?.publication_state === "PUBLISHED" && (
          <button
            type="button"
            className="btn btn-primary touch-target"
            data-testid="open-onboarding-forms-btn"
            disabled={isReadOnlyOffline}
            onClick={() => {
              if (onNavigateOnboarding) {
                onNavigateOnboarding();
                return;
              }
              onNavigateFeature("onboarding_forms");
            }}
          >
            {onboardingModuleBtnLabel}
          </button>
        )}
        {onNavigateCommunity && (
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="member-community-btn"
            onClick={onNavigateCommunity}
          >
            {locale === "ru" ? "Сообщество и правила" : "Community & Rules"}
          </button>
        )}

        {!session.authenticated ? (
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="member-entry-btn"
            onClick={onNavigateEntry}
          >
            {t.entry.submitBtn}
          </button>
        ) : (
          <>
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="member-reentry-btn"
              onClick={onNavigateReentry}
            >
              {t.app.nav.reentry}
            </button>
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="member-settings-btn"
              onClick={onNavigateSettings}
            >
              {t.app.nav.settings}
            </button>
          </>
        )}
      </div>

      {/* Accessible Dialog for Guarded Preflight / Unmapped Dynamic Action */}
      <SafeDialog
        open={dialogState !== null}
        title={
          dialogState
            ? (t.home.commandLabels[dialogState.commandId]?.title ?? dialogState.commandId)
            : t.dialog.detailsTitle
        }
        description={dialogState?.commandId}
        onClose={() => setDialogState(null)}
        testId="member-action-dialog"
        footer={
          <>
            {dialogFeature && dialogState && !dialogState.preflight?.forbidden && (
              <button
                type="button"
                className="btn btn-primary touch-target"
                data-testid="dialog-open-feature-btn"
                onClick={() => {
                  const target = dialogFeature;
                  setDialogState(null);
                  onNavigateFeature(target);
                }}
              >
                {t.home.openActionBtn}
              </button>
            )}
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="dialog-refresh-btn"
              onClick={() => {
                setDialogState(null);
                void handleRefresh();
              }}
            >
              {t.settings.refreshBtn}
            </button>
          </>
        }
      >
        {dialogState?.preflight ? (
          <div className="stack-sm">
            <StatusBadge
              tone={dialogState.preflight.forbidden ? "danger" : "warn"}
              icon={dialogState.preflight.forbidden ? "×" : "!"}
              label={dialogState.preflight.code}
              testId="preflight-outcome-badge"
            />
            <p style={{ margin: 0 }}>{translateErrorCode(dialogState.preflight.code)}</p>
            {dialogState.preflight.correlationId && (
              <p className="mono-id" data-testid="preflight-correlation-id" style={{ margin: 0 }}>
                {t.states.ui.correlationId}: {dialogState.preflight.correlationId}
              </p>
            )}
          </div>
        ) : (
          <div className="stack-sm">
            <p style={{ margin: 0 }}>{t.unavailable.subtitle}</p>
            {dialogState?.resourceId && (
              <code className="mono-id">{dialogState.resourceId}</code>
            )}
          </div>
        )}
      </SafeDialog>
    </section>
  );
}

export default MemberApplicantHome;
