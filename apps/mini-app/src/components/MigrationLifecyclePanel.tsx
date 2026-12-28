import "./S4R6.css";
import { useState } from "react";
import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface MigrationPlanSummary {
  migration_id: string;
  version: number;
  state: string;
  phase: string | null;
  resource_id: string;
  coverage_kind: string;
  coverage_state: string;
  known_count: number;
  unknown_count: number | null;
  completed_count: number;
  pending_count: number;
  failed_count: number;
  last_committed_ordinal: number;
  progress_watermark: number;
  enforcement_authorized: boolean;
  enforcement_receipt_id?: string | null;
  next_actions: readonly string[];
}

export interface MigrationLifecyclePanelProps {
  locale: "ru" | "en";
  plan: MigrationPlanSummary | null;
  canManage: boolean;
  busy: boolean;
  feedback: string | null;
  error: string | null;
  onStep: (
    migrationId: string,
    batchSize: number,
    outcome: "UNKNOWN" | "CONFIRMED" | "FAILED",
  ) => Promise<void>;
  onActivate: (migrationId: string, stepUpProofId: string) => Promise<void>;
  onPause: (migrationId: string, stepUpProofId: string) => Promise<void>;
  onResume: (migrationId: string, stepUpProofId: string) => Promise<void>;
  onAuthorizeEnforcement: (migrationId: string, stepUpProofId: string) => Promise<void>;
  onFinish: (migrationId: string, reasonCode: string, stepUpProofId: string) => Promise<void>;
  onCancel: (migrationId: string, reasonCode: string, stepUpProofId: string) => Promise<void>;
}

interface LifecycleCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly noPlanSelected: string;
  readonly stateLabel: string;
  readonly phaseLabel: string;
  readonly phaseNone: string;
  readonly coverageLabel: string;
  readonly cursorLabel: string;
  readonly watermarkLabel: string;
  readonly knownLabel: string;
  readonly unknownLabel: string;
  readonly unknownValue: string;
  readonly completedLabel: string;
  readonly pendingLabel: string;
  readonly failedLabel: string;
  readonly enforcementAuthorized: string;
  readonly enforcementNotAuthorized: string;
  readonly receiptLabel: string;
  readonly batchSectionHeading: string;
  readonly outcomeLabel: string;
  readonly outcomeUnknown: string;
  readonly outcomeConfirmed: string;
  readonly outcomeFailed: string;
  readonly stepBtn: string;
  readonly steppingBtn: string;
  readonly lifecycleSectionHeading: string;
  readonly stepUpLabel: string;
  readonly stepUpPlaceholder: string;
  readonly reasonLabel: string;
  readonly reasonPlaceholder: string;
  readonly activateBtn: string;
  readonly pauseBtn: string;
  readonly resumeBtn: string;
  readonly authorizeBtn: string;
  readonly finishBtn: string;
  readonly cancelBtn: string;
  readonly readOnlyNotice: string;
  readonly stateDraft: string;
  readonly stateRunning: string;
  readonly statePaused: string;
  readonly stateCompleted: string;
  readonly stateCancelled: string;
  readonly stateExpired: string;
}

const COPY: Record<"ru" | "en", LifecycleCopy> = {
  ru: {
    heading: "Жизненный цикл и пошаговое исполнение",
    subtitle:
      "Управляйте активацией, паузой, возобновлением, батч-шагами и явной авторизацией применения правил после льготного периода.",
    noPlanSelected: "Выберите существующий план миграции или зафиксируйте новый в планировщике.",
    stateLabel: "Состояние",
    phaseLabel: "Фаза",
    phaseNone: "Не задана",
    coverageLabel: "Охват",
    cursorLabel: "Последний зафиксированный курсор",
    watermarkLabel: "Водяной знак прогресса",
    knownLabel: "Известно",
    unknownLabel: "Ненаблюдаемых",
    unknownValue: "Неизвестно",
    completedLabel: "Подтверждено",
    pendingLabel: "Ожидает",
    failedLabel: "Ошибки",
    enforcementAuthorized: "Применение авторизовано",
    enforcementNotAuthorized: "Применение не авторизовано",
    receiptLabel: "Квитанция авторизации",
    batchSectionHeading: "Выполнение следующего батча (STEP)",
    outcomeLabel: "Моделируемый исход внешнего шага",
    outcomeUnknown: "UNKNOWN (честный неопределённый исход)",
    outcomeConfirmed: "CONFIRMED (подтверждено)",
    outcomeFailed: "FAILED (ошибка доставки)",
    stepBtn: "Выполнить батч-шаг (STEP)",
    steppingBtn: "Выполняется шаг…",
    lifecycleSectionHeading: "Переходы жизненного цикла (требуется Step-Up)",
    stepUpLabel: "Подтверждение Step-Up (proof_id)",
    stepUpPlaceholder: "Введите одноразовый proof_id Step-Up…",
    reasonLabel: "Код причины (для завершения / отмены)",
    reasonPlaceholder: "Например, MIGRATION_COMPLETE_OK",
    activateBtn: "Активировать (ACTIVATE)",
    pauseBtn: "Поставить на паузу (PAUSE)",
    resumeBtn: "Возобновить (RESUME)",
    authorizeBtn: "Авторизовать применение (AUTHORIZE)",
    finishBtn: "Завершить план (FINISH)",
    cancelBtn: "Отменить план (CANCEL)",
    readOnlyNotice:
      "Режим просмотра: изменение состояния и запуск батч-шагов требуют право migration.manage.",
    stateDraft: "Черновик (DRAFT)",
    stateRunning: "Выполняется (RUNNING)",
    statePaused: "На паузе (PAUSED)",
    stateCompleted: "Завершён (COMPLETED)",
    stateCancelled: "Отменён (CANCELLED)",
    stateExpired: "Истёк (EXPIRED)",
  },
  en: {
    heading: "Lifecycle & Batch Execution",
    subtitle:
      "Control activation, pause, resume, batch steps, and explicit post-grace enforcement authorization.",
    noPlanSelected: "Select an existing migration plan or commit a new one in the planner.",
    stateLabel: "State",
    phaseLabel: "Phase",
    phaseNone: "None",
    coverageLabel: "Coverage",
    cursorLabel: "Last committed cursor",
    watermarkLabel: "Progress watermark",
    knownLabel: "Known",
    unknownLabel: "Unobserved",
    unknownValue: "Unknown",
    completedLabel: "Confirmed",
    pendingLabel: "Pending",
    failedLabel: "Failed",
    enforcementAuthorized: "Enforcement authorized",
    enforcementNotAuthorized: "Enforcement not authorized",
    receiptLabel: "Authorization receipt",
    batchSectionHeading: "Execute Next Batch (STEP)",
    outcomeLabel: "Simulated external step outcome",
    outcomeUnknown: "UNKNOWN (honest indeterminate outcome)",
    outcomeConfirmed: "CONFIRMED (confirmed delivery)",
    outcomeFailed: "FAILED (delivery failure)",
    stepBtn: "Execute Batch Step (STEP)",
    steppingBtn: "Executing step…",
    lifecycleSectionHeading: "Lifecycle Transitions (Step-Up required)",
    stepUpLabel: "Step-Up confirmation (proof_id)",
    stepUpPlaceholder: "Enter single-use Step-Up proof_id…",
    reasonLabel: "Reason code (for finish / cancel)",
    reasonPlaceholder: "e.g. MIGRATION_COMPLETE_OK",
    activateBtn: "Activate (ACTIVATE)",
    pauseBtn: "Pause (PAUSE)",
    resumeBtn: "Resume (RESUME)",
    authorizeBtn: "Authorize Enforcement (AUTHORIZE)",
    finishBtn: "Finish Plan (FINISH)",
    cancelBtn: "Cancel Plan (CANCEL)",
    readOnlyNotice:
      "Read-only view: lifecycle transitions and batch steps require the migration.manage capability.",
    stateDraft: "Draft (DRAFT)",
    stateRunning: "Running (RUNNING)",
    statePaused: "Paused (PAUSED)",
    stateCompleted: "Completed (COMPLETED)",
    stateCancelled: "Cancelled (CANCELLED)",
    stateExpired: "Expired (EXPIRED)",
  },
};

function planStateMeta(
  state: string,
  copy: LifecycleCopy,
): { tone: StatusTone; icon: string; label: string } {
  switch (state.toUpperCase()) {
    case "DRAFT":
      return { tone: "neutral", icon: "○", label: copy.stateDraft };
    case "RUNNING":
      return { tone: "info", icon: "…", label: copy.stateRunning };
    case "PAUSED":
      return { tone: "warn", icon: "!", label: copy.statePaused };
    case "COMPLETED":
      return { tone: "ok", icon: "✓", label: copy.stateCompleted };
    case "CANCELLED":
      return { tone: "danger", icon: "×", label: copy.stateCancelled };
    case "EXPIRED":
      return { tone: "warn", icon: "!", label: copy.stateExpired };
    default:
      return { tone: "neutral", icon: "•", label: state };
  }
}

export function MigrationLifecyclePanel({
  locale,
  plan,
  canManage,
  busy,
  feedback,
  error,
  onStep,
  onActivate,
  onPause,
  onResume,
  onAuthorizeEnforcement,
  onFinish,
  onCancel,
}: MigrationLifecyclePanelProps) {
  const copy = COPY[locale];

  const [stepOutcome, setStepOutcome] = useState<"UNKNOWN" | "CONFIRMED" | "FAILED">("UNKNOWN");
  const [stepUpProofId, setStepUpProofId] = useState<string>("");
  const [reasonCode, setReasonCode] = useState<string>("MIGRATION_OPERATOR_ACTION");

  const nextSet = new Set(plan?.next_actions ?? []);
  const hasProof = stepUpProofId.trim().length > 0;
  const hasReason = reasonCode.trim().length > 0;

  const canAct = (action: string): boolean =>
    Boolean(plan) && canManage && !busy && nextSet.has(action) && hasProof;

  const canStep =
    Boolean(plan) &&
    plan?.state.toUpperCase() === "RUNNING" &&
    canManage &&
    !busy;

  const runWithProof = async (fn: (migrationId: string, proof: string) => Promise<void>) => {
    if (!plan || !hasProof || !canManage || busy) {
      return;
    }
    const proof = stepUpProofId.trim();
    await fn(plan.migration_id, proof);
    setStepUpProofId("");
  };

  const runTerminal = async (
    fn: (migrationId: string, reason: string, proof: string) => Promise<void>,
  ) => {
    if (!plan || !hasProof || !hasReason || !canManage || busy) {
      return;
    }
    const proof = stepUpProofId.trim();
    const reason = reasonCode.trim();
    await fn(plan.migration_id, reason, proof);
    setStepUpProofId("");
  };

  return (
    <section data-s4r6=""
      className="card stack-sm migration-lifecycle-panel"
      data-testid="migration-lifecycle-panel"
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

      {!plan ? (
        <p className="text-sm text-muted" style={{ margin: 0 }}>
          {copy.noPlanSelected}
        </p>
      ) : (
        <>
          {/* Active Plan State & Progress Summary */}
          <div
            className="card-subtle stack-xs"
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
              <div data-testid="migration-active-state">
                <StatusBadge
                  tone={planStateMeta(plan.state, copy).tone}
                  icon={planStateMeta(plan.state, copy).icon}
                  label={`${planStateMeta(plan.state, copy).label} · v${plan.version}`}
                  role="status"
                />
              </div>
              <div data-testid="migration-enforcement-badge">
                <StatusBadge
                  tone={plan.enforcement_authorized ? "ok" : "warn"}
                  icon={plan.enforcement_authorized ? "✓" : "!"}
                  label={
                    plan.enforcement_authorized
                      ? copy.enforcementAuthorized
                      : copy.enforcementNotAuthorized
                  }
                  role="status"
                />
              </div>
            </div>

            <details><summary>{locale === "ru" ? "Технические сведения о ходе переноса" : "Technical progress details"}</summary>
            <div
              className="text-xs"
              data-testid="migration-active-cursor"
              style={{ overflowWrap: "anywhere" }}
            >
              <strong>{copy.cursorLabel}:</strong> #{plan.last_committed_ordinal} ·{" "}
              <strong>{copy.watermarkLabel}:</strong> {plan.progress_watermark}
            </div></details>

            <dl
              style={{
                margin: 0,
                display: "grid",
                gridTemplateColumns: "repeat(auto-fit, minmax(120px, 1fr))",
                gap: "6px",
                fontSize: "0.8125rem",
              }}
            >
              <div>
                <dt className="text-muted">{copy.stateLabel}</dt>
                <dd style={{ margin: 0 }}>{plan.state}</dd>
              </div>
              <div>
                <dt className="text-muted">{copy.phaseLabel}</dt>
                <dd style={{ margin: 0 }}>{plan.phase ?? copy.phaseNone}</dd>
              </div>
              <div>
                <dt className="text-muted">{copy.coverageLabel}</dt>
                <dd style={{ margin: 0 }}>
                  {plan.coverage_kind} / {plan.coverage_state}
                </dd>
              </div>
              <div>
                <dt className="text-muted">{copy.knownLabel}</dt>
                <dd style={{ margin: 0, fontWeight: 600 }}>{plan.known_count}</dd>
              </div>
              <div>
                <dt className="text-muted">{copy.unknownLabel}</dt>
                <dd style={{ margin: 0, fontWeight: 600 }}>
                  {plan.unknown_count === null ? copy.unknownValue : String(plan.unknown_count)}
                </dd>
              </div>
              <div>
                <dt className="text-muted">{copy.completedLabel}</dt>
                <dd style={{ margin: 0 }}>{plan.completed_count}</dd>
              </div>
              <div>
                <dt className="text-muted">{copy.pendingLabel}</dt>
                <dd style={{ margin: 0 }}>{plan.pending_count}</dd>
              </div>
              <div>
                <dt className="text-muted">{copy.failedLabel}</dt>
                <dd style={{ margin: 0 }}>{plan.failed_count}</dd>
              </div>
              {plan.enforcement_receipt_id && (
                <div>
                  <dt className="text-muted">{copy.receiptLabel}</dt>
                  <dd style={{ margin: 0, overflowWrap: "anywhere" }}>
                    {plan.enforcement_receipt_id}
                  </dd>
                </div>
              )}
            </dl>
          </div>

          {!canManage && (
            <p className="text-xs text-muted" style={{ margin: 0 }}>
              {copy.readOnlyNotice}
            </p>
          )}

          {/* Batch Step Controls */}
          <div
            className="card-subtle stack-xs"
            style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
          >
            <strong className="text-sm">{copy.batchSectionHeading}</strong>
            <label className="field-group stack-xs" htmlFor="migration-step-outcome-field">
              <span className="text-xs" style={{ fontWeight: 600 }}>
                {copy.outcomeLabel}
              </span>
              <select
                id="migration-step-outcome-field"
                className="select"
                data-testid="migration-step-outcome-select"
                value={stepOutcome}
                onChange={(ev) =>
                  setStepOutcome(ev.target.value as "UNKNOWN" | "CONFIRMED" | "FAILED")
                }
                disabled={!canManage || busy}
                style={{
                  width: "100%",
                  maxWidth: "100%",
                  minWidth: 0,
                  minHeight: "44px",
                  boxSizing: "border-box",
                }}
              >
                <option value="UNKNOWN">{copy.outcomeUnknown}</option>
                <option value="CONFIRMED">{copy.outcomeConfirmed}</option>
                <option value="FAILED">{copy.outcomeFailed}</option>
              </select>
            </label>
            <button
              type="button"
              className="btn btn-primary touch-target"
              data-testid="migration-step-btn"
              disabled={!canStep}
              onClick={() => void onStep(plan.migration_id, 2, stepOutcome)}
              style={{ minHeight: "44px", width: "100%", maxWidth: "100%", boxSizing: "border-box" }}
            >
              {busy ? copy.steppingBtn : copy.stepBtn}
            </button>
          </div>

          {/* Step-Up Lifecycle Transition Controls */}
          <div
            className="card-subtle stack-sm"
            style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
          >
            <strong className="text-sm">{copy.lifecycleSectionHeading}</strong>

            <label className="field-group stack-xs" htmlFor="migration-lifecycle-stepup-field">
              <span className="text-xs" style={{ fontWeight: 600 }}>
                {copy.stepUpLabel}
              </span>
              <input
                id="migration-lifecycle-stepup-field"
                type="text"
                className="input"
                data-testid="migration-lifecycle-stepup-input"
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

            <label className="field-group stack-xs" htmlFor="migration-reason-field">
              <span className="text-xs" style={{ fontWeight: 600 }}>
                {copy.reasonLabel}
              </span>
              <input
                id="migration-reason-field"
                type="text"
                className="input"
                data-testid="migration-reason-input"
                value={reasonCode}
                onChange={(ev) => setReasonCode(ev.target.value)}
                placeholder={copy.reasonPlaceholder}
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

            <div
              className="row-wrap"
              style={{ display: "flex", flexWrap: "wrap", gap: "8px", minWidth: 0 }}
            >
              <button
                type="button"
                className="btn btn-primary touch-target"
                data-testid="migration-activate-btn"
                disabled={!canAct("ACTIVATE")}
                onClick={() => void runWithProof(onActivate)}
                style={{ minHeight: "44px", flex: "1 1 135px" }}
              >
                {copy.activateBtn}
              </button>
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="migration-pause-btn"
                disabled={!canAct("PAUSE")}
                onClick={() => void runWithProof(onPause)}
                style={{ minHeight: "44px", flex: "1 1 135px" }}
              >
                {copy.pauseBtn}
              </button>
              <button
                type="button"
                className="btn btn-primary touch-target"
                data-testid="migration-resume-btn"
                disabled={!canAct("RESUME")}
                onClick={() => void runWithProof(onResume)}
                style={{ minHeight: "44px", flex: "1 1 135px" }}
              >
                {copy.resumeBtn}
              </button>
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="migration-authorize-btn"
                disabled={!canAct("AUTHORIZE_ENFORCEMENT")}
                onClick={() => void runWithProof(onAuthorizeEnforcement)}
                style={{ minHeight: "44px", flex: "1 1 135px" }}
              >
                {copy.authorizeBtn}
              </button>
              <button
                type="button"
                className="btn btn-ok touch-target"
                data-testid="migration-finish-btn"
                disabled={!canAct("FINISH") || !hasReason}
                onClick={() => void runTerminal(onFinish)}
                style={{ minHeight: "44px", flex: "1 1 135px" }}
              >
                {copy.finishBtn}
              </button>
              <button
                type="button"
                className="btn btn-danger touch-target"
                data-testid="migration-cancel-btn"
                disabled={!canAct("CANCEL") || !hasReason}
                onClick={() => void runTerminal(onCancel)}
                style={{ minHeight: "44px", flex: "1 1 135px" }}
              >
                {copy.cancelBtn}
              </button>
            </div>
          </div>
        </>
      )}
    </section>
  );
}

export default MigrationLifecyclePanel;
