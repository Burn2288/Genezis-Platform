import "../components/S4R6.css";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  callContract,
  isApiError,
  newIdempotencyKey,
  newRequestId,
} from "../api/client";
import {
  containsHtmlOrForbiddenControl,
  MAX_OTHER_TEXT_SCALARS,
  normalizeNfcTrim,
  readFrozenForm,
  scalarLength,
} from "../api/onboarding";
import type {
  ApiError,
  FormChoiceView,
  ScopeSelector,
  SourceAnswer,
} from "../api/types";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import { SafeDialog } from "../components/SafeDialog";
import { ErrorState, LoadingState } from "../components/StateViews";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import { useI18n, type Locale } from "../i18n";

export interface SourceCorrectionPanelProps {
  readonly tenantId: string;
  readonly communityId: string;
  readonly submissionId: string;
  readonly submissionVersion: number | null;
  readonly formId: string | null;
  readonly formVersion: number | null;
  readonly state: string;
  readonly reusedFromSubmissionId?: string | null;
  readonly deletionState?: string | null;
  readonly correctionId?: string | null;
  readonly correctionState?: string | null;
  readonly onMutated?: () => void;
}

interface SourceReadResult {
  readonly submission_id: string;
  readonly form_version: number;
  readonly answer: SourceAnswer;
  readonly observed_campaign_id: string | null;
  readonly quality: "OBSERVED" | "SELF_REPORTED" | "CONFLICT" | "UNKNOWN" | string;
}

interface SubmissionCorrectResult {
  readonly submission_id: string;
  readonly version: number;
  readonly state: "CORRECTED";
  readonly correction_id: string;
}

interface SubmissionDeleteResult {
  readonly submission_id: string;
  readonly version: number;
  readonly state: "DELETION_PENDING";
  readonly correction_id: string;
}

interface CorrectionReadResult {
  readonly correction_id: string;
  readonly state: "ACCEPTED" | "APPLYING" | "CONFIRMED" | "FAILED" | string;
  readonly version: number;
  readonly remaining_projections: readonly string[];
}

interface PanelCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly loadingLabel: string;
  readonly refreshBtn: string;
  readonly deniedTitle: string;
  readonly deniedBody: string;
  readonly answerLabel: string;
  readonly observedCampaignLabel: string;
  readonly observedCampaignNone: string;
  readonly qualityLabel: string;
  readonly frozenFormVersionLabel: string;
  readonly correctOpenBtn: string;
  readonly correctCancelBtn: string;
  readonly correctFormTitle: string;
  readonly correctFormHint: string;
  readonly otherInputLabel: string;
  readonly otherInputPlaceholder: string;
  readonly otherRequiredError: string;
  readonly otherTooLongError: string;
  readonly otherForbiddenCharsError: string;
  readonly submitCorrectBtn: string;
  readonly submittingCorrectBtn: string;
  readonly versionConflictTitle: string;
  readonly versionConflictBody: string;
  readonly reloadVersionBtn: string;
  readonly savedBannerTitle: string;
  readonly savedBannerBody: string;
  readonly deleteOpenBtn: string;
  readonly deleteDialogTitle: string;
  readonly deleteDialogBody: string;
  readonly deleteDialogHint: string;
  readonly deleteConfirmBtn: string;
  readonly deletingBtn: string;
  readonly cancelBtn: string;
  readonly deleteBannerTitle: string;
  readonly deleteBannerBody: string;
  readonly correctionStatusLabel: string;
  readonly remainingProjectionsLabel: string;
  readonly refreshStatusBtn: string;
  readonly reusedBlockedNotice: string;
  readonly notSubmittedNotice: string;
  readonly deletedReadNotice: string;
  readonly noChoicesNotice: string;
  readonly qualityLabels: Record<string, string>;
  readonly correctionStateLabels: Record<string, string>;
}

const COPY: Record<Locale, PanelCopy> = {
  ru: {
    title: "Ответ об источнике, исправление и удаление",
    subtitle:
      "Чтение собственного ответа (CR-05.source.read.v1), исправление по зафиксированной версии формы и удаление по запросу приватности.",
    loadingLabel: "Загрузка сохранённого ответа с сервера…",
    refreshBtn: "Обновить",
    deniedTitle: "Нет прав на чтение индивидуального ответа",
    deniedBody:
      "Право сводной аналитики не открывает просмотр отдельных ответов. Для просмотра требуется явное право source.answer.read.",
    answerLabel: "Выбранный источник",
    observedCampaignLabel: "Наблюдаемая кампания",
    observedCampaignNone: "Не зафиксирована",
    qualityLabel: "Качество данных",
    frozenFormVersionLabel: "Зафиксированная версия формы",
    correctOpenBtn: "Исправить ответ",
    correctCancelBtn: "Скрыть форму",
    correctFormTitle: "Исправление ответа по зафиксированной версии формы",
    correctFormHint:
      "Доступны только варианты из исходной зафиксированной версии формы. Наблюдаемый маршрут и первое касание не изменяются.",
    otherInputLabel: "Уточнение для варианта «Другое» (1–120 символов)",
    otherInputPlaceholder: "Укажите источник (до 120 символов)…",
    otherRequiredError: "Для варианта «Другое» необходимо указать пояснение (1–120 символов).",
    otherTooLongError: "Текст не должен превышать 120 символов.",
    otherForbiddenCharsError: "HTML-теги (<, >) и управляющие символы запрещены.",
    submitCorrectBtn: "Сохранить исправление",
    submittingCorrectBtn: "Сохранение…",
    versionConflictTitle: "Конфликт версий (409 VERSION_CONFLICT)",
    versionConflictBody:
      "Запись была изменена другим запросом. Загрузите актуальную версию с сервера перед повторным сохранением.",
    reloadVersionBtn: "Загрузить актуальную версию",
    savedBannerTitle: "Исправление сохранено (CORRECTED)",
    savedBannerBody:
      "Ответ обновлён с увеличением версии; наблюдаемый маршрут, кампания и первое касание сохранены без изменений.",
    deleteOpenBtn: "Удалить ответ",
    deleteDialogTitle: "Удалить ответ об источнике?",
    deleteDialogBody:
      "Ответ будет немедленно скрыт из просмотров и активной аналитики (статус DELETION_PENDING) с фиксацией водяного знака приватности.",
    deleteDialogHint:
      "Операционная учётная запись, членство и выданные права доступа не удаляются и не изменяются.",
    deleteConfirmBtn: "Подтвердить удаление",
    deletingBtn: "Удаление…",
    cancelBtn: "Отмена",
    deleteBannerTitle: "Запрос на удаление принят (DELETION_PENDING)",
    deleteBannerBody:
      "Ответ немедленно скрыт из чтения и активной аналитики. Операционная учётная запись, членство и права доступа не затронуты.",
    correctionStatusLabel: "Статус операции приватности",
    remainingProjectionsLabel: "Ожидающие проекции",
    refreshStatusBtn: "Проверить статус",
    reusedBlockedNotice:
      "Эта запись создана повторным использованием формы (REUSED_FORM) и не редактируется напрямую — исправляйте исходную заявку.",
    notSubmittedNotice:
      "Исправление и удаление доступны только для отправленной анкеты (SUBMITTED).",
    deletedReadNotice:
      "Ответ удалён или ожидает подтверждения барьера восстановления и больше не отображается.",
    noChoicesNotice: "Список вариантов зафиксированной версии формы недоступен.",
    qualityLabels: {
      OBSERVED: "Подтверждено наблюдением (OBSERVED)",
      SELF_REPORTED: "Только ответ участника (SELF_REPORTED)",
      CONFLICT: "Расхождение с наблюдением (CONFLICT)",
      UNKNOWN: "Не определено (UNKNOWN)",
    },
    correctionStateLabels: {
      ACCEPTED: "Принято (ACCEPTED)",
      APPLYING: "Применяется (APPLYING)",
      CONFIRMED: "Подтверждено (CONFIRMED)",
      FAILED: "Ошибка (FAILED)",
    },
  },
  en: {
    title: "Source Answer, Correction & Deletion",
    subtitle:
      "Individual source answer read (CR-05.source.read.v1), frozen-version correction, and privacy deletion.",
    loadingLabel: "Loading recorded source answer from server…",
    refreshBtn: "Refresh",
    deniedTitle: "Individual answer access denied",
    deniedBody:
      "Aggregate analytics permissions never grant access to individual answers. Explicit source.answer.read capability is required.",
    answerLabel: "Selected source",
    observedCampaignLabel: "Observed campaign",
    observedCampaignNone: "None recorded",
    qualityLabel: "Evidence quality",
    frozenFormVersionLabel: "Frozen form version",
    correctOpenBtn: "Correct answer",
    correctCancelBtn: "Cancel editing",
    correctFormTitle: "Correct answer against frozen form version",
    correctFormHint:
      "Only choices from the original frozen form version are allowed. Observed route, campaign, and first touch stay unchanged.",
    otherInputLabel: "Details for 'Other' (1–120 characters)",
    otherInputPlaceholder: "Describe source (up to 120 characters)…",
    otherRequiredError: "Please provide details for 'Other' (1–120 characters).",
    otherTooLongError: "Details must not exceed 120 characters.",
    otherForbiddenCharsError: "HTML angle brackets (<, >) and control characters are forbidden.",
    submitCorrectBtn: "Save correction",
    submittingCorrectBtn: "Saving…",
    versionConflictTitle: "Version conflict (409 VERSION_CONFLICT)",
    versionConflictBody:
      "This submission was updated by another request. Reload the latest version from the server before saving again.",
    reloadVersionBtn: "Reload latest version",
    savedBannerTitle: "Correction saved (CORRECTED)",
    savedBannerBody:
      "Your answer was updated to the next version while observed route, campaign, and first touch remained preserved.",
    deleteOpenBtn: "Delete answer",
    deleteDialogTitle: "Delete source answer?",
    deleteDialogBody:
      "Your answer will be hidden immediately from reads and active analytics (DELETION_PENDING) with a sealed privacy watermark.",
    deleteDialogHint:
      "Operational identity, membership, and independent access grants remain untouched.",
    deleteConfirmBtn: "Confirm deletion",
    deletingBtn: "Deleting…",
    cancelBtn: "Cancel",
    deleteBannerTitle: "Deletion requested (DELETION_PENDING)",
    deleteBannerBody:
      "Your answer is immediately hidden from active reads and analytics. Operational identity, membership, and grants are untouched.",
    correctionStatusLabel: "Privacy job status",
    remainingProjectionsLabel: "Remaining projections",
    refreshStatusBtn: "Check status",
    reusedBlockedNotice:
      "This record was created via REUSED_FORM and cannot be corrected directly — update the source submission instead.",
    notSubmittedNotice:
      "Correction and deletion are only available once the submission is SUBMITTED.",
    deletedReadNotice:
      "This answer is deleted or awaiting restore-barrier confirmation and is no longer displayed.",
    noChoicesNotice: "Frozen form choices could not be loaded for this submission.",
    qualityLabels: {
      OBSERVED: "Observed (OBSERVED)",
      SELF_REPORTED: "Self-reported (SELF_REPORTED)",
      CONFLICT: "Conflict with observed (CONFLICT)",
      UNKNOWN: "Unknown (UNKNOWN)",
    },
    correctionStateLabels: {
      ACCEPTED: "Accepted (ACCEPTED)",
      APPLYING: "Applying (APPLYING)",
      CONFIRMED: "Confirmed (CONFIRMED)",
      FAILED: "Failed (FAILED)",
    },
  },
};

function qualityTone(quality: string): StatusTone {
  switch (quality) {
    case "OBSERVED":
      return "ok";
    case "SELF_REPORTED":
      return "info";
    case "CONFLICT":
      return "warn";
    default:
      return "neutral";
  }
}

function correctionStateTone(state: string): StatusTone {
  switch (state) {
    case "CONFIRMED":
      return "ok";
    case "APPLYING":
    case "ACCEPTED":
      return "warn";
    case "FAILED":
      return "danger";
    default:
      return "neutral";
  }
}

/**
 * DEV-28 Wave 3 (S5): Individual Source Read, Frozen-Version Correction & Privacy Deletion Panel.
 * Uses strictly canonical contracts (`CR-05.source.read.v1`, `CR-04.form.read.v1`,
 * `CR-13.submission.correct.v1`, `CR-13.submission.delete.v1`, `CR-13.correction.read.v1`).
 */
export function SourceCorrectionPanel({
  tenantId,
  communityId: _communityId,
  submissionId,
  submissionVersion,
  formId: _formId,
  formVersion,
  state,
  reusedFromSubmissionId,
  deletionState,
  correctionId,
  correctionState,
  onMutated,
}: SourceCorrectionPanelProps) {
  const { locale, translateErrorCode } = useI18n();
  const { announce } = useLiveAnnouncer();
  const copy = COPY[locale];

  const scope = useMemo<ScopeSelector>(
    () => ({ kind: "TENANT", tenant_id: tenantId }),
    [tenantId],
  );

  const [loading, setLoading] = useState<boolean>(true);
  const [sourceRead, setSourceRead] = useState<SourceReadResult | null>(null);
  const [readDenied, setReadDenied] = useState<boolean>(false);
  const [readDeleted, setReadDeleted] = useState<boolean>(false);
  const [loadError, setLoadError] = useState<ApiError | null>(null);

  const [frozenChoices, setFrozenChoices] = useState<readonly FormChoiceView[]>([]);
  const [choicesLoading, setChoicesLoading] = useState<boolean>(false);

  const [activeVersion, setActiveVersion] = useState<number>(submissionVersion ?? 1);
  const [editOpen, setEditOpen] = useState<boolean>(false);
  const [selectedChoiceId, setSelectedChoiceId] = useState<string>("");
  const [otherText, setOtherText] = useState<string>("");
  const [validationError, setValidationError] = useState<string | null>(null);

  const [submittingCorrect, setSubmittingCorrect] = useState<boolean>(false);
  const [versionConflictError, setVersionConflictError] = useState<ApiError | null>(null);
  const [actionError, setActionError] = useState<ApiError | null>(null);
  const [savedCorrection, setSavedCorrection] = useState<SubmissionCorrectResult | null>(null);

  const [deleteDialogOpen, setDeleteDialogOpen] = useState<boolean>(false);
  const [deleting, setDeleting] = useState<boolean>(false);
  const [deleteResult, setDeleteResult] = useState<SubmissionDeleteResult | null>(null);

  const [activeCorrectionId, setActiveCorrectionId] = useState<string | null>(
    correctionId ?? null,
  );
  const [correctionRead, setCorrectionRead] = useState<CorrectionReadResult | null>(null);
  const [correctionLoading, setCorrectionLoading] = useState<boolean>(false);

  const reqSeqRef = useRef<number>(0);

  const isDeleted =
    readDeleted ||
    deleteResult !== null ||
    deletionState === "DELETION_PENDING" ||
    deletionState === "DELETED" ||
    state === "DELETION_PENDING" ||
    state === "DELETED";

  useEffect(() => {
    if (typeof submissionVersion === "number" && submissionVersion >= 1) {
      setActiveVersion(submissionVersion);
    }
  }, [submissionVersion]);

  useEffect(() => {
    if (correctionId) {
      setActiveCorrectionId(correctionId);
    }
  }, [correctionId]);

  const loadCorrectionStatus = useCallback(
    async (corrId: string) => {
      if (!tenantId || !corrId) {
        return;
      }
      setCorrectionLoading(true);
      try {
        const env = await callContract<CorrectionReadResult>(
          "CR-13.correction.read.v1",
          {
            request_id: newRequestId("corr-read"),
            scope,
            input: { correction_id: corrId },
          },
          { mutation: false },
        );
        setCorrectionRead(env.result);
      } catch {
        // Non-fatal: keep last known correction status if read fails transiently.
      } finally {
        setCorrectionLoading(false);
      }
    },
    [scope, tenantId],
  );

  const loadFrozenChoices = useCallback(async () => {
    if (!tenantId || !submissionId) {
      return;
    }
    setChoicesLoading(true);
    try {
      const env = await readFrozenForm({
        scope,
        submission_id: submissionId,
      });
      setFrozenChoices(env.result.choices);
    } catch {
      // Non-fatal when actor lacks SubmissionSelf (e.g. privacy_agent).
    } finally {
      setChoicesLoading(false);
    }
  }, [scope, submissionId, tenantId]);

  const loadSourceAnswer = useCallback(async () => {
    if (!tenantId || !submissionId) {
      setLoading(false);
      return;
    }
    const seq = ++reqSeqRef.current;
    setLoading(true);
    setLoadError(null);
    setReadDenied(false);

    if (
      deletionState === "DELETION_PENDING" ||
      deletionState === "DELETED" ||
      state === "DELETION_PENDING" ||
      state === "DELETED"
    ) {
      setSourceRead(null);
      setReadDeleted(true);
      setLoading(false);
      return;
    }

    try {
      const env = await callContract<SourceReadResult>(
        "CR-05.source.read.v1",
        {
          request_id: newRequestId("src-read"),
          scope,
          input: { submission_id: submissionId },
        },
        { mutation: false },
      );
      if (seq !== reqSeqRef.current) {
        return;
      }
      setSourceRead(env.result);
      setReadDeleted(false);
      setSelectedChoiceId(env.result.answer.choice_id);
      setOtherText(env.result.answer.other_text ?? "");
      void loadFrozenChoices();
    } catch (err: unknown) {
      if (seq !== reqSeqRef.current) {
        return;
      }
      if (isApiError(err)) {
        if (err.code === "FORBIDDEN" || err.httpStatus === 403) {
          setReadDenied(true);
          setSourceRead(null);
        } else if (err.code === "NOT_FOUND" || err.httpStatus === 404) {
          setReadDeleted(true);
          setSourceRead(null);
        } else if (err.code === "INVALID_STATE") {
          setSourceRead(null);
        } else {
          setLoadError(err);
        }
      } else {
        setLoadError({ code: "UNKNOWN", retryable: true, unknown: true });
      }
    } finally {
      if (seq === reqSeqRef.current) {
        setLoading(false);
      }
    }
  }, [deletionState, loadFrozenChoices, scope, state, submissionId, tenantId]);

  useEffect(() => {
    setEditOpen(false);
    setVersionConflictError(null);
    setActionError(null);
    setSavedCorrection(null);
    setDeleteResult(null);
    setReadDeleted(false);
  }, [submissionId, tenantId]);

  useEffect(() => {
    void loadSourceAnswer();
  }, [loadSourceAnswer]);

  useEffect(() => {
    if (activeCorrectionId) {
      void loadCorrectionStatus(activeCorrectionId);
    }
  }, [activeCorrectionId, loadCorrectionStatus]);

  const handleOpenEdit = useCallback(() => {
    setValidationError(null);
    setVersionConflictError(null);
    setActionError(null);
    if (sourceRead) {
      setSelectedChoiceId(sourceRead.answer.choice_id);
      setOtherText(sourceRead.answer.other_text ?? "");
    }
    setEditOpen(true);
    if (frozenChoices.length === 0) {
      void loadFrozenChoices();
    }
  }, [frozenChoices.length, loadFrozenChoices, sourceRead]);

  const selectedChoice = useMemo(
    () => frozenChoices.find((c) => c.choice_id === selectedChoiceId) ?? null,
    [frozenChoices, selectedChoiceId],
  );
  const isOtherSelected = selectedChoice?.kind === "OTHER";
  const otherScalarCount = scalarLength(normalizeNfcTrim(otherText));

  const handleSubmitCorrection = useCallback(async () => {
    if (!selectedChoiceId || submittingCorrect) {
      return;
    }
    setValidationError(null);
    setVersionConflictError(null);
    setActionError(null);

    let answerPayload: SourceAnswer = { choice_id: selectedChoiceId };
    if (isOtherSelected) {
      if (containsHtmlOrForbiddenControl(otherText)) {
        setValidationError(copy.otherForbiddenCharsError);
        return;
      }
      const norm = normalizeNfcTrim(otherText);
      const len = scalarLength(norm);
      if (len === 0) {
        setValidationError(copy.otherRequiredError);
        return;
      }
      if (len > MAX_OTHER_TEXT_SCALARS) {
        setValidationError(copy.otherTooLongError);
        return;
      }
      answerPayload = { choice_id: selectedChoiceId, other_text: norm };
    }

    setSubmittingCorrect(true);
    try {
      const env = await callContract<SubmissionCorrectResult>(
        "CR-13.submission.correct.v1",
        {
          request_id: newRequestId("sub-corr"),
          idempotency_key: newIdempotencyKey("sub-corr"),
          expected_version: activeVersion,
          scope,
          input: {
            submission_id: submissionId,
            answer: answerPayload,
            reason_code: "USER_CORRECTION",
          },
        },
        { mutation: true },
      );

      setActiveVersion(env.result.version);
      setSavedCorrection(env.result);
      setActiveCorrectionId(env.result.correction_id);
      setEditOpen(false);
      announce(copy.savedBannerTitle, "polite");

      await Promise.all([
        loadSourceAnswer(),
        loadCorrectionStatus(env.result.correction_id),
      ]);
      onMutated?.();
    } catch (err: unknown) {
      const apiErr: ApiError = isApiError(err)
        ? err
        : { code: "UNKNOWN", retryable: false, unknown: true };
      if (apiErr.code === "VERSION_CONFLICT") {
        setVersionConflictError(apiErr);
      } else {
        setActionError(apiErr);
      }
      announce(translateErrorCode(apiErr.code), "assertive");
    } finally {
      setSubmittingCorrect(false);
    }
  }, [
    activeVersion,
    announce,
    copy.otherForbiddenCharsError,
    copy.otherRequiredError,
    copy.otherTooLongError,
    copy.savedBannerTitle,
    isOtherSelected,
    loadCorrectionStatus,
    loadSourceAnswer,
    onMutated,
    otherText,
    scope,
    selectedChoiceId,
    submissionId,
    submittingCorrect,
    translateErrorCode,
  ]);

  const handleConfirmDelete = useCallback(async () => {
    if (deleting) {
      return;
    }
    setDeleting(true);
    setActionError(null);
    setVersionConflictError(null);

    try {
      const env = await callContract<SubmissionDeleteResult>(
        "CR-13.submission.delete.v1",
        {
          request_id: newRequestId("sub-del"),
          idempotency_key: newIdempotencyKey("sub-del"),
          expected_version: activeVersion,
          scope,
          input: {
            submission_id: submissionId,
            reason_code: "USER_DELETE",
          },
        },
        { mutation: true },
      );

      // Privacy invariant: IMMEDIATELY scrub answer from local component state.
      setSourceRead(null);
      setEditOpen(false);
      setSelectedChoiceId("");
      setOtherText("");
      setSavedCorrection(null);
      setReadDeleted(true);
      setDeleteDialogOpen(false);
      setActiveVersion(env.result.version);
      setDeleteResult(env.result);
      setActiveCorrectionId(env.result.correction_id);
      announce(copy.deleteBannerTitle, "polite");

      await loadCorrectionStatus(env.result.correction_id);
      onMutated?.();
    } catch (err: unknown) {
      const apiErr: ApiError = isApiError(err)
        ? err
        : { code: "UNKNOWN", retryable: false, unknown: true };
      setDeleteDialogOpen(false);
      if (apiErr.code === "VERSION_CONFLICT") {
        setVersionConflictError(apiErr);
      } else {
        setActionError(apiErr);
      }
      announce(translateErrorCode(apiErr.code), "assertive");
    } finally {
      setDeleting(false);
    }
  }, [
    activeVersion,
    announce,
    copy.deleteBannerTitle,
    deleting,
    loadCorrectionStatus,
    onMutated,
    scope,
    submissionId,
    translateErrorCode,
  ]);

  const handleReloadVersion = useCallback(() => {
    setVersionConflictError(null);
    setActionError(null);
    void loadSourceAnswer();
    onMutated?.();
  }, [loadSourceAnswer, onMutated]);

  const resolvedAnswerLabel = useMemo(() => {
    if (!sourceRead) {
      return null;
    }
    const found = frozenChoices.find((c) => c.choice_id === sourceRead.answer.choice_id);
    if (!found) {
      return sourceRead.answer.choice_id;
    }
    if (locale === "en" && found.label_i18n?.en) {
      return found.label_i18n.en;
    }
    if (locale === "ru" && found.label_i18n?.ru) {
      return found.label_i18n.ru;
    }
    return found.label;
  }, [frozenChoices, locale, sourceRead]);

  const isReused = Boolean(reusedFromSubmissionId);
  const isSubmitted = state === "SUBMITTED";
  const canMutate = !isDeleted && !isReused && isSubmitted && !readDenied && sourceRead !== null;

  const effectiveCorrState =
    correctionRead?.state ?? correctionState ?? null;

  return (
    <section data-s4r6=""
      className="card stack-sm"
      data-testid="source-read-panel"
      aria-labelledby="source-read-panel-heading"
      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
    >
      <div className="row-between">
        <div className="stack-xs" style={{ minWidth: 0 }}>
          <h2 id="source-read-panel-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
            {copy.title}
          </h2>
          <p className="text-muted text-sm" style={{ margin: 0 }}>
            {copy.subtitle}
          </p>
        </div>
        <button
          type="button"
          className="btn btn-secondary touch-target"
          data-testid="source-read-refresh-btn"
          disabled={loading}
          onClick={() => void loadSourceAnswer()}
        >
          {copy.refreshBtn}
        </button>
      </div>

      {loading ? (
        <LoadingState compact message={copy.loadingLabel} />
      ) : readDenied ? (
        <div
          className="card-subtle state-panel state-panel--warn stack-xs"
          data-testid="source-read-denied"
          role="status"
        >
          <strong className="text-sm">{copy.deniedTitle}</strong>
          <p className="text-sm text-muted" style={{ margin: 0 }}>
            {copy.deniedBody}
          </p>
        </div>
      ) : loadError ? (
        <ErrorState
          code={loadError.code}
          correlationId={loadError.correlation_id}
          retryable={loadError.retryable}
          onRetry={() => void loadSourceAnswer()}
        />
      ) : (
        <>
          {(deleteResult || isDeleted) && (
            <div
              className="card-subtle state-panel state-panel--warn stack-xs"
              data-testid="source-delete-status-banner"
              role="status"
              aria-live="polite"
            >
              <strong className="text-sm">{copy.deleteBannerTitle}</strong>
              <p className="text-sm text-muted" style={{ margin: 0 }}>
                {copy.deleteBannerBody}
              </p>
              {(deleteResult || activeCorrectionId) && (
                <div className="row-wrap text-xs text-muted">
                  {deleteResult && <code className="mono-id">v{deleteResult.version}</code>}
                  <code className="mono-id">
                    {deleteResult?.correction_id ?? activeCorrectionId}
                  </code>
                </div>
              )}
            </div>
          )}

          {savedCorrection && !isDeleted && (
            <div
              className="card-subtle state-panel state-panel--ok stack-xs"
              data-testid="source-correct-saved-banner"
              role="status"
              aria-live="polite"
            >
              <strong className="text-sm">{copy.savedBannerTitle}</strong>
              <p className="text-sm text-muted" style={{ margin: 0 }}>
                {copy.savedBannerBody}
              </p>
              <div className="row-wrap text-xs text-muted">
                <code className="mono-id">v{savedCorrection.version}</code>
                <code className="mono-id">{savedCorrection.correction_id}</code>
              </div>
            </div>
          )}

          {versionConflictError && (
            <div
              className="card-subtle state-panel state-panel--danger stack-xs"
              data-testid="source-correct-version-conflict"
              role="alert"
            >
              <strong className="text-sm">{copy.versionConflictTitle}</strong>
              <p className="text-sm text-muted" style={{ margin: 0 }}>
                {copy.versionConflictBody}
              </p>
              <div>
                <button
                  type="button"
                  className="btn btn-secondary touch-target"
                  data-testid="source-correct-reload-btn"
                  onClick={handleReloadVersion}
                >
                  {copy.reloadVersionBtn}
                </button>
              </div>
            </div>
          )}

          {actionError && (
            <ErrorState
              testId="source-action-error"
              code={actionError.code}
              correlationId={actionError.correlation_id}
              retryable={false}
            />
          )}

          {isDeleted ? (
            <p className="card-subtle text-sm text-muted" style={{ margin: 0 }}>
              {copy.deletedReadNotice}
            </p>
          ) : sourceRead ? (
            <dl className="status-dl">
              <div className="status-dl-row">
                <dt>{copy.qualityLabel}</dt>
                <dd>
                  <StatusBadge
                    tone={qualityTone(sourceRead.quality)}
                    label={copy.qualityLabels[sourceRead.quality] ?? sourceRead.quality}
                    testId="source-read-quality-badge"
                  />
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.answerLabel}</dt>
                <dd data-testid="source-read-answer-text">
                  <span>{resolvedAnswerLabel ?? sourceRead.answer.choice_id}</span>
                  {sourceRead.answer.other_text && (
                    <span className="text-muted"> — {sourceRead.answer.other_text}</span>
                  )}
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.observedCampaignLabel}</dt>
                <dd data-testid="source-read-observed-campaign">
                  {sourceRead.observed_campaign_id ? (
                    <code className="mono-id">{sourceRead.observed_campaign_id}</code>
                  ) : (
                    <span className="text-muted">{copy.observedCampaignNone}</span>
                  )}
                </dd>
              </div>
              <div className="status-dl-row">
                <dt>{copy.frozenFormVersionLabel}</dt>
                <dd>v{sourceRead.form_version ?? formVersion ?? 1}</dd>
              </div>
            </dl>
          ) : !isSubmitted ? (
            <p className="text-sm text-muted" style={{ margin: 0 }}>
              {copy.notSubmittedNotice}
            </p>
          ) : null}

          {isReused && !isDeleted && (
            <p className="card-subtle text-xs text-muted" style={{ margin: 0 }}>
              {copy.reusedBlockedNotice}
            </p>
          )}

          {!isDeleted && (
            <div className="row-wrap">
              <button
                type="button"
                className="btn btn-primary touch-target"
                data-testid="source-correct-open-btn"
                disabled={!canMutate}
                onClick={() => (editOpen ? setEditOpen(false) : handleOpenEdit())}
              >
                {editOpen ? copy.correctCancelBtn : copy.correctOpenBtn}
              </button>
              <button
                type="button"
                className="btn btn-danger touch-target"
                data-testid="source-delete-open-btn"
                disabled={!canMutate || deleting}
                onClick={() => setDeleteDialogOpen(true)}
              >
                {copy.deleteOpenBtn}
              </button>
            </div>
          )}

          {editOpen && !isDeleted && (
            <div
              className="card-subtle stack-sm"
              data-testid="source-correct-form"
              style={{ minWidth: 0 }}
            >
              <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.correctFormTitle}</h3>
              <p className="text-xs text-muted" style={{ margin: 0 }}>
                {copy.correctFormHint}
              </p>

              {choicesLoading ? (
                <LoadingState compact />
              ) : frozenChoices.length === 0 ? (
                <p className="text-xs text-muted" style={{ margin: 0 }}>
                  {copy.noChoicesNotice}
                </p>
              ) : (
                <div className="s4r6-options s4r6-list" role="radiogroup" aria-label={copy.answerLabel}>
                  {frozenChoices.map((choice) => {
                    const checked = selectedChoiceId === choice.choice_id;
                    const label =
                      locale === "en" && choice.label_i18n?.en
                        ? choice.label_i18n.en
                        : locale === "ru" && choice.label_i18n?.ru
                          ? choice.label_i18n.ru
                          : choice.label;
                    return (
                      <label
                        key={choice.choice_id}
                        className="card row-between touch-target"
                        style={{
                          padding: "10px 12px",
                          cursor: "pointer",
                          borderColor: checked
                            ? "var(--accent-primary, #0F766E)"
                            : undefined,
                        }}
                      >
                        <span className="row-wrap" style={{ gap: "8px" }}>
                          <input
                            type="radio"
                            name={`source-correct-${submissionId}`}
                            value={choice.choice_id}
                            checked={checked}
                            data-testid={`source-correct-choice-${choice.choice_id}`}
                            onChange={() => {
                              setSelectedChoiceId(choice.choice_id);
                              setValidationError(null);
                            }}
                          />
                          <span className="text-sm">{label}</span>
                        </span>
                        <code className="mono-id">{choice.kind}</code>
                      </label>
                    );
                  })}
                </div>
              )}

              {isOtherSelected && (
                <div className="stack-xs">
                  <label htmlFor="source-correct-other-input" className="field-label">
                    {copy.otherInputLabel} ({otherScalarCount}/{MAX_OTHER_TEXT_SCALARS})
                  </label>
                  <input
                    id="source-correct-other-input"
                    type="text"
                    className="field-input"
                    data-testid="source-correct-other-input"
                    maxLength={MAX_OTHER_TEXT_SCALARS}
                    placeholder={copy.otherInputPlaceholder}
                    value={otherText}
                    onChange={(ev) => {
                      setOtherText(ev.target.value);
                      setValidationError(null);
                    }}
                  />
                </div>
              )}

              {validationError && (
                <p
                  className="text-xs"
                  role="alert"
                  style={{ margin: 0, color: "var(--tone-danger-ink, #B91C1C)" }}
                >
                  {validationError}
                </p>
              )}

              <div className="row-wrap">
                <button
                  type="button"
                  className="btn btn-primary touch-target"
                  data-testid="source-correct-submit-btn"
                  disabled={submittingCorrect || !selectedChoiceId}
                  onClick={() => void handleSubmitCorrection()}
                >
                  {submittingCorrect ? copy.submittingCorrectBtn : copy.submitCorrectBtn}
                </button>
                <button
                  type="button"
                  className="btn btn-secondary touch-target"
                  disabled={submittingCorrect}
                  onClick={() => setEditOpen(false)}
                >
                  {copy.cancelBtn}
                </button>
              </div>
            </div>
          )}

          {(activeCorrectionId || effectiveCorrState) && (
            <div className="card-subtle stack-xs" style={{ minWidth: 0 }}>
              <div className="row-between">
                <span className="text-xs text-muted">{copy.correctionStatusLabel}</span>
                {effectiveCorrState && (
                  <StatusBadge
                    tone={correctionStateTone(effectiveCorrState)}
                    label={
                      copy.correctionStateLabels[effectiveCorrState] ?? effectiveCorrState
                    }
                    testId="source-correction-status-badge"
                  />
                )}
              </div>
              {correctionRead && correctionRead.remaining_projections.length > 0 && (
                <p className="text-xs text-muted" style={{ margin: 0 }}>
                  {copy.remainingProjectionsLabel}:{" "}
                  <code className="mono-id">
                    {correctionRead.remaining_projections.join(", ")}
                  </code>
                </p>
              )}
              {activeCorrectionId && (
                <div className="row-between">
                  <code className="mono-id">{activeCorrectionId}</code>
                  <button
                    type="button"
                    className="btn btn-secondary touch-target"
                    data-testid="source-correction-refresh-btn"
                    disabled={correctionLoading}
                    onClick={() => void loadCorrectionStatus(activeCorrectionId)}
                  >
                    {copy.refreshStatusBtn}
                  </button>
                </div>
              )}
            </div>
          )}
        </>
      )}

      <SafeDialog
        open={deleteDialogOpen}
        title={copy.deleteDialogTitle}
        onClose={() => {
          if (!deleting) {
            setDeleteDialogOpen(false);
          }
        }}
        testId="source-delete-confirm-dialog"
        footer={
          <>
            <button
              type="button"
              className="btn btn-danger touch-target"
              data-testid="source-delete-confirm-btn"
              disabled={deleting}
              onClick={() => void handleConfirmDelete()}
            >
              {deleting ? copy.deletingBtn : copy.deleteConfirmBtn}
            </button>
            <button
              type="button"
              className="btn btn-secondary touch-target"
              disabled={deleting}
              onClick={() => setDeleteDialogOpen(false)}
            >
              {copy.cancelBtn}
            </button>
          </>
        }
      >
        <p className="text-sm" style={{ margin: 0 }}>
          {copy.deleteDialogBody}
        </p>
        <p className="text-xs text-muted" style={{ margin: 0 }}>
          {copy.deleteDialogHint}
        </p>
      </SafeDialog>
    </section>
  );
}

export default SourceCorrectionPanel;
