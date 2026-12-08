import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface ProtectionPolicyView {
  readonly policy_id: string;
  readonly version: number;
  readonly default_duration_seconds: number;
  readonly min_duration_seconds: number;
  readonly max_duration_seconds: number;
  readonly max_facts_per_minute: number;
  readonly max_facts_total: number;
}

export interface ProtectionModeView {
  readonly mode_id: string | null;
  readonly version: number;
  readonly generation: number;
  readonly resource_id: string;
  readonly state: string;
  readonly reason_code?: string | null;
  readonly coverage: string;
  readonly activated_at_ms?: number | null;
  readonly activated_at?: string | null;
  readonly expires_at_ms?: number | null;
  readonly expires_at?: string | null;
  readonly stopped_at_ms?: number | null;
  readonly stopped_at?: string | null;
  readonly facts_emitted_total: number;
  readonly facts_emitted_in_minute?: number;
  readonly effective_expired?: boolean;
}

export interface NewcomerEpisodeView {
  readonly episode_key: string;
  readonly subject_id: string;
  readonly history_known: boolean;
  readonly observed_join_at_ms?: number | null;
  readonly observed_join_at?: string | null;
  readonly newcomer_until_ms?: number | null;
  readonly newcomer_until?: string | null;
  readonly seen_join_events_count?: number;
  readonly last_review_item_id?: string | null;
}

export interface DetectorAuditEntryView {
  readonly id: string;
  readonly at: string;
  readonly actor_id: string;
  readonly command_id: string;
  readonly target_id: string;
  readonly outcome_state: string;
  readonly summary: string;
}

export interface ProtectionJoinResultView {
  readonly outcome: string;
  readonly mode_id?: string | null;
  readonly mode_state: string;
  readonly mode_coverage?: string | null;
  readonly observed_join_at_ms?: number | null;
  readonly newcomer_until_ms?: number | null;
  readonly notification_eligible: boolean;
  readonly next_eligible_at_ms?: number | null;
  readonly review_item_id?: string | null;
  readonly review_created: boolean;
}

export interface NewcomerRaidPanelProps {
  readonly locale: "ru" | "en";
  readonly busy: boolean;
  readonly canManageProtection: boolean;
  readonly canEvaluate: boolean;
  readonly protectionPolicy: ProtectionPolicyView | null;
  readonly protectionMode: ProtectionModeView | null;
  readonly protectionHistory: readonly ProtectionModeView[];
  readonly newcomerEpisodes: readonly NewcomerEpisodeView[];
  readonly auditLog: readonly DetectorAuditEntryView[];
  readonly durationInput: string;
  readonly reasonCode: string;
  readonly timeMsInput: string;
  readonly stepUpProofId: string;
  readonly joinSubjectInput: string;
  readonly joinKeyInput: string;
  readonly historyKnown: boolean;
  readonly joinTimeMsInput: string;
  readonly observeNowMsInput: string;
  readonly lastJoinResult: ProtectionJoinResultView | null;
  readonly onDurationInputChange: (value: string) => void;
  readonly onReasonCodeChange: (value: "MANUAL_RAID" | "NEWCOMER_REVIEW") => void;
  readonly onTimeMsInputChange: (value: string) => void;
  readonly onMintStepUp: (
    commandId: "CR-18.protection.start.v1" | "CR-18.protection.stop.v1",
  ) => Promise<void> | void;
  readonly onStartProtection: () => Promise<void> | void;
  readonly onStopProtection: () => Promise<void> | void;
  readonly onJoinSubjectInputChange: (value: string) => void;
  readonly onJoinKeyInputChange: (value: string) => void;
  readonly onHistoryKnownChange: (value: boolean) => void;
  readonly onJoinTimeMsInputChange: (value: string) => void;
  readonly onObserveNowMsInputChange: (value: string) => void;
  readonly onObserveJoin: () => Promise<void> | void;
}

interface ProtectionPanelCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly boundsLabel: string;
  readonly currentModeLabel: string;
  readonly stateInactive: string;
  readonly stateActive: string;
  readonly stateStopped: string;
  readonly stateExpired: string;
  readonly coverageLabel: string;
  readonly expiresAtLabel: string;
  readonly factsTotalLabel: string;
  readonly modeControlsHeading: string;
  readonly durationLabel: string;
  readonly reasonLabel: string;
  readonly reasonManualRaid: string;
  readonly reasonNewcomerReview: string;
  readonly timeMsLabel: string;
  readonly stepUpStatusReady: string;
  readonly stepUpStatusMissing: string;
  readonly mintStepUpBtn: string;
  readonly startBtn: string;
  readonly stopBtn: string;
  readonly manageReadOnlyNotice: string;
  readonly joinSectionHeading: string;
  readonly joinSubjectLabel: string;
  readonly joinKeyLabel: string;
  readonly historyKnownLabel: string;
  readonly joinTimeLabel: string;
  readonly observeNowLabel: string;
  readonly observeJoinBtn: string;
  readonly observingBtn: string;
  readonly joinOutcomeLabel: string;
  readonly joinOutcomeIdle: string;
  readonly historyHeading: string;
  readonly historyEmpty: string;
  readonly episodesHeading: string;
  readonly episodesEmpty: string;
  readonly historyKnownYes: string;
  readonly historyKnownNo: string;
  readonly auditHeading: string;
  readonly auditEmpty: string;
}

const COPY: Record<"ru" | "en", ProtectionPanelCopy> = {
  ru: {
    heading: "Защита от рейда и проверка новичков",
    subtitle:
      "Ограниченный по времени режим защиты с подтверждением Step-Up, автоистечением и очередью ручной проверки (без автобанов).",
    boundsLabel: "Ограничения режима",
    currentModeLabel: "Текущий режим защиты",
    stateInactive: "Не активен (INACTIVE)",
    stateActive: "Активен (ACTIVE)",
    stateStopped: "Остановлен (STOPPED)",
    stateExpired: "Истёк (EXPIRED)",
    coverageLabel: "Охват",
    expiresAtLabel: "Истекает (UTC)",
    factsTotalLabel: "Зафиксировано фактов",
    modeControlsHeading: "Управление режимом защиты (требуется Step-Up)",
    durationLabel: "Длительность (60–3600 сек.)",
    reasonLabel: "Причина активации",
    reasonManualRaid: "Ручной режим антирейда (MANUAL_RAID)",
    reasonNewcomerReview: "Проверка новичков (NEWCOMER_REVIEW)",
    timeMsLabel: "Время операции (UTC ms)",
    stepUpStatusReady: "Step-Up подтверждение готово",
    stepUpStatusMissing: "Сначала получите одноразовое Step-Up подтверждение",
    mintStepUpBtn: "Получить Step-Up proof",
    startBtn: "Включить защиту (START)",
    stopBtn: "Остановить защиту (STOP)",
    manageReadOnlyNotice:
      "Режим просмотра: включение и остановка режима защиты требуют право detectors.protection.manage.",
    joinSectionHeading: "Наблюдение входа участника (Newcomer Join)",
    joinSubjectLabel: "Участник (subject_id)",
    joinKeyLabel: "Ключ события входа (provider_join_event_key)",
    historyKnownLabel: "История вступления подтверждена (history_known)",
    joinTimeLabel: "Время входа (observed_join_at_ms)",
    observeNowLabel: "Текущее время оценки (now_ms)",
    observeJoinBtn: "Наблюдать вход участника",
    observingBtn: "Проверка…",
    joinOutcomeLabel: "Исход наблюдения входа",
    joinOutcomeIdle: "Не выполнялось",
    historyHeading: "История режимов защиты",
    historyEmpty: "История активаций режима защиты пока пуста.",
    episodesHeading: "Эпизоды новичков",
    episodesEmpty: "Эпизодов новичков пока нет.",
    historyKnownYes: "история известна",
    historyKnownNo: "история неизвестна",
    auditHeading: "Журнал аудита детекторов и защиты",
    auditEmpty: "Записей аудита пока нет.",
  },
  en: {
    heading: "Newcomer & Raid Protection Mode",
    subtitle:
      "Time-bounded protection mode gated by Step-Up, automatic expiry, and review-only newcomer checks (never auto-ban).",
    boundsLabel: "Mode limits",
    currentModeLabel: "Current protection mode",
    stateInactive: "Inactive (INACTIVE)",
    stateActive: "Active (ACTIVE)",
    stateStopped: "Stopped (STOPPED)",
    stateExpired: "Expired (EXPIRED)",
    coverageLabel: "Coverage",
    expiresAtLabel: "Expires at (UTC)",
    factsTotalLabel: "Facts emitted",
    modeControlsHeading: "Protection Mode Controls (Step-Up required)",
    durationLabel: "Duration (60–3600 seconds)",
    reasonLabel: "Activation reason",
    reasonManualRaid: "Manual raid protection (MANUAL_RAID)",
    reasonNewcomerReview: "Newcomer review (NEWCOMER_REVIEW)",
    timeMsLabel: "Operation timestamp (UTC ms)",
    stepUpStatusReady: "Step-Up proof ready",
    stepUpStatusMissing: "Mint a single-use Step-Up proof first",
    mintStepUpBtn: "Mint Step-Up Proof",
    startBtn: "Start Protection (START)",
    stopBtn: "Stop Protection (STOP)",
    manageReadOnlyNotice:
      "Read-only view: starting or stopping protection mode requires detectors.protection.manage.",
    joinSectionHeading: "Observe Newcomer Join",
    joinSubjectLabel: "Subject ID (subject_id)",
    joinKeyLabel: "Join event key (provider_join_event_key)",
    historyKnownLabel: "Join history known (history_known)",
    joinTimeLabel: "Observed join timestamp (ms)",
    observeNowLabel: "Evaluation now timestamp (ms)",
    observeJoinBtn: "Observe Join Event",
    observingBtn: "Evaluating…",
    joinOutcomeLabel: "Join observation outcome",
    joinOutcomeIdle: "Not observed yet",
    historyHeading: "Protection Mode History",
    historyEmpty: "No protection mode activations yet.",
    episodesHeading: "Newcomer Episodes",
    episodesEmpty: "No newcomer episodes recorded yet.",
    historyKnownYes: "history known",
    historyKnownNo: "history unknown",
    auditHeading: "Detectors & Protection Audit Log",
    auditEmpty: "No audit entries yet.",
  },
};

function modeStateMeta(
  state: string,
  copy: ProtectionPanelCopy,
): { tone: StatusTone; icon: string; label: string } {
  switch (state.toUpperCase()) {
    case "ACTIVE":
      return { tone: "warn", icon: "!", label: copy.stateActive };
    case "STOPPED":
      return { tone: "neutral", icon: "•", label: copy.stateStopped };
    case "EXPIRED":
      return { tone: "info", icon: "i", label: copy.stateExpired };
    case "INACTIVE":
    default:
      return { tone: "neutral", icon: "○", label: copy.stateInactive };
  }
}

function joinOutcomeTone(outcome: string): { tone: StatusTone; icon: string } {
  switch (outcome.toUpperCase()) {
    case "NEWCOMER_PROTECTION_REVIEW":
      return { tone: "warn", icon: "!" };
    case "MODE_EXPIRED":
    case "UNKNOWN_HISTORY":
      return { tone: "neutral", icon: "?" };
    case "DUPLICATE_JOIN_DEDUP":
      return { tone: "info", icon: "i" };
    default:
      return { tone: "ok", icon: "✓" };
  }
}

export function NewcomerRaidPanel({
  locale,
  busy,
  canManageProtection,
  canEvaluate,
  protectionPolicy,
  protectionMode,
  protectionHistory,
  newcomerEpisodes,
  auditLog,
  durationInput,
  reasonCode,
  timeMsInput,
  stepUpProofId,
  joinSubjectInput,
  joinKeyInput,
  historyKnown,
  joinTimeMsInput,
  observeNowMsInput,
  lastJoinResult,
  onDurationInputChange,
  onReasonCodeChange,
  onTimeMsInputChange,
  onMintStepUp,
  onStartProtection,
  onStopProtection,
  onJoinSubjectInputChange,
  onJoinKeyInputChange,
  onHistoryKnownChange,
  onJoinTimeMsInputChange,
  onObserveNowMsInputChange,
  onObserveJoin,
}: NewcomerRaidPanelProps) {
  const copy = COPY[locale];

  const modeState = protectionMode?.state ?? "INACTIVE";
  const isActive = modeState.toUpperCase() === "ACTIVE";
  const modeMeta = modeStateMeta(modeState, copy);
  const hasProof = stepUpProofId.trim().length > 0;

  const joinTone = lastJoinResult
    ? joinOutcomeTone(lastJoinResult.outcome)
    : { tone: "neutral" as StatusTone, icon: "•" };
  const joinLabel = lastJoinResult
    ? `${lastJoinResult.outcome} (${lastJoinResult.mode_state})`
    : copy.joinOutcomeIdle;

  return (
    <section
      className="card protection-card stack-sm"
      data-testid="newcomer-raid-panel"
      aria-label={copy.heading}
      style={{
        minWidth: 0,
        maxWidth: "100%",
        boxSizing: "border-box",
        overflowWrap: "anywhere",
      }}
    >
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <h2 style={{ margin: 0, fontSize: "1.0625rem" }}>{copy.heading}</h2>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.subtitle}
        </p>
        {protectionPolicy && (
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.boundsLabel}: {protectionPolicy.min_duration_seconds}–
            {protectionPolicy.max_duration_seconds}s · {protectionPolicy.max_facts_per_minute}/min ·{" "}
            {protectionPolicy.max_facts_total} max
          </p>
        )}
      </div>

      {/* Current Protection Mode Status */}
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
          <span className="text-xs text-muted">{copy.currentModeLabel}</span>
          <StatusBadge
            tone={modeMeta.tone}
            icon={modeMeta.icon}
            label={modeMeta.label}
            testId="protection-mode-badge"
            role="status"
          />
        </div>
        {protectionMode && (
          <div className="text-xs text-muted" style={{ overflowWrap: "anywhere" }}>
            {copy.coverageLabel}: <strong>{protectionMode.coverage}</strong>
            {protectionMode.expires_at
              ? ` · ${copy.expiresAtLabel}: ${protectionMode.expires_at}`
              : ""}{" "}
            · {copy.factsTotalLabel}: {protectionMode.facts_emitted_total}
          </div>
        )}
      </div>

      {/* Protection Mode Controls (Step-Up) */}
      {canManageProtection ? (
        <div
          className="card-subtle stack-xs"
          style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
        >
          <strong className="text-sm">{copy.modeControlsHeading}</strong>

          <label className="field-group stack-xs" htmlFor="protection-duration-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.durationLabel}
            </span>
            <input
              id="protection-duration-field"
              type="text"
              className="input"
              data-testid="protection-duration-input"
              value={durationInput}
              onChange={(ev) => onDurationInputChange(ev.target.value)}
              disabled={busy}
              style={{
                width: "100%",
                maxWidth: "100%",
                minWidth: 0,
                minHeight: "44px",
                boxSizing: "border-box",
              }}
            />
          </label>

          <label className="field-group stack-xs" htmlFor="protection-reason-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.reasonLabel}
            </span>
            <select
              id="protection-reason-field"
              className="select"
              data-testid="protection-reason-select"
              value={reasonCode}
              onChange={(ev) =>
                onReasonCodeChange(ev.target.value as "MANUAL_RAID" | "NEWCOMER_REVIEW")
              }
              disabled={busy}
              style={{
                width: "100%",
                maxWidth: "100%",
                minWidth: 0,
                minHeight: "44px",
                boxSizing: "border-box",
              }}
            >
              <option value="MANUAL_RAID">{copy.reasonManualRaid}</option>
              <option value="NEWCOMER_REVIEW">{copy.reasonNewcomerReview}</option>
            </select>
          </label>

          <label className="field-group stack-xs" htmlFor="protection-time-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.timeMsLabel}
            </span>
            <input
              id="protection-time-field"
              type="text"
              className="input"
              data-testid="protection-time-input"
              value={timeMsInput}
              onChange={(ev) => onTimeMsInputChange(ev.target.value)}
              disabled={busy}
              style={{
                width: "100%",
                maxWidth: "100%",
                minWidth: 0,
                minHeight: "44px",
                boxSizing: "border-box",
              }}
            />
          </label>

          <div className="text-xs text-muted">
            {hasProof ? copy.stepUpStatusReady : copy.stepUpStatusMissing}
          </div>

          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="protection-stepup-btn"
            disabled={busy}
            onClick={() =>
              void onMintStepUp(
                isActive ? "CR-18.protection.stop.v1" : "CR-18.protection.start.v1",
              )
            }
            style={{
              minHeight: "44px",
              width: "100%",
              maxWidth: "100%",
              boxSizing: "border-box",
            }}
          >
            {copy.mintStepUpBtn}
          </button>

          <div
            className="row-wrap"
            style={{ display: "flex", flexWrap: "wrap", gap: "8px", minWidth: 0 }}
          >
            <button
              type="button"
              className="btn btn-primary touch-target"
              data-testid="protection-start-btn"
              disabled={busy || isActive || !hasProof}
              onClick={() => void onStartProtection()}
              style={{ minHeight: "44px", flex: "1 1 135px" }}
            >
              {copy.startBtn}
            </button>
            <button
              type="button"
              className="btn btn-danger touch-target"
              data-testid="protection-stop-btn"
              disabled={busy || !isActive || !hasProof}
              onClick={() => void onStopProtection()}
              style={{ minHeight: "44px", flex: "1 1 135px" }}
            >
              {copy.stopBtn}
            </button>
          </div>
        </div>
      ) : (
        <p className="text-xs text-muted" style={{ margin: 0 }}>
          {copy.manageReadOnlyNotice}
        </p>
      )}

      {/* Observe Newcomer Join Controls */}
      <div
        className="card-subtle stack-xs"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <strong className="text-sm">{copy.joinSectionHeading}</strong>

        <label className="field-group stack-xs" htmlFor="protection-join-subject-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.joinSubjectLabel}
          </span>
          <input
            id="protection-join-subject-field"
            type="text"
            className="input"
            data-testid="protection-join-subject-input"
            value={joinSubjectInput}
            onChange={(ev) => onJoinSubjectInputChange(ev.target.value)}
            disabled={!canEvaluate || busy}
            style={{
              width: "100%",
              maxWidth: "100%",
              minWidth: 0,
              minHeight: "44px",
              boxSizing: "border-box",
            }}
          />
        </label>

        <label className="field-group stack-xs" htmlFor="protection-join-key-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.joinKeyLabel}
          </span>
          <input
            id="protection-join-key-field"
            type="text"
            className="input"
            data-testid="protection-join-key-input"
            value={joinKeyInput}
            onChange={(ev) => onJoinKeyInputChange(ev.target.value)}
            disabled={!canEvaluate || busy}
            style={{
              width: "100%",
              maxWidth: "100%",
              minWidth: 0,
              minHeight: "44px",
              boxSizing: "border-box",
            }}
          />
        </label>

        <label
          className="touch-target"
          style={{
            display: "flex",
            alignItems: "center",
            gap: "8px",
            minHeight: "44px",
            cursor: !canEvaluate || busy ? "not-allowed" : "pointer",
          }}
        >
          <input
            type="checkbox"
            data-testid="protection-history-known-checkbox"
            checked={historyKnown}
            onChange={(ev) => onHistoryKnownChange(ev.target.checked)}
            disabled={!canEvaluate || busy}
            style={{ width: "20px", height: "20px", flexShrink: 0 }}
          />
          <span className="text-xs">{copy.historyKnownLabel}</span>
        </label>

        <label className="field-group stack-xs" htmlFor="protection-join-time-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.joinTimeLabel}
          </span>
          <input
            id="protection-join-time-field"
            type="text"
            className="input"
            data-testid="protection-join-time-input"
            value={joinTimeMsInput}
            onChange={(ev) => onJoinTimeMsInputChange(ev.target.value)}
            disabled={!canEvaluate || busy}
            style={{
              width: "100%",
              maxWidth: "100%",
              minWidth: 0,
              minHeight: "44px",
              boxSizing: "border-box",
            }}
          />
        </label>

        <label className="field-group stack-xs" htmlFor="protection-now-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.observeNowLabel}
          </span>
          <input
            id="protection-now-field"
            type="text"
            className="input"
            data-testid="protection-now-input"
            value={observeNowMsInput}
            onChange={(ev) => onObserveNowMsInputChange(ev.target.value)}
            disabled={!canEvaluate || busy}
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
          className="btn btn-primary touch-target"
          data-testid="protection-observe-join-btn"
          disabled={!canEvaluate || busy || !joinSubjectInput.trim()}
          onClick={() => void onObserveJoin()}
          style={{
            minHeight: "44px",
            width: "100%",
            maxWidth: "100%",
            boxSizing: "border-box",
          }}
        >
          {busy ? copy.observingBtn : copy.observeJoinBtn}
        </button>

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
          <span className="text-xs text-muted">{copy.joinOutcomeLabel}</span>
          <StatusBadge
            tone={joinTone.tone}
            icon={joinTone.icon}
            label={joinLabel}
            testId="protection-join-outcome-badge"
            role="status"
          />
        </div>
      </div>

      {/* Protection History & Newcomer Episodes */}
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <strong className="text-sm">{copy.historyHeading}</strong>
        {protectionHistory.length === 0 ? (
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.historyEmpty}
          </p>
        ) : (
          <div className="stack-xs" style={{ minWidth: 0 }}>
            {protectionHistory.map((m, idx) => (
              <div
                key={m.mode_id ?? `mode-${idx}`}
                className="card-subtle text-xs"
                style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box", overflowWrap: "anywhere" }}
              >
                <strong>{m.mode_id ?? "mode"}</strong> · {m.state} · {m.coverage}
                {m.expires_at ? ` · ${m.expires_at}` : ""}
              </div>
            ))}
          </div>
        )}
      </div>

      <div className="stack-xs" style={{ minWidth: 0 }}>
        <strong className="text-sm">{copy.episodesHeading}</strong>
        {newcomerEpisodes.length === 0 ? (
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.episodesEmpty}
          </p>
        ) : (
          <div className="stack-xs" style={{ minWidth: 0 }}>
            {newcomerEpisodes.map((ep) => (
              <div
                key={ep.episode_key}
                className="card-subtle text-xs"
                style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box", overflowWrap: "anywhere" }}
              >
                <strong>{ep.subject_id}</strong> ·{" "}
                {ep.history_known ? copy.historyKnownYes : copy.historyKnownNo}
                {ep.newcomer_until ? ` · ${ep.newcomer_until}` : ""}
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Audit Log (Always Rendered) */}
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <strong className="text-sm">{copy.auditHeading}</strong>
        <ul
          data-testid="protection-audit-log"
          className="stack-xs"
          style={{ listStyle: "none", margin: 0, padding: 0, minWidth: 0 }}
        >
          {auditLog.length === 0 ? (
            <li className="text-xs text-muted">{copy.auditEmpty}</li>
          ) : (
            auditLog.map((item) => (
              <li
                key={item.id}
                className="card-subtle text-xs stack-xs"
                style={{
                  minWidth: 0,
                  maxWidth: "100%",
                  boxSizing: "border-box",
                  overflowWrap: "anywhere",
                }}
              >
                <div
                  style={{
                    display: "flex",
                    flexWrap: "wrap",
                    justifyContent: "space-between",
                    gap: "6px",
                  }}
                >
                  <strong>{item.command_id}</strong>
                  <span className="text-muted">{item.at}</span>
                </div>
                <div>
                  {item.target_id} · {item.outcome_state} · {item.actor_id}
                </div>
                <div className="text-muted">{item.summary}</div>
              </li>
            ))
          )}
        </ul>
      </div>
    </section>
  );
}

export default NewcomerRaidPanel;
