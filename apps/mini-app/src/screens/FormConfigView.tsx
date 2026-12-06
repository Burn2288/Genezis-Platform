import { useCallback, useEffect, useState } from "react";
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
export function FormConfigView({
  initialCommunityId,
  onNavigateCommunity,
  onBackHome,
}: FormConfigViewProps) {
  const { locale, translateErrorCode } = useI18n();
  const copy = COPY[locale];
  const home = useHome();
  const session = useSession();

  const tenantId =
    home.activeProjectId ??
    home.homeContext?.active_project_id ??
    session.defaultTenantId ??
    "proj-alpha";

  const [selectedCommunityId, setSelectedCommunityId] = useState<string>(() =>
    resolveInitialCommunity(initialCommunityId),
  );
  const [editorProj, setEditorProj] = useState<OnboardingEditorProjection | null>(null);
  const [loading, setLoading] = useState<boolean>(true);
  const [loadError, setLoadError] = useState<ApiError | null>(null);
  const [refreshNonce, setRefreshNonce] = useState<number>(0);

  useEffect(() => {
    if (initialCommunityId && initialCommunityId.trim().length > 0) {
      setSelectedCommunityId(initialCommunityId.trim());
    }
  }, [initialCommunityId]);

  const loadEditorProjection = useCallback(async () => {
    setLoading(true);
    setLoadError(null);
    try {
      const env = await readOnboardingProjection({
        scope: { kind: "TENANT", tenant_id: tenantId },
        community_id: selectedCommunityId,
        view: "EDITOR",
      });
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
  }, [selectedCommunityId, tenantId]);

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

  return (
    <section
      className="stack-md dev27-workspace"
      data-testid="form-config-view"
      aria-labelledby="form-config-heading"
    >
      <header className="card dev27-editorial-card stack-sm">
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
      </header>

      {loading && <LoadingState compact message={copy.loadingProjection} />}

      {loadError && (
        <ErrorState
          code={loadError.code}
          message={translateErrorCode(loadError.code)}
          correlationId={loadError.correlation_id ?? null}
          onRetry={() => void loadEditorProjection()}
          testId="form-config-error"
        />
      )}

      <div className="dev27-workspace-grid">
        <div className="stack-md" style={{ minWidth: 0 }}>
          <FormEditorPanel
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

        <div className="stack-md" style={{ minWidth: 0 }}>
          <FormVersionsPreviewPanel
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
        </div>
      </div>
    </section>
  );
}

export default FormConfigView;
