import { useCallback, useMemo, useState } from "react";
import type { RoleHomeScreenProps } from "../App";
import type { PermittedAction, ProjectListResult, ProjectReadResult } from "../api/types";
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
import { useI18n, type Locale } from "../i18n";
import { DEV26_SHELL_COPY_EN } from "../i18n/en";
import { DEV26_SHELL_COPY_RU } from "../i18n/ru";
import { useHome, type GuardedPreflightOutcome } from "../state/homeContext";

type GuardedCommandId = "CR-09.rule.publish.v1" | "CR-01.binding.rotate.v1";

type OwnerActionDomain = "project_byob" | "team_access" | "rules_forms" | "support_other";

interface PreflightDialogState {
  commandId: GuardedCommandId;
  loading: boolean;
  outcome: GuardedPreflightOutcome | null;
}

interface ProjectReadDialogState {
  open: boolean;
  loading: boolean;
  result: ProjectReadResult | null;
}

interface ProjectListDialogState {
  open: boolean;
  loading: boolean;
  result: ProjectListResult | null;
}

const PROJECT_STATE_FALLBACKS: Record<Locale, Record<string, string>> = {
  ru: {
    STAGED: "Подготавливается",
    ACTIVE: "Активен",
    DISABLED: "Отключён",
    SUSPENDED: "Приостановлен",
    ARCHIVED: "В архиве",
  },
  en: {
    STAGED: "Staged",
    ACTIVE: "Active",
    DISABLED: "Disabled",
    SUSPENDED: "Suspended",
    ARCHIVED: "Archived",
  },
};

const ONBOARDING_FALLBACKS: Record<Locale, Record<string, string>> = {
  ru: {
    NOT_STARTED: "Не начато",
    IN_PROGRESS: "В процессе",
    SUBMITTED: "Отправлено",
    EXPIRED: "Срок истёк",
  },
  en: {
    NOT_STARTED: "Not started",
    IN_PROGRESS: "In progress",
    SUBMITTED: "Submitted",
    EXPIRED: "Expired",
  },
};

const GRANT_FALLBACKS: Record<Locale, Record<string, string>> = {
  ru: {
    NONE: "Нет доступа",
    PENDING: "Ожидает активации",
    GRANTED: "Выдан",
    ACTIVE: "Активен",
    REVOKED: "Отозван",
    EXPIRED: "Срок истёк",
  },
  en: {
    NONE: "No grant",
    PENDING: "Pending activation",
    GRANTED: "Granted",
    ACTIVE: "Active",
    REVOKED: "Revoked",
    EXPIRED: "Expired",
  },
};

function isGuardedCommand(commandId: string): commandId is GuardedCommandId {
  return commandId === "CR-09.rule.publish.v1" || commandId === "CR-01.binding.rotate.v1";
}

function resolveFeatureSlugForCommand(commandId: string): string {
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
    case "CR-08.grant.grant.v1":
      return "team_management";
    case "CR-04.form.publish.v1":
    case "CR-07.request.decide.v1":
      return "onboarding_forms";
    case "CR-08.restriction.apply.v1":
    case "CR-09.rule.publish.v1":
    case "CR-11.ticket.list.v1":
    case "CR-11.ticket.create.v1":
    case "CR-11.appeal.review.v1":
      return "moderation_console";
    default:
      return "default";
  }
}

function classifyOwnerDomain(commandId: string): OwnerActionDomain {
  if (commandId.startsWith("CR-01.")) {
    return "project_byob";
  }
  if (commandId.startsWith("CR-12.") || commandId === "CR-08.grant.grant.v1") {
    return "team_access";
  }
  if (
    commandId.startsWith("CR-09.") ||
    commandId.startsWith("CR-04.") ||
    commandId.startsWith("CR-07.") ||
    commandId === "CR-08.restriction.apply.v1"
  ) {
    return "rules_forms";
  }
  return "support_other";
}

function projectStateTone(state: string | null | undefined): StatusTone {
  switch (state) {
    case "ACTIVE":
      return "ok";
    case "STAGED":
      return "info";
    case "SUSPENDED":
    case "DISABLED":
      return "warn";
    case "ARCHIVED":
      return "neutral";
    default:
      return "neutral";
  }
}

function publicationTone(state: string | null | undefined): StatusTone {
  if (state === "PUBLISHED") {
    return "ok";
  }
  if (state === "UNCONFIGURED") {
    return "warn";
  }
  return "info";
}

function lookupStateLabel(
  dict: Record<string, string>,
  fallback: Record<string, string>,
  value: string | null | undefined,
): string {
  if (!value) {
    return "—";
  }
  return dict[value] ?? fallback[value] ?? value;
}

/**
 * DEV-25 S5: Owner Home Screen (`data-testid="home-owner"`).
 * Strictly capability-driven: every action card and diagnostics access check
 * derives solely from server-returned `permitted_actions`.
 */
export function OwnerHome({
  onNavigateFeature,
  onNavigateReentry,
  onNavigateSettings,
  onNavigateSetup,
  onNavigateTeam,
  onNavigateDiagnostics,
  onNavigateCommunity,
  onNavigateForms,
}: RoleHomeScreenProps) {
  const { locale, t, formatUtcDateTime, translateErrorCode } = useI18n();
  const shellCopy = locale === "ru" ? DEV26_SHELL_COPY_RU : DEV26_SHELL_COPY_EN;
  const home = useHome();
  const { announce } = useLiveAnnouncer();

  const [preflightDialog, setPreflightDialog] = useState<PreflightDialogState | null>(null);
  const [projectReadDialog, setProjectReadDialog] = useState<ProjectReadDialogState>({
    open: false,
    loading: false,
    result: null,
  });
  const [projectListDialog, setProjectListDialog] = useState<ProjectListDialogState>({
    open: false,
    loading: false,
    result: null,
  });

  const diagnosticsPermitted = home.hasPermittedAction("CR-10.diagnostics.read.v1");

  const copy = useMemo(() => {
    if (locale === "ru") {
      return {
        projectSectionTitle: "Контекст активного проекта",
        projectNameLabel: "Проект",
        projectIdLabel: "Идентификатор проекта",
        projectVersionLabel: "Версия проекта",
        projectStateLabel: "Состояние проекта",
        communityLabel: "Сообщество",
        communityIdLabel: "Идентификатор сообщества",
        preflightBadge: "Серверная проверка",
        guardedDialogTitle: "Проверка защищённого действия",
        guardedDialogChecking: "Выполняется проверка серверных полномочий…",
        guardedDeniedDetail:
          "Права проверяются сервером в реальном времени. Если полномочие было отозвано, обновите контекст.",
        guardedScheduledTitle: "Полномочие подтверждено сервером; модуль запланирован",
        guardedScheduledDetail:
          "Мутация не имитируется на клиенте. Управление этим разделом откроется в следующем этапе.",
        openMilestoneBtn: "Подробнее об этапе",
        loadDiagnosticsBtn: "Загрузить диагностику",
        refreshDiagnosticsBtn: "Обновить диагностику",
        diagnosticsStatusGranted: "Разрешено грантом",
        diagnosticsStatusDenied: "Не выдано",
        diagnosticsOfflineNotice:
          "Чтение диагностики требует активного подключения и проверки прав на сервере.",
        diagnosticsEmpty: "Диагностических записей для выбранного контекста пока нет.",
        projectDetailTitle: "Серверная конфигурация проекта",
        projectListTitle: "Доступные проекты",
        projectResourceTitle: "Привязка ресурса",
        resourceIdLabel: "Основной ресурс",
        resourceKindLabel: "Тип ресурса",
        resourceStateLabel: "Состояние ресурса",
        noProjectsFound: "Сервер не вернул доступных проектов.",
        offlineSnapshotTitle: "Сохранённая сводка (только чтение)",
        offlineActionsDisabled:
          "В автономном режиме список активных действий очищен; все изменения заблокированы до возврата сети.",
        domains: {
          project_byob: "Проект и привязка ботов (BYOB)",
          team_access: "Команда и полномочия",
          rules_forms: "Правила, формы и защита",
          support_other: "Поддержка и диагностика",
        } as Record<OwnerActionDomain, string>,
      };
    }
    return {
      projectSectionTitle: "Active Project Context",
      projectNameLabel: "Project",
      projectIdLabel: "Project ID",
      projectVersionLabel: "Project Version",
      projectStateLabel: "Project State",
      communityLabel: "Community",
      communityIdLabel: "Community ID",
      preflightBadge: "Server preflight",
      guardedDialogTitle: "Guarded Action Verification",
      guardedDialogChecking: "Checking live server authority…",
      guardedDeniedDetail:
        "Capabilities are verified live on the server. If access was revoked, reload your current context.",
      guardedScheduledTitle: "Capability verified; module scheduled",
      guardedScheduledDetail:
        "This build never fakes mutation success. Management for this module opens in the planned milestone.",
      openMilestoneBtn: "View milestone details",
      loadDiagnosticsBtn: "Load Diagnostics",
      refreshDiagnosticsBtn: "Refresh Diagnostics",
      diagnosticsStatusGranted: "Grant active",
      diagnosticsStatusDenied: "Not granted",
      diagnosticsOfflineNotice:
        "Diagnostics reads require a live server connection and explicit capability verification.",
      diagnosticsEmpty: "No diagnostic entries are recorded for the active scope.",
      projectDetailTitle: "Authoritative Project Configuration",
      projectListTitle: "Accessible Projects",
      projectResourceTitle: "Resource Setup",
      resourceIdLabel: "Primary Resource",
      resourceKindLabel: "Resource Kind",
      resourceStateLabel: "Resource State",
      noProjectsFound: "The server returned no accessible projects.",
      offlineSnapshotTitle: "Cached Read-Only Summary",
      offlineActionsDisabled:
        "Permitted actions are cleared while offline; all state-changing operations stay disabled until connectivity returns.",
      domains: {
        project_byob: "Project & Bot Bindings (BYOB)",
        team_access: "Team & Capability Governance",
        rules_forms: "Rules, Forms & Protection",
        support_other: "Support & Diagnostics",
      } as Record<OwnerActionDomain, string>,
    };
  }, [locale]);

  const groupedActions = useMemo(() => {
    const groups: Record<OwnerActionDomain, PermittedAction[]> = {
      project_byob: [],
      team_access: [],
      rules_forms: [],
      support_other: [],
    };
    for (const action of home.permittedActions) {
      groups[classifyOwnerDomain(action.command_id)].push(action);
    }
    return groups;
  }, [home.permittedActions]);

  const handleRefresh = useCallback(async () => {
    announce(t.a11y.loadingData, "polite");
    await home.refreshHome();
    announce(t.states.ui.ready, "polite");
  }, [announce, home, t.a11y.loadingData, t.states.ui.ready]);

  const handleLoadDiagnostics = useCallback(async () => {
    if (!diagnosticsPermitted || home.isOffline) {
      return;
    }
    announce(t.a11y.loadingData, "polite");
    const result = await home.loadDiagnostics(home.activeProjectId ?? undefined);
    if (result) {
      announce(`${t.home.diagnosticsTitle}: ${t.states.ui.ready}`, "polite");
    } else {
      announce(`${t.home.diagnosticsTitle}: ${t.states.ui.error}`, "assertive");
    }
  }, [
    announce,
    diagnosticsPermitted,
    home,
    t.a11y.loadingData,
    t.home.diagnosticsTitle,
    t.states.ui.error,
    t.states.ui.ready,
  ]);

  const handleGuardedPreflight = useCallback(
    async (commandId: GuardedCommandId) => {
      setPreflightDialog({ commandId, loading: true, outcome: null });
      announce(copy.guardedDialogChecking, "polite");
      const outcome = await home.preflightGuardedAction(
        commandId,
        home.activeProjectId ?? undefined,
      );
      setPreflightDialog({ commandId, loading: false, outcome });
      announce(
        translateErrorCode(outcome.code),
        outcome.forbidden ? "assertive" : "polite",
      );
    },
    [announce, copy.guardedDialogChecking, home, translateErrorCode],
  );

  const handleOpenProjectDetail = useCallback(async () => {
    const tenantId = home.activeProjectId;
    if (!tenantId) {
      onNavigateFeature("project_setup");
      return;
    }
    setProjectReadDialog({ open: true, loading: true, result: home.projectRead });
    const result = await home.loadProjectDetail(tenantId);
    setProjectReadDialog({ open: true, loading: false, result });
  }, [home, onNavigateFeature]);

  const handleOpenProjectList = useCallback(async () => {
    setProjectListDialog({ open: true, loading: true, result: home.projectList });
    const result = await home.loadProjectList();
    setProjectListDialog({ open: true, loading: false, result });
  }, [home]);

  const handleActionClick = useCallback(
    (action: PermittedAction) => {
      const cmd = action.command_id;
      if (cmd === "CR-09.rule.publish.v1") {
        void handleGuardedPreflight(cmd);
        return;
      }
      if (
        cmd === "CR-01.binding.stage.v1" ||
        cmd === "CR-01.binding.activate.v1" ||
        cmd === "CR-01.binding.rotate.v1" ||
        cmd === "CR-01.binding.transfer.v1" ||
        cmd === "CR-01.binding.disconnect.v1" ||
        cmd === "CR-01.custody.intake.v1" ||
        cmd === "CR-01.resource.register.v1"
      ) {
        if (onNavigateSetup) {
          onNavigateSetup();
          return;
        }
        onNavigateFeature("project_setup");
        return;
      }
      if (
        cmd === "CR-12.team.list.v1" ||
        cmd === "CR-12.capability.invite.v1" ||
        cmd === "CR-12.capability.revoke.v1"
      ) {
        if (onNavigateTeam) {
          onNavigateTeam();
          return;
        }
        onNavigateFeature("team_management");
        return;
      }
      if (cmd === "CR-10.diagnostics.read.v1") {
        if (onNavigateDiagnostics) {
          onNavigateDiagnostics();
          return;
        }
        void handleLoadDiagnostics();
        return;
      }
      if (cmd === "CR-01.project.read.v1") {
        void handleOpenProjectDetail();
        return;
      }
      if (cmd === "CR-01.project.list.v1") {
        void handleOpenProjectList();
        return;
      }
      if (cmd.startsWith("CR-04.")) {
        if (onNavigateForms) {
          onNavigateForms();
          return;
        }
        onNavigateFeature("onboarding_forms");
        return;
      }
      if (cmd === "CR-02.preferences.read.v1" || cmd === "CR-02.preferences.update.v1") {
        onNavigateSettings();
        return;
      }
      onNavigateFeature(resolveFeatureSlugForCommand(cmd));
    },
    [
      handleGuardedPreflight,
      handleLoadDiagnostics,
      handleOpenProjectDetail,
      handleOpenProjectList,
      onNavigateDiagnostics,
      onNavigateFeature,
      onNavigateForms,
      onNavigateSettings,
      onNavigateSetup,
      onNavigateTeam,
    ],
  );

  const renderHeaderCard = (showReadyBadge: boolean) => {
    const project = home.activeProject;
    const projectState = project?.state ?? null;
    const projectStateText = lookupStateLabel(
      t.states.project as Record<string, string>,
      PROJECT_STATE_FALLBACKS[locale],
      projectState,
    );

    return (
      <header
        className="card stack-sm"
        data-testid="owner-project-summary"
        aria-labelledby="owner-home-heading"
      >
        <div className="row-between">
          <div className="stack-xs">
            <h1
              id="owner-home-heading"
              data-route-heading="true"
              tabIndex={-1}
              style={{ margin: 0, fontSize: "1.25rem", lineHeight: 1.3 }}
            >
              {t.roles.OWNER.title}
            </h1>
            <p className="text-muted text-sm" style={{ margin: 0 }}>
              {t.roles.OWNER.description}
            </p>
          </div>
          <div className="row-wrap">
            {projectState && (
              <StatusBadge
                tone={projectStateTone(projectState)}
                label={projectStateText}
                testId="owner-project-state-badge"
              />
            )}
            {showReadyBadge && <ReadyStateBadge />}
          </div>
        </div>

        <p
          className="card-subtle text-xs text-muted"
          data-testid="role-label-notice"
          style={{ margin: 0 }}
        >
          {t.home.roleLabelOnlyNotice}
        </p>

        {project && (
          <dl className="status-dl" aria-label={copy.projectSectionTitle}>
            <div className="status-dl-row">
              <dt>{copy.projectNameLabel}</dt>
              <dd data-testid="owner-project-name">{project.name}</dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.projectIdLabel}</dt>
              <dd>
                <code className="mono-id" data-testid="owner-project-id">
                  {project.project_id}
                </code>
              </dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.projectVersionLabel}</dt>
              <dd data-testid="owner-project-version">v{project.version}</dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.projectStateLabel}</dt>
              <dd>{projectStateText}</dd>
            </div>
          </dl>
        )}

        <div className="row-wrap">
          {onNavigateSetup && (
            <button
              type="button"
              className="btn btn-primary touch-target"
              data-testid="owner-setup-btn"
              onClick={onNavigateSetup}
            >
              {shellCopy.ownerSetupBtn}
            </button>
          )}
          {onNavigateTeam && (
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="owner-team-btn"
              onClick={onNavigateTeam}
            >
              {shellCopy.ownerTeamBtn}
            </button>
          )}
          {onNavigateDiagnostics && (
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="owner-diagnostics-btn"
              onClick={onNavigateDiagnostics}
            >
              {shellCopy.ownerDiagnosticsBtn}
            </button>
          )}
          {onNavigateForms && (
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="owner-forms-btn"
              onClick={onNavigateForms}
            >
              {locale === "ru" ? "Формы онбординга" : "Onboarding Forms"}
            </button>
          )}
          {onNavigateCommunity && (
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="owner-community-btn"
              onClick={onNavigateCommunity}
            >
              {locale === "ru" ? "Сообщество и правила" : "Community & Rules"}
            </button>
          )}
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="owner-refresh-btn"
            disabled={home.viewState === "LOADING"}
            onClick={() => void handleRefresh()}
          >
            {t.settings.refreshBtn}
          </button>
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="owner-reentry-btn"
            onClick={onNavigateReentry}
          >
            {t.app.nav.reentry}
          </button>
          <button
            type="button"
            className="btn btn-ghost touch-target"
            data-testid="owner-settings-btn"
            onClick={onNavigateSettings}
          >
            {t.app.nav.settings}
          </button>
        </div>
      </header>
    );
  };

  if (home.viewState === "LOADING") {
    return (
      <section className="stack-md s3-scope" data-testid="home-owner" aria-labelledby="owner-home-heading">
        {renderHeaderCard(false)}
        <LoadingState detail={t.a11y.loadingData} />
      </section>
    );
  }

  if (home.viewState === "ERROR") {
    return (
      <section className="stack-md s3-scope" data-testid="home-owner" aria-labelledby="owner-home-heading">
        {renderHeaderCard(false)}
        <ErrorState
          code={home.lastError?.code}
          correlationId={home.lastCorrelationId}
          retryable={home.lastError?.retryable ?? true}
          onRetry={() => void handleRefresh()}
        />
      </section>
    );
  }

  if (home.viewState === "UNKNOWN") {
    return (
      <section className="stack-md s3-scope" data-testid="home-owner" aria-labelledby="owner-home-heading">
        {renderHeaderCard(false)}
        <UnknownOutcomeBanner
          correlationId={home.lastCorrelationId}
          onCheckState={() => void handleRefresh()}
        />
      </section>
    );
  }

  if (home.viewState === "OFFLINE_LIMITED") {
    const snap = home.offlineSnapshot;
    const scopeLabel = home.activeProject
      ? `${home.activeProject.name} (${home.activeProject.project_id})`
      : snap?.community_id ?? undefined;

    return (
      <section className="stack-md s3-scope" data-testid="home-owner" aria-labelledby="owner-home-heading">
        {renderHeaderCard(false)}
        <OfflineLimitedBanner
          cachedAt={snap?.cachedAt ?? null}
          scopeLabel={scopeLabel}
          onRetry={() => void handleRefresh()}
        />

        {snap && (
          <section className="card stack-sm" data-testid="owner-offline-summary">
            <h2 style={{ margin: 0, fontSize: "1.05rem" }}>{copy.offlineSnapshotTitle}</h2>
            <dl className="status-dl">
              <div className="status-dl-row">
                <dt>{copy.communityLabel}</dt>
                <dd>{snap.name}</dd>
              </div>
              <div className="status-dl-row">
                <dt>{t.home.publicationLabel}</dt>
                <dd>
                  <StatusBadge
                    tone={publicationTone(snap.publication_state)}
                    label={
                      t.states.publication[snap.publication_state] ?? snap.publication_state
                    }
                  />
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{t.home.rulesVersionLabel}</dt>
                <dd>{snap.rules_version !== null ? `v${snap.rules_version}` : "—"}</dd>
              </div>
              <div className="status-dl-row">
                <dt>{t.home.onboardingLabel}</dt>
                <dd>
                  {lookupStateLabel(
                    t.states.onboarding as Record<string, string>,
                    ONBOARDING_FALLBACKS[locale],
                    snap.onboarding.state,
                  )}
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{t.home.grantLabel}</dt>
                <dd>
                  {lookupStateLabel(
                    t.states.grant as Record<string, string>,
                    GRANT_FALLBACKS[locale],
                    snap.grant.state,
                  )}
                </dd>
              </div>
            </dl>
          </section>
        )}

        <section
          className="card stack-sm"
          data-testid="permitted-actions-list"
          aria-labelledby="owner-offline-actions-heading"
        >
          <h2 id="owner-offline-actions-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
            {t.home.permittedActionsTitle}
          </h2>
          <p className="text-muted text-sm" style={{ margin: 0 }}>
            {copy.offlineActionsDisabled}
          </p>
        </section>

        <section
          className="card stack-sm"
          data-testid="diagnostics-panel"
          aria-labelledby="owner-offline-diag-heading"
        >
          <div className="row-between">
            <h2 id="owner-offline-diag-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
              {t.home.diagnosticsTitle}
            </h2>
            <StatusBadge tone="warn" label={copy.diagnosticsStatusDenied} />
          </div>
          <p className="text-muted text-sm" style={{ margin: 0 }}>
            {copy.diagnosticsOfflineNotice}
          </p>
        </section>
      </section>
    );
  }

  if (home.viewState === "EMPTY" && !home.activeProject && !home.homeRead) {
    return (
      <section className="stack-md s3-scope" data-testid="home-owner" aria-labelledby="owner-home-heading">
        {renderHeaderCard(false)}
        <EmptyState
          title={t.app.noProjectSelected}
          message={t.home.noPermittedActions}
          actionLabel={t.settings.refreshBtn}
          onAction={() => void handleRefresh()}
          actionTestId="owner-empty-refresh-btn"
        />
      </section>
    );
  }

  const community = home.homeRead;
  const domainOrder: readonly OwnerActionDomain[] = [
    "project_byob",
    "team_access",
    "rules_forms",
    "support_other",
  ];

  return (
    <section className="stack-md s3-scope" data-testid="home-owner" aria-labelledby="owner-home-heading">
      {renderHeaderCard(true)}

      {community && (
        <section
          className="card stack-sm"
          data-testid="owner-community-summary"
          aria-labelledby="owner-community-heading"
        >
          <div className="row-between">
            <h2 id="owner-community-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
              {t.home.communityStatusTitle}
            </h2>
            <StatusBadge
              tone={publicationTone(community.publication_state)}
              label={
                t.states.publication[community.publication_state] ?? community.publication_state
              }
              testId="owner-publication-badge"
            />
          </div>

          {community.description && (
            <p className="text-muted text-sm" style={{ margin: 0 }}>
              {community.description}
            </p>
          )}

          <details>
            <summary style={{ minHeight: 44, display: "flex", alignItems: "center", cursor: "pointer", overflowWrap: "anywhere" }}>
              <span>{copy.communityLabel} · <bdi data-testid="owner-community-name">{community.name}</bdi> ▾</span>
            </summary>
            <dl className="status-dl">
              <div className="status-dl-row">
                <dt>{copy.communityIdLabel}</dt>
                <dd>
                  <code className="mono-id">{community.community_id}</code>
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{t.home.rulesVersionLabel}</dt>
                <dd data-testid="owner-rules-version">
                  {community.rules_version !== null ? `v${community.rules_version}` : "—"}
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{t.home.observationLabel}</dt>
                <dd>
                  {t.states.observation[community.observation] ?? community.observation}
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{t.home.observedAtLabel}</dt>
                <dd>{formatUtcDateTime(community.observed_at)}</dd>
              </div>
            </dl>
          </details>

          {community.publication_state === "UNCONFIGURED" && (
            <p
              className="card-subtle text-sm text-muted"
              data-testid="owner-unconfigured-rules-notice"
              style={{ margin: 0 }}
            >
              {t.home.unconfiguredRulesNotice}
            </p>
          )}
        </section>
      )}

      <section
        className="card stack-md"
        data-testid="permitted-actions-list"
        aria-labelledby="owner-actions-heading"
      >
        <div className="row-between">
          <h2 id="owner-actions-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
            {t.home.permittedActionsTitle}
          </h2>
          <StatusBadge
            tone={home.permittedActions.length > 0 ? "info" : "neutral"}
            label={String(home.permittedActions.length)}
            testId="owner-actions-count"
          />
        </div>

        {home.permittedActions.length === 0 ? (
          <EmptyState
            testId="owner-actions-empty"
            message={t.home.noPermittedActions}
          />
        ) : (
          <div className="stack-md">
            {domainOrder.map((domain) => {
              const items = groupedActions[domain];
              if (items.length === 0) {
                return null;
              }
              return (
                <div
                  key={domain}
                  className="stack-sm"
                  data-testid={`owner-domain-${domain}`}
                >
                  <h3 className="text-sm text-muted" style={{ margin: 0 }}>
                    {copy.domains[domain]}
                  </h3>
                  <div className="action-grid">
                    {items.map((action) => {
                      const guarded = isGuardedCommand(action.command_id);
                      return (
                        <ActionCard
                          key={`${action.command_id}:${action.resource_id ?? "tenant"}`}
                          commandId={action.command_id}
                          resourceId={action.resource_id}
                          badgeLabel={guarded ? copy.preflightBadge : undefined}
                          badgeTone={guarded ? "warn" : "info"}
                          buttonLabel={
                            guarded ? t.home.runPreflightBtn : t.home.openActionBtn
                          }
                          onAction={() => handleActionClick(action)}
                        />
                      );
                    })}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </section>

      <section
        className="card stack-sm"
        data-testid="diagnostics-panel"
        aria-labelledby="owner-diagnostics-heading"
      >
        <div className="row-between">
          <h2 id="owner-diagnostics-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
            {t.home.diagnosticsTitle}
          </h2>
          <StatusBadge
            tone={diagnosticsPermitted ? "ok" : "neutral"}
            label={
              diagnosticsPermitted
                ? copy.diagnosticsStatusGranted
                : copy.diagnosticsStatusDenied
            }
            testId="diagnostics-status-badge"
          />
        </div>

        {!diagnosticsPermitted ? (
          <>
            <p
              className="text-muted text-sm"
              data-testid="diagnostics-denied-notice"
              style={{ margin: 0 }}
            >
              {t.home.diagnosticsDeniedNotice}
            </p>
            {home.diagnosticsError && (
              <ErrorState
                testId="diagnostics-error"
                code={home.diagnosticsError.code}
                correlationId={home.diagnosticsError.correlation_id}
                retryable={false}
              />
            )}
          </>
        ) : (
          <div className="stack-sm">
            <p
              className="text-muted text-sm"
              data-testid="diagnostics-granted-notice"
              style={{ margin: 0 }}
            >
              {t.home.diagnosticsGrantedNotice}
            </p>
            <div>
              <button
                type="button"
                className="btn btn-primary touch-target"
                data-testid="diagnostics-load-btn"
                disabled={home.diagnosticsLoading || home.isOffline}
                onClick={() => void handleLoadDiagnostics()}
              >
                {home.diagnostics ? copy.refreshDiagnosticsBtn : copy.loadDiagnosticsBtn}
              </button>
            </div>

            {home.diagnosticsLoading && (
              <LoadingState compact testId="diagnostics-loading" />
            )}

            {home.diagnosticsError && (
              <ErrorState
                testId="diagnostics-error"
                code={home.diagnosticsError.code}
                correlationId={home.diagnosticsError.correlation_id}
                retryable={home.diagnosticsError.retryable}
                onRetry={() => void handleLoadDiagnostics()}
              />
            )}

            {home.diagnostics && !home.diagnosticsLoading && (
              <div className="stack-sm" data-testid="diagnostics-entries">
                <div className="row-wrap">
                  <StatusBadge
                    tone="ok"
                    label={home.diagnostics.status}
                    testId="diagnostics-result-status"
                  />
                </div>
                {home.diagnostics.diagnostic_entries.length === 0 ? (
                  <EmptyState testId="diagnostics-empty" message={copy.diagnosticsEmpty} />
                ) : (
                  <ul
                    className="stack-xs"
                    style={{ listStyle: "none", margin: 0, padding: 0 }}
                  >
                    {home.diagnostics.diagnostic_entries.map((entry) => (
                      <li
                        key={entry.entry_id}
                        className="card-subtle stack-xs"
                        data-testid={`diagnostic-entry-${entry.entry_id}`}
                      >
                        <div className="row-between">
                          <strong className="text-sm">{entry.category}</strong>
                          <StatusBadge tone="info" label={entry.state} />
                        </div>
                        <p className="text-sm" style={{ margin: 0 }}>
                          {entry.safe_summary}
                        </p>
                        <div className="row-between text-xs text-muted">
                          <code className="mono-id">{entry.entry_id}</code>
                          <span>{formatUtcDateTime(entry.recorded_at)}</span>
                        </div>
                      </li>
                    ))}
                  </ul>
                )}
              </div>
            )}
          </div>
        )}
      </section>

      <SafeDialog
        open={preflightDialog !== null}
        title={
          preflightDialog
            ? `${copy.guardedDialogTitle}: ${
                t.home.commandLabels[preflightDialog.commandId]?.title ??
                preflightDialog.commandId
              }`
            : copy.guardedDialogTitle
        }
        onClose={() => setPreflightDialog(null)}
        testId="guarded-action-dialog"
        footer={
          preflightDialog && !preflightDialog.loading && preflightDialog.outcome ? (
            <>
              {preflightDialog.outcome.forbidden ? (
                <button
                  type="button"
                  className="btn btn-secondary touch-target"
                  data-testid="preflight-refresh-btn"
                  onClick={() => {
                    setPreflightDialog(null);
                    void handleRefresh();
                  }}
                >
                  {t.settings.refreshBtn}
                </button>
              ) : preflightDialog.outcome.code !== "UNKNOWN" &&
                preflightDialog.outcome.code !== "NETWORK_OFFLINE" &&
                preflightDialog.outcome.code !== "OFFLINE_LIMITED" ? (
                <button
                  type="button"
                  className="btn btn-primary touch-target"
                  data-testid="preflight-open-milestone-btn"
                  onClick={() => {
                    const slug = resolveFeatureSlugForCommand(preflightDialog.commandId);
                    setPreflightDialog(null);
                    onNavigateFeature(slug);
                  }}
                >
                  {copy.openMilestoneBtn}
                </button>
              ) : null}
              <button
                type="button"
                className="btn btn-secondary touch-target"
                onClick={() => setPreflightDialog(null)}
              >
                {t.dialog.closeLabel}
              </button>
            </>
          ) : undefined
        }
      >
        {preflightDialog?.loading ? (
          <LoadingState compact message={copy.guardedDialogChecking} />
        ) : preflightDialog?.outcome ? (
          <div className="stack-sm">
            <div>
              <code className="mono-id">{preflightDialog.commandId}</code>
            </div>
            {preflightDialog.outcome.forbidden ||
            preflightDialog.outcome.code === "FORBIDDEN" ? (
              <ErrorState
                testId="preflight-error"
                code="FORBIDDEN"
                detail={copy.guardedDeniedDetail}
                correlationId={preflightDialog.outcome.correlationId}
                retryable={false}
              />
            ) : preflightDialog.outcome.code === "UNKNOWN" ? (
              <UnknownOutcomeBanner
                correlationId={preflightDialog.outcome.correlationId}
                onCheckState={() => {
                  setPreflightDialog(null);
                  void handleRefresh();
                }}
              />
            ) : preflightDialog.outcome.code === "NETWORK_OFFLINE" ||
              preflightDialog.outcome.code === "OFFLINE_LIMITED" ? (
              <OfflineLimitedBanner
                onRetry={() => {
                  setPreflightDialog(null);
                  void handleRefresh();
                }}
              />
            ) : (
              <div className="card-subtle stack-xs" data-testid="preflight-outcome-info">
                <div className="row-wrap">
                  <StatusBadge
                    tone="info"
                    label={preflightDialog.outcome.code}
                    testId="preflight-outcome-code"
                  />
                </div>
                <p style={{ margin: 0, fontWeight: 600 }}>{copy.guardedScheduledTitle}</p>
                <p className="text-sm text-muted" style={{ margin: 0 }}>
                  {translateErrorCode(preflightDialog.outcome.code)}
                </p>
                <p className="text-xs text-muted" style={{ margin: 0 }}>
                  {copy.guardedScheduledDetail}
                </p>
                {preflightDialog.outcome.correlationId && (
                  <p className="mono-id" data-testid="preflight-correlation-id" style={{ margin: 0 }}>
                    {t.states.ui.correlationId}: {preflightDialog.outcome.correlationId}
                  </p>
                )}
              </div>
            )}
          </div>
        ) : null}
      </SafeDialog>

      <SafeDialog
        open={projectReadDialog.open}
        title={copy.projectDetailTitle}
        onClose={() => setProjectReadDialog((prev) => ({ ...prev, open: false }))}
        testId="project-detail-dialog"
        footer={
          <>
            <button
              type="button"
              className="btn btn-primary touch-target"
              onClick={() => {
                setProjectReadDialog((prev) => ({ ...prev, open: false }));
                onNavigateFeature("project_setup");
              }}
            >
              {copy.openMilestoneBtn}
            </button>
            <button
              type="button"
              className="btn btn-secondary touch-target"
              onClick={() => setProjectReadDialog((prev) => ({ ...prev, open: false }))}
            >
              {t.dialog.closeLabel}
            </button>
          </>
        }
      >
        {projectReadDialog.loading ? (
          <LoadingState compact />
        ) : projectReadDialog.result ? (
          <div className="stack-sm">
            <dl className="status-dl">
              <div className="status-dl-row">
                <dt>{copy.projectNameLabel}</dt>
                <dd>{projectReadDialog.result.name}</dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.projectIdLabel}</dt>
                <dd>
                  <code className="mono-id">{projectReadDialog.result.project_id}</code>
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.projectVersionLabel}</dt>
                <dd>v{projectReadDialog.result.version}</dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.projectStateLabel}</dt>
                <dd>
                  <StatusBadge
                    tone={projectStateTone(projectReadDialog.result.state)}
                    label={lookupStateLabel(
                      t.states.project as Record<string, string>,
                      PROJECT_STATE_FALLBACKS[locale],
                      projectReadDialog.result.state,
                    )}
                  />
                </dd>
              </div>
            </dl>
            {projectReadDialog.result.resource_setup && (
              <div className="card-subtle stack-xs">
                <h3 className="text-sm" style={{ margin: 0 }}>
                  {copy.projectResourceTitle}
                </h3>
                <dl className="status-dl">
                  <div className="status-dl-row">
                    <dt>{copy.resourceIdLabel}</dt>
                    <dd>
                      <code className="mono-id">
                        {projectReadDialog.result.resource_setup.primary_resource_id}
                      </code>
                    </dd>
                  </div>
                  <div className="status-dl-row">
                    <dt>{copy.resourceKindLabel}</dt>
                    <dd>{projectReadDialog.result.resource_setup.kind}</dd>
                  </div>
                  <div className="status-dl-row">
                    <dt>{copy.resourceStateLabel}</dt>
                    <dd>{projectReadDialog.result.resource_setup.state}</dd>
                  </div>
                </dl>
              </div>
            )}
          </div>
        ) : (
          <ErrorState
            code={home.lastError?.code ?? "FORBIDDEN"}
            correlationId={home.lastCorrelationId}
            retryable={false}
          />
        )}
      </SafeDialog>

      <SafeDialog
        open={projectListDialog.open}
        title={copy.projectListTitle}
        onClose={() => setProjectListDialog((prev) => ({ ...prev, open: false }))}
        testId="project-list-dialog"
        footer={
          <button
            type="button"
            className="btn btn-secondary touch-target"
            onClick={() => setProjectListDialog((prev) => ({ ...prev, open: false }))}
          >
            {t.dialog.closeLabel}
          </button>
        }
      >
        {projectListDialog.loading ? (
          <LoadingState compact />
        ) : projectListDialog.result && projectListDialog.result.items.length > 0 ? (
          <ul className="stack-xs" style={{ listStyle: "none", margin: 0, padding: 0 }}>
            {projectListDialog.result.items.map((item) => (
              <li key={item.project_id} className="card-subtle row-between">
                <div className="stack-xs">
                  <strong className="text-sm">{item.name}</strong>
                  <code className="mono-id">{item.project_id}</code>
                </div>
                <StatusBadge tone="neutral" label={`v${item.version}`} />
              </li>
            ))}
          </ul>
        ) : (
          <EmptyState message={copy.noProjectsFound} />
        )}
      </SafeDialog>
    </section>
  );
}

export default OwnerHome;
