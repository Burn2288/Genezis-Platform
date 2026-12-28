import "./S4R6.css";
import { useEffect, useMemo, useState, type FormEvent } from "react";
import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface MigrationResourceOption {
  resource_id: string;
  name: string;
}

export interface MigrationCandidateView {
  subject_id: string;
  verification: string; // VERIFIED_ELIGIBLE | EXCLUDED_OR_EXEMPT | UNVERIFIED_UNKNOWN
  eligible: boolean;
  excluded_reason?: string | null;
  source_observation_id?: string | null;
}

export interface MigrationPreviewSummary {
  preview_token: string;
  valid_until: string;
  eligibility_watermark: string;
  coverage_state: string;
  eligible_count: number;
  excluded_count: number;
  unverified_count: number;
  unknown_count: number | null;
  binding_epoch: number;
  entry_policy_revision: number;
}

export interface MigrationPlannerPanelProps {
  locale: "ru" | "en";
  resources: readonly MigrationResourceOption[];
  candidates: readonly MigrationCandidateView[];
  preview: MigrationPreviewSummary | null;
  canManage: boolean;
  busy: boolean;
  feedback: string | null;
  error: string | null;
  onPreview: (input: {
    resourceId: string;
    subjectSelectors: string[];
    noticeAt: string;
    deadlineAt: string;
  }) => Promise<void>;
  onCommit: (input: {
    resourceId: string;
    subjectSelectors: string[];
    noticeAt: string;
    deadlineAt: string;
    previewToken: string;
    instructionRu: string;
    instructionEn: string;
    stepUpProofId: string;
  }) => Promise<void>;
}

interface PlannerCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly resourceLabel: string;
  readonly candidatesHeading: string;
  readonly candidatesHint: string;
  readonly noCandidates: string;
  readonly badgeVerified: string;
  readonly badgeExcluded: string;
  readonly badgeUnverified: string;
  readonly observationLabel: string;
  readonly noticeAtLabel: string;
  readonly deadlineAtLabel: string;
  readonly previewBtn: string;
  readonly previewingBtn: string;
  readonly previewSummaryHeading: string;
  readonly coverageLabel: string;
  readonly coveragePartial: string;
  readonly coverageUnknown: string;
  readonly eligibleCountLabel: string;
  readonly excludedCountLabel: string;
  readonly unverifiedCountLabel: string;
  readonly unknownCountLabel: string;
  readonly unknownCountValue: string;
  readonly bindingEpochLabel: string;
  readonly policyRevLabel: string;
  readonly validUntilLabel: string;
  readonly watermarkLabel: string;
  readonly commitHeading: string;
  readonly instrRuLabel: string;
  readonly instrEnLabel: string;
  readonly stepUpLabel: string;
  readonly stepUpPlaceholder: string;
  readonly commitBtn: string;
  readonly committingBtn: string;
  readonly previewRequiredHint: string;
  readonly readOnlyNotice: string;
}

const DEFAULT_INSTRUCTION_RU =
  "Пожалуйста, пройдите повторную проверку доступа в мини-приложении до завершения льготного периода.";
const DEFAULT_INSTRUCTION_EN =
  "Please complete onboarding re-verification in the Mini App before the grace period deadline.";

const COPY: Record<"ru" | "en", PlannerCopy> = {
  ru: {
    heading: "Планировщик миграции участников",
    subtitle:
      "Предварительный расчёт охвата и фиксация плана миграции. Непроверенные и исключённые кандидаты никогда не попадают в когорту исполнения.",
    resourceLabel: "Целевой ресурс",
    candidatesHeading: "Наблюдаемые кандидаты когорты",
    candidatesHint:
      "Выбрать можно только подтверждённых кандидатов (VERIFIED_ELIGIBLE). Исключённые и непроверенные записи заблокированы.",
    noCandidates: "Для выбранного ресурса нет наблюдаемых кандидатов.",
    badgeVerified: "Проверен и допущен",
    badgeExcluded: "Исключён / освобождён",
    badgeUnverified: "Непроверенный / исключён",
    observationLabel: "Наблюдение",
    noticeAtLabel: "Время уведомления (UTC, RFC3339)",
    deadlineAtLabel: "Крайний срок grace-периода (UTC, RFC3339)",
    previewBtn: "Рассчитать предпросмотр (PREVIEW)",
    previewingBtn: "Расчёт…",
    previewSummaryHeading: "Сводка предпросмотра",
    coverageLabel: "Охват",
    coveragePartial: "Частичный (PARTIAL)",
    coverageUnknown: "Неизвестен (UNKNOWN)",
    eligibleCountLabel: "Проверенных к миграции",
    excludedCountLabel: "Исключено / освобождено",
    unverifiedCountLabel: "Непроверенных",
    unknownCountLabel: "Ненаблюдаемых (unknown)",
    unknownCountValue: "Неизвестно",
    bindingEpochLabel: "Эпоха привязки",
    policyRevLabel: "Ревизия политики входа",
    validUntilLabel: "Предпросмотр действует до",
    watermarkLabel: "Водяной знак отбора",
    commitHeading: "Фиксация плана (COMMIT)",
    instrRuLabel: "Инструкция участникам (RU)",
    instrEnLabel: "Инструкция участникам (EN)",
    stepUpLabel: "Подтверждение Step-Up (proof_id)",
    stepUpPlaceholder: "Введите одноразовый proof_id Step-Up…",
    commitBtn: "Зафиксировать план миграции (COMMIT)",
    committingBtn: "Фиксация…",
    previewRequiredHint:
      "Сначала выполните предпросмотр (PREVIEW), затем укажите инструкции и одноразовый Step-Up proof_id.",
    readOnlyNotice:
      "Режим только для чтения: предпросмотр и фиксация плана требуют право migration.manage.",
  },
  en: {
    heading: "Member Migration Planner",
    subtitle:
      "Compute an honest preview and commit a snapshot migration plan. Unverified and excluded candidates never enter cohort execution jobs.",
    resourceLabel: "Target resource",
    candidatesHeading: "Observed cohort candidates",
    candidatesHint:
      "Only verified candidates (VERIFIED_ELIGIBLE) can be selected. Excluded and unverified records stay disabled.",
    noCandidates: "No observed candidates found for the selected resource.",
    badgeVerified: "Verified eligible",
    badgeExcluded: "Excluded / exempt",
    badgeUnverified: "Unverified / excluded",
    observationLabel: "Observation",
    noticeAtLabel: "Notice timestamp (UTC, RFC3339)",
    deadlineAtLabel: "Grace deadline (UTC, RFC3339)",
    previewBtn: "Compute Preview (PREVIEW)",
    previewingBtn: "Computing…",
    previewSummaryHeading: "Preview Summary",
    coverageLabel: "Coverage",
    coveragePartial: "Partial (PARTIAL)",
    coverageUnknown: "Unknown (UNKNOWN)",
    eligibleCountLabel: "Verified eligible",
    excludedCountLabel: "Excluded / exempt",
    unverifiedCountLabel: "Unverified",
    unknownCountLabel: "Unobserved (unknown)",
    unknownCountValue: "Unknown",
    bindingEpochLabel: "Binding epoch",
    policyRevLabel: "Entry policy revision",
    validUntilLabel: "Preview valid until",
    watermarkLabel: "Eligibility watermark",
    commitHeading: "Commit Plan (COMMIT)",
    instrRuLabel: "Member instruction (RU)",
    instrEnLabel: "Member instruction (EN)",
    stepUpLabel: "Step-Up confirmation (proof_id)",
    stepUpPlaceholder: "Enter single-use Step-Up proof_id…",
    commitBtn: "Commit Migration Plan (COMMIT)",
    committingBtn: "Committing…",
    previewRequiredHint:
      "Run PREVIEW first, then provide bilingual instructions and a single-use Step-Up proof_id.",
    readOnlyNotice:
      "Read-only mode: previewing and committing a migration plan require the migration.manage capability.",
  },
};

function candidateBadgeMeta(
  verification: string,
  copy: PlannerCopy,
): { tone: StatusTone; icon: string; label: string } {
  switch (verification.toUpperCase()) {
    case "VERIFIED_ELIGIBLE":
      return { tone: "ok", icon: "✓", label: copy.badgeVerified };
    case "EXCLUDED_OR_EXEMPT":
      return { tone: "neutral", icon: "•", label: copy.badgeExcluded };
    case "UNVERIFIED_UNKNOWN":
    default:
      return { tone: "warn", icon: "!", label: copy.badgeUnverified };
  }
}

export function MigrationPlannerPanel({
  locale,
  resources,
  candidates,
  preview,
  canManage,
  busy,
  feedback,
  error,
  onPreview,
  onCommit,
}: MigrationPlannerPanelProps) {
  const copy = COPY[locale];

  const defaultResourceId = resources[0]?.resource_id ?? "";
  const [resourceId, setResourceId] = useState<string>(defaultResourceId);

  const verifiedIdsKey = useMemo(
    () =>
      candidates
        .filter((c) => c.verification.toUpperCase() === "VERIFIED_ELIGIBLE")
        .map((c) => c.subject_id)
        .join(","),
    [candidates],
  );

  const [selectedSubjects, setSelectedSubjects] = useState<string[]>(() =>
    candidates
      .filter((c) => c.verification.toUpperCase() === "VERIFIED_ELIGIBLE")
      .map((c) => c.subject_id),
  );
  const [noticeAt, setNoticeAt] = useState<string>("2026-12-10T10:00:00Z");
  const [deadlineAt, setDeadlineAt] = useState<string>("2026-12-17T10:00:00Z");
  const [instructionRu, setInstructionRu] = useState<string>(DEFAULT_INSTRUCTION_RU);
  const [instructionEn, setInstructionEn] = useState<string>(DEFAULT_INSTRUCTION_EN);
  const [stepUpProofId, setStepUpProofId] = useState<string>("");

  useEffect(() => {
    if (!resourceId && defaultResourceId) {
      setResourceId(defaultResourceId);
    } else if (
      resourceId &&
      resources.length > 0 &&
      !resources.some((r) => r.resource_id === resourceId)
    ) {
      setResourceId(defaultResourceId);
    }
  }, [defaultResourceId, resourceId, resources]);

  useEffect(() => {
    if (selectedSubjects.length === 0 && verifiedIdsKey.length > 0) {
      setSelectedSubjects(verifiedIdsKey.split(","));
    }
  }, [verifiedIdsKey, selectedSubjects.length]);

  const selectedSet = useMemo(() => new Set(selectedSubjects), [selectedSubjects]);

  const handleToggleCandidate = (subjectId: string) => {
    setSelectedSubjects((prev) =>
      prev.includes(subjectId)
        ? prev.filter((id) => id !== subjectId)
        : [...prev, subjectId],
    );
  };

  const handlePreviewClick = async () => {
    if (!canManage || busy || !resourceId || selectedSubjects.length === 0) {
      return;
    }
    const cleanNotice = noticeAt.trim();
    const cleanDeadline = deadlineAt.trim();
    if (!cleanNotice || !cleanDeadline) {
      return;
    }
    await onPreview({
      resourceId,
      subjectSelectors: [...selectedSubjects],
      noticeAt: cleanNotice,
      deadlineAt: cleanDeadline,
    });
  };

  const handleCommitSubmit = async (ev: FormEvent<HTMLFormElement>) => {
    ev.preventDefault();
    if (!canManage || busy || !preview || !resourceId || selectedSubjects.length === 0) {
      return;
    }
    const proof = stepUpProofId.trim();
    const ruText = instructionRu.trim();
    const enText = instructionEn.trim();
    if (!proof || !ruText || !enText) {
      return;
    }
    await onCommit({
      resourceId,
      subjectSelectors: [...selectedSubjects],
      noticeAt: noticeAt.trim(),
      deadlineAt: deadlineAt.trim(),
      previewToken: preview.preview_token,
      instructionRu: ruText,
      instructionEn: enText,
      stepUpProofId: proof,
    });
    setStepUpProofId("");
  };

  const canPreviewNow =
    canManage &&
    !busy &&
    resourceId.length > 0 &&
    selectedSubjects.length > 0 &&
    noticeAt.trim().length > 0 &&
    deadlineAt.trim().length > 0;

  const canCommitNow =
    canPreviewNow &&
    preview !== null &&
    preview.preview_token.length > 0 &&
    instructionRu.trim().length > 0 &&
    instructionEn.trim().length > 0 &&
    stepUpProofId.trim().length > 0;

  return (
    <section data-s4r6=""
      className="card stack-sm migration-planner-panel"
      data-testid="migration-planner-panel"
      aria-label={copy.heading}
      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
    >
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <h2 style={{ margin: 0, fontSize: "1.0625rem" }}>{copy.heading}</h2>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.subtitle}
        </p>
      </div>

      {feedback && (
        <div
          className="card-subtle state-panel--ok text-xs"
          role="status"
          aria-live="polite"
          style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box", overflowWrap: "anywhere" }}
        >
          {feedback}
        </div>
      )}

      {error && (
        <div
          className="card-subtle state-panel--danger text-xs"
          role="alert"
          style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box", overflowWrap: "anywhere" }}
        >
          {error}
        </div>
      )}

      {!canManage && (
        <p className="text-xs text-muted" style={{ margin: 0 }}>
          {copy.readOnlyNotice}
        </p>
      )}

      {/* Resource Selection */}
      <label className="field-group stack-xs" htmlFor="migration-resource-field">
        <span className="text-xs" style={{ fontWeight: 600 }}>
          {copy.resourceLabel}
        </span>
        <select
          id="migration-resource-field"
          className="select"
          data-testid="migration-resource-select"
          value={resourceId}
          onChange={(ev) => setResourceId(ev.target.value)}
          disabled={busy || resources.length === 0}
          style={{
            width: "100%",
            maxWidth: "100%",
            minWidth: 0,
            minHeight: "44px",
            boxSizing: "border-box",
          }}
        >
          {resources.map((r) => (
            <option key={r.resource_id} value={r.resource_id}>
              {r.name}
            </option>
          ))}
        </select>
      </label>

      {/* Candidate Checkboxes */}
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <strong className="text-sm">{copy.candidatesHeading}</strong>
        <p className="text-xs text-muted" style={{ margin: 0 }}>
          {copy.candidatesHint}
        </p>

        {candidates.length === 0 ? (
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.noCandidates}
          </p>
        ) : (
          <div className="s4r6-list s4r6-options" style={{ minWidth: 0 }}>
            <small role="status">{locale === "ru" ? "Выбрано" : "Selected"} · {candidates.filter(c =>
              c.verification.toUpperCase() === "VERIFIED_ELIGIBLE" && selectedSet.has(c.subject_id)).length}</small>
            {candidates.map((c) => {
              const isVerified = c.verification.toUpperCase() === "VERIFIED_ELIGIBLE";
              const badge = candidateBadgeMeta(c.verification, copy);
              const checked = isVerified && selectedSet.has(c.subject_id);
              return (
                <label
                  key={c.subject_id}
                  className="card-subtle touch-target"
                  style={{
                    display: "flex",
                    flexWrap: "wrap",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: "8px",
                    minHeight: "44px",
                    minWidth: 0,
                    maxWidth: "100%",
                    boxSizing: "border-box",
                    cursor: !canManage || busy || !isVerified ? "not-allowed" : "pointer",
                    opacity: isVerified ? 1 : 0.8,
                  }}
                >
                  <span
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: "10px",
                      minWidth: 0,
                      flex: "1 1 160px",
                    }}
                  >
                    <input
                      type="checkbox"
                      data-testid={`migration-candidate-toggle-${c.subject_id}`}
                      checked={checked}
                      disabled={!canManage || busy || !isVerified}
                      onChange={() => handleToggleCandidate(c.subject_id)}
                      style={{ width: "20px", height: "20px", flexShrink: 0 }}
                    />
                    <span style={{ minWidth: 0, overflowWrap: "anywhere" }}>
                      <strong className="text-xs">{c.subject_id}</strong>
                      {c.excluded_reason && (
                        <span className="text-xs text-muted" style={{ display: "block" }}>
                          {c.excluded_reason}
                        </span>
                      )}
                      {c.source_observation_id && (
                        <span className="text-xs text-muted" style={{ display: "block" }}>
                          {copy.observationLabel}: {c.source_observation_id}
                        </span>
                      )}
                    </span>
                  </span>
                  <StatusBadge tone={badge.tone} icon={badge.icon} label={badge.label} />
                </label>
              );
            })}
          </div>
        )}
      </div>

      {/* Window Timestamps & Preview Action */}
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <label className="field-group stack-xs" htmlFor="migration-notice-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.noticeAtLabel}
          </span>
          <input
            id="migration-notice-field"
            type="text"
            className="input"
            data-testid="migration-notice-input"
            value={noticeAt}
            onChange={(ev) => setNoticeAt(ev.target.value)}
            disabled={!canManage || busy}
            style={{
              width: "100%",
              maxWidth: "100%",
              minWidth: 0,
              minHeight: "44px",
              boxSizing: "border-box",
            }}
          />
        </label>

        <label className="field-group stack-xs" htmlFor="migration-deadline-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.deadlineAtLabel}
          </span>
          <input
            id="migration-deadline-field"
            type="text"
            className="input"
            data-testid="migration-deadline-input"
            value={deadlineAt}
            onChange={(ev) => setDeadlineAt(ev.target.value)}
            disabled={!canManage || busy}
            style={{
              width: "100%",
              maxWidth: "100%",
              minWidth: 0,
              minHeight: "44px",
              boxSizing: "border-box",
            }}
          />
        </label>

        <button
          type="button"
          className="btn btn-secondary touch-target"
          data-testid="migration-preview-btn"
          disabled={!canPreviewNow}
          onClick={() => void handlePreviewClick()}
          style={{ minHeight: "44px", width: "100%", maxWidth: "100%", boxSizing: "border-box" }}
        >
          {busy ? copy.previewingBtn : copy.previewBtn}
        </button>
      </div>

      {/* Preview Summary */}
      {preview && (
        <div
          className="card-subtle stack-xs"
          data-testid="migration-preview-summary"
          style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
        >
          <div
            style={{
              display: "flex",
              flexWrap: "wrap",
              alignItems: "center",
              justifyContent: "space-between",
              gap: "8px",
              minWidth: 0,
            }}
          >
            <strong className="text-sm">{copy.previewSummaryHeading}</strong>
            <StatusBadge
              tone={preview.coverage_state.toUpperCase() === "UNKNOWN" ? "warn" : "info"}
              icon={preview.coverage_state.toUpperCase() === "UNKNOWN" ? "?" : "i"}
              label={`${copy.coverageLabel}: ${
                preview.coverage_state.toUpperCase() === "UNKNOWN"
                  ? copy.coverageUnknown
                  : copy.coveragePartial
              }`}
              role="status"
            />
          </div>

          <dl
            style={{
              margin: 0,
              display: "grid",
              gridTemplateColumns: "repeat(auto-fit, minmax(130px, 1fr))",
              gap: "6px",
              fontSize: "0.8125rem",
            }}
          >
            <div>
              <dt className="text-muted">{copy.eligibleCountLabel}</dt>
              <dd style={{ margin: 0, fontWeight: 600 }}>{preview.eligible_count}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.excludedCountLabel}</dt>
              <dd style={{ margin: 0, fontWeight: 600 }}>{preview.excluded_count}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.unverifiedCountLabel}</dt>
              <dd style={{ margin: 0, fontWeight: 600 }}>{preview.unverified_count}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.unknownCountLabel}</dt>
              <dd style={{ margin: 0, fontWeight: 600 }}>
                {preview.unknown_count === null
                  ? copy.unknownCountValue
                  : String(preview.unknown_count)}
              </dd>
            </div>
            <div>
              <dt className="text-muted">{copy.bindingEpochLabel}</dt>
              <dd style={{ margin: 0 }}>{preview.binding_epoch}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.policyRevLabel}</dt>
              <dd style={{ margin: 0 }}>v{preview.entry_policy_revision}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.validUntilLabel}</dt>
              <dd style={{ margin: 0, overflowWrap: "anywhere" }}>{preview.valid_until}</dd>
            </div>
            <div>
              <dt className="text-muted">{copy.watermarkLabel}</dt>
              <dd
                style={{
                  margin: 0,
                  fontFamily: "var(--font-mono, ui-monospace, monospace)",
                  overflowWrap: "anywhere",
                }}
              >
                {preview.eligibility_watermark.slice(0, 16)}…
              </dd>
            </div>
          </dl>
        </div>
      )}

      {/* Commit Form */}
      <form
        className="card-subtle stack-sm"
        onSubmit={(ev) => void handleCommitSubmit(ev)}
        noValidate
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <strong className="text-sm">{copy.commitHeading}</strong>

        <label className="field-group stack-xs" htmlFor="migration-instr-ru-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.instrRuLabel}
          </span>
          <textarea
            id="migration-instr-ru-field"
            className="input"
            rows={2}
            data-testid="migration-instr-ru"
            value={instructionRu}
            onChange={(ev) => setInstructionRu(ev.target.value)}
            disabled={!canManage || busy}
            style={{
              width: "100%",
              maxWidth: "100%",
              minWidth: 0,
              boxSizing: "border-box",
              resize: "vertical",
            }}
          />
        </label>

        <label className="field-group stack-xs" htmlFor="migration-instr-en-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.instrEnLabel}
          </span>
          <textarea
            id="migration-instr-en-field"
            className="input"
            rows={2}
            data-testid="migration-instr-en"
            value={instructionEn}
            onChange={(ev) => setInstructionEn(ev.target.value)}
            disabled={!canManage || busy}
            style={{
              width: "100%",
              maxWidth: "100%",
              minWidth: 0,
              boxSizing: "border-box",
              resize: "vertical",
            }}
          />
        </label>

        <label className="field-group stack-xs" htmlFor="migration-commit-stepup-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.stepUpLabel}
          </span>
          <input
            id="migration-commit-stepup-field"
            type="text"
            className="input"
            data-testid="migration-commit-stepup-input"
            value={stepUpProofId}
            onChange={(ev) => setStepUpProofId(ev.target.value)}
            placeholder={copy.stepUpPlaceholder}
            disabled={!canManage || busy}
            style={{
              width: "100%",
              maxWidth: "100%",
              minWidth: 0,
              minHeight: "44px",
              boxSizing: "border-box",
            }}
          />
        </label>

        {!preview && (
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.previewRequiredHint}
          </p>
        )}

        <button
          type="submit"
          className="btn btn-primary touch-target"
          data-testid="migration-commit-btn"
          disabled={!canCommitNow}
          style={{ minHeight: "44px", width: "100%", maxWidth: "100%", boxSizing: "border-box" }}
        >
          {busy ? copy.committingBtn : copy.commitBtn}
        </button>
      </form>
    </section>
  );
}

export default MigrationPlannerPanel;
