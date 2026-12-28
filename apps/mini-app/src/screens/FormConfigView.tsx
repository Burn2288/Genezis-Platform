import "../components/S4R6.css";
import "../components/s4.css";
import { useCallback, useContext, useEffect, useLayoutEffect, useRef, useState } from "react";
import { FormExitContext } from "../state/formExit";
import { isApiError } from "../api/client";
import { readOnboardingProjection } from "../api/onboarding";
import type {
  ApiError,
  FormDraftSaveResult,
  FormPublishResult,
  OnboardingEditorProjection,
} from "../api/types";
import { useI18n, type Locale } from "../i18n";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";
import { ErrorState, LoadingState } from "../components/StateViews";
import { StatusBadge } from "../components/StatusBadge";
import { FormEditorPanel } from "./FormEditorPanel";
import { FormVersionsPreviewPanel } from "./FormVersionsPreviewPanel";

export interface FormConfigViewProps {
  readonly initialCommunityId?: string;
  readonly onNavigateCommunity?: (communityId: string) => void;
  readonly onBackHome?: () => void;
}

interface CommunityOption {
  readonly id: string;
  readonly labelRu: string;
  readonly labelEn: string;
}

const COMMUNITY_OPTIONS: readonly CommunityOption[] = [
  {
    id: "comm-gamma",
    labelRu: "Сообщество Gamma (comm-gamma)",
    labelEn: "Gamma Community (comm-gamma)",
  },
  {
    id: "comm-alpha",
    labelRu: "Сообщество Alpha (comm-alpha)",
    labelEn: "Alpha Community (comm-alpha)",
  },
];

interface FormConfigCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly communityLabel: string;
  readonly refreshBtn: string;
  readonly openCommunityBtn: string;
  readonly backHomeBtn: string;
  readonly publishedPrefix: string;
  readonly unconfiguredLabel: string;
  readonly draftPrefix: string;
  readonly noDraftLabel: string;
  readonly rulesPrefix: string;
  readonly capDraft: string;
  readonly capPreview: string;
  readonly capPublish: string;
  readonly capVersions: string;
  readonly capAllowed: string;
  readonly capDenied: string;
  readonly boundaryNote: string;
  readonly loadingProjection: string;
}

const COPY: Record<Locale, FormConfigCopy> = {
  ru: {
    title: "Конструктор формы и публикации онбординга",
    subtitle:
      "Редактирование черновика анкеты (RU/EN), безопасный предпросмотр без побочных эффектов и публикация версии через Step-Up.",
    communityLabel: "Целевое сообщество",
    refreshBtn: "Обновить состояние",
    openCommunityBtn: "Открыть главную сообщества",
    backHomeBtn: "На главную",
    publishedPrefix: "Опубликовано",
    unconfiguredLabel: "НЕ НАСТРОЕНО (UNCONFIGURED)",
    draftPrefix: "Черновик",
    noDraftLabel: "Нет черновика",
    rulesPrefix: "Версия правил",
    capDraft: "Черновик (form.draft)",
    capPreview: "Предпросмотр (form.preview)",
    capPublish: "Публикация (form.publish)",
    capVersions: "Версии (form.configure)",
    capAllowed: "Разрешено",
    capDenied: "Нет права",
    boundaryNote:
      "Права редактирования, предпросмотра и публикации вычисляются сервером независимо от метки роли. Предпросмотр никогда не изменяет опубликованную версию.",
    loadingProjection: "Загрузка серверной проекции конструктора формы…",
  },
  en: {
    title: "Onboarding Form Editor & Publishing",
    subtitle:
      "Configure bilingual RU/EN form drafts, inspect read-only previews without side effects, and publish immutable versions via Step-Up.",
    communityLabel: "Target community",
    refreshBtn: "Refresh State",
    openCommunityBtn: "Open Community Home",
    backHomeBtn: "Back to Home",
    publishedPrefix: "Published",
    unconfiguredLabel: "UNCONFIGURED",
    draftPrefix: "Active Draft",
    noDraftLabel: "No draft",
    rulesPrefix: "Rules version",
    capDraft: "Draft (form.draft)",
    capPreview: "Preview (form.preview)",
    capPublish: "Publish (form.publish)",
    capVersions: "Versions (form.configure)",
    capAllowed: "Granted",
    capDenied: "Not granted",
    boundaryNote:
      "Draft, preview, and publish permissions are resolved server-side from explicit capabilities rather than role labels. Preview never changes the published pointer.",
    loadingProjection: "Loading authoritative form editor projection…",
  },
};

function resolveInitialCommunity(initialCommunityId?: string): string {
  if (initialCommunityId && initialCommunityId.trim().length > 0) {
    return initialCommunityId.trim();
  }
  return "comm-gamma";
}

/**
 * DEV-27 S9 Unified Form Configuration Workspace (`/app/forms`).
 *
 * Composes `FormEditorPanel` and `FormVersionsPreviewPanel` with live server
 * `EDITOR` capability projection (`CR-04.onboarding.projection.v1`) and keeps
 * version lists, pointer badges, and draft state synchronized across saves and
 * publications without persisting any form content to browser storage.
 */
export function FormConfigView(props: FormConfigViewProps) {
  const { operatorUI, subjectId } = useSession();
  const { activeProject, homeContext, activeCommunityId, homeRead } = useHome();
  const { locale } = useI18n();
  if (operatorUI && (!activeProject?.project_id?.trim() || !activeProject.community_id?.trim() ||
      homeContext?.subject_id !== subjectId || homeContext?.active_project_id !== activeProject.project_id ||
      activeProject.community_id !== homeContext.active_community_id ||
      activeProject.community_id !== activeCommunityId || activeProject.community_id !== homeRead?.community_id)) {
    return <p role="alert">{locale === "ru" ? "Откройте проект, чтобы настроить анкету." : "Open a project to edit its form."}</p>;
  }
  return <FormWorkspace key={operatorUI ? JSON.stringify([subjectId, activeProject?.project_id, activeCommunityId]) : "legacy"} {...props} />;
}

function FormWorkspace({
  initialCommunityId,
  onNavigateCommunity,
  onBackHome,
}: FormConfigViewProps) {
  const { locale, translateErrorCode } = useI18n();
  const copy = COPY[locale];
  const home = useHome();
  const session = useSession();

  const operator = session.operatorUI;
  const [editing, edit] = useState(false);
  const [history, showHistory] = useState(false);
  const [editState, setEditState] = useState<"clean" | "dirty" | "saving">("clean");
  const exit = useContext(FormExitContext);
  const pending = useRef<(() => void) | null>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const [leaving, setLeaving] = useState(false);
  const [revision, resetEditor] = useState(0);
  const ru = locale === "ru";
  const tenantId = operator ? home.activeProject!.project_id :
    home.activeProjectId ??
    home.homeContext?.active_project_id ??
    session.defaultTenantId ??
    "proj-alpha";

  const [selectedCommunityId, setSelectedCommunityId] = useState<string>(() =>
    operator ? home.activeProject!.community_id! : resolveInitialCommunity(initialCommunityId),
  );
  const [editorProj, setEditorProj] = useState<OnboardingEditorProjection | null>(null);
  const [loading, setLoading] = useState<boolean>(true);
  const [loadError, setLoadError] = useState<ApiError | null>(null);
  const [refreshNonce, setRefreshNonce] = useState<number>(0);

  useEffect(() => {
    if (!operator && initialCommunityId && initialCommunityId.trim().length > 0) {
      setSelectedCommunityId(initialCommunityId.trim());
    }
  }, [initialCommunityId, operator]);

  const loadEditorProjection = useCallback(async () => {
    setLoading(true);
    setLoadError(null);
    try {
      const env = await readOnboardingProjection({
        scope: { kind: "TENANT", tenant_id: tenantId },
        community_id: selectedCommunityId,
        view: "EDITOR",
      });
      if (operator && (env.result.editor?.community_id !== selectedCommunityId ||
          !env.result.editor.capabilities)) throw Error();
      setEditorProj(env.result.editor ?? null);
    } catch (err: unknown) {
      if (isApiError(err)) {
        setLoadError(err);
      } else {
        setLoadError({ code: "TEMPORARILY_UNAVAILABLE", retryable: true });
      }
      setEditorProj(null);
    } finally {
      setLoading(false);
    }
  }, [selectedCommunityId, tenantId, operator]);

  useEffect(() => {
    void loadEditorProjection();
  }, [loadEditorProjection]);

  const triggerFullSync = useCallback(async () => {
    await loadEditorProjection();
    setRefreshNonce((prev) => prev + 1);
    await home.refreshHome();
  }, [home, loadEditorProjection]);

  const handleDraftSaved = useCallback(
    (_res: FormDraftSaveResult) => {
      void (async () => {
        await loadEditorProjection();
        setRefreshNonce((prev) => prev + 1);
      })();
    },
    [loadEditorProjection],
  );

  const handlePublished = useCallback(
    async (_res: FormPublishResult) => {
      await loadEditorProjection();
      setRefreshNonce((prev) => prev + 1);
      await home.refreshHome();
    },
    [home, loadEditorProjection],
  );

  const handleRefreshEditor = useCallback(async () => {
    await loadEditorProjection();
    setRefreshNonce((prev) => prev + 1);
  }, [loadEditorProjection]);

  const caps = editorProj?.capabilities;
  const exists = Boolean(editorProj?.active_form_id);
  const workspace = !operator || (!!editorProj && (exists || (editing && caps?.can_draft)));
  const versions = history || (!caps?.can_draft && !caps?.can_preview);
  const editorVisible = !operator || !exists || !versions;
  const protect = operator && workspace && editState !== "clean";
  const ask = useCallback((action: () => void, leave: boolean) => {
    if (!protect) return action();
    if (editState === "saving" || dialog.current?.open) return;
    pending.current = action;
    setLeaving(leave);
    dialog.current?.showModal();
  }, [protect, editState]);
  useLayoutEffect(() => {
    if (!exit || !protect) return;
    exit.current = leave => ask(leave, true);
    return () => { exit.current = null; };
  }, [exit, protect, ask]);

  return (
    <section data-s4r6=""
      className={operator ? "stack-md dev27-workspace ft-forms s4-panel" : "stack-md dev27-workspace"}
      data-testid="form-config-view"
      aria-labelledby="form-config-heading"
    >
      {operator ? (
        <>
          <style>{`
            .ft-forms {overflow-wrap:anywhere}
            .ft-forms :is(.card, .card-subtle) {border-radius:16px;box-shadow:none}
            .ft-forms :is(button,summary,input:not([type=radio],[type=checkbox]),select,textarea) {min-height:46px;max-width:100%;white-space:normal}
            .ft-forms :is(input:not([type=radio],[type=checkbox]),select,textarea) {width:100%;font-size:16px}
            .ft-forms summary {cursor:pointer;color:var(--accent-primary);padding:12px 0;font-weight:600}
            .ft-forms .ft-switch {display:flex;flex-wrap:wrap;gap:4px;background:var(--bg-surface);padding:4px;border-radius:16px}
            .ft-forms .ft-switch button {flex:1;min-width:0;padding:6px;border:0;border-radius:12px;font:inherit;font-weight:600;background:transparent;color:inherit;cursor:pointer}
            .ft-forms .ft-switch [aria-pressed=true] {color:var(--accent-primary);background:var(--accent-soft)}
            .ft-forms [hidden] {display:none}
            .ft-forms .btn {height:auto;line-height:1.3}
            .ft-forms .btn-primary {width:100%}
            .ft-forms .card-subtle .row-wrap button {padding-inline:10px}
            .ft-forms .ft-switch {scroll-margin-top:12px}
            .ft-forms .field-input::placeholder {font-size:14px}
            .ft-forms [data-testid="form-preview-locale-switch"] {display:flex;gap:6px;flex-wrap:nowrap}
            .ft-forms [data-testid="form-preview-locale-switch"] button {width:auto;min-width:48px}
            .ft-forms .ft-draft-state {min-height:46px}
            .ft-forms .ft-draft-state .btn {padding-inline:8px}
            .ft-forms [data-testid^="form-editor-choice-row-"] {overflow-anchor:none}
            .ft-forms .field-label {font-size:14px}
            .ft-forms fieldset {min-inline-size:0}
            .ft-forms legend {max-width:100%}
          `}</style>
          <div className="row-between">
            <div>
              <h1 id="form-config-heading" data-route-heading="true" tabIndex={-1}>{ru ? "Настройки анкеты" : "Form settings"}</h1>
              <p className="text-muted">{home.activeProject?.name}</p>
            </div>
            <button className="btn btn-secondary" data-testid="form-config-refresh-btn"
              disabled={loading || editState === "saving"} onClick={() => ask(() => {
                if (protect) {
                  resetEditor(n => n + 1);
                  setEditState("clean");
                  showHistory(false);
                } else void triggerFullSync();
              }, false)}>{ru ? "Обновить" : "Refresh"}</button>
          </div>
          <dialog ref={dialog} aria-labelledby="ft-discard-heading" data-testid="form-discard"
            style={{width:"min(360px, 90vw)", boxSizing:"border-box", border:0, borderRadius:18, color:"inherit", background:"var(--bg-surface)"}}
            onCancel={() => { pending.current = null; }}>
            <div className="stack-md">
              <h2 id="ft-discard-heading">{leaving
                ? ru ? "Выйти без сохранения?" : "Leave without saving?"
                : ru ? "Сбросить изменения?" : "Discard changes?"}</h2>
              <p>{ru ? "Последние правки анкеты будут потеряны. Сохранённая версия останется без изменений." : "Your latest edits will be lost. The saved version will stay unchanged."}</p>
              <button type="button" className="btn btn-primary" onClick={() => {
                pending.current = null;
                dialog.current?.close();
              }}>{ru ? "Продолжить редактирование" : "Keep editing"}</button>
              <button type="button" className="btn btn-secondary" onClick={() => {
                const action = pending.current;
                pending.current = null;
                dialog.current?.close();
                action?.();
              }}>{leaving ? ru ? "Выйти без сохранения" : "Discard and leave" : ru ? "Сбросить правки" : "Discard edits"}</button>
            </div>
          </dialog>
          {editorProj && !exists && !workspace && (
            <section className="at-box" data-testid="form-config-empty">
              <h2>{ru ? "Анкеты пока нет" : "No form yet"}</h2>
              <p>{caps?.can_draft
                ? ru ? "Подготовьте приветствие, вопрос и правила для новых участников на русском и английском. Участники увидят анкету после публикации." : "Write a welcome, question and rules in Russian and English. Members will see the form only after publication."
                : ru ? "Создать анкету может участник команды с правом редактирования." : "A team member with editing permission can create a form."}</p>
              {caps?.can_draft && <button onClick={() => edit(true)}>{ru ? "Создать анкету" : "Create form"}</button>}
            </section>
          )}
          {exists && (
            <>
              <div className="row-wrap" role="status">
                {editorProj?.active_draft_version && <StatusBadge tone="info" label={`${ru ? "Черновик" : "Draft"} №${editorProj.active_draft_version}`} />}
                <StatusBadge tone={editorProj?.current_published_version ? "ok" : "neutral"}
                  label={editorProj?.current_published_version ? `${copy.publishedPrefix} №${editorProj.current_published_version}` : ru ? "Не опубликована" : "Not published"} />
              </div>
              {(caps?.can_draft || caps?.can_preview) && (
                <div className="ft-switch">
                  <button aria-pressed={!versions} onClick={() => showHistory(false)}>{ru ? "Анкета" : "Form"}</button>
                  <button aria-pressed={versions} onClick={() => showHistory(true)}>{ru ? "Версии и публикация" : "Versions and publishing"}</button>
                </div>
              )}
            </>
          )}
        </>
      ) : <header className="card dev27-editorial-card stack-sm">
        <div className="row-between">
          <div className="stack-xs">
            <h1
              id="form-config-heading"
              data-route-heading="true"
              tabIndex={-1}
              style={{ margin: 0, fontSize: "1.25rem" }}
            >
              {copy.title}
            </h1>
            <p className="text-muted text-sm" style={{ margin: 0 }}>
              {copy.subtitle}
            </p>
          </div>

          <div className="row-wrap">
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="form-config-refresh-btn"
              disabled={loading}
              onClick={() => void triggerFullSync()}
            >
              {copy.refreshBtn}
            </button>
            {onNavigateCommunity && (
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="form-config-open-community-btn"
                onClick={() => onNavigateCommunity(selectedCommunityId)}
              >
                {copy.openCommunityBtn}
              </button>
            )}
            {onBackHome && (
              <button
                type="button"
                className="btn btn-ghost touch-target"
                data-testid="form-config-back-btn"
                onClick={onBackHome}
              >
                {copy.backHomeBtn}
              </button>
            )}
          </div>
        </div>

        <div className="dev27-control-row">
          <label htmlFor="form-config-community-select" className="field-label">
            {copy.communityLabel}
          </label>
          <select
            id="form-config-community-select"
            className="field-select"
            data-testid="form-config-community-select"
            value={selectedCommunityId}
            onChange={(ev) => {
              setSelectedCommunityId(ev.target.value);
              setRefreshNonce((prev) => prev + 1);
            }}
          >
            {COMMUNITY_OPTIONS.map((opt) => (
              <option key={opt.id} value={opt.id}>
                {locale === "ru" ? opt.labelRu : opt.labelEn}
              </option>
            ))}
          </select>
        </div>

        <div className="row-wrap" aria-live="polite">
          <StatusBadge
            tone={editorProj?.current_published_version ? "ok" : "warn"}
            icon={editorProj?.current_published_version ? "✓" : "!"}
            label={
              editorProj?.current_published_version
                ? `${copy.publishedPrefix}: v${editorProj.current_published_version}`
                : copy.unconfiguredLabel
            }
            testId="form-config-published-badge"
          />
          <StatusBadge
            tone={editorProj?.active_draft_version ? "info" : "neutral"}
            icon="•"
            label={
              editorProj?.active_draft_version
                ? `${copy.draftPrefix}: v${editorProj.active_draft_version}`
                : copy.noDraftLabel
            }
            testId="form-config-draft-badge"
          />
          {editorProj?.current_rules_version !== null &&
            editorProj?.current_rules_version !== undefined && (
              <StatusBadge
                tone="info"
                icon="§"
                label={`${copy.rulesPrefix}: v${editorProj.current_rules_version}`}
                testId="form-config-rules-badge"
              />
            )}
        </div>

        {caps && (
          <div className="row-wrap" data-testid="form-config-capabilities">
            <StatusBadge
              tone={caps.can_draft ? "ok" : "neutral"}
              icon={caps.can_draft ? "✓" : "×"}
              label={`${copy.capDraft}: ${caps.can_draft ? copy.capAllowed : copy.capDenied}`}
            />
            <StatusBadge
              tone={caps.can_preview ? "ok" : "neutral"}
              icon={caps.can_preview ? "✓" : "×"}
              label={`${copy.capPreview}: ${caps.can_preview ? copy.capAllowed : copy.capDenied}`}
            />
            <StatusBadge
              tone={caps.can_publish ? "ok" : "warn"}
              icon={caps.can_publish ? "✓" : "×"}
              label={`${copy.capPublish}: ${caps.can_publish ? copy.capAllowed : copy.capDenied}`}
            />
            <StatusBadge
              tone={caps.can_list_versions ? "ok" : "neutral"}
              icon={caps.can_list_versions ? "✓" : "×"}
              label={`${copy.capVersions}: ${caps.can_list_versions ? copy.capAllowed : copy.capDenied}`}
            />
          </div>
        )}

        <p className="text-muted text-xs" style={{ margin: 0 }}>
          {copy.boundaryNote}
        </p>
      </header>}

      {loading && <LoadingState compact message={operator ? (ru ? "Загружаем анкету…" : "Loading form…") : copy.loadingProjection} />}

      {operator && loadError && (
        <section className="at-box" role="alert" data-testid="form-config-error">
          <p>{ru ? "Не удалось загрузить анкету этого сообщества. Проверьте доступ и повторите попытку." : "Unable to load the form for this community. Check your access and try again."}</p>
          <button onClick={() => void loadEditorProjection()}>{ru ? "Повторить" : "Retry"}</button>
        </section>
      )}
      {!operator && loadError && (
        <ErrorState
          code={loadError.code}
          message={translateErrorCode(loadError.code)}
          correlationId={loadError.correlation_id ?? null}
          onRetry={() => void loadEditorProjection()}
          testId="form-config-error"
        />
      )}

      {workspace && <div className={operator ? "stack-md" : "dev27-workspace-grid"}>
        <div hidden={!editorVisible} className="stack-md" style={{ minWidth: 0 }}>
          <FormEditorPanel
            key={revision}
            onEditState={operator ? setEditState : undefined}
            operator={operator}
            tenantId={tenantId}
            communityId={selectedCommunityId}
            initialFormId={editorProj?.active_form_id ?? null}
            initialDraftVersion={editorProj?.active_draft_version ?? null}
            currentPublishedVersion={editorProj?.current_published_version ?? null}
            canDraft={caps?.can_draft}
            canPreview={caps?.can_preview}
            refreshNonce={refreshNonce}
            onDraftSaved={handleDraftSaved}
          />
        </div>

        {(!operator || exists) && <div hidden={operator && editorVisible} className="stack-md" style={{ minWidth: 0 }}>
          <FormVersionsPreviewPanel
            pendingEdits={protect}
            operator={operator}
            tenantId={tenantId}
            communityId={selectedCommunityId}
            formId={editorProj?.active_form_id ?? null}
            activeDraftVersion={editorProj?.active_draft_version ?? null}
            currentPublishedVersion={editorProj?.current_published_version ?? null}
            currentRulesVersion={editorProj?.current_rules_version ?? null}
            canListVersions={caps?.can_list_versions}
            canPreview={caps?.can_preview}
            canPublish={caps?.can_publish}
            refreshToken={refreshNonce}
            onPublished={handlePublished}
            onRefreshEditor={handleRefreshEditor}
          />
        </div>}
      </div>}
      {operator && <div className="row-wrap">
        {onNavigateCommunity && <button className="btn btn-secondary" onClick={() => onNavigateCommunity(selectedCommunityId)}>{ru ? "К сообществу" : "Community"}</button>}
        {onBackHome && <button className="btn btn-ghost" onClick={onBackHome}>{copy.backHomeBtn}</button>}
      </div>}
    </section>
  );
}

export default FormConfigView;
