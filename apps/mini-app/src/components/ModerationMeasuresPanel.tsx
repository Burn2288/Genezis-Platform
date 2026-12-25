import { useState, type FormEvent } from "react";
import type { ModerationRestrictionWire, RestrictionCause } from "../api/moderation";
import { MODERATION_COPY, formatCauseLabel } from "../i18n/moderationCopy";
import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface ModerationMeasuresPanelProps {
  locale: "ru" | "en";
  resourceId: string;
  restrictions: readonly ModerationRestrictionWire[];
  canRestrict: boolean;
  busy: boolean;
  onApplyRestriction: (input: {
    subjectSelector: string;
    cause: RestrictionCause;
    until: string;
    reason: string;
  }) => Promise<void> | void;
  onLiftRestriction: (input: {
    restrictionId: string;
    version: number;
    reason: string;
  }) => Promise<void> | void;
}

const RESTRICTION_CAUSES: readonly RestrictionCause[] = [
  "MANUAL",
  "SPAM",
  "ABUSE",
  "ONBOARDING",
];

function isRestrictionCause(value: string): value is RestrictionCause {
  return (
    value === "ONBOARDING" ||
    value === "SPAM" ||
    value === "ABUSE" ||
    value === "MANUAL"
  );
}

interface MeasuresPanelCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly applyFormHeading: string;
  readonly subjectLabel: string;
  readonly causeLabel: string;
  readonly untilLabel: string;
  readonly reasonLabel: string;
  readonly applyBtn: string;
  readonly applyingBtn: string;
  readonly readOnlyNotice: string;
  readonly emptyRestrictions: string;
  readonly stateInForce: string;
  readonly stateLifted: string;
  readonly dimensionsLabel: string;
  readonly dimMessages: string;
  readonly dimMedia: string;
  readonly dimJoin: string;
  readonly allowedShort: string;
  readonly deniedShort: string;
  readonly expiresLabel: string;
  readonly noExpiry: string;
  readonly operationLabel: string;
  readonly liftBtn: string;
  readonly isolationNote: string;
}

const COPY: Record<"ru" | "en", MeasuresPanelCopy> = {
  ru: {
    heading: "Меры и ограничения доступа",
    subtitle:
      "Применяйте и снимайте отдельные серверные ограничения. Снятие одной меры никогда не снимает независимые санкции.",
    applyFormHeading: "Применить ограничение",
    subjectLabel: "Идентификатор участника (subject_selector)",
    causeLabel: "Причина / класс ограничения",
    untilLabel: "Действует до (UTC, RFC3339)",
    reasonLabel: "Основание применения",
    applyBtn: "Применить ограничение",
    applyingBtn: "Применение…",
    readOnlyNotice:
      "Режим просмотра: применение и снятие ограничений требуют право moderation.restrict.",
    emptyRestrictions: "Для выбранного ресурса ограничений не зафиксировано.",
    stateInForce: "Действует (IN_FORCE)",
    stateLifted: "Снято (LIFTED)",
    dimensionsLabel: "Измерения прав",
    dimMessages: "Сообщения",
    dimMedia: "Медиа",
    dimJoin: "Вход",
    allowedShort: "разрешено",
    deniedShort: "запрещено",
    expiresLabel: "Истекает (UTC)",
    noExpiry: "Бессрочно",
    operationLabel: "Операция",
    liftBtn: "Снять ограничение",
    isolationNote:
      "Снятие отдельной записи не затрагивает параллельные санкции SPAM, ABUSE, MANUAL или внешние запреты.",
  },
  en: {
    heading: "Manual Measures & Restrictions",
    subtitle:
      "Apply and lift individual server restrictions. Lifting one measure never removes independent sanctions.",
    applyFormHeading: "Apply Restriction",
    subjectLabel: "Target subject (subject_selector)",
    causeLabel: "Restriction cause",
    untilLabel: "Effective until (UTC, RFC3339)",
    reasonLabel: "Reason",
    applyBtn: "Apply Restriction",
    applyingBtn: "Applying…",
    readOnlyNotice:
      "Read-only view: applying or lifting restrictions requires the moderation.restrict capability.",
    emptyRestrictions: "No restrictions recorded for the selected resource.",
    stateInForce: "In force (IN_FORCE)",
    stateLifted: "Lifted (LIFTED)",
    dimensionsLabel: "Permission dimensions",
    dimMessages: "Messages",
    dimMedia: "Media",
    dimJoin: "Join",
    allowedShort: "allowed",
    deniedShort: "denied",
    expiresLabel: "Expires (UTC)",
    noExpiry: "No expiry",
    operationLabel: "Operation",
    liftBtn: "Lift Restriction",
    isolationNote:
      "Lifting a single restriction never alters co-existing SPAM, ABUSE, MANUAL, or external deny facts.",
  },
};

function restrictionStateMeta(
  state: string,
  copy: MeasuresPanelCopy,
): { tone: StatusTone; icon: string; label: string } {
  switch (state.toUpperCase()) {
    case "IN_FORCE":
      return { tone: "danger", icon: "!", label: copy.stateInForce };
    case "LIFTED":
      return { tone: "neutral", icon: "✓", label: copy.stateLifted };
    default:
      return { tone: "neutral", icon: "•", label: state };
  }
}

export function ModerationMeasuresPanel({
  locale,
  resourceId,
  restrictions,
  canRestrict,
  busy,
  onApplyRestriction,
  onLiftRestriction,
}: ModerationMeasuresPanelProps) {
  const copy = COPY[locale];
  const sharedCopy = MODERATION_COPY[locale];

  const [subjectSelector, setSubjectSelector] = useState<string>("subj-dev33-spammer");
  const [cause, setCause] = useState<RestrictionCause>("MANUAL");
  const [until, setUntil] = useState<string>("");
  const [reason, setReason] = useState<string>("Manual moderation measure applied");

  const cleanUntil = until.trim();
  const validUntil = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$/.test(cleanUntil) &&
    Date.parse(cleanUntil) > Date.now() &&
    new Date(cleanUntil).toISOString().replace(".000Z", "Z") === cleanUntil;

  const handleApplySubmit = async (ev: FormEvent<HTMLFormElement>) => {
    ev.preventDefault();
    if (!canRestrict || busy) {
      return;
    }
    const cleanSubject = subjectSelector.trim();
    const cleanReason = reason.trim();
    if (!cleanSubject || !validUntil || Date.parse(cleanUntil) <= Date.now() || !cleanReason) {
      return;
    }
    await onApplyRestriction({
      subjectSelector: cleanSubject,
      cause,
      until: cleanUntil,
      reason: cleanReason,
    });
  };

  return (
    <section
      className="card moderation-card stack-sm"
      data-testid="moderation-measures-panel"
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

      {/* Apply Form */}
      {canRestrict ? (
        <form
          className="card-subtle moderation-card stack-sm"
          data-testid="measure-apply-form"
          onSubmit={(ev) => void handleApplySubmit(ev)}
          noValidate
          style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
        >
          <strong className="text-sm">{copy.applyFormHeading}</strong>

          <label className="field-group stack-xs" htmlFor="measure-subject-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.subjectLabel}
            </span>
            <input
              id="measure-subject-field"
              type="text"
              className="input"
              data-testid="measure-subject-input"
              value={subjectSelector}
              onChange={(ev) => setSubjectSelector(ev.target.value)}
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

          <label className="field-group stack-xs" htmlFor="measure-cause-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.causeLabel}
            </span>
            <select
              id="measure-cause-field"
              className="select"
              data-testid="measure-cause-select"
              value={cause}
              onChange={(ev) => setCause(ev.target.value as RestrictionCause)}
              disabled={busy}
              style={{
                width: "100%",
                maxWidth: "100%",
                minWidth: 0,
                minHeight: "44px",
                boxSizing: "border-box",
              }}
            >
              {RESTRICTION_CAUSES.map((c) => (
                <option key={c} value={c}>
                  {formatCauseLabel(c, sharedCopy)}
                </option>
              ))}
            </select>
          </label>

          <label className="field-group stack-xs" htmlFor="measure-until-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.untilLabel}
            </span>
            <input
              id="measure-until-field"
              type="text"
              className="input"
              data-testid="measure-until-input"
              placeholder="YYYY-MM-DDTHH:mm:ssZ"
              aria-invalid={!!until && !validUntil}
              value={until}
              onChange={(ev) => setUntil(ev.target.value)}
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

          {until && !validUntil && <small role="alert">
            {locale === "ru" ? "Укажите будущий срок в UTC с точностью до секунды." : "Enter a future UTC deadline in whole seconds."}
          </small>}
          <label className="field-group stack-xs" htmlFor="measure-reason-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.reasonLabel}
            </span>
            <input
              id="measure-reason-field"
              type="text"
              className="input"
              data-testid="measure-reason-input"
              value={reason}
              onChange={(ev) => setReason(ev.target.value)}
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
            type="submit"
            className="btn btn-primary touch-target"
            data-testid="measure-apply-submit"
            disabled={
              busy || !subjectSelector.trim() || !validUntil || !reason.trim()
            }
            style={{
              minHeight: "44px",
              width: "100%",
              maxWidth: "100%",
              boxSizing: "border-box",
            }}
          >
            {busy ? copy.applyingBtn : copy.applyBtn}
          </button>
        </form>
      ) : (
        <p className="text-xs text-muted" style={{ margin: 0 }}>
          {copy.readOnlyNotice}
        </p>
      )}

      <p className="text-xs text-muted" style={{ margin: 0 }}>
        {copy.isolationNote}
      </p>

      {/* Restrictions List */}
      {restrictions.length === 0 ? (
        <p className="text-sm text-muted" style={{ margin: 0 }}>
          {copy.emptyRestrictions}
        </p>
      ) : (
        <div className="stack-sm" style={{ minWidth: 0 }}>
          {restrictions.map((r) => {
            const stMeta = restrictionStateMeta(r.state, copy);
            const causeLabel = isRestrictionCause(r.cause)
              ? formatCauseLabel(r.cause, sharedCopy)
              : r.cause;
            const isInForce = r.state.toUpperCase() === "IN_FORCE";

            return (
              <article
                key={r.id}
                className="card-subtle moderation-card stack-xs"
                data-testid={`restriction-row-${r.id}`}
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
                    {r.subject_id} (v{r.version})
                  </strong>
                  <StatusBadge
                    tone={stMeta.tone}
                    icon={stMeta.icon}
                    label={stMeta.label}
                    role="status"
                  />
                </div>

                <div style={{ display: "flex", flexWrap: "wrap", gap: "8px", minWidth: 0 }}>
                  <StatusBadge tone="info" icon="•" label={causeLabel} />
                  <span className="text-xs text-muted" style={{ overflowWrap: "anywhere" }}>
                    {copy.expiresLabel}: {r.expires_at ?? copy.noExpiry}
                  </span>
                </div>

                <div className="text-xs" style={{ overflowWrap: "anywhere" }}>
                  {r.reason}
                </div>

                <div className="text-xs text-muted" style={{ overflowWrap: "anywhere" }}>
                  <strong>{copy.dimensionsLabel}:</strong> {copy.dimMessages}:{" "}
                  {r.dimensions.send_messages ? copy.allowedShort : copy.deniedShort},{" "}
                  {copy.dimMedia}:{" "}
                  {r.dimensions.send_media ? copy.allowedShort : copy.deniedShort},{" "}
                  {copy.dimJoin}:{" "}
                  {r.dimensions.join ? copy.allowedShort : copy.deniedShort}
                </div>

                <div className="text-xs text-muted" style={{ overflowWrap: "anywhere" }}>
                  {copy.operationLabel}: {r.apply_operation_id}
                  {r.lift_operation_id ? ` -> ${r.lift_operation_id}` : ""}
                </div>

                {isInForce && canRestrict && (
                  <button
                    type="button"
                    className="btn btn-secondary touch-target"
                    data-testid={`restriction-lift-btn-${r.id}`}
                    disabled={busy}
                    onClick={() =>
                      void onLiftRestriction({
                        restrictionId: r.id,
                        version: Math.max(1, r.version),
                        reason: "Manual moderation measure lifted",
                      })
                    }
                    style={{
                      minHeight: "44px",
                      width: "100%",
                      maxWidth: "100%",
                      boxSizing: "border-box",
                    }}
                  >
                    {copy.liftBtn}
                  </button>
                )}
              </article>
            );
          })}
        </div>
      )}
    </section>
  );
}

export default ModerationMeasuresPanel;
