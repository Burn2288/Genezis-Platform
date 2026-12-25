/**
 * DEV-26 S2: Server-Backed Projects Setup Panel (`FC-BYOB-VERIFY-OWNER`).
 *
 * - Reads real `CR-01.project.list.v1` and `CR-01.project.read.v1` contracts.
 * - Supports selecting projects, inspecting `STAGED`/`ACTIVE` state and
 *   `resource_setup`, creating new `STAGED` projects (`CR-01.project.create.v1`),
 *   and transitioning to owner bootstrap verification.
 * - Zero `localStorage`, `sessionStorage`, or URL secret writes.
 */
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { callContract, isApiError, newRequestId } from "../api/client";
import { createProject } from "../api/management";
import type {
  ApiError,
  HomeProjectSummary,
  ProjectCreateResult,
  ProjectListItem,
  ProjectListResult,
  ProjectReadResult,
} from "../api/types";
import { EmptyState, ErrorState, LoadingState } from "../components/StateViews";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import { useI18n } from "../i18n";

export interface ProjectsSetupPanelProps {
  readonly activeTenantId: string | null;
  readonly onSelectProject?: (projectId: string) => void;
  readonly onRefresh?: () => Promise<void> | void;
  readonly onOpenBootstrap?: () => void;
}

interface ProjectsCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly refreshBtn: string;
  readonly openBootstrapBtn: string;
  readonly listTitle: string;
  readonly emptyTitle: string;
  readonly emptyMessage: string;
  readonly activeSelectionBadge: string;
  readonly versionPrefix: string;
  readonly detailTitle: string;
  readonly detailLoading: string;
  readonly projectIdLabel: string;
  readonly stateLabel: string;
  readonly resourceSetupTitle: string;
  readonly communityLabel: string;
  readonly primaryResourceLabel: string;
  readonly resourceStateLabel: string;
  readonly resourceKindLabel: string;
  readonly noResourceSetup: string;
  readonly createTitle: string;
  readonly createHint: string;
  readonly createInputLabel: string;
  readonly createInputPlaceholder: string;
  readonly createBtn: string;
  readonly creatingLabel: string;
  readonly createdNotice: string;
  readonly activateInBootstrapBtn: string;
  readonly nameRequiredError: string;
}

const COPY: Record<"ru" | "en", ProjectsCopy> = {
  ru: {
    title: "Проекты и состояние настройки",
    subtitle:
      "Список проектов, в которых ваша учётная запись обладает подтверждёнными сервером правами доступа.",
    refreshBtn: "Обновить список",
    openBootstrapBtn: "Подтверждение владельца (Bootstrap)",
    listTitle: "Доступные проекты",
    emptyTitle: "Проекты не найдены",
    emptyMessage:
      "Для текущей учётной записи пока нет доступных проектов. Создайте проект или пройдите подтверждение владельца.",
    activeSelectionBadge: "Выбран",
    versionPrefix: "v",
    detailTitle: "Карточка проекта (CR-01.project.read.v1)",
    detailLoading: "Загружаем состояние проекта…",
    projectIdLabel: "ID проекта",
    stateLabel: "Состояние",
    resourceSetupTitle: "Первичная привязка сообщества и ресурса",
    communityLabel: "Сообщество",
    primaryResourceLabel: "Основной ресурс",
    resourceStateLabel: "Статус привязки",
    resourceKindLabel: "Тип",
    noResourceSetup: "Первичная настройка ресурса ещё не задана.",
    createTitle: "Создать новый проект (STAGED)",
    createHint:
      "Новый проект создаётся сервером в состоянии STAGED и требует активации первого владельца.",
    createInputLabel: "Название проекта",
    createInputPlaceholder: "Например: Community Hub",
    createBtn: "Создать проект",
    creatingLabel: "Создаём проект…",
    createdNotice: "Проект создан в состоянии STAGED.",
    activateInBootstrapBtn: "Перейти к активации владельца",
    nameRequiredError: "Введите название проекта (от 1 до 120 символов).",
  },
  en: {
    title: "Projects & Setup State",
    subtitle:
      "Server-verified projects where the current account holds active access.",
    refreshBtn: "Refresh List",
    openBootstrapBtn: "Owner Bootstrap",
    listTitle: "Accessible Projects",
    emptyTitle: "No Projects Found",
    emptyMessage:
      "No projects are currently accessible for this account. Create a project or complete owner bootstrap.",
    activeSelectionBadge: "Selected",
    versionPrefix: "v",
    detailTitle: "Project Details (CR-01.project.read.v1)",
    detailLoading: "Loading project details…",
    projectIdLabel: "Project ID",
    stateLabel: "State",
    resourceSetupTitle: "Initial Community & Resource Setup",
    communityLabel: "Community",
    primaryResourceLabel: "Primary Resource",
    resourceStateLabel: "Setup State",
    resourceKindLabel: "Kind",
    noResourceSetup: "No initial resource setup is recorded yet.",
    createTitle: "Create New Project (STAGED)",
    createHint:
      "Creates a server-persisted project in STAGED state pending first-owner activation.",
    createInputLabel: "Project Name",
    createInputPlaceholder: "e.g., Community Hub",
    createBtn: "Create Project",
    creatingLabel: "Creating project…",
    createdNotice: "Project created in STAGED state.",
    activateInBootstrapBtn: "Open Owner Bootstrap",
    nameRequiredError: "Enter a project name (1 to 120 characters).",
  },
};

function normalizeError(err: unknown): ApiError {
  if (isApiError(err)) {
    return err;
  }
  return {
    code: "TEMPORARILY_UNAVAILABLE",
    retryable: true,
  };
}

function projectStateTone(state: string): StatusTone {
  switch (state) {
    case "ACTIVE":
      return "ok";
    case "STAGED":
      return "warn";
    case "DISABLED":
    case "SUSPENDED":
    case "ARCHIVED":
      return "danger";
    default:
      return "neutral";
  }
}

export function ProjectsSetupPanel({
  activeTenantId,
  onSelectProject,
  onRefresh,
  onOpenBootstrap,
}: ProjectsSetupPanelProps) {
  const { locale, t, translateErrorCode } = useI18n();
  const copy = COPY[locale];

  const [items, setItems] = useState<readonly ProjectListItem[]>([]);
  const [loadingList, setLoadingList] = useState<boolean>(true);
  const [listError, setListError] = useState<ApiError | null>(null);

  const [selectedId, setSelectedId] = useState<string | null>(activeTenantId);
  const [detail, setDetail] = useState<ProjectReadResult | null>(null);
  const [loadingDetail, setLoadingDetail] = useState<boolean>(false);
  const [detailError, setDetailError] = useState<ApiError | null>(null);

  const [newProjectName, setNewProjectName] = useState<string>("");
  const [creating, setCreating] = useState<boolean>(false);
  const [createError, setCreateError] = useState<ApiError | null>(null);
  const [createdProject, setCreatedProject] = useState<ProjectCreateResult | null>(null);

  const loadProjectDetail = useCallback(async (projectId: string) => {
    setLoadingDetail(true);
    setDetailError(null);
    try {
      const env = await callContract<ProjectReadResult>("CR-01.project.read.v1", {
        request_id: newRequestId("proj-read"),
        scope: { kind: "TENANT", tenant_id: projectId },
        input: {},
      });
      setDetail(env.result);
    } catch (rawErr) {
      setDetail(null);
      setDetailError(normalizeError(rawErr));
    } finally {
      setLoadingDetail(false);
    }
  }, []);

  const loadProjectList = useCallback(async () => {
    setLoadingList(true);
    setListError(null);
    try {
      const env = await callContract<ProjectListResult>("CR-01.project.list.v1", {
        request_id: newRequestId("proj-list"),
        scope: { kind: "GLOBAL_OWNER" },
        input: { page: { limit: 50 } },
      });
      const fetched = env.result.items;
      setItems(fetched);

      const nextSelected =
        (activeTenantId && fetched.some((p) => p.project_id === activeTenantId)
          ? activeTenantId
          : null) ??
        (selectedId && fetched.some((p) => p.project_id === selectedId) ? selectedId : null) ??
        fetched[0]?.project_id ??
        null;

      setSelectedId(nextSelected);
      if (nextSelected) {
        await loadProjectDetail(nextSelected);
      } else {
        setDetail(null);
        setDetailError(null);
      }
    } catch (rawErr) {
      setItems([]);
      setDetail(null);
      setListError(normalizeError(rawErr));
    } finally {
      setLoadingList(false);
    }
  }, [activeTenantId, loadProjectDetail, selectedId]);

  useEffect(() => {
    void loadProjectList();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeTenantId]);

  const handleSelectRow = async (projectId: string) => {
    setSelectedId(projectId);
    onSelectProject?.(projectId);
    await loadProjectDetail(projectId);
  };

  const handleRefreshClick = async () => {
    await loadProjectList();
    await onRefresh?.();
  };

  const handleCreateSubmit = async (ev: FormEvent) => {
    ev.preventDefault();
    if (creating) {
      return;
    }
    const trimmed = newProjectName.trim();
    if (trimmed.length === 0 || trimmed.length > 120) {
      setCreateError({
        code: "INVALID_REQUEST",
        correlation_id: null,
        retryable: false,
      });
      return;
    }
    setCreating(true);
    setCreateError(null);
    try {
      const env = await createProject({ name: trimmed });
      setCreatedProject(env.result);
      setNewProjectName("");
      await loadProjectList();
      await onRefresh?.();
    } catch (rawErr) {
      setCreateError(normalizeError(rawErr));
    } finally {
      setCreating(false);
    }
  };

  const localizeProjectState = (state: string): string => {
    const map = t.states.project as Record<string, string>;
    return map[state] ?? state;
  };

  return (
    <section
      className="stack-md"
      data-testid="projects-setup-panel"
      aria-labelledby="projects-setup-heading"
    >
      <div className="card stack-sm">
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: "8px",
          }}
        >
          <div style={{ minWidth: 0 }}>
            <h2 id="projects-setup-heading" style={{ margin: 0, fontSize: "1.125rem" }}>
              {copy.title}
            </h2>
            <p className="text-muted text-sm" style={{ margin: "4px 0 0" }}>
              {copy.subtitle}
            </p>
          </div>
          <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
            <button
              type="button"
              className="btn btn-secondary touch-target"
              style={{ minHeight: "44px", minWidth: "44px" }}
              disabled={loadingList}
              onClick={() => void handleRefreshClick()}
            >
              {copy.refreshBtn}
            </button>
            {onOpenBootstrap && (
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="projects-open-bootstrap-btn"
                style={{ minHeight: "44px", minWidth: "44px" }}
                onClick={onOpenBootstrap}
              >
                {copy.openBootstrapBtn}
              </button>
            )}
          </div>
        </div>
      </div>

      {loadingList && <LoadingState compact />}

      {!loadingList && listError && (
        <ErrorState
          code={listError.code}
          correlationId={listError.correlation_id}
          retryable
          onRetry={() => void handleRefreshClick()}
        />
      )}

      {!loadingList && !listError && items.length === 0 && (
        <EmptyState
          title={copy.emptyTitle}
          message={copy.emptyMessage}
          testId="projects-empty"
          actionLabel={onOpenBootstrap ? copy.openBootstrapBtn : undefined}
          onAction={onOpenBootstrap}
        />
      )}

      {!loadingList && !listError && items.length > 0 && (
        <div className="card stack-sm">
          <strong className="text-sm">{copy.listTitle}</strong>
          <ul
            data-testid="projects-list"
            style={{
              listStyle: "none",
              margin: 0,
              padding: 0,
              display: "flex",
              flexDirection: "column",
              gap: "8px",
            }}
          >
            {items.map((item) => {
              const isSelected = item.project_id === selectedId;
              return (
                <li key={item.project_id}>
                  <button
                    type="button"
                    data-testid={`project-item-${item.project_id}`}
                    aria-pressed={isSelected}
                    className={`btn touch-target ${isSelected ? "btn-primary" : "btn-secondary"}`}
                    style={{
                      width: "100%",
                      minHeight: "44px",
                      display: "flex",
                      flexWrap: "wrap",
                      alignItems: "center",
                      justifyContent: "space-between",
                      gap: "8px",
                      textAlign: "left",
                    }}
                    onClick={() => void handleSelectRow(item.project_id)}
                  >
                    <span style={{ minWidth: 0, overflowWrap: "anywhere" }}>
                      <strong>{item.name}</strong>{" "}
                      <span className="mono-id" style={{ opacity: 0.85 }}>
                        ({item.project_id})
                      </span>
                    </span>
                    <span style={{ display: "inline-flex", alignItems: "center", gap: "6px" }}>
                      <span className="mono-id">
                        {copy.versionPrefix}
                        {item.version}
                      </span>
                      {isSelected && (
                        <StatusBadge tone="ok" label={copy.activeSelectionBadge} />
                      )}
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        </div>
      )}

      {selectedId && loadingDetail && <LoadingState compact message={copy.detailLoading} />}

      {selectedId && !loadingDetail && detailError && (
        <ErrorState
          code={detailError.code}
          correlationId={detailError.correlation_id}
          retryable
          onRetry={() => void loadProjectDetail(selectedId)}
        />
      )}

      {selectedId && !loadingDetail && !detailError && detail && (
        <div className="card stack-sm" data-testid="project-detail-card">
          <div
            style={{
              display: "flex",
              flexWrap: "wrap",
              alignItems: "center",
              justifyContent: "space-between",
              gap: "8px",
            }}
          >
            <strong className="text-sm">{copy.detailTitle}</strong>
            <StatusBadge
              tone={projectStateTone(detail.state)}
              label={localizeProjectState(detail.state)}
              testId="project-detail-state-badge"
            />
          </div>

          <div className="stack-xs text-sm" style={{ overflowWrap: "anywhere" }}>
            <div>
              <strong>{detail.name}</strong>{" "}
              <span className="text-muted">
                ({copy.versionPrefix}
                {detail.version})
              </span>
            </div>
            <div>
              <span className="text-muted">{copy.projectIdLabel}: </span>
              <code className="mono-id">{detail.project_id}</code>
            </div>
            <div>
              <span className="text-muted">{copy.stateLabel}: </span>
              <span>{localizeProjectState(detail.state)}</span>
            </div>
          </div>

          <div className="card-subtle stack-xs text-sm">
            <strong className="text-sm">{copy.resourceSetupTitle}</strong>
            {detail.resource_setup ? (
              <div className="stack-xs" style={{ overflowWrap: "anywhere" }}>
                <div>
                  <span className="text-muted">{copy.communityLabel}: </span>
                  <code className="mono-id">
                    {detail.resource_setup.community_id} ({copy.versionPrefix}
                    {detail.resource_setup.community_version})
                  </code>
                </div>
                <div>
                  <span className="text-muted">{copy.primaryResourceLabel}: </span>
                  <code className="mono-id">
                    {detail.resource_setup.primary_resource_id} ({copy.versionPrefix}
                    {detail.resource_setup.resource_version})
                  </code>
                </div>
                <div>
                  <span className="text-muted">{copy.resourceStateLabel}: </span>
                  <StatusBadge
                    tone={projectStateTone(detail.resource_setup.state)}
                    label={detail.resource_setup.state}
                  />
                </div>
                <div>
                  <span className="text-muted">{copy.resourceKindLabel}: </span>
                  <code className="mono-id">{detail.resource_setup.kind}</code>
                </div>
              </div>
            ) : (
              <p className="text-muted" style={{ margin: 0 }}>
                {copy.noResourceSetup}
              </p>
            )}
          </div>
        </div>
      )}

      {/* Create STAGED Project form */}
      <form className="card stack-sm" onSubmit={(ev) => void handleCreateSubmit(ev)} noValidate>
        <h3 style={{ margin: 0, fontSize: "1rem" }}>{copy.createTitle}</h3>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.createHint}
        </p>

        <label htmlFor="project-create-input" className="stack-xs">
          <span style={{ fontWeight: 600 }}>{copy.createInputLabel}</span>
          <input
            id="project-create-input"
            type="text"
            data-testid="project-create-input"
            value={newProjectName}
            maxLength={120}
            placeholder={copy.createInputPlaceholder}
            disabled={creating}
            onChange={(ev) => setNewProjectName(ev.target.value)}
            style={{
              minHeight: "44px",
              width: "100%",
              maxWidth: "100%",
              padding: "8px 12px",
              boxSizing: "border-box",
              borderRadius: "8px",
              border: "1px solid var(--border-hairline, #E2E8F0)",
            }}
          />
        </label>

        <div>
          <button
            type="submit"
            className="btn btn-primary touch-target"
            data-testid="project-create-btn"
            style={{ minHeight: "44px", minWidth: "44px" }}
            disabled={creating}
          >
            {creating ? copy.creatingLabel : copy.createBtn}
          </button>
        </div>

        {createError && (
          <ErrorState
            code={createError.code}
            message={
              createError.code === "INVALID_REQUEST" && newProjectName.trim().length === 0
                ? copy.nameRequiredError
                : translateErrorCode(createError.code)
            }
            correlationId={createError.correlation_id}
            retryable={false}
          />
        )}

        {createdProject && (
          <div className="card-subtle stack-xs text-sm" data-testid="project-created-summary">
            <div
              style={{
                display: "flex",
                flexWrap: "wrap",
                alignItems: "center",
                justifyContent: "space-between",
                gap: "8px",
              }}
            >
              <span>{copy.createdNotice}</span>
              <StatusBadge tone="warn" label={createdProject.state} />
            </div>
            <div style={{ overflowWrap: "anywhere" }}>
              <span className="text-muted">{copy.projectIdLabel}: </span>
              <code className="mono-id">{createdProject.id}</code>
            </div>
            {onOpenBootstrap && (
              <div>
                <button
                  type="button"
                  className="btn btn-secondary touch-target"
                  style={{ minHeight: "44px", minWidth: "44px" }}
                  onClick={onOpenBootstrap}
                >
                  {copy.activateInBootstrapBtn}
                </button>
              </div>
            )}
          </div>
        )}
      </form>
    </section>
  );
}

export default ProjectsSetupPanel;

const overviewCopy = {
  ru: {
    title: "Выбранный проект",
    staged: "Ожидает активации",
    unknown: "Статус уточняется",
    retry: "Повторить загрузку",
    loading: "Загружаем сведения…",
    group: "Группа",
    notConfigured: "Пока не настроена",
    technical: "Технические сведения",
    project: "Проект",
    version: "версия",
    typeAndState: "Тип и состояние",
    switchProject: "Сменить проект",
    errors: {
      mismatch: "Не удалось подтвердить выбранный проект.",
      denied: "Нет доступа к подробностям проекта.",
      load: "Не удалось загрузить сведения о проекте.",
    },
    groupStates: new Map([
      ["ACTIVE", "Активна"],
      ["VERIFIED", "Права подтверждены"],
      ["STAGED", "Ожидает проверки"],
      ["DISABLED", "Отключена"],
      ["SUSPENDED", "Приостановлена"],
      ["ARCHIVED", "В архиве"],
    ]),
  },
  en: {
    title: "Selected project",
    staged: "Awaiting activation",
    unknown: "Status pending",
    retry: "Try again",
    loading: "Loading details…",
    group: "Group",
    notConfigured: "Not set up yet",
    technical: "Technical details",
    project: "Project",
    version: "version",
    typeAndState: "Type and status",
    switchProject: "Switch project",
    errors: {
      mismatch: "Could not verify the selected project.",
      denied: "You don’t have access to this project’s details.",
      load: "Could not load project details.",
    },
    groupStates: new Map([
      ["ACTIVE", "Active"],
      ["VERIFIED", "Permissions verified"],
      ["STAGED", "Awaiting verification"],
      ["DISABLED", "Disabled"],
      ["SUSPENDED", "Suspended"],
      ["ARCHIVED", "Archived"],
    ]),
  },
};

// Use the current account's project context. The global owner list can omit
// the selected project and must never determine which tenant to inspect.
export function OperatorProjectPanel({
  project,
  projects,
  select,
}: {
  project: HomeProjectSummary;
  projects: readonly HomeProjectSummary[];
  select: (id: string) => void;
}) {
  const { locale, t } = useI18n();
  const copy = overviewCopy[locale];
  const projectStates = { ...t.states.project, STAGED: copy.staged };
  const [detail, setDetail] = useState<ProjectReadResult | null>(null);
  const [failure, setFailure] = useState<keyof typeof copy.errors | null>(null);
  const [attempt, retry] = useState(0);
  const { project_id, community_id } = project;

  useEffect(() => {
    const controller = new AbortController();
    setFailure(null);
    setDetail(null);
    void callContract<ProjectReadResult>(
      "CR-01.project.read.v1",
      {
        request_id: newRequestId("proj-read"),
        scope: { kind: "TENANT", tenant_id: project_id },
        input: {},
      },
      { signal: controller.signal },
    )
      .then(({ result }) => {
        if (controller.signal.aborted) return;
        if (
          result.project_id !== project_id ||
          (result.resource_setup &&
            result.resource_setup.community_id !== community_id)
        ) {
          setFailure("mismatch");
          return;
        }
        setDetail(result);
      })
      .catch((error) => {
        if (!controller.signal.aborted)
          setFailure(
            isApiError(error) && error.httpStatus === 403 ? "denied" : "load",
          );
      });
    return () => controller.abort();
  }, [project_id, community_id, attempt]);

  const others = projects.filter(
    (p) =>
      p.project_id !== project_id &&
      (p.presentation_role === "OWNER" || p.presentation_role === "ADMIN"),
  );
  const group = detail?.resource_setup;
  const state = detail?.state ?? project.state;
  return (
    <section className="at-box" data-testid="projects-setup-panel">
      <h2>{copy.title}</h2>
      <div data-testid="project-detail-card">
        <strong>{detail?.name ?? project.name}</strong>
        <div data-testid="project-detail-state-badge">
          {Object.hasOwn(projectStates, state)
            ? projectStates[state as HomeProjectSummary["state"]]
            : copy.unknown}
        </div>
      </div>
      {failure ? (
        <>
          <p role="alert">{copy.errors[failure]}</p>
          <button onClick={() => retry((n) => n + 1)}>{copy.retry}</button>
        </>
      ) : !detail ? (
        <p role="status">{copy.loading}</p>
      ) : (
        <>
          <div>
            <strong>{copy.group}</strong>
            <div>
              {group
                ? (copy.groupStates.get(group.state) ?? copy.unknown)
                : copy.notConfigured}
            </div>
          </div>
          <details>
            <summary
              style={{ minHeight: 48, paddingBlock: 12, cursor: "pointer" }}
            >
              {copy.technical}
            </summary>
            <dl>
              <dt>{copy.project}</dt>
              <dd>
                {project_id} · {copy.version} {detail.version}
              </dd>
              {group && (
                <>
                  <dt>{COPY[locale].communityLabel}</dt>
                  <dd>
                    {community_id} · {copy.version} {group.community_version}
                  </dd>
                  <dt>{COPY[locale].primaryResourceLabel}</dt>
                  <dd>
                    {group.primary_resource_id} · {copy.version}{" "}
                    {group.resource_version}
                  </dd>
                  <dt>{copy.typeAndState}</dt>
                  <dd>
                    {group.kind} · {group.state}
                  </dd>
                </>
              )}
            </dl>
          </details>
        </>
      )}
      {others.length > 0 && (
        <div className="stack-sm" data-testid="projects-list">
          <h3>{copy.switchProject}</h3>
          {others.map((p) => (
            <button
              key={p.project_id}
              type="button"
              data-testid={`project-item-${p.project_id}`}
              style={{
                width: "100%",
                background: "var(--accent-soft)",
                color: "var(--ink-primary)",
                overflowWrap: "anywhere",
              }}
              onClick={() => select(p.project_id)}
            >
              {p.name} · {projectStates[p.state]}
            </button>
          ))}
        </div>
      )}
    </section>
  );
}
