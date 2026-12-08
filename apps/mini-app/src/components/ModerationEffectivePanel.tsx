import { useMemo, useState } from "react";
import type {
  EffectiveState,
  EffectiveSubjectWire,
  ExternalFactWire,
  ModerationAuditWire,
  RestrictionCause,
} from "../api/moderation";
import {
  MODERATION_COPY,
  formatCauseLabel,
  formatEffectiveStateLabel,
} from "../i18n/moderationCopy";
import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface ModerationEffectivePanelProps {
  locale: "ru" | "en";
  resourceId: string;
  effectiveSubjects: readonly EffectiveSubjectWire[];
  selectedSubjectId: string;
  selectedEffective: EffectiveSubjectWire | null;
  externalFacts: readonly ExternalFactWire[];
  auditLog: readonly ModerationAuditWire[];
  canRestrict: boolean;
  busy: boolean;
  onSelectSubject: (subjectId: string) => void;
  onRefreshEffective: (subjectId: string) => Promise<void> | void;
  onSetExternalFact: (input: {
    subjectId: string;
    readbackState: "CONFIRMED" | "ABSENT" | "UNKNOWN";
    reason: string;
  }) => Promise<void> | void;
}

function isRestrictionCause(value: string): value is RestrictionCause {
  return (
    value === "ONBOARDING" ||
    value === "SPAM" ||
    value === "ABUSE" ||
    value === "MANUAL"
  );
}

interface EffectivePanelCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly subjectSelectLabel: string;
  readonly refreshBtn: string;
  readonly refreshingBtn: string;
  readonly noSubjectSelected: string;
  readonly evaluatedAtLabel: string;
  readonly dimensionsLabel: string;
  readonly dimMessages: string;
  readonly dimMedia: string;
  readonly dimJoin: string;
  readonly allowedLabel: string;
  readonly deniedLabel: string;
  readonly blockingCausesLabel: string;
  readonly liftedCausesLabel: string;
  readonly expiredCausesLabel: string;
  readonly noneValue: string;
  readonly deferredLabel: string;
  readonly deferredYes: string;
  readonly deferredNo: string;
  readonly externalReadbackLabel: string;
  readonly externalDeniesLabel: string;
  readonly explanationLabel: string;
  readonly externalControlHeading: string;
  readonly externalStateLabel: string;
  readonly externalReasonLabel: string;
  readonly externalSubmitBtn: string;
  readonly externalFactsHeading: string;
  readonly externalFactsEmpty: string;
  readonly auditHeading: string;
  readonly auditEmpty: string;
  readonly readOnlyNotice: string;
}

const COPY: Record<"ru" | "en", EffectivePanelCopy> = {
  ru: {
    heading: "Итоговый эффект и внешний readback",
    subtitle:
      "Комбинирует активные серверные ограничения и внешние факты Telegram по принципу приоритета запрета (deny wins).",
    subjectSelectLabel: "Участник для оценки",
    refreshBtn: "Пересчитать эффект",
    refreshingBtn: "Пересчёт…",
    noSubjectSelected: "Выберите участника для просмотра итогового эффекта.",
    evaluatedAtLabel: "Рассчитано (UTC)",
    dimensionsLabel: "Итоговые права по измерениям",
    dimMessages: "Сообщения",
    dimMedia: "Медиа",
    dimJoin: "Вход",
    allowedLabel: "разрешено",
    deniedLabel: "запрещено",
    blockingCausesLabel: "Блокирующие причины",
    liftedCausesLabel: "Снятые причины",
    expiredCausesLabel: "Истёкшие причины",
    noneValue: "Нет",
    deferredLabel: "Повышение прав отложено (raise_rights_deferred)",
    deferredYes: "Да (повышение заблокировано)",
    deferredNo: "Нет",
    externalReadbackLabel: "Внешний readback Telegram",
    externalDeniesLabel: "Внешние запреты",
    explanationLabel: "Пояснение сервера",
    externalControlHeading: "Установить внешний факт readback Telegram",
    externalStateLabel: "Состояние внешнего readback",
    externalReasonLabel: "Причина обновления readback",
    externalSubmitBtn: "Сохранить внешний факт",
    externalFactsHeading: "Сохранённые внешние факты",
    externalFactsEmpty: "Внешние факты для ресурса не заданы.",
    auditHeading: "Журнал аудита модерации",
    auditEmpty: "Записей аудита пока нет.",
    readOnlyNotice:
      "Режим просмотра: изменение внешнего readback требует право moderation.restrict.",
  },
  en: {
    heading: "Combined Effective State & External Readback",
    subtitle:
      "Combines active server restrictions with external Telegram readback facts using strict deny-wins semantics.",
    subjectSelectLabel: "Subject to evaluate",
    refreshBtn: "Refresh Effective State",
    refreshingBtn: "Refreshing…",
    noSubjectSelected: "Select a subject to inspect combined effective permissions.",
    evaluatedAtLabel: "Evaluated at (UTC)",
    dimensionsLabel: "Effective permission dimensions",
    dimMessages: "Messages",
    dimMedia: "Media",
    dimJoin: "Join",
    allowedLabel: "allowed",
    deniedLabel: "denied",
    blockingCausesLabel: "Blocking causes",
    liftedCausesLabel: "Lifted causes",
    expiredCausesLabel: "Expired causes",
    noneValue: "None",
    deferredLabel: "Raise rights deferred (raise_rights_deferred)",
    deferredYes: "Yes (rights raise deferred)",
    deferredNo: "No",
    externalReadbackLabel: "External Telegram readback",
    externalDeniesLabel: "External denies",
    explanationLabel: "Server explanation",
    externalControlHeading: "Set External Telegram Readback Fact",
    externalStateLabel: "External readback state",
    externalReasonLabel: "Readback update reason",
    externalSubmitBtn: "Save External Fact",
    externalFactsHeading: "Recorded External Facts",
    externalFactsEmpty: "No external facts recorded for this resource.",
    auditHeading: "Moderation Audit Log",
    auditEmpty: "No moderation audit entries yet.",
    readOnlyNotice:
      "Read-only view: updating external readback facts requires the moderation.restrict capability.",
  },
};

function effectiveStateTone(state: EffectiveState): { tone: StatusTone; icon: string } {
  switch (state) {
    case "UNRESTRICTED":
      return { tone: "ok", icon: "✓" };
    case "RESTRICTED":
      return { tone: "danger", icon: "×" };
    case "UNKNOWN_EXTERNAL":
    default:
      return { tone: "warn", icon: "?" };
  }
}

export function ModerationEffectivePanel({
  locale,
  resourceId,
  effectiveSubjects,
  selectedSubjectId,
  selectedEffective,
  externalFacts,
  auditLog,
  canRestrict,
  busy,
  onSelectSubject,
  onRefreshEffective,
  onSetExternalFact,
}: ModerationEffectivePanelProps) {
  const copy = COPY[locale];
  const sharedCopy = MODERATION_COPY[locale];

  const [externalState, setExternalState] = useState<"UNKNOWN" | "CONFIRMED" | "ABSENT">(
    "UNKNOWN",
  );
  const [externalReason, setExternalReason] = useState<string>(
    "External Telegram readback updated",
  );

  const subjectOptions = useMemo(() => {
    const ids = new Set<string>();
    const out: string[] = [];
    for (const s of effectiveSubjects) {
      if (!ids.has(s.subject_id)) {
        ids.add(s.subject_id);
        out.push(s.subject_id);
      }
    }
    if (selectedSubjectId && !ids.has(selectedSubjectId)) {
      out.unshift(selectedSubjectId);
    }
    return out;
  }, [effectiveSubjects, selectedSubjectId]);

  const activeSubjectId = selectedSubjectId || subjectOptions[0] || "";
  const activeEffective =
    selectedEffective ??
    effectiveSubjects.find((s) => s.subject_id === activeSubjectId) ??
    null;

  const formatCauseList = (list: readonly string[]): string => {
    if (list.length === 0) {
      return copy.noneValue;
    }
    return list
      .map((item) =>
        isRestrictionCause(item) ? formatCauseLabel(item, sharedCopy) : item,
      )
      .join(", ");
  };

  return (
    <section
      className="card moderation-card stack-sm"
      data-testid="moderation-effective-panel"
      aria-label={copy.heading}
      style={{
        minWidth: 0,
        maxWidth: "100%",
        boxSizing: "border-box",
        overflowWrap: "anywhere",
      }}
    >
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <h2 style={{ margin: 0, fontSize: "1.0625rem" }}>
          {copy.heading} ({resourceId})
        </h2>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.subtitle}
        </p>
      </div>

      {/* Subject Selector + Refresh */}
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <label className="field-group stack-xs" htmlFor="effective-subject-field">
          <span className="text-xs" style={{ fontWeight: 600 }}>
            {copy.subjectSelectLabel}
          </span>
          <select
            id="effective-subject-field"
            className="select"
            data-testid="effective-subject-select"
            value={activeSubjectId}
            onChange={(ev) => onSelectSubject(ev.target.value)}
            disabled={busy || subjectOptions.length === 0}
            style={{
              width: "100%",
              maxWidth: "100%",
              minWidth: 0,
              minHeight: "44px",
              boxSizing: "border-box",
            }}
          >
            {subjectOptions.map((sid) => (
              <option key={sid} value={sid}>
                {sid}
              </option>
            ))}
          </select>
        </label>

        <button
          type="button"
          className="btn btn-secondary touch-target"
          data-testid="effective-refresh-btn"
          disabled={busy || !activeSubjectId}
          onClick={() => void onRefreshEffective(activeSubjectId)}
          style={{
            minHeight: "44px",
            width: "100%",
            maxWidth: "100%",
            boxSizing: "border-box",
          }}
        >
          {busy ? copy.refreshingBtn : copy.refreshBtn}
        </button>
      </div>

      {/* Effective Evaluation Summary */}
      {!activeEffective ? (
        <p className="text-sm text-muted" style={{ margin: 0 }}>
          {copy.noSubjectSelected}
        </p>
      ) : (
        <div
          className="card-subtle moderation-card stack-xs"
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
              alignItems: "center",
              justifyContent: "space-between",
              gap: "8px",
              minWidth: 0,
            }}
          >
            <strong className="text-sm" style={{ overflowWrap: "anywhere" }}>
              {activeEffective.subject_id}
            </strong>
            <StatusBadge
              tone={effectiveStateTone(activeEffective.effective_state).tone}
              icon={effectiveStateTone(activeEffective.effective_state).icon}
              label={formatEffectiveStateLabel(activeEffective.effective_state, sharedCopy)}
              testId="effective-state-badge"
              role="status"
            />
          </div>

          <div className="text-xs text-muted" style={{ overflowWrap: "anywhere" }}>
            {copy.evaluatedAtLabel}: {activeEffective.evaluated_at}
          </div>

          <div
            data-testid="effective-dimensions"
            className="stack-xs"
            style={{ minWidth: 0 }}
          >
            <strong className="text-xs">{copy.dimensionsLabel}</strong>
            <div style={{ display: "flex", flexWrap: "wrap", gap: "8px", minWidth: 0 }}>
              <StatusBadge
                tone={activeEffective.dimensions.send_messages ? "ok" : "danger"}
                icon={activeEffective.dimensions.send_messages ? "✓" : "×"}
                label={`${copy.dimMessages}: ${
                  activeEffective.dimensions.send_messages
                    ? copy.allowedLabel
                    : copy.deniedLabel
                }`}
              />
              <StatusBadge
                tone={activeEffective.dimensions.send_media ? "ok" : "danger"}
                icon={activeEffective.dimensions.send_media ? "✓" : "×"}
                label={`${copy.dimMedia}: ${
                  activeEffective.dimensions.send_media ? copy.allowedLabel : copy.deniedLabel
                }`}
              />
              <StatusBadge
                tone={activeEffective.dimensions.join ? "ok" : "danger"}
                icon={activeEffective.dimensions.join ? "✓" : "×"}
                label={`${copy.dimJoin}: ${
                  activeEffective.dimensions.join ? copy.allowedLabel : copy.deniedLabel
                }`}
              />
            </div>
          </div>

          <div
            data-testid="effective-blocking-causes"
            className="text-xs stack-xs"
            style={{ minWidth: 0, overflowWrap: "anywhere" }}
          >
            <div>
              <strong>{copy.blockingCausesLabel}:</strong>{" "}
              {formatCauseList(activeEffective.blocking_causes)}
            </div>
            <div>
              <strong>{copy.liftedCausesLabel}:</strong>{" "}
              {formatCauseList(activeEffective.lifted_causes)}
            </div>
            <div>
              <strong>{copy.expiredCausesLabel}:</strong>{" "}
              {formatCauseList(activeEffective.expired_causes)}
            </div>
          </div>

          <div
            data-testid="effective-deferred-flag"
            className="text-xs stack-xs"
            style={{ minWidth: 0, overflowWrap: "anywhere" }}
          >
            <div>
              <strong>{copy.deferredLabel}:</strong>{" "}
              {activeEffective.raise_rights_deferred ? copy.deferredYes : copy.deferredNo}
            </div>
            <div>
              <strong>{copy.externalReadbackLabel}:</strong>{" "}
              {activeEffective.external_readback_state}
            </div>
            {activeEffective.external_denies.length > 0 && (
              <div>
                <strong>{copy.externalDeniesLabel}:</strong>{" "}
                {activeEffective.external_denies.join(", ")}
              </div>
            )}
          </div>

          <div className="text-xs text-muted" style={{ overflowWrap: "anywhere" }}>
            <strong>{copy.explanationLabel}:</strong> {activeEffective.explanation}
          </div>
        </div>
      )}

      {/* External Readback Control */}
      {canRestrict ? (
        <div
          className="card-subtle moderation-card stack-sm"
          style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
        >
          <strong className="text-sm">{copy.externalControlHeading}</strong>

          <label className="field-group stack-xs" htmlFor="external-state-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.externalStateLabel}
            </span>
            <select
              id="external-state-field"
              className="select"
              data-testid="external-state-select"
              value={externalState}
              onChange={(ev) =>
                setExternalState(ev.target.value as "UNKNOWN" | "CONFIRMED" | "ABSENT")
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
              <option value="UNKNOWN">UNKNOWN</option>
              <option value="CONFIRMED">CONFIRMED</option>
              <option value="ABSENT">ABSENT</option>
            </select>
          </label>

          <label className="field-group stack-xs" htmlFor="external-reason-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.externalReasonLabel}
            </span>
            <input
              id="external-reason-field"
              type="text"
              className="input"
              data-testid="external-reason-input"
              value={externalReason}
              onChange={(ev) => setExternalReason(ev.target.value)}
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

          <button
            type="button"
            className="btn btn-primary touch-target"
            data-testid="external-set-submit"
            disabled={busy || !activeSubjectId || !externalReason.trim()}
            onClick={() =>
              void onSetExternalFact({
                subjectId: activeSubjectId,
                readbackState: externalState,
                reason: externalReason.trim(),
              })
            }
            style={{
              minHeight: "44px",
              width: "100%",
              maxWidth: "100%",
              boxSizing: "border-box",
            }}
          >
            {copy.externalSubmitBtn}
          </button>
        </div>
      ) : (
        <p className="text-xs text-muted" style={{ margin: 0 }}>
          {copy.readOnlyNotice}
        </p>
      )}

      {/* External Facts Summary */}
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <strong className="text-sm">{copy.externalFactsHeading}</strong>
        {externalFacts.length === 0 ? (
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.externalFactsEmpty}
          </p>
        ) : (
          <div className="stack-xs" style={{ minWidth: 0 }}>
            {externalFacts.map((f) => (
              <div
                key={f.id}
                className="card-subtle text-xs"
                style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box", overflowWrap: "anywhere" }}
              >
                <strong>{f.subject_id}</strong> · {f.readback_state} · {f.reason} ({f.updated_at})
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Audit Log */}
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <strong className="text-sm">{copy.auditHeading}</strong>
        <ul
          data-testid="moderation-audit-log"
          className="stack-xs"
          style={{ listStyle: "none", margin: 0, padding: 0, minWidth: 0 }}
        >
          {auditLog.length === 0 ? (
            <li className="text-xs text-muted">{copy.auditEmpty}</li>
          ) : (
            auditLog.map((entry) => (
              <li
                key={entry.id}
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
                  <strong>{entry.command_id}</strong>
                  <span className="text-muted">{entry.at}</span>
                </div>
                <div>
                  {entry.subject_id} · {entry.outcome_state} · {entry.actor_id}
                </div>
                <div className="text-muted">{entry.summary}</div>
              </li>
            ))
          )}
        </ul>
      </div>
    </section>
  );
}

export default ModerationEffectivePanel;
