import "../components/S4R6.css";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { readAssurance } from "../api/management";
import { FormDeviceConfirmation, publishCommand, type PublicationProof } from "./FormDeviceConfirmation";
import { callContract, isApiError } from "../api/client";
import {
  establishOnboardingStepUp,
  listFormVersions,
  parseFormText,
  previewFormVersion,
  publishFormVersion,
  readOnboardingProjection,
} from "../api/onboarding";
import type {
  ApiError,
  FormChoiceInput,
  FormPreviewResult,
  FormPublishResult,
  FormVersionListItem,
  FormVersionState,
  LocalizedText,
  OnboardingEditorProjection,
  ScopeSelector,
} from "../api/types";
import { useI18n, type Locale } from "../i18n";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import { StepUpPanel, type StepUpReadyPayload } from "../components/StepUpPanel";
import { SafeDialog } from "../components/SafeDialog";
import {
  EmptyState,
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
  UnknownOutcomeBanner,
} from "../components/StateViews";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";

export interface DraftPublishPayload {
  readonly version: number;
  readonly choices: readonly FormChoiceInput[];
  readonly rules_text: string;
  readonly rules_i18n?: LocalizedText;
}

export interface FormVersionsPreviewPanelProps {
  readonly operator?: boolean;
  readonly tenantId: string;
  readonly communityId: string;
  readonly formId?: string | null;
  readonly activeDraftVersion?: number | null;
  readonly currentPublishedVersion?: number | null;
  readonly currentRulesVersion?: number | null;
  readonly canListVersions?: boolean;
  readonly canPreview?: boolean;
  readonly canPublish?: boolean;
  readonly pendingEdits?: boolean;
  readonly refreshToken?: number;
  readonly draftPayload?: DraftPublishPayload | null;
  readonly onPublished?: (result: FormPublishResult) => Promise<void> | void;
  readonly onRefreshEditor?: () => Promise<void> | void;
}

type LoadPhase = "LOADING" | "READY" | "ERROR" | "OFFLINE_LIMITED" | "UNKNOWN";

interface VersionsCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly refreshBtn: string;
  readonly loadMoreBtn: string;
  readonly previewLatestBtn: string;
  readonly previewRowBtn: string;
  readonly noFormTitle: string;
  readonly noFormMessage: string;
  readonly emptyVersionsTitle: string;
  readonly emptyVersionsMessage: string;
  readonly versionPrefix: string;
  readonly publishedAtLabel: string;
  readonly notPublishedLabel: string;
  readonly currentPointerBadge: string;
  readonly currentRulesLabel: string;
  readonly unconfiguredLabel: string;
  readonly stateDraft: string;
  readonly statePublished: string;
  readonly stateRetired: string;
  readonly previewDialogTitle: string;
  readonly previewReadOnlyBadge: string;
  readonly previewReadOnlyNotice: string;
  readonly previewLocaleLabel: string;
  readonly previewFallbackNotice: string;
  readonly previewHeadingLabel: string;
  readonly previewIntroLabel: string;
  readonly previewQuestionLabel: string;
  readonly previewRulesLabel: string;
  readonly previewChoicesLabel: string;
  readonly previewRawFallbackLabel: string;
  readonly choiceKindKnown: string;
  readonly choiceKindOther: string;
  readonly choiceKindUnknown: string;
  readonly publishTitle: string;
  readonly publishSubtitle: string;
  readonly publishNoCapNotice: string;
  readonly publishNoDraftNotice: string;
  readonly publishTargetDraftLabel: string;
  readonly publishNextVersionLabel: string;
  readonly publishImpactTitle: string;
  readonly publishImpactNewStarts: string;
  readonly publishImpactIsolation: string;
  readonly publishImpactPolicyReplace: string;
  readonly publishStepUpHint: string;
  readonly publishConfirmBtn: string;
  readonly publishingBtn: string;
  readonly publishSuccessTitle: string;
  readonly publishSuccessBody: string;
  readonly publishOperationLabel: string;
  readonly closeBtn: string;
}

const COPY: Record<Locale, VersionsCopy> = {
  ru: {
    title: "Версии формы, предпросмотр и публикация",
    subtitle:
      "Неизменяемая история версий формы, безопасный предпросмотр только для чтения и публикация с подтверждением Step-Up.",
    refreshBtn: "Обновить список",
    loadMoreBtn: "Загрузить ещё версии",
    previewLatestBtn: "Предпросмотр выбранной версии",
    previewRowBtn: "Предпросмотр",
    noFormTitle: "Форма ещё не создана",
    noFormMessage:
      "Сохраните первый черновик формы в редакторе, чтобы открыть историю версий, предпросмотр и публикацию.",
    emptyVersionsTitle: "Версий пока нет",
    emptyVersionsMessage: "Для этой формы пока не зарегистрировано версий.",
    versionPrefix: "Версия",
    publishedAtLabel: "Опубликовано",
    notPublishedLabel: "Не опубликовано",
    currentPointerBadge: "ТЕКУЩАЯ ОПУБЛИКОВАННАЯ",
    currentRulesLabel: "Текущая версия правил",
    unconfiguredLabel: "Не опубликована (UNCONFIGURED)",
    stateDraft: "ЧЕРНОВИК",
    statePublished: "ОПУБЛИКОВАНА",
    stateRetired: "АРХИВНАЯ",
    previewDialogTitle: "Предпросмотр формы (только чтение)",
    previewReadOnlyBadge: "ТОЛЬКО ЧТЕНИЕ",
    previewReadOnlyNotice:
      "Предпросмотр не изменяет текущую опубликованную версию, не меняет указатель сообщества и не создаёт заявок.",
    previewLocaleLabel: "Язык предпросмотра",
    previewFallbackNotice:
      "Английский перевод не задан — показан резервный текст на русском языке.",
    previewHeadingLabel: "Заголовок",
    previewIntroLabel: "Вводный текст",
    previewQuestionLabel: "Вопрос об источнике",
    previewRulesLabel: "Правила сообщества",
    previewChoicesLabel: "Варианты ответа",
    previewRawFallbackLabel: "Текст формы",
    choiceKindKnown: "ИЗВЕСТНЫЙ",
    choiceKindOther: "ДРУГОЕ",
    choiceKindUnknown: "НЕИЗВЕСТНО",
    publishTitle: "Публикация черновика (Step-Up)",
    publishSubtitle:
      "Публикация создаёт новую неизменяемую версию и атомарно переключает текущий указатель сообщества.",
    publishNoCapNotice:
      "Право публикации формы (form.publish) не выдано текущей учётной записи. Вы можете просматривать версии и предпросмотр, но публикация заблокирована сервером.",
    publishNoDraftNotice:
      "Нет активного черновика для публикации. Сначала сохраните черновик в редакторе формы.",
    publishTargetDraftLabel: "Черновик к публикации",
    publishNextVersionLabel: "Новая неизменяемая версия",
    publishImpactTitle: "Влияние публикации на попытки анкетирования",
    publishImpactNewStarts:
      "Новые попытки онбординга автоматически привяжутся к новой опубликованной версии формы и правил.",
    publishImpactIsolation:
      "Если текст правил не изменился, текущие незавершённые попытки (IN_PROGRESS) продолжат работать на своей замороженной версии без сброса.",
    publishImpactPolicyReplace:
      "Если текст правил существенно изменился, версия правил увеличится, а незавершённые попытки со старыми правилами перейдут в EXPIRED (POLICY_REPLACED). Уже отправленные (SUBMITTED) заявки никогда не изменяются.",
    publishStepUpHint:
      "Пройдите серверную проверку Step-Up выше, чтобы активировать кнопку публикации.",
    publishConfirmBtn: "Опубликовать версию формы",
    publishingBtn: "Публикация…",
    publishSuccessTitle: "Версия формы опубликована",
    publishSuccessBody:
      "Создана неизменяемая опубликованная версия и обновлён текущий указатель сообщества.",
    publishOperationLabel: "Публикация версии формы",
    closeBtn: "Закрыть",
  },
  en: {
    title: "Form Versions, Preview & Publication",
    subtitle:
      "Immutable form version history, strictly read-only preview, and Step-Up gated publication.",
    refreshBtn: "Refresh List",
    loadMoreBtn: "Load More Versions",
    previewLatestBtn: "Preview Selected Version",
    previewRowBtn: "Preview",
    noFormTitle: "No form created yet",
    noFormMessage:
      "Save an initial form draft in the editor to view version history, preview, and publish.",
    emptyVersionsTitle: "No versions yet",
    emptyVersionsMessage: "No versions have been recorded for this form yet.",
    versionPrefix: "Version",
    publishedAtLabel: "Published at",
    notPublishedLabel: "Not published",
    currentPointerBadge: "CURRENT PUBLISHED",
    currentRulesLabel: "Current Rules Version",
    unconfiguredLabel: "Unconfigured (not yet published)",
    stateDraft: "DRAFT",
    statePublished: "PUBLISHED",
    stateRetired: "RETIRED",
    previewDialogTitle: "Read-Only Form Preview",
    previewReadOnlyBadge: "READ-ONLY",
    previewReadOnlyNotice:
      "Preview never mutates the current published pointer, never alters rules versions, and never creates submissions.",
    previewLocaleLabel: "Preview language",
    previewFallbackNotice:
      "English translation is absent — showing Russian fallback copy.",
    previewHeadingLabel: "Heading",
    previewIntroLabel: "Introduction",
    previewQuestionLabel: "Source Question",
    previewRulesLabel: "Community Rules",
    previewChoicesLabel: "Source Choices",
    previewRawFallbackLabel: "Form Text",
    choiceKindKnown: "KNOWN",
    choiceKindOther: "OTHER",
    choiceKindUnknown: "UNKNOWN",
    publishTitle: "Publish Draft (Step-Up Required)",
    publishSubtitle:
      "Publishing writes a new immutable version and atomically advances the community's current pointer.",
    publishNoCapNotice:
      "Form publication capability (form.publish) is not granted to this account. Version history and read-only preview remain available, while publishing is denied by the server.",
    publishNoDraftNotice:
      "No active draft is ready to publish. Save a draft in the form editor first.",
    publishTargetDraftLabel: "Draft to publish",
    publishNextVersionLabel: "New immutable version",
    publishImpactTitle: "Impact on new and in-progress onboarding attempts",
    publishImpactNewStarts:
      "New onboarding starts will bind to the newly published immutable form and rules version.",
    publishImpactIsolation:
      "If the rules text did not change, existing IN_PROGRESS attempts remain isolated on their frozen version without disruption.",
    publishImpactPolicyReplace:
      "If the rules text materially changed, rules_version increments and prior IN_PROGRESS attempts transition to EXPIRED (POLICY_REPLACED). Already SUBMITTED attempts are never altered.",
    publishStepUpHint:
      "Complete server Step-Up verification above to enable the publish confirmation button.",
    publishConfirmBtn: "Publish Form Version",
    publishingBtn: "Publishing…",
    publishSuccessTitle: "Form version published",
    publishSuccessBody:
      "Immutable published version recorded and community current pointer updated atomically.",
    publishOperationLabel: "Form Version Publication",
    closeBtn: "Close",
  },
};

function versionStateTone(state: FormVersionState): StatusTone {
  switch (state) {
    case "PUBLISHED":
      return "ok";
    case "DRAFT":
      return "info";
    case "RETIRED":
    default:
      return "neutral";
  }
}

function versionStateLabel(state: FormVersionState, copy: VersionsCopy): string {
  switch (state) {
    case "PUBLISHED":
      return copy.statePublished;
    case "DRAFT":
      return copy.stateDraft;
    case "RETIRED":
    default:
      return copy.stateRetired;
  }
}

function choiceKindLabel(kind: string, copy: VersionsCopy): string {
  switch (kind) {
    case "OTHER":
      return copy.choiceKindOther;
    case "UNKNOWN":
      return copy.choiceKindUnknown;
    case "KNOWN":
    default:
      return copy.choiceKindKnown;
  }
}

function shouldResetStepUp(code: string): boolean {
  const upper = code.toUpperCase();
  return (
    upper === "STEP_UP_REQUIRED" ||
    upper === "STEP_UP_EXPIRED" ||
    upper === "PROOF_BOUND_TO_OTHER_OPERATION" ||
    upper === "CHALLENGE_EXPIRED" ||
    upper === "INVALID_STATE"
  );
}

const operatorVersions: Record<Locale, VersionsCopy> = {
  ru: {
    ...COPY.ru,
    title: "Сохранённые версии",
    subtitle: "Откройте версию, чтобы проверить тексты и варианты ответа на обоих языках.",
    previewLatestBtn: "Посмотреть анкету",
    currentPointerBadge: "Сейчас опубликована",
    unconfiguredLabel: "Ещё не опубликована",
    stateDraft: "Черновик",
    statePublished: "Опубликована",
    stateRetired: "В архиве",
    previewDialogTitle: "Предпросмотр анкеты",
    previewReadOnlyBadge: "Просмотр",
    previewReadOnlyNotice: "Вы видите сохранённую версию. Ответы не отправляются.",
    choiceKindKnown: "Готовый ответ",
    choiceKindOther: "Свободный ответ",
    choiceKindUnknown: "Затрудняюсь",
    publishTitle: "Публикация",
    publishSubtitle: "Участникам будет доступен последний сохранённый черновик.",
    publishNoCapNotice: "У вас нет права публиковать анкеты.",
    publishNextVersionLabel: "После публикации",
    publishImpactTitle: "Что изменится для участников",
    publishImpactNewStarts: "Новые участники увидят эту анкету и её правила.",
    publishImpactIsolation: "Если правила прежние, начатые анкеты можно закончить в прежней версии.",
    publishImpactPolicyReplace:
      "При существенном изменении правил незавершённые анкеты придётся заполнить заново. Отправленные заявки сохранятся.",
    publishStepUpHint: "Сначала подтвердите действие, затем опубликуйте анкету.",
    publishConfirmBtn: "Опубликовать анкету",
    publishSuccessBody: "Новая анкета доступна участникам.",
  },
  en: {
    ...COPY.en,
    title: "Saved versions",
    subtitle: "Preview each saved form in both languages.",
    currentPointerBadge: "Current form",
    unconfiguredLabel: "Not published",
    previewReadOnlyNotice: "You are viewing a saved form. Answers are not submitted.",
    publishTitle: "Publish form",
    publishSubtitle: "The latest saved draft will become available to members.",
    publishNoCapNotice: "You cannot publish forms.",
    publishNextVersionLabel: "After publishing",
    publishImpactTitle: "What changes for members",
    publishImpactNewStarts: "New members will see the new form and rules.",
    publishImpactIsolation: "If the rules stay the same, members can finish forms they already started.",
    publishImpactPolicyReplace:
      "Major rule changes require members to restart unfinished forms. Submitted applications stay intact.",
    publishStepUpHint: "Confirm the action before publishing.",
    publishSuccessBody: "Members can now use the new form.",
  },
};

// Use the same onboarding assurance service as other form operations. A pending
// request only enables publication after the server confirms its approval.
function PublicationConfirmation({
  scope,
  form,
  ready,
  disabled,
  onReady,
  reset,
}: {
  scope: ScopeSelector;
  form: string;
  ready: boolean;
  disabled: boolean;
  onReady: (value: StepUpReadyPayload) => void;
  reset: () => void;
}) {
  const { locale } = useI18n();
  const ru = locale === "ru";
  const [pending, setPending] = useState<StepUpReadyPayload>();
  const [number, setNumber] = useState("");
  const [busy, wait] = useState(false);
  const [message, report] = useState("");
  const live = useRef(true);
  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
    };
  }, [live]);

  async function verify() {
    if (busy || disabled) return;
    wait(true);
    report("");
    try {
      if (pending) {
        const id = number.trim();
        const { result } = await readAssurance(scope, id);
        if (!live.current) return;
        if (
          result.record_kind !== "APPROVAL" ||
          result.reference_id !== id ||
          result.binding.intent_id !== pending.intentId
        )
          throw Error();
        if (result.state === "PENDING") {
          report(ru ? "Решение ещё не принято." : "Still awaiting a decision.");
          return;
        }
        if (result.state !== "APPROVED" || !(Date.parse(pending.expiresAt) > Date.now())) throw Error();
        onReady({ ...pending, approvalId: id });
        return;
      }
      const { result } = await establishOnboardingStepUp(scope, "CR-04.form.publish.v1", form);
      if (!live.current) return;
      if (
        result.state !== "ACTIVE" ||
        !result.reference_id ||
        !result.intent_id ||
        !(Date.parse(result.expires_at) > Date.now())
      )
        throw Error();
      const confirmation = {
        proofId: result.reference_id,
        intentId: result.intent_id,
        approvalId: result.approval_id,
        expiresAt: result.expires_at,
      };
      if (result.approval_status === "PENDING") {
        setPending(confirmation);
        setNumber(result.approval_id ?? "");
      } else if (
        result.next_action === "PROCEED" &&
        ["NOT_REQUIRED", "APPROVED"].includes(result.approval_status)
      ) {
        onReady(confirmation);
      } else throw Error();
    } catch {
      report(
        ru
          ? "Подтверждение не получено. Проверьте доступ и срок действия запроса."
          : "Verification failed. Check your access and request expiry.",
      );
    } finally {
      if (live.current) wait(false);
    }
  }

  return (
    <div className="stack-sm" data-testid="form-publish-stepup-panel">
      {ready ? (
        <p role="status">
          {ru
            ? "Публикация подтверждена. Теперь можно опубликовать анкету."
            : "Verified. You can now publish the form."}
        </p>
      ) : (
        <>
          {pending && (
            <>
              <p>
                {ru
                  ? "Попросите другого проверяющего одобрить действие"
                  : "Ask another reviewer to approve this action"}{" "}
                · {pending.intentId}
              </p>
              <label>
                {ru ? "Номер запроса" : "Request number"}
                <input value={number} disabled={busy} onChange={(e) => setNumber(e.target.value)} />
              </label>
            </>
          )}
          <button
            type="button"
            className="btn btn-secondary"
            disabled={disabled || busy || (!!pending && !number.trim())}
            data-testid={
              pending ? "form-publish-stepup-check-approval-btn" : "form-publish-stepup-start-btn"
            }
            onClick={() => void verify()}
          >
            {busy
              ? "…"
              : pending
                ? ru
                  ? "Проверить решение"
                  : "Check decision"
                : ru
                  ? "Подтвердить публикацию"
                  : "Verify publication"}
          </button>
        </>
      )}
      {message && <p role="status">{message}</p>}
      {(pending || ready) && (
        <button type="button" className="btn btn-ghost" onClick={reset} disabled={busy || disabled}>
          {ru ? "Получить новое подтверждение" : "Start verification again"}
        </button>
      )}
    </div>
  );
}

/**
 * DEV-27 Stream 4: Form Versions, Read-Only Preview & Step-Up Publication panel (`FC-FORM-CONFIG`).
 *
 * - Lists immutable form version history (`CR-04.form.versions.list.v1`) with cursor pagination.
 * - Opens a strictly read-only RU/EN preview (`CR-04.form.preview.v1`) inside `SafeDialog`.
 * - Gates publication (`CR-04.form.publish.v1`) behind role-free `can_publish`, an explicit
 *   impact summary, and a fresh intent-bound single-use proof.
 */
export function FormVersionsPreviewPanel({
  operator = false,
  tenantId,
  communityId,
  formId = null,
  activeDraftVersion,
  currentPublishedVersion,
  currentRulesVersion,
  canListVersions,
  canPreview,
  canPublish,
  pendingEdits = false,
  refreshToken = 0,
  draftPayload = null,
  onPublished,
  onRefreshEditor,
}: FormVersionsPreviewPanelProps) {
  const { locale, formatUtcDateTime, translateErrorCode } = useI18n();
  const { announce } = useLiveAnnouncer();
  const copy = (operator ? operatorVersions : COPY)[locale];


  const scope = useMemo<ScopeSelector>(
    () => ({ kind: "TENANT", tenant_id: tenantId }),
    [tenantId],
  );

  const [editorProj, setEditorProj] = useState<OnboardingEditorProjection | null>(null);
  const [loadPhase, setLoadPhase] = useState<LoadPhase>("LOADING");
  const [loadError, setLoadError] = useState<ApiError | null>(null);
  const [versions, setVersions] = useState<readonly FormVersionListItem[]>([]);
  const [archiveOnly, setArchiveOnly] = useState(false);
  const hasArchive = operator && versions.some(item => item.state === "RETIRED");
  const [nextAfterVersion, setNextAfterVersion] = useState<number | null>(null);
  const [loadingMore, setLoadingMore] = useState<boolean>(false);

  // Preview dialog state (strictly read-only).
  const [previewOpen, setPreviewOpen] = useState<boolean>(false);
  const [previewLoading, setPreviewLoading] = useState<boolean>(false);
  const [previewError, setPreviewError] = useState<ApiError | null>(null);
  const [previewData, setPreviewData] = useState<FormPreviewResult | null>(null);
  const [previewLocale, setPreviewLocale] = useState<Locale>(locale);

  // Step-Up publish state.
  const devicePublication = operator && tenantId.startsWith("ft-project-");
  const [stepUp, setStepUp] = useState<PublicationProof | null>(null);
  const [stepUpKey, setStepUpKey] = useState<number>(0);
  const [publishing, setPublishing] = useState<boolean>(false);
  const [publishError, setPublishError] = useState<ApiError | null>(null);
  const [publishUnknownCorrId, setPublishUnknownCorrId] = useState<string | null>(null);
  const [publishOffline, setPublishOffline] = useState<boolean>(false);
  const [lastPublished, setLastPublished] = useState<FormPublishResult | null>(null);

  const resolvedFormId = formId ?? editorProj?.active_form_id ?? null;
  const resolvedDraftVersion =
    activeDraftVersion !== undefined
      ? activeDraftVersion
      : (editorProj?.active_draft_version ??
        versions.find((v) => v.state === "DRAFT")?.version ??
        null);
  const resolvedPublishedVersion =
    currentPublishedVersion !== undefined
      ? currentPublishedVersion
      : (editorProj?.current_published_version ??
        versions.find((v) => v.state === "PUBLISHED")?.version ??
        null);
  const resolvedRulesVersion =
    currentRulesVersion !== undefined
      ? currentRulesVersion
      : (editorProj?.current_rules_version ?? null);

  const effectiveCanList =
    canListVersions !== undefined
      ? canListVersions
      : (editorProj?.capabilities.can_list_versions ?? true);
  const effectiveCanPreview =
    canPreview !== undefined
      ? canPreview
      : (editorProj?.capabilities.can_preview ?? true);
  const effectiveCanPublish =
    pendingEdits ? false : canPublish !== undefined
      ? canPublish
      : (editorProj?.capabilities.can_publish ?? false);

  const loadVersions = useCallback(async () => {
    setLoadPhase("LOADING");
    setLoadError(null);
    try {
      let effectiveFormId = formId;
      let allowList = canListVersions ?? true;

      const projEnv = await readOnboardingProjection({
        scope,
        community_id: communityId,
        view: "EDITOR",
      }).catch(() => null);

      if (operator && projEnv?.result.editor?.community_id !== communityId) throw Error();
      if (projEnv?.result.editor) {
        setEditorProj(projEnv.result.editor);
        if (!effectiveFormId) {
          effectiveFormId = projEnv.result.editor.active_form_id;
        }
        if (canListVersions === undefined) {
          allowList = projEnv.result.editor.capabilities.can_list_versions;
        }
      }

      if (!effectiveFormId || !allowList) {
        setVersions([]);
        setNextAfterVersion(null);
        setLoadPhase("READY");
        return;
      }

      const listEnv = await listFormVersions({
        scope,
        form_id: effectiveFormId,
        limit: 25,
      });
      setArchiveOnly(false);
      setVersions(listEnv.result.versions);
      setNextAfterVersion(listEnv.result.next_after_version);
      setLoadPhase("READY");
    } catch (rawErr: unknown) {
      if (isApiError(rawErr)) {
        setLoadError(rawErr);
        if (rawErr.unknown) {
          setLoadPhase("UNKNOWN");
        } else if (rawErr.offline) {
          setLoadPhase("OFFLINE_LIMITED");
        } else {
          setLoadPhase("ERROR");
        }
      } else {
        setLoadError({ code: "TEMPORARILY_UNAVAILABLE", retryable: true });
        setLoadPhase("ERROR");
      }
    }
  }, [canListVersions, communityId, formId, scope, operator]);

  useEffect(() => {
    setStepUp(null);
    setStepUpKey((k) => k + 1);
    setPublishError(null);
    setPublishUnknownCorrId(null);
    setPublishOffline(false);
    setLastPublished(null);
  }, [communityId, resolvedFormId, tenantId]);

  useEffect(() => {
    if (operator) {
      setStepUp(null);
      setStepUpKey(k => k + 1);
    }
  }, [operator, resolvedDraftVersion, effectiveCanPublish, pendingEdits]);

  useEffect(() => {
    void loadVersions();
  }, [loadVersions, refreshToken]);

  const handleLoadMore = async () => {
    if (!resolvedFormId || nextAfterVersion === null || loadingMore) {
      return;
    }
    setLoadingMore(true);
    try {
      const moreEnv = await listFormVersions({
        scope,
        form_id: resolvedFormId,
        after_version: nextAfterVersion,
        limit: 25,
      });
      setVersions((prev) => [...prev, ...moreEnv.result.versions]);
      setNextAfterVersion(moreEnv.result.next_after_version);
    } catch (rawErr: unknown) {
      if (isApiError(rawErr)) {
        setLoadError(rawErr);
      }
    } finally {
      setLoadingMore(false);
    }
  };

  const openPreview = async (targetVersion: number) => {
    if (!resolvedFormId || !effectiveCanPreview) {
      return;
    }
    setPreviewOpen(true);
    setPreviewLoading(true);
    setPreviewError(null);
    setPreviewData(null);
    setPreviewLocale(locale);
    try {
      const env = await previewFormVersion({
        scope,
        form_id: resolvedFormId,
        form_version: targetVersion,
      });
      setPreviewData(env.result);
    } catch (rawErr: unknown) {
      if (isApiError(rawErr)) {
        setPreviewError(rawErr);
      } else {
        setPreviewError({ code: "TEMPORARILY_UNAVAILABLE", retryable: true });
      }
    } finally {
      setPreviewLoading(false);
    }
  };

  const handleStepUpReady = useCallback((payload: StepUpReadyPayload) => {
    setStepUp(payload);
    setPublishError(null);
    setPublishUnknownCorrId(null);
    setPublishOffline(false);
  }, []);

  useEffect(() => {
    if (!operator || !stepUp) return;
    const timer = window.setTimeout(() => {
      setStepUp(null);
      setStepUpKey(k => k + 1);
    }, Math.min(2147483647, Math.max(0, Date.parse(stepUp.expiresAt) - Date.now())));
    return () => window.clearTimeout(timer);
  }, [operator, stepUp]);

  const handlePublish = async () => {
    if (
      publishing ||
      !effectiveCanPublish ||
      !resolvedFormId ||
      resolvedDraftVersion === null ||
      !stepUp
    ) {
      return;
    }

    setPublishing(true);
    setPublishError(null);
    setPublishUnknownCorrId(null);
    setPublishOffline(false);
    setLastPublished(null);

    try {
      let pubEnv;
      if (devicePublication) {
        const request = stepUp.request;
        if (!request || request.scope !== scope || request.expected_version !== resolvedDraftVersion ||
            request.input.form_id !== resolvedFormId || request.input.community_id !== communityId ||
            !(Date.parse(stepUp.expiresAt) > Date.now()) || pendingEdits) throw Error();
        // Submit precisely the saved snapshot that was confirmed, once.
        setStepUp(null);
        setStepUpKey(k => k + 1);
        pubEnv = await callContract<FormPublishResult>(publishCommand,
          { ...request, security_references: { proof_id: stepUp.proofId } }, { mutation: true });
        if (pubEnv.result.form_id !== resolvedFormId || pubEnv.result.version !== resolvedDraftVersion + 1)
          throw Error();
      } else {
        let choicesToPublish: readonly FormChoiceInput[];
        let rulesTextToPublish: string;
        let rulesI18nToPublish: LocalizedText | undefined;

        if (draftPayload && draftPayload.version === resolvedDraftVersion) {
          choicesToPublish = draftPayload.choices;
          rulesTextToPublish = draftPayload.rules_text;
          rulesI18nToPublish = draftPayload.rules_i18n;
        } else {
          // Authoritative read-only fetch of the exact saved draft before publishing.
          const prevEnv = await previewFormVersion({
            scope,
            form_id: resolvedFormId,
            form_version: resolvedDraftVersion,
          });
          choicesToPublish = prevEnv.result.choices.map((ch) => ({
            choice_id: ch.choice_id,
            label: ch.label,
            kind: ch.kind,
            label_i18n: ch.label_i18n,
          }));
          rulesTextToPublish = prevEnv.result.rules_i18n?.ru ?? prevEnv.result.rules_text;
          rulesI18nToPublish = prevEnv.result.rules_i18n;
        }

        pubEnv = await publishFormVersion({
          scope,
          community_id: communityId,
          form_id: resolvedFormId,
          choices: choicesToPublish,
          rules_text: rulesTextToPublish,
          rules_i18n: rulesI18nToPublish,
          expected_version: resolvedDraftVersion,
          proof_id: stepUp.proofId,
        });

      }
      const outcome = pubEnv.result;
      setLastPublished(outcome);
      // Clear consumed single-use Step-Up proof cleanly.
      setStepUp(null);
      setStepUpKey((k) => k + 1);
      announce(copy.publishSuccessTitle, "polite");

      await loadVersions();
      await onPublished?.(outcome);
      await onRefreshEditor?.();
    } catch (rawErr: unknown) {
      if (isApiError(rawErr)) {
        if (rawErr.unknown) {
          setPublishUnknownCorrId(rawErr.correlation_id ?? null);
          setStepUp(null);
          setStepUpKey((k) => k + 1);
        } else if (rawErr.offline) {
          setPublishOffline(true);
        } else {
          setPublishError(rawErr);
          if (shouldResetStepUp(rawErr.code)) {
            setStepUp(null);
            setStepUpKey((k) => k + 1);
          }
        }
      } else {
        setPublishError({ code: "TEMPORARILY_UNAVAILABLE", retryable: true });
      }
    } finally {
      setPublishing(false);
    }
  };

  // Compute preview localized text without mutating any server state.
  const previewResolved = useMemo(() => {
    if (!previewData) {
      return null;
    }
    const i18n = previewData.rules_i18n;
    let rawText = previewData.rules_text;
    let fallbackUsed = previewData.locale_fallback;

    if (i18n) {
      if (previewLocale === "en") {
        if (i18n.en && i18n.en.trim().length > 0) {
          rawText = i18n.en;
          fallbackUsed = false;
        } else {
          rawText = i18n.ru;
          fallbackUsed = true;
        }
      } else {
        rawText = i18n.ru;
        fallbackUsed = false;
      }
    }

    const parsed = parseFormText(rawText);
    const localizedChoices = previewData.choices.map((ch) => {
      let label = ch.label;
      if (ch.label_i18n) {
        if (previewLocale === "en" && ch.label_i18n.en && ch.label_i18n.en.trim().length > 0) {
          label = ch.label_i18n.en;
        } else if (ch.label_i18n.ru && ch.label_i18n.ru.trim().length > 0) {
          label = ch.label_i18n.ru;
        }
      }
      return {
        choice_id: ch.choice_id,
        kind: ch.kind,
        label,
      };
    });

    return {
      rawText,
      parsed,
      fallbackUsed,
      choices: localizedChoices,
    };
  }, [previewData, previewLocale]);

  const primaryPreviewVersion =
    resolvedDraftVersion ??
    resolvedPublishedVersion ??
    (versions.length > 0 ? versions[versions.length - 1].version : null);

  return (
    <section data-s4r6=""
      className="stack-md"
      data-testid="form-versions-panel"
      aria-labelledby="form-versions-heading"
    >
      <div className="card stack-sm">
        <div className="row-between">
          <div className="stack-xs">
            <h2 id="form-versions-heading" style={{ margin: 0, fontSize: "1.125rem" }}>
              {copy.title}
            </h2>
            <p className="text-muted text-sm" style={{ margin: 0 }}>
              {copy.subtitle}
            </p>
          </div>
          <div className="row-wrap">
            {resolvedFormId && primaryPreviewVersion !== null && effectiveCanPreview && (
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="form-preview-btn"
                onClick={() => void openPreview(primaryPreviewVersion)}
              >
                {copy.previewLatestBtn} (v{primaryPreviewVersion})
              </button>
            )}
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="form-versions-refresh-btn"
              disabled={loadPhase === "LOADING"}
              onClick={() => void loadVersions()}
            >
              {copy.refreshBtn}
            </button>
          </div>
        </div>

        {(!operator || resolvedRulesVersion !== null) && <div className="row-wrap">
          {!operator && (resolvedPublishedVersion !== null ? (
            <StatusBadge
              tone="ok"
              icon="✓"
              label={`${copy.currentPointerBadge}: v${resolvedPublishedVersion}`}
              testId="form-current-published-badge"
            />
          ) : (
            <StatusBadge
              tone="warn"
              icon="!"
              label={copy.unconfiguredLabel}
              testId="form-current-published-badge"
            />
          ))}
          {resolvedRulesVersion !== null && (
            <StatusBadge
              tone="info"
              icon="i"
              label={`${copy.currentRulesLabel}: r${resolvedRulesVersion}`}
              testId="form-current-rules-badge"
            />
          )}
        </div>}

        {loadPhase === "LOADING" && <LoadingState compact />}

        {loadPhase === "OFFLINE_LIMITED" && (
          <OfflineLimitedBanner onRetry={() => void loadVersions()} />
        )}

        {loadPhase === "UNKNOWN" && (
          <UnknownOutcomeBanner
            correlationId={loadError?.correlation_id ?? null}
            onCheckState={() => void loadVersions()}
            checkLabel={copy.refreshBtn}
          />
        )}

        {loadPhase === "ERROR" && (
          <ErrorState
            code={loadError?.code ?? "TEMPORARILY_UNAVAILABLE"}
            correlationId={loadError?.correlation_id ?? null}
            onRetry={() => void loadVersions()}
          />
        )}

        {loadPhase === "READY" && (
          <div className="stack-sm" data-testid="form-versions-list">
            {!resolvedFormId ? (
              <EmptyState
                title={copy.noFormTitle}
                message={copy.noFormMessage}
                testId="form-versions-empty"
              />
            ) : !effectiveCanList ? (
              <div className="card-subtle text-xs text-muted" role="status">
                {translateErrorCode("FORBIDDEN")}
              </div>
            ) : versions.length === 0 ? (
              <EmptyState
                title={copy.emptyVersionsTitle}
                message={copy.emptyVersionsMessage}
                testId="form-versions-empty"
              />
            ) : (
              <>
                {hasArchive && <>
                  <label className="row-wrap touch-target form-archive-filter">
                    <input type="checkbox" checked={archiveOnly}
                      onChange={e => setArchiveOnly(e.target.checked)} />
                    {locale === "ru" ? "Только архивные версии" : "Archived versions only"}
                  </label>
                  {archiveOnly && <p className="text-sm text-muted">
                    {locale === "ru"
                      ? "Заменённые версии попадают сюда автоматически. Просмотр не меняет анкету и отправленные ответы."
                      : "Replaced versions are archived automatically. Previewing them leaves the form and submitted answers unchanged."}
                  </p>}
                </>}
                <div className="s4r6-list">{versions.filter(item => !hasArchive || !archiveOnly || item.state === "RETIRED").map((item) => {
                  const isCurrent =
                    item.state === "PUBLISHED" &&
                    resolvedPublishedVersion === item.version;
                  return (
                    <article
                      key={item.version}
                      className="card-subtle stack-xs"
                      data-testid={`form-version-item-v${item.version}`}
                    >
                      <div className="row-between">
                        <div className="row-wrap">
                          <strong className="text-sm">
                            {copy.versionPrefix} {operator ? "" : "v"}{item.version}
                          </strong>
                          <StatusBadge
                            tone={versionStateTone(item.state)}
                            label={versionStateLabel(item.state, copy)}
                            testId={`form-version-state-v${item.version}`}
                          />
                          {isCurrent && (
                            <StatusBadge
                              tone="ok"
                              icon="★"
                              label={copy.currentPointerBadge}
                            />
                          )}
                        </div>
                        {effectiveCanPreview && (
                          <button
                            type="button"
                            className="btn btn-secondary touch-target"
                            data-testid={`form-preview-btn-v${item.version}`}
                            onClick={() => void openPreview(item.version)}
                          >
                            {copy.previewRowBtn}
                          </button>
                        )}
                      </div>
                      {(!operator || item.published_at) && <p className="text-xs text-muted" style={{ margin: 0 }}>
                        {copy.publishedAtLabel}:{" "}
                        {item.published_at
                          ? formatUtcDateTime(item.published_at)
                          : copy.notPublishedLabel}
                      </p>}
                    </article>
                  );
                })}</div>
                {nextAfterVersion !== null && (
                  <div>
                    <button
                      type="button"
                      className="btn btn-secondary touch-target"
                      data-testid="form-versions-load-more-btn"
                      disabled={loadingMore}
                      onClick={() => void handleLoadMore()}
                    >
                      {copy.loadMoreBtn}
                    </button>
                  </div>
                )}
              </>
            )}
          </div>
        )}
      </div>

      {/* Step-Up Publication Section */}
      <div className="card stack-sm" data-testid="form-publish-section">
        <h3 style={{ margin: 0, fontSize: "1rem" }}>{copy.publishTitle}</h3>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.publishSubtitle}
        </p>

        {pendingEdits ? (
          <p role="status">{locale === "ru" ? "Чтобы опубликовать анкету, сначала сохраните изменения на вкладке «Анкета»." : "Save your changes on the Form tab before publishing."}</p>
        ) : !effectiveCanPublish ? (
          <div
            className="card-subtle state-panel--warn text-xs"
            role="status"
            data-testid="form-publish-forbidden-notice"
          >
            {copy.publishNoCapNotice}
          </div>
        ) : !resolvedFormId || resolvedDraftVersion === null ? (
          <div
            className="card-subtle text-xs text-muted"
            role="status"
            data-testid="form-publish-no-draft"
          >
            {copy.publishNoDraftNotice}
          </div>
        ) : (
          <div className="stack-sm">
            <dl className="status-dl">
              <div className="status-dl-row">
                <dt>{copy.publishTargetDraftLabel}</dt>
                <dd>v{resolvedDraftVersion}</dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.publishNextVersionLabel}</dt>
                <dd>v{resolvedDraftVersion + 1}</dd>
              </div>
            </dl>

            <div
              className="card-subtle state-panel--warn stack-xs"
              role="note"
              data-testid="form-publish-impact-note"
            >
              <strong className="text-sm">{copy.publishImpactTitle}</strong>
              <p className="text-xs text-muted" style={{ margin: 0 }}>
                {copy.publishImpactNewStarts}
              </p>
              <p className="text-xs text-muted" style={{ margin: 0 }}>
                {copy.publishImpactIsolation}
              </p>
              <p className="text-xs text-muted" style={{ margin: 0 }}>
                {copy.publishImpactPolicyReplace}
              </p>
            </div>

            {devicePublication ? (
              <FormDeviceConfirmation key={JSON.stringify([stepUpKey, tenantId, communityId, resolvedFormId, resolvedDraftVersion])}
                scope={scope} project={tenantId} community={communityId} form={resolvedFormId}
                version={resolvedDraftVersion} ready={!!stepUp} disabled={publishing} onReady={handleStepUpReady}
                reset={() => { setStepUp(null); setStepUpKey(k => k + 1); }} />
            ) : operator ? (
              <PublicationConfirmation key={stepUpKey} scope={scope} form={resolvedFormId}
                disabled={publishing} ready={!!stepUp} onReady={handleStepUpReady}
                reset={() => {setStepUp(null); setStepUpKey(k => k + 1);}} />
            ) : (
            <StepUpPanel
              key={stepUpKey}
              scope={{ kind: "TENANT", tenant_id: tenantId }}
              intentCommandId="CR-04.form.publish.v1"
              intentTargetId={resolvedFormId}
              testIdPrefix="form-publish-stepup"
              disabled={publishing}
              onReady={handleStepUpReady}
            />
            )}

            {!stepUp && (
              <p className="text-xs text-muted" style={{ margin: 0 }}>
                {copy.publishStepUpHint}
              </p>
            )}

            <div className="row-wrap">
              <button
                type="button"
                className="btn btn-primary touch-target"
                data-testid="form-publish-confirm-btn"
                disabled={publishing || !stepUp}
                onClick={() => void handlePublish()}
              >
                {publishing
                  ? copy.publishingBtn
                  : `${copy.publishConfirmBtn} (v${resolvedDraftVersion + 1})`}
              </button>
            </div>
          </div>
        )}

        {lastPublished && (
          <div
            className="card-subtle state-panel--ok stack-xs"
            role="status"
            aria-live="polite"
            data-testid="form-publish-success"
          >
            <strong className="text-sm">
              {copy.publishSuccessTitle}: v{lastPublished.version}
            </strong>
            <p className="text-xs text-muted" style={{ margin: 0 }}>
              {copy.publishSuccessBody}
            </p>
          </div>
        )}

        {publishOffline && (
          <OfflineLimitedBanner
            onRetry={() => void loadVersions()}
            testId="form-publish-offline"
          />
        )}

        {publishUnknownCorrId !== null && (
          <UnknownOutcomeBanner
            operationLabel={copy.publishOperationLabel}
            correlationId={publishUnknownCorrId || null}
            onCheckState={() => void loadVersions()}
            checkLabel={copy.refreshBtn}
            testId="form-publish-unknown"
          />
        )}

        {publishError && (
          <ErrorState
            code={publishError.code}
            message={translateErrorCode(publishError.code)}
            correlationId={publishError.correlation_id ?? null}
            retryable={publishError.code === "VERSION_CONFLICT"}
            onRetry={
              publishError.code === "VERSION_CONFLICT"
                ? () => void loadVersions()
                : undefined
            }
            retryLabel={copy.refreshBtn}
            testId="form-publish-error"
          />
        )}
      </div>

      {/* Strictly Read-Only Preview Modal */}
      <SafeDialog
        open={previewOpen}
        title={copy.previewDialogTitle}
        description={copy.previewReadOnlyNotice}
        onClose={() => setPreviewOpen(false)}
        closeLabel={copy.closeBtn}
        testId="form-preview-dialog"
        footer={
          <button
            type="button"
            className="btn btn-secondary touch-target"
            onClick={() => setPreviewOpen(false)}
          >
            {copy.closeBtn}
          </button>
        }
      >
        <div className="row-between">
          <StatusBadge
            tone="info"
            icon="i"
            label={copy.previewReadOnlyBadge}
            testId="form-preview-readonly-badge"
          />
          <div
            className="row-wrap"
            role="group"
            aria-label={copy.previewLocaleLabel}
            data-testid="form-preview-locale-switch"
          >
            <button
              type="button"
              className={`btn touch-target ${
                previewLocale === "ru" ? "btn-primary" : "btn-secondary"
              }`}
              data-testid="form-preview-locale-ru"
              aria-pressed={previewLocale === "ru"}
              onClick={() => setPreviewLocale("ru")}
            >
              RU
            </button>
            <button
              type="button"
              className={`btn touch-target ${
                previewLocale === "en" ? "btn-primary" : "btn-secondary"
              }`}
              data-testid="form-preview-locale-en"
              aria-pressed={previewLocale === "en"}
              onClick={() => setPreviewLocale("en")}
            >
              EN
            </button>
          </div>
        </div>

        {previewLoading && <LoadingState compact />}

        {previewError && (
          <ErrorState
            code={previewError.code}
            correlationId={previewError.correlation_id ?? null}
            retryable={false}
          />
        )}

        {!previewLoading && !previewError && previewData && previewResolved && (
          <div className="stack-sm">
            <div className="row-wrap text-xs text-muted">
              <span>
                {copy.versionPrefix}: <strong>v{previewData.version}</strong>
              </span>
              {(!operator || resolvedPublishedVersion !== null) && <><span>•</span>
              <span>
                {copy.currentPointerBadge}:{" "}
                <strong>
                  {resolvedPublishedVersion !== null
                    ? `v${resolvedPublishedVersion}`
                    : copy.unconfiguredLabel}
                </strong>
              </span></>}
            </div>

            {previewResolved.fallbackUsed && (
              <div className="card-subtle state-panel--warn text-xs" role="status">
                {copy.previewFallbackNotice}
              </div>
            )}

            {previewResolved.parsed ? (
              <div className="stack-sm">
                <div className="card-subtle stack-xs">
                  <span className="field-label" style={{ marginBottom: 0 }}>
                    {copy.previewHeadingLabel}
                  </span>
                  <strong>{previewResolved.parsed.heading}</strong>
                </div>
                <div className="card-subtle stack-xs">
                  <span className="field-label" style={{ marginBottom: 0 }}>
                    {copy.previewIntroLabel}
                  </span>
                  <p className="text-sm" style={{ margin: 0 }}>
                    {previewResolved.parsed.intro}
                  </p>
                </div>
                <div className="card-subtle stack-xs">
                  <span className="field-label" style={{ marginBottom: 0 }}>
                    {copy.previewQuestionLabel}
                  </span>
                  <p className="text-sm" style={{ margin: 0, fontWeight: 600 }}>
                    {previewResolved.parsed.question}
                  </p>
                </div>
                <div className="card-subtle stack-xs">
                  <span className="field-label" style={{ marginBottom: 0 }}>
                    {copy.previewRulesLabel}
                  </span>
                  <p
                    className="text-sm"
                    style={{ margin: 0, whiteSpace: "pre-wrap" }}
                  >
                    {previewResolved.parsed.rules_body}
                  </p>
                </div>
              </div>
            ) : (
              <div className="card-subtle stack-xs">
                <span className="field-label" style={{ marginBottom: 0 }}>
                  {copy.previewRawFallbackLabel}
                </span>
                <p className="text-sm" style={{ margin: 0, whiteSpace: "pre-wrap" }}>
                  {previewResolved.rawText}
                </p>
              </div>
            )}

            <div className="card-subtle stack-xs">
              <span className="field-label" style={{ marginBottom: 0 }}>
                {copy.previewChoicesLabel}
              </span>
              <ul
                className="stack-xs"
                style={{ listStyle: "none", margin: 0, padding: 0 }}
              >
                {previewResolved.choices.map((choice) => (
                  <li key={choice.choice_id} className="row-between">
                    <span className="text-sm">{choice.label}</span>
                    <StatusBadge
                      tone={
                        choice.kind === "KNOWN"
                          ? "ok"
                          : choice.kind === "OTHER"
                            ? "info"
                            : "neutral"
                      }
                      label={choiceKindLabel(choice.kind, copy)}
                    />
                  </li>
                ))}
              </ul>
            </div>
          </div>
        )}
      </SafeDialog>
    </section>
  );
}

export default FormVersionsPreviewPanel;
