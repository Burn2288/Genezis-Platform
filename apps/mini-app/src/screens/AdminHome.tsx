import { useCallback, useMemo, useState } from "react";
import "../components/S2R6.css";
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
import { useHome, type GuardedPreflightOutcome } from "../state/homeContext";

type GuardedCommandId = "CR-09.rule.publish.v1" | "CR-01.binding.rotate.v1";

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

const REVIEW_PATH_COMMANDS: readonly string[] = [
  "CR-07.request.decide.v1",
  "CR-11.ticket.list.v1",
  "CR-11.appeal.review.v1",
  "CR-11.ticket.create.v1",
  "CR-08.restriction.apply.v1",
];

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
 * DEV-25 S5: Admin Home Screen (`data-testid="home-admin"`).
 * Distinct operational surface for granted project admins:
 * - separates draft/edit visibility from publish authority (`draftVsPublishedNotice`);
 * - surfaces granted review/triage lanes without leaking owner-only controls;
 * - renders strictly server-returned `permitted_actions` and independently gates diagnostics.
 */
export function AdminHome({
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
  const rulePublishPermitted = home.hasPermittedAction("CR-09.rule.publish.v1");
  const formPublishPermitted = home.hasPermittedAction("CR-04.form.publish.v1");

  const activeReviewCommands = useMemo(() => {
    const allowed = new Set(home.permittedActions.map((item) => item.command_id));
    return REVIEW_PATH_COMMANDS.filter((cmd) => allowed.has(cmd));
  }, [home.permittedActions]);

  const copy = useMemo(() => {
    if (locale === "ru") {
      return {
        grantedScopeTitle: "Выданный контекст проекта",
        projectNameLabel: "Проект",
        projectIdLabel: "Идентификатор проекта",
        projectVersionLabel: "Версия проекта",
        projectStateLabel: "Состояние проекта",
        communityLabel: "Сообщество",
        grantedActionsCountLabel: "Активных серверных прав",
        draftSectionTitle: "Черновики и публикация конфигурации",
        rulePublishLabel: "Публикация правил (CR-09.rule.publish.v1)",
        formPublishLabel: "Публикация форм (CR-04.form.publish.v1)",
        publishGranted: "Право публикации выдано",
        publishNotGranted: "Только чтение / без права публикации",
        reviewSectionTitle: "Операционные контуры проверки",
        reviewSectionHint:
          "Показываются только контуры заявок, обращений и апелляций, подтверждённые активными серверными грантами.",
        reviewNoneActive:
          "Для текущего проекта не выдано активных прав рассмотрения заявок или обращений.",
        reviewGrantedTag: "Грант активен",
        actionsSubtitle:
          "Отображаются исключительно команды из серверного списка permitted_actions. Действия владельца без гранта скрыты.",
        preflightBadge: "Серверная проверка",
        guardedDialogTitle: "Проверка защищённого действия",
        guardedDialogChecking: "Выполняется проверка серверных полномочий…",
        guardedDeniedDetail:
          "Полномочие не подтверждено сервером (403 FORBIDDEN). Обновите контекст для синхронизации.",
        guardedScheduledTitle: "Полномочие подтверждено сервером; модуль запланирован",
        guardedScheduledDetail:
          "Мутация не выполняется локально и не имитируется. Раздел будет добавлен в запланированном этапе.",
        openMilestoneBtn: "Подробнее об этапе",
        loadDiagnosticsBtn: "Загрузить диагностику",
        refreshDiagnosticsBtn: "Обновить диагностику",
        diagnosticsStatusGranted: "Разрешено грантом",
        diagnosticsStatusDenied: "Не выдано",
        diagnosticsOfflineNotice:
          "Чтение диагностики недоступно в автономном режиме и требует живой проверки прав на сервере.",
        diagnosticsEmpty: "Диагностические записи для выбранного контекста отсутствуют.",
        projectDetailTitle: "Сведения о проекте",
        projectListTitle: "Доступные проекты",
        projectResourceTitle: "Привязка ресурса",
        resourceIdLabel: "Основной ресурс",
        resourceKindLabel: "Тип ресурса",
        resourceStateLabel: "Состояние ресурса",
        noProjectsFound: "Сервер не вернул доступных проектов.",
        offlineSnapshotTitle: "Кешированная сводка (только чтение)",
        offlineActionsDisabled:
          "Автономный режим: список разрешённых действий очищен, все операции изменения заблокированы.",
      };
    }
    return {
      grantedScopeTitle: "Granted Project Scope",
      projectNameLabel: "Project",
      projectIdLabel: "Project ID",
      projectVersionLabel: "Project Version",
      projectStateLabel: "Project State",
      communityLabel: "Community",
      grantedActionsCountLabel: "Active Server Grants",
      draftSectionTitle: "Draft vs. Published Configuration",
      rulePublishLabel: "Rule publication (CR-09.rule.publish.v1)",
      formPublishLabel: "Form publication (CR-04.form.publish.v1)",
      publishGranted: "Publish authority granted",
      publishNotGranted: "Read-only / publish not granted",
      reviewSectionTitle: "Operational Review Paths",
      reviewSectionHint:
        "Only onboarding decisions, support queues, and appeal paths backed by active server grants are shown.",
      reviewNoneActive:
        "No active request-decision or support-review capabilities are granted in this project scope.",
      reviewGrantedTag: "Grant active",
      actionsSubtitle:
        "Rendered strictly from server-returned permitted_actions. Unpermitted owner-only controls are excluded.",
      preflightBadge: "Server preflight",
      guardedDialogTitle: "Guarded Action Verification",
      guardedDialogChecking: "Checking live server authority…",
      guardedDeniedDetail:
        "Live server authority denied this action (403 FORBIDDEN). Refresh your context to resync capabilities.",
      guardedScheduledTitle: "Capability verified; module scheduled",
      guardedScheduledDetail:
        "This build never fakes mutation success. Management controls open in the planned milestone.",
      openMilestoneBtn: "View milestone details",
      loadDiagnosticsBtn: "Load Diagnostics",
      refreshDiagnosticsBtn: "Refresh Diagnostics",
      diagnosticsStatusGranted: "Grant active",
      diagnosticsStatusDenied: "Not granted",
      diagnosticsOfflineNotice:
        "Diagnostics reads stay disabled offline and require live server capability verification.",
      diagnosticsEmpty: "No diagnostic entries are recorded for this project scope.",
      projectDetailTitle: "Project Details",
      projectListTitle: "Accessible Projects",
      projectResourceTitle: "Resource Setup",
      resourceIdLabel: "Primary Resource",
      resourceKindLabel: "Resource Kind",
      resourceStateLabel: "Resource State",
      noProjectsFound: "The server returned no accessible projects.",
      offlineSnapshotTitle: "Cached Read-Only Summary",
      offlineActionsDisabled:
        "Offline limited mode: permitted actions are cleared and all mutations stay disabled.",
    };
  }, [locale]);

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
        cmd === "CR-01.binding.disconnect.v1"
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
        className="card stack-sm r6-panel"
        data-testid="admin-project-summary"
        aria-labelledby="admin-home-heading"
      >
        <div className="row-between">
          <div className="stack-xs">
            <h1
              id="admin-home-heading"
              data-route-heading="true"
              tabIndex={-1}
              style={{ margin: 0, fontSize: "18px", lineHeight: 1.3 }}
            >
              {t.roles.ADMIN.title}
            </h1>
            <p className="text-muted text-sm" style={{ margin: 0 }}>
              {t.roles.ADMIN.description}
            </p>
          </div>
          <div className="row-wrap">
            {projectState && (
              <StatusBadge
                tone={projectStateTone(projectState)}
                label={projectStateText}
                testId="admin-project-state-badge"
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
          <dl className="status-dl" aria-label={copy.grantedScopeTitle}>
            <div className="status-dl-row">
              <dt>{copy.projectNameLabel}</dt>
              <dd data-testid="admin-project-name">{project.name}</dd>
            </div>
          </dl>)}
        {project && <details>
          <summary>{locale === "ru" ? "Сведения о проекте" : "Project details"}</summary>
          <dl className="status-dl">
            <div className="status-dl-row">
              <dt>{copy.projectIdLabel}</dt>
              <dd>
                <code className="mono-id" data-testid="admin-project-id">
                  {project.project_id}
                </code>
              </dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.projectVersionLabel}</dt>
              <dd data-testid="admin-project-version">v{project.version}</dd>
            </div>
            <div className="status-dl-row">
              <dt>{copy.grantedActionsCountLabel}</dt>
              <dd data-testid="admin-grants-count">{home.permittedActions.length}</dd>
            </div>
          </dl>
        </details>)}

        <div className="row-wrap">
          {onNavigateForms && (
            <button
              type="button"
              className="btn btn-primary touch-target"
              data-testid="admin-forms-btn"
              onClick={onNavigateForms}
            >
              {locale === "ru" ? "Формы онбординга" : "Onboarding Forms"}
            </button>
          )}
          {onNavigateCommunity && (
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="admin-community-btn"
              onClick={onNavigateCommunity}
            >
              {locale === "ru" ? "Сообщество и правила" : "Community & Rules"}
            </button>
          )}
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="admin-refresh-btn"
            disabled={home.viewState === "LOADING"}
            onClick={() => void handleRefresh()}
          >
            {t.settings.refreshBtn}
          </button>
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="admin-reentry-btn"
            onClick={onNavigateReentry}
          >
            {t.app.nav.reentry}
          </button>
          <button
            type="button"
            className="btn btn-ghost touch-target"
            data-testid="admin-settings-btn"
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
      <section className="stack-md r6-stack s6-project-home" data-testid="home-admin" aria-labelledby="admin-home-heading">
        {renderHeaderCard(false)}
        <LoadingState detail={t.a11y.loadingData} />
      </section>
    );
  }

  if (home.viewState === "ERROR") {
    return (
      <section className="stack-md r6-stack s6-project-home" data-testid="home-admin" aria-labelledby="admin-home-heading">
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
      <section className="stack-md r6-stack s6-project-home" data-testid="home-admin" aria-labelledby="admin-home-heading">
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
      <section className="stack-md r6-stack s6-project-home" data-testid="home-admin" aria-labelledby="admin-home-heading">
        {renderHeaderCard(false)}
        <OfflineLimitedBanner
          cachedAt={snap?.cachedAt ?? null}
          scopeLabel={scopeLabel}
          onRetry={() => void handleRefresh()}
        />

        {snap && (
          <section className="card stack-sm" data-testid="admin-offline-summary">
            <h2 style={{ margin: 0, fontSize: "16px" }}>{copy.offlineSnapshotTitle}</h2>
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
          aria-labelledby="admin-offline-actions-heading"
        >
          <h2 id="admin-offline-actions-heading" style={{ margin: 0, fontSize: "16px" }}>
            {t.home.permittedActionsTitle}
          </h2>
          <p className="text-muted text-sm" style={{ margin: 0 }}>
            {copy.offlineActionsDisabled}
          </p>
        </section>

        <section
          className="card stack-sm"
          data-testid="diagnostics-panel"
          aria-labelledby="admin-offline-diag-heading"
        >
          <div className="row-between">
            <h2 id="admin-offline-diag-heading" style={{ margin: 0, fontSize: "16px" }}>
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
      <section className="stack-md r6-stack s6-project-home" data-testid="home-admin" aria-labelledby="admin-home-heading">
        {renderHeaderCard(false)}
        <EmptyState
          title={t.app.noProjectSelected}
          message={t.home.noPermittedActions}
          actionLabel={t.settings.refreshBtn}
          onAction={() => void handleRefresh()}
          actionTestId="admin-empty-refresh-btn"
        />
      </section>
    );
  }

  const community = home.homeRead;

  return (
    <section className="stack-md r6-stack s6-project-home" data-testid="home-admin" aria-labelledby="admin-home-heading">
      {renderHeaderCard(true)}

      <section
        className="card state-panel stack-sm"
        data-testid="draft-vs-published-notice"
        aria-labelledby="admin-draft-publish-heading"
      >
        <div className="row-between">
          <h2 id="admin-draft-publish-heading" style={{ margin: 0, fontSize: "16px" }}>
            {copy.draftSectionTitle}
          </h2>
          {community && (
            <StatusBadge
              tone={publicationTone(community.publication_state)}
              label={
                t.states.publication[community.publication_state] ?? community.publication_state
              }
              testId="admin-publication-badge"
            />
          )}
        </div>

        <p className="text-sm" style={{ margin: 0 }}>
          {t.home.draftVsPublishedNotice}
        </p>

        <dl className="status-dl">
          {community && (
            <div className="status-dl-row">
              <dt>{t.home.rulesVersionLabel}</dt>
              <dd data-testid="admin-rules-version">
                {community.rules_version !== null ? `v${community.rules_version}` : "—"}
              </dd>
            </div>
          )}
          <div className="status-dl-row">
            <dt>{copy.rulePublishLabel}</dt>
            <dd>
              <StatusBadge
                tone={rulePublishPermitted ? "ok" : "neutral"}
                label={rulePublishPermitted ? copy.publishGranted : copy.publishNotGranted}
                testId="admin-rule-publish-status"
              />
            </dd>
          </div>
          <div className="status-dl-row">
            <dt>{copy.formPublishLabel}</dt>
            <dd>
              <StatusBadge
                tone={formPublishPermitted ? "ok" : "neutral"}
                label={formPublishPermitted ? copy.publishGranted : copy.publishNotGranted}
                testId="admin-form-publish-status"
              />
            </dd>
          </div>
        </dl>

        {community?.publication_state === "UNCONFIGURED" && (
          <p
            className="card-subtle text-sm text-muted"
            data-testid="admin-unconfigured-rules-notice"
            style={{ margin: 0 }}
          >
            {t.home.unconfiguredRulesNotice}
          </p>
        )}
      </section>

      <section
        className="card stack-sm"
        data-testid="admin-review-paths"
        aria-labelledby="admin-review-heading"
      >
        <div className="row-between">
          <h2 id="admin-review-heading" style={{ margin: 0, fontSize: "16px" }}>
            {copy.reviewSectionTitle}
          </h2>
          <StatusBadge
            tone={activeReviewCommands.length > 0 ? "info" : "neutral"}
            label={String(activeReviewCommands.length)}
            testId="admin-review-count"
          />
        </div>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.reviewSectionHint}
        </p>

        {activeReviewCommands.length === 0 ? (
          <p className="card-subtle text-sm text-muted" style={{ margin: 0 }}>
            {copy.reviewNoneActive}
          </p>
        ) : (
          <ul className="stack-xs" style={{ listStyle: "none", margin: 0, padding: 0 }}>
            {activeReviewCommands.map((cmd) => {
              const label = t.home.commandLabels[cmd];
              return (
                <li
                  key={cmd}
                  className="card-subtle row-between"
                  data-testid={`admin-review-lane-${cmd}`}
                >
                  <div className="stack-xs">
                    <strong className="text-sm">{label?.title ?? cmd}</strong>
                    <code className="mono-id">{cmd}</code>
                  </div>
                  <StatusBadge tone="ok" label={copy.reviewGrantedTag} />
                </li>
              );
            })}
          </ul>
        )}
      </section>

      <section
        className="card stack-sm"
        data-testid="permitted-actions-list"
        aria-labelledby="admin-actions-heading"
      >
        <div className="row-between">
          <h2 id="admin-actions-heading" style={{ margin: 0, fontSize: "16px" }}>
            {t.home.permittedActionsTitle}
          </h2>
          <StatusBadge
            tone={home.permittedActions.length > 0 ? "info" : "neutral"}
            label={String(home.permittedActions.length)}
            testId="admin-actions-count"
          />
        </div>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.actionsSubtitle}
        </p>

        {home.permittedActions.length === 0 ? (
          <EmptyState
            testId="admin-actions-empty"
            message={t.home.noPermittedActions}
          />
        ) : (
          <div className="action-grid r6-list s6-action-list">
            {home.permittedActions.map((action) => {
              const guarded = isGuardedCommand(action.command_id);
              return (
                <ActionCard
                  key={`${action.command_id}:${action.resource_id ?? "tenant"}`}
                  commandId={action.command_id}
                  resourceId={action.resource_id}
                  badgeLabel={guarded ? copy.preflightBadge : undefined}
                  badgeTone={guarded ? "warn" : "info"}
                  buttonLabel={guarded ? t.home.runPreflightBtn : t.home.openActionBtn}
                  onAction={() => handleActionClick(action)}
                />
              );
            })}
          </div>
        )}
      </section>

      <section
        className="card stack-sm"
        data-testid="diagnostics-panel"
        aria-labelledby="admin-diagnostics-heading"
      >
        <div className="row-between">
          <h2 id="admin-diagnostics-heading" style={{ margin: 0, fontSize: "16px" }}>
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
              <div className="stack-sm r6-list" data-testid="diagnostics-entries">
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

export default AdminHome;
