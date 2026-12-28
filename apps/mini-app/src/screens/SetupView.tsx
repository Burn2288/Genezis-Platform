import { ResourceDirectory } from "./ResourceDirectory";
import { ResourceConnectionContext } from "../components/ResourceConnectionContext";
import { useContext, useRef, useCallback, useEffect, useMemo, useState } from "react";
import {
  listBindings,
  readCustodyStatus,
  readResources,
} from "../api/management";
import type {
  BotBindingItem,
  CustodyReceiptStatusItem,
  HomeProjectSummary,
  ManagedResourceItem,
} from "../api/types";
import { useI18n, type Locale } from "../i18n";
import { DEV26_SHELL_COPY_EN } from "../i18n/en";
import { DEV26_SHELL_COPY_RU } from "../i18n/ru";
import { useHome } from "../state/homeContext";
import { EmptyState } from "../components/StateViews";
import { useSession } from "../state/sessionContext";
import { OperatorProjectPanel, ProjectsSetupPanel } from "./ProjectsSetupPanel";
import { ResourcesPanel } from "./ResourcesPanel";
import { CustodyPanel } from "./CustodyPanel";
import { BotBindingPanel } from "./BotBindingPanel";
import { BindingLifecyclePanel } from "./BindingLifecyclePanel";

export type SetupTabId =
  | "links"
  | "projects"
  | "resources"
  | "custody"
  | "binding"
  | "lifecycle";

const operatorButton = {
  minHeight: 48,
  font: "inherit",
  fontWeight: 600,
  border: 0,
  borderRadius: 14,
  cursor: "pointer",
  whiteSpace: "normal",
  background: "var(--bg-surface)",
  color: "var(--ink-primary)",
  padding: "8px 12px",
} as const;

const operatorCopy: Record<
  Locale,
  {
    title: string;
    sections: string;
    tabs: Record<SetupTabId, string>;
    actions: Record<Exclude<SetupTabId, "projects" | "resources" | "links">, string>;
    refreshing: string;
    refresh: string;
  }
> = {
  ru: {
    title: "Настройки проекта",
    sections: "Разделы настроек",
    tabs: {
      links: "Боты и группы",
      projects: "Обзор",
      resources: "Управление ресурсами",
      custody: "Токен бота",
      binding: "Привязка бота",
      lifecycle: "Управление ботом",
    },
    actions: {
      custody: "Способ подключения и сохранённые квитанции",
      binding: "Подготовить или активировать привязку",
      lifecycle: "Заменить токен, перенести или отключить бота",
    },
    refreshing: "Обновляем…",
    refresh: "Обновить данные",
  },
  en: {
    title: "Project settings",
    sections: DEV26_SHELL_COPY_EN.setupTabsLabel,
    tabs: {
      links: "Bots and groups",
      projects: "Overview",
      resources: "Manage resources",
      custody: "Bot token",
      binding: "Bot connection",
      lifecycle: "Manage bot",
    },
    actions: {
      custody: "Submit a token or check if it was saved",
      binding: "Prepare or activate the bot connection",
      lifecycle: "Replace the token, transfer the bot or disconnect it",
    },
    refreshing: "Refreshing…",
    refresh: "Refresh",
  },
};

export interface SetupViewProps {
  readonly onOpenRules?: (botId: string) => void;
  readonly initialTab?: SetupTabId;
  readonly onOpenBootstrap?: () => void;
  readonly onBackHome?: () => void;
  readonly onAuthorityRefresh?: () => Promise<void> | void;
}

/**
 * DEV-26 S9 Unified Project Setup & BYOB Workspace (`/app/setup`).
 *
 * Composes `ProjectsSetupPanel`, `ResourcesPanel`, `CustodyPanel`,
 * `BotBindingPanel`, and `BindingLifecyclePanel` inside accessible tabs,
 * synchronizing authoritative server state across all five panels without
 * ever storing raw tokens, cookies, or proofs in browser storage.
 */
export function SetupView({
  onOpenRules,
  initialTab = "projects",
  onOpenBootstrap,
  onBackHome,
  onAuthorityRefresh,
}: SetupViewProps) {
  const { locale } = useI18n();
  const shellCopy = locale === "ru" ? DEV26_SHELL_COPY_RU : DEV26_SHELL_COPY_EN;
  const home = useHome();
  const session = useSession();
  const operator = session.operatorUI;
  const connection = useContext(ResourceConnectionContext);
  const serial = useRef(0);
  const [directory, setDirectory] = useState<{
    scope: string; resources: readonly ManagedResourceItem[] | null;
    bindings: readonly BotBindingItem[] | null; partial: boolean;
  }>();
  const [currentBot, selectBot] = useState<{scope:string; id:string}>();
  const [fromLinks, returnToLinks] = useState(false);
  const [selectedGroup, selectGroup] = useState<{scope: string; id: string}>();
  const [revision, refresh] = useState(0);

  const [activeTab, setActiveTab] = useState<SetupTabId>(initialTab);
  const [resources, setResources] = useState<readonly ManagedResourceItem[]>(
    [],
  );
  const [receipts, setReceipts] = useState<readonly CustodyReceiptStatusItem[]>(
    [],
  );
  const [bindings, setBindings] = useState<readonly BotBindingItem[]>([]);
  const [syncing, setSyncing] = useState<boolean>(false);

  const tenantId =
    home.activeProjectId ?? home.homeContext?.active_project_id ?? null;
  const communityId =
    home.activeCommunityId ??
    home.activeProject?.community_id ??
    home.homeContext?.active_community_id ??
    "comm-alpha";
  const availableProjects: readonly HomeProjectSummary[] =
    home.homeContext?.projects ?? [];

  const scope = JSON.stringify([session.sessionKey, tenantId, communityId]);
  const ftOwner = operator && tenantId?.startsWith("ft-project-") &&
    home.activeProject?.project_id === tenantId && home.activeProject.community_id === communityId &&
    home.activeProject.state === "ACTIVE" && home.activeProject.presentation_role === "OWNER" &&
    !!session.subjectId && home.homeContext?.subject_id === session.subjectId &&
    !home.lastError && home.viewState === "READY" && !home.isOffline;
  const syncSharedSetupState = useCallback(async () => {
    const request = ++serial.current;
    setDirectory(undefined);
    if (!tenantId) {
      setSyncing(false);
      setResources([]);
      setReceipts([]);
      setBindings([]);
      return;
    }
    setSyncing(true);
    try {
      const [resResult, custResult, bindResult] = await Promise.allSettled([
        readResources(tenantId),
        readCustodyStatus(tenantId),
        listBindings(tenantId),
      ]);
      if (request !== serial.current) return;
      const res = resResult.status === "fulfilled" ? resResult.value.result : null;
      const bots = bindResult.status === "fulfilled" ? bindResult.value.result : null;
      setDirectory({
        scope,
        resources: Array.isArray(res?.items) ? res.items.filter(r => r.community_id === communityId &&
          (r.resource_type === "GROUP" || r.resource_type === "CHANNEL")) : null,
        bindings: Array.isArray(bots?.items) && bots.items.every(b => b.project_id === tenantId &&
          !!b.bot_id && Array.isArray(b.rights)) ? bots.items : null,
        partial: !!(res?.next_cursor || bots?.next_cursor),
      });
      if (resResult.status === "fulfilled") {
        setResources(resResult.value.result.items);
      }
      if (custResult.status === "fulfilled") {
        setReceipts(custResult.value.result.receipts);
      }
      if (bindResult.status === "fulfilled") {
        setBindings(bindResult.value.result.items);
      }
    } finally {
      if (request === serial.current) setSyncing(false);
    }
  }, [tenantId, scope, communityId]);

  useEffect(() => {
    void syncSharedSetupState();
    return () => { serial.current++; };
  }, [syncSharedSetupState]);

  const handleFullRefresh = useCallback(async () => {
    await home.refreshHome();
    await onAuthorityRefresh?.();
    await syncSharedSetupState();
    if (operator) refresh((n) => n + 1);
  }, [home, onAuthorityRefresh, syncSharedSetupState, operator]);

  const handleSelectProject = useCallback(
    (projectId: string) => {
      const matched = availableProjects.find((p) => p.project_id === projectId);
      void home.selectProject(projectId, matched?.community_id);
    },
    [availableProjects, home],
  );

  const preferredResource = useMemo<ManagedResourceItem | null>(() => {
    if (resources.length === 0) {
      return null;
    }
    return (
      resources.find((r) => r.state === "VERIFIED" && r.evidence_id) ??
      resources[0] ??
      null
    );
  }, [resources]);

  const activeBinding = useMemo<BotBindingItem | null>(() => {
    if (bindings.length === 0) {
      return null;
    }
    return (
      bindings.find((b) => b.binding_state === "ACTIVE") ??
      bindings.find((b) => b.binding_state === "STAGED") ??
      bindings[0] ??
      null
    );
  }, [bindings]);

  const tabs: ReadonlyArray<{
    readonly id: SetupTabId;
    readonly label: string;
  }> = [
    { id: "projects", label: shellCopy.tabProjects },
    ...(ftOwner ? [{ id: "links" as const, label: operatorCopy[locale].tabs.links }] : []),
    { id: "resources", label: shellCopy.tabResources },
    { id: "custody", label: shellCopy.tabCustody },
    { id: "binding", label: shellCopy.tabBinding },
    { id: "lifecycle", label: shellCopy.tabLifecycle },
  ];

  const panel = (
    <div
      id={`setup-tabpanel-${activeTab}`}
      role="tabpanel"
      aria-labelledby={operator && activeTab === "links" ? "setup-view-heading" : `setup-tab-${activeTab}`}
      className="stack-md"
    >
      {activeTab === "links" && ftOwner && (
        directory?.scope === scope ? <ResourceDirectory key={scope} {...directory}
          selected={currentBot?.scope === scope ? currentBot.id : undefined}
          select={id => selectBot(id ? {scope,id} : undefined)}
          onOpenRules={onOpenRules} manageGroups={id => {
            returnToLinks(true);
            selectGroup(id ? {scope, id} : undefined);
            setActiveTab("resources");
          }}
          manageBot={connection?.project === tenantId && connection?.community === communityId ? connection.open : undefined}
          connectBot={connection?.project === tenantId && connection?.community === communityId &&
            directory.bindings?.length === 0 && !directory.partial ? connection.open : undefined} />
        : <p role="status">{operatorCopy[locale].refreshing}</p>
      )}
      {activeTab === "projects" &&
        (operator ? (
          home.activeProject && (
            <OperatorProjectPanel
              key={JSON.stringify([tenantId, communityId, revision])}
              project={home.activeProject}
              projects={availableProjects}
              select={handleSelectProject}
            />
          )
        ) : (
          <ProjectsSetupPanel
            activeTenantId={tenantId}
            onSelectProject={handleSelectProject}
            onRefresh={handleFullRefresh}
            onOpenBootstrap={onOpenBootstrap}
          />
        ))}

      {activeTab !== "projects" && !tenantId && (
        <EmptyState
          title={shellCopy.setupTitle}
          message={shellCopy.setupNoProject}
          actionLabel={shellCopy.tabProjects}
          actionTestId="setup-goto-projects-btn"
          onAction={() => setActiveTab("projects")}
        />
      )}

      {activeTab === "resources" && tenantId && (
        <ResourcesPanel
          selectedId={ftOwner && selectedGroup?.scope === scope ? selectedGroup.id : undefined}
          tenantId={tenantId}
          communityId={communityId}
          onResourcesChanged={handleFullRefresh}
        />
      )}

      {activeTab === "custody" && tenantId && (
        <CustodyPanel
          key={session.runtimeEnvironment ?? "unknown"}
          openConnection={ftOwner && connection?.project === tenantId && connection?.community === communityId
            ? connection.open : undefined}
          tenantId={tenantId}
          resourceId={preferredResource?.resource_id ?? null}
          controlEvidenceId={preferredResource?.evidence_id ?? null}
          bindingId={activeBinding?.binding_id ?? null}
          expectedBindingVersion={activeBinding?.version ?? 1}
          expectedCredentialEpoch={
            activeBinding ? activeBinding.credential_epoch + 1 : 1
          }
          onReceiptStored={() => {
            void syncSharedSetupState();
          }}
          onAuthorityRefresh={handleFullRefresh}
        />
      )}

      {activeTab === "binding" && tenantId && (
        <BotBindingPanel
          tenantId={tenantId}
          receipts={receipts}
          resources={resources}
          onBindingChanged={handleFullRefresh}
        />
      )}

      {activeTab === "lifecycle" && tenantId && (
        <BindingLifecyclePanel
          tenantId={tenantId}
          bindings={bindings}
          receipts={receipts}
          availableProjects={availableProjects}
          onLifecycleChanged={handleFullRefresh}
        />
      )}
    </div>
  );

  if (operator) {
    const project = home.activeProject;
    const copy = operatorCopy[locale];
    const showLinks = activeTab === "links";
    const navigation = (
        <div
          className="setup-tabs"
          role={showLinks ? "group" : "tablist"}
          aria-label={copy.sections}
          data-testid="setup-tabs"
        >
          {tabs.filter(({id}) => !showLinks || id !== "links").map(({ id }) => {
            const selected = activeTab === id;
            return (
              <button
                key={id}
                type="button"
                role={showLinks ? undefined : "tab"}
                id={`setup-tab-${id}`}
                aria-selected={showLinks ? undefined : selected}
                aria-controls={selected ? `setup-tabpanel-${id}` : undefined}
                className="setup-tab"
                data-testid={`setup-tab-${id}`}
                style={{
                  ...operatorButton,
                  background: selected
                    ? "var(--r3-accent, #c6aaff)"
                    : "var(--bg-surface)",
                  color: selected ? "#101116" : "var(--ink-primary)",
                }}
                onClick={() => { returnToLinks(showLinks); selectGroup(undefined); setActiveTab(id); }}
              >
                <span>{copy.tabs[id]}</span>
                {showLinks && (id === "custody" || id === "binding" || id === "lifecycle") &&
                  <small className="r6-meta">{copy.actions[id]}</small>}
              </button>
            );
          })}
        </div>
    );
    return (
      <section
        className="stack-md s3-scope s3-settings"
        data-resource-directory={showLinks && currentBot?.scope !== scope ? "true" : undefined}
        data-r4-level={fromLinks && !showLinks ? "group" : undefined}
        data-testid="setup-view"
        data-s3-surface=""
        aria-labelledby="setup-view-heading"
      >
        <div className="s3-setup-title">
          {fromLinks && !showLinks && <button type="button" data-r4-back className="r4-back"
            aria-label={currentBot?.scope === scope ? (locale === "ru" ? "К боту" : "Back to bot") : copy.tabs.links}
            onClick={() => { returnToLinks(false); selectGroup(undefined); setActiveTab("links"); }}>←</button>}
          <h1 id="setup-view-heading" data-route-heading="true" tabIndex={-1}>
            {showLinks ? copy.tabs.links : copy.title}
          </h1>
        </div>
        {project && !showLinks && activeTab !== "projects" && <strong>{project.name}</strong>}
        {panel}
        {!(showLinks && currentBot?.scope === scope) && <details className="r4-card" key={activeTab}>
          <summary style={{ minHeight: 44, cursor: "pointer", fontWeight: 600 }}>
            {locale === "ru" ? "Другие настройки" : "Other settings"}
          </summary>
          {project && showLinks && <p>{project.name}</p>}
          {navigation}
        </details>}
        <button
          className="r4-secondary"
          type="button"
          data-testid="setup-refresh-btn"
          disabled={syncing}
          onClick={() => void handleFullRefresh()}
        >
          {syncing ? copy.refreshing : copy.refresh}
        </button>
        {onBackHome && !fromLinks && (
          <button
            style={operatorButton}
            type="button"
            data-testid="setup-back-home-btn"
            onClick={onBackHome}
          >
            {shellCopy.setupBackHome}
          </button>
        )}
      </section>
    );
  }

  return (
    <section
      className="stack-md"
      data-testid="setup-view"
      data-s3-surface=""
      aria-labelledby="setup-view-heading"
    >
      <header className="card stack-sm">
        <div className="row-between">
          <div className="stack-xs">
            <h1
              id="setup-view-heading"
              data-route-heading="true"
              tabIndex={-1}
              style={{ margin: 0, fontSize: "1.25rem" }}
            >
              {shellCopy.setupTitle}
            </h1>
            <p className="text-muted text-sm" style={{ margin: 0 }}>
              {shellCopy.setupSubtitle}
            </p>
          </div>
          <div className="row-wrap">
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="setup-refresh-btn"
              disabled={syncing}
              onClick={() => void handleFullRefresh()}
            >
              {shellCopy.setupRefreshAll}
            </button>
            {onBackHome && (
              <button
                type="button"
                className="btn btn-ghost touch-target"
                data-testid="setup-back-home-btn"
                onClick={onBackHome}
              >
                {shellCopy.setupBackHome}
              </button>
            )}
          </div>
        </div>

        <div
          className="setup-tabs"
          role="tablist"
          aria-label={shellCopy.setupTabsLabel}
          data-testid="setup-tabs"
        >
          {tabs.map((tab) => {
            const selected = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                role="tab"
                id={`setup-tab-${tab.id}`}
                aria-selected={selected}
                aria-controls={`setup-tabpanel-${tab.id}`}
                className="btn btn-nav setup-tab touch-target"
                data-testid={`setup-tab-${tab.id}`}
                onClick={() => setActiveTab(tab.id)}
              >
                {tab.label}
              </button>
            );
          })}
        </div>
      </header>

      {panel}
    </section>
  );
}

export default SetupView;
