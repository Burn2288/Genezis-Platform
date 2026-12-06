import { useState } from "react";
import type { RoleHomeScreenProps } from "../App";
import type { HomeProjectSummary, PermittedAction } from "../api/types";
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

function projectStateMeta(
  state: HomeProjectSummary["state"],
  locale: Locale,
  t: Translations,
): { tone: StatusTone; icon: string; label: string } {
  switch (state) {
    case "ACTIVE":
      return { tone: "ok", icon: "✓", label: t.states.project.ACTIVE };
    case "STAGED":
      return { tone: "info", icon: "i", label: t.states.project.STAGED };
    case "SUSPENDED":
      return { tone: "warn", icon: "!", label: t.states.project.SUSPENDED };
    case "ARCHIVED":
      return { tone: "neutral", icon: "•", label: t.states.project.ARCHIVED };
    case "DISABLED":
      return {
        tone: "danger",
        icon: "×",
        label: locale === "ru" ? "Отключён" : "Disabled",
      };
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

interface ActionDialogState {
  readonly commandId: string;
  readonly resourceId: string | null;
  readonly preflight: GuardedPreflightOutcome | null;
}

/**
 * Moderator Home screen (DEV-25 S6).
 *
 * Security & authority invariants:
 * - Role label ("Moderator") NEVER grants any capability by itself.
 * - All actionable controls derive exclusively from server-returned `permitted_actions`.
 * - Never exposes token custody, owner transfer, or project configuration controls
 *   merely due to the Moderator role label, while honoring any individual server
 *   capability dynamically (zero static deny).
 * - Diagnostics (`CR-10.diagnostics.read.v1`) is independently gated and never assumed.
 * - Never fakes mutation success; guarded preflight & future routes are honest.
 */
export function ModeratorHome({
  onNavigateFeature,
  onNavigateReentry,
  onNavigateSettings,
  onNavigateEntry,
  onNavigateSetup,
  onNavigateTeam,
  onNavigateDiagnostics,
}: RoleHomeScreenProps) {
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
    (home.homeRead !== null
      ? home.hasPermittedAction("CR-10.diagnostics.read.v1")
      : Boolean(home.homeContext?.diagnostics_permitted));

  const handleRefresh = async () => {
    announce(t.a11y.loadingData, "polite");
    await home.refreshHome();
    announce(t.states.ui.ready, "polite");
  };

  const handleLoadDiagnostics = async () => {
    if (!diagnosticsPermitted) {
      announce(t.home.diagnosticsDeniedNotice, "polite");
      return;
    }
    announce(t.a11y.loadingData, "polite");
    const result = await home.loadDiagnostics(home.activeProjectId ?? undefined);
    if (result) {
      announce(
        locale === "ru"
          ? `Диагностика загружена: записей ${result.diagnostic_entries.length}`
          : `Diagnostics loaded: ${result.diagnostic_entries.length} entries`,
        "polite",
      );
    } else {
      announce(t.states.ui.error, "assertive");
    }
  };

  const handlePermittedAction = async (action: PermittedAction) => {
    if (isReadOnlyOffline) {
      announce(t.states.ui.offlineLimited, "assertive");
      return;
    }

    if (action.command_id === "CR-10.diagnostics.read.v1") {
      if (onNavigateDiagnostics) {
        onNavigateDiagnostics();
        return;
      }
      await handleLoadDiagnostics();
      return;
    }

    if (
      action.command_id === "CR-12.team.list.v1" ||
      action.command_id === "CR-12.capability.invite.v1" ||
      action.command_id === "CR-12.capability.revoke.v1"
    ) {
      if (onNavigateTeam) {
        onNavigateTeam();
        return;
      }
      onNavigateFeature("team_management");
      return;
    }

    if (
      action.command_id === "CR-01.project.read.v1" ||
      action.command_id === "CR-01.project.list.v1" ||
      action.command_id === "CR-01.binding.stage.v1" ||
      action.command_id === "CR-01.binding.activate.v1" ||
      action.command_id === "CR-01.binding.rotate.v1"
    ) {
      if (onNavigateSetup) {
        onNavigateSetup();
        return;
      }
      onNavigateFeature("project_setup");
      return;
    }

    if (
      action.command_id === "CR-02.preferences.read.v1" ||
      action.command_id === "CR-02.preferences.update.v1"
    ) {
      onNavigateSettings();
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

  const queueCapabilities: ReadonlyArray<{
    readonly commandId: string;
    readonly label: string;
    readonly testId: string;
  }> = [
    {
      commandId: "CR-07.request.decide.v1",
      label: t.home.commandLabels["CR-07.request.decide.v1"]?.title ?? "CR-07.request.decide.v1",
      testId: "mod-cap-request-decide",
    },
    {
      commandId: "CR-08.restriction.apply.v1",
      label:
        t.home.commandLabels["CR-08.restriction.apply.v1"]?.title ?? "CR-08.restriction.apply.v1",
      testId: "mod-cap-restriction-apply",
    },
    {
      commandId: "CR-08.grant.grant.v1",
      label: t.home.commandLabels["CR-08.grant.grant.v1"]?.title ?? "CR-08.grant.grant.v1",
      testId: "mod-cap-grant-manage",
    },
    {
      commandId: "CR-11.ticket.list.v1",
      label: t.home.commandLabels["CR-11.ticket.list.v1"]?.title ?? "CR-11.ticket.list.v1",
      testId: "mod-cap-ticket-list",
    },
    {
      commandId: "CR-11.appeal.review.v1",
      label: t.home.commandLabels["CR-11.appeal.review.v1"]?.title ?? "CR-11.appeal.review.v1",
      testId: "mod-cap-appeal-review",
    },
    {
      commandId: "CR-11.ticket.create.v1",
      label: t.home.commandLabels["CR-11.ticket.create.v1"]?.title ?? "CR-11.ticket.create.v1",
      testId: "mod-cap-ticket-create",
    },
  ];

  const activeProject = home.activeProject;
  const projectStateBadge = activeProject
    ? projectStateMeta(activeProject.state, locale, t)
    : null;

  const grantedLabel = locale === "ru" ? "Выдано сервером" : "Granted by server";
  const notGrantedLabel = locale === "ru" ? "Не выдано" : "Not granted";
  const scopeSectionTitle = locale === "ru" ? "Область модерации" : "Moderation Scope";
  const queuesSectionTitle =
    locale === "ru"
      ? "Доступность очередей модерации, апелляций и обращений"
      : "Moderation, Appeals & Support Queue Availability";
  const queuesScopeHint =
    locale === "ru"
      ? "Индикаторы отражают только активные серверные гранты для выбранного проекта. Данные очередей не имитируются локально."
      : "Indicators reflect active server capability grants for the selected scope. Queue items are never fabricated locally.";
  const loadDiagnosticsLabel =
    locale === "ru" ? "Загрузить диагностику" : "Load Diagnostics";
  const dialogFeature = dialogState ? mapCommandToFeature(dialogState.commandId) : null;

  return (
    <section
      className="stack-md"
      data-testid="home-moderator"
      aria-labelledby="moderator-home-heading"
    >
      {/* Role Header & Non-Authoritative Label Notice */}
      <div className="card stack-sm">
        <div className="row-between">
          <div className="row-wrap">
            <StatusBadge
              tone="info"
              icon="i"
              label={t.roles.MODERATOR.title}
              testId="moderator-role-badge"
            />
            {home.viewState === "READY" && <ReadyStateBadge />}
          </div>
          {session.authenticated && (
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="moderator-refresh-btn"
              disabled={home.viewState === "LOADING"}
              onClick={() => void handleRefresh()}
            >
              {t.settings.refreshBtn}
            </button>
          )}
        </div>

        <h1
          id="moderator-home-heading"
          data-route-heading="true"
          style={{ margin: 0, fontSize: "1.25rem" }}
        >
          {t.roles.MODERATOR.title}
        </h1>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {t.roles.MODERATOR.description}
        </p>
        <p
          className="text-muted text-xs"
          data-testid="role-label-only-notice"
          style={{ margin: 0 }}
        >
          {t.home.roleLabelOnlyNotice}
        </p>
      </div>

      {/* Unauthenticated Gate */}
      {!session.authenticated && (
        <div className="card state-panel state-panel--warn stack-sm" data-testid="moderator-unauth">
          <p style={{ margin: 0, fontWeight: 600 }}>{t.errors.UNAUTHENTICATED}</p>
          <div>
            <button
              type="button"
              className="btn btn-primary touch-target"
              data-testid="moderator-signin-btn"
              onClick={onNavigateEntry}
            >
              {t.entry.submitBtn}
            </button>
          </div>
        </div>
      )}

      {/* Consistent UI States */}
      {session.authenticated && home.viewState === "LOADING" && (
        <LoadingState detail={t.a11y.loadingData} />
      )}

      {session.authenticated && home.viewState === "OFFLINE_LIMITED" && (
        <OfflineLimitedBanner
          cachedAt={home.offlineSnapshot?.cachedAt}
          scopeLabel={activeProject?.name ?? home.offlineSnapshot?.name ?? undefined}
          onRetry={() => void handleRefresh()}
        />
      )}

      {session.authenticated && home.viewState === "UNKNOWN" && (
        <UnknownOutcomeBanner
          operationLabel={t.roles.MODERATOR.title}
          correlationId={home.lastCorrelationId}
          onCheckState={() => void handleRefresh()}
        />
      )}

      {session.authenticated && home.viewState === "ERROR" && (
        <ErrorState
          code={home.lastError?.code}
          correlationId={home.lastCorrelationId}
          retryable={home.lastError?.retryable ?? true}
          onRetry={() => void handleRefresh()}
        />
      )}

      {session.authenticated && home.viewState === "EMPTY" && (
        <EmptyState
          title={t.app.noProjectSelected}
          message={t.states.ui.empty}
          actionLabel={t.settings.refreshBtn}
          onAction={() => void handleRefresh()}
        />
      )}

      {/* Scoped Project & Community Context */}
      {session.authenticated &&
        (activeProject || home.homeRead || home.offlineSnapshot) && (
          <section
            className="card stack-sm"
            data-testid="moderator-scope-card"
            aria-labelledby="moderator-scope-heading"
          >
            <div className="row-between">
              <h2 id="moderator-scope-heading" style={{ margin: 0, fontSize: "1.0625rem" }}>
                {scopeSectionTitle}
              </h2>
              {projectStateBadge && (
                <StatusBadge
                  tone={projectStateBadge.tone}
                  icon={projectStateBadge.icon}
                  label={projectStateBadge.label}
                  testId="moderator-project-state"
                />
              )}
            </div>

            <dl className="status-dl">
              {activeProject && (
                <div className="status-dl-row">
                  <dt>{t.app.contextLabel}</dt>
                  <dd>
                    <span>{activeProject.name}</span>{" "}
                    <code className="mono-id">{activeProject.project_id}</code>
                  </dd>
                </div>
              )}

              {(home.homeRead ?? home.offlineSnapshot) && (
                <div className="status-dl-row">
                  <dt>{t.home.communityStatusTitle}</dt>
                  <dd>
                    <span>{(home.homeRead ?? home.offlineSnapshot)?.name}</span>{" "}
                    <code className="mono-id">
                      {(home.homeRead ?? home.offlineSnapshot)?.community_id}
                    </code>
                  </dd>
                </div>
              )}

              {(home.homeRead ?? home.offlineSnapshot) && (
                <div className="status-dl-row">
                  <dt>{t.home.publicationLabel}</dt>
                  <dd>
                    {(home.homeRead ?? home.offlineSnapshot)?.publication_state ===
                    "PUBLISHED" ? (
                      <StatusBadge
                        tone="ok"
                        icon="✓"
                        label={t.states.publication.PUBLISHED}
                        testId="moderator-publication-badge"
                      />
                    ) : (
                      <StatusBadge
                        tone="warn"
                        icon="!"
                        label={t.states.publication.UNCONFIGURED}
                        testId="moderator-publication-badge"
                      />
                    )}
                  </dd>
                </div>
              )}
            </dl>
          </section>
        )}

      {/* Scoped Queue / Appeal / Support Availability Summary */}
      {session.authenticated && home.viewState !== "LOADING" && (
        <section
          className="card stack-sm"
          data-testid="moderator-queue-summary"
          aria-labelledby="moderator-queues-heading"
        >
          <h2 id="moderator-queues-heading" style={{ margin: 0, fontSize: "1.0625rem" }}>
            {queuesSectionTitle}
          </h2>
          <p className="text-muted text-xs" style={{ margin: 0 }}>
            {queuesScopeHint}
          </p>

          <dl className="status-dl">
            {queueCapabilities.map((cap) => {
              const granted = !isReadOnlyOffline && home.hasPermittedAction(cap.commandId);
              return (
                <div key={cap.commandId} className="status-dl-row">
                  <dt>
                    <span>{cap.label}</span>{" "}
                    <code className="mono-id">{cap.commandId}</code>
                  </dt>
                  <dd>
                    <StatusBadge
                      tone={granted ? "ok" : "neutral"}
                      icon={granted ? "✓" : "•"}
                      label={granted ? grantedLabel : notGrantedLabel}
                      testId={cap.testId}
                    />
                  </dd>
                </div>
              );
            })}
          </dl>
        </section>
      )}

      {/* Server-Permitted Actions (Strict Dynamic Projection, Zero Static Deny) */}
      {session.authenticated && (
        <section
          className="card stack-sm"
          aria-labelledby="moderator-actions-heading"
        >
          <div className="row-between">
            <h2 id="moderator-actions-heading" style={{ margin: 0, fontSize: "1.0625rem" }}>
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
            className={home.permittedActions.length > 0 ? "action-grid" : "stack-sm"}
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
      )}

      {/* Independently Gated Diagnostics Panel (CR-10.diagnostics.read.v1) */}
      {session.authenticated && (
        <section
          className="card stack-sm"
          data-testid="diagnostics-panel"
          aria-labelledby="moderator-diagnostics-heading"
        >
          <div className="row-between">
            <h2 id="moderator-diagnostics-heading" style={{ margin: 0, fontSize: "1.0625rem" }}>
              {t.home.diagnosticsTitle}
            </h2>
            <StatusBadge
              tone={diagnosticsPermitted ? "ok" : "neutral"}
              icon={diagnosticsPermitted ? "✓" : "•"}
              label={
                diagnosticsPermitted
                  ? t.home.diagnosticsGrantedNotice
                  : t.home.diagnosticsDeniedNotice
              }
              testId="diagnostics-status-badge"
            />
          </div>

          {!diagnosticsPermitted ? (
            <p className="text-muted text-sm" style={{ margin: 0 }}>
              {t.home.diagnosticsDeniedNotice}
            </p>
          ) : (
            <div className="stack-sm">
              <div className="row-wrap">
                <button
                  type="button"
                  className="btn btn-secondary touch-target"
                  data-testid="diagnostics-load-btn"
                  disabled={home.diagnosticsLoading || isReadOnlyOffline}
                  onClick={() => void handleLoadDiagnostics()}
                >
                  {loadDiagnosticsLabel}
                </button>
              </div>

              {home.diagnosticsLoading && (
                <LoadingState compact testId="diagnostics-loading" />
              )}

              {home.diagnosticsError && (
                <ErrorState
                  code={home.diagnosticsError.code}
                  correlationId={home.diagnosticsError.correlation_id}
                  retryable={home.diagnosticsError.retryable}
                  onRetry={() => void handleLoadDiagnostics()}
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
            </div>
          )}
        </section>
      )}

      {/* Navigation Utilities (Re-entry & Settings) */}
      {session.authenticated && (
        <div className="card row-wrap" data-testid="moderator-utilities">
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="moderator-reentry-btn"
            onClick={onNavigateReentry}
          >
            {t.app.nav.reentry}
          </button>
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="moderator-settings-btn"
            onClick={onNavigateSettings}
          >
            {t.app.nav.settings}
          </button>
        </div>
      )}

      {/* Accessible Dialog for Guarded Preflight & Unmapped Dynamic Capabilities */}
      <SafeDialog
        open={dialogState !== null}
        title={
          dialogState
            ? (t.home.commandLabels[dialogState.commandId]?.title ?? dialogState.commandId)
            : t.dialog.detailsTitle
        }
        description={dialogState?.commandId}
        onClose={() => setDialogState(null)}
        testId="moderator-action-dialog"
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

export default ModeratorHome;
