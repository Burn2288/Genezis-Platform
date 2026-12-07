import { useEffect, useMemo, useState, type FormEvent } from "react";
import type { PolicySpaceOption } from "./InitialSpacesPolicyPanel";
import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface GrantRowView {
  grant_id: string;
  version: number;
  resource_id: string;
  resource_name?: string;
  subject_id: string;
  state: string;
  reason?: string;
  source_policy_id?: string | null;
  source_policy_revision?: number | null;
  operation_id?: string | null;
  operation_state?: string | null;
  observation_state: string;
  observed_at?: string | null;
}

export interface GrantsLifecyclePanelProps {
  locale: "ru" | "en";
  spaces: PolicySpaceOption[];
  grants: GrantRowView[];
  canManage: boolean;
  busy: boolean;
  feedback: string | null;
  error: string | null;
  onGrant: (resourceId: string, subjectId: string, reason: string) => Promise<void>;
  onRevoke: (grantId: string, expectedVersion: number, reason: string) => Promise<void>;
  onExpire: (grantId: string, expectedVersion: number, reason: string) => Promise<void>;
}

interface GrantsPanelCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly issueFormHeading: string;
  readonly resourceLabel: string;
  readonly subjectLabel: string;
  readonly subjectPlaceholder: string;
  readonly reasonLabel: string;
  readonly reasonPlaceholder: string;
  readonly grantSubmitBtn: string;
  readonly submittingBtn: string;
  readonly navOnlySuffix: string;
  readonly readOnlyNotice: string;
  readonly emptyGrants: string;
  readonly stateGranted: string;
  readonly stateRevoked: string;
  readonly stateExpired: string;
  readonly obsLabel: string;
  readonly obsPresent: string;
  readonly obsAbsent: string;
  readonly obsUnknown: string;
  readonly obsHonestHint: string;
  readonly operationLabel: string;
  readonly policyPinLabel: string;
  readonly subjectFieldLabel: string;
  readonly reasonFieldLabel: string;
  readonly observedAtLabel: string;
  readonly revokeBtn: string;
  readonly expireBtn: string;
  readonly defaultRevokeReason: string;
  readonly defaultExpireReason: string;
}

const COPY: Record<"ru" | "en", GrantsPanelCopy> = {
  ru: {
    heading: "Управление грантами доступа",
    subtitle:
      "Выдача, отзыв и истечение серверных грантов пространств. Грант на сервере и наблюдение членства в Telegram всегда разделены.",
    issueFormHeading: "Выдать грант доступа",
    resourceLabel: "Пространство (приватный чат, канал или приложение)",
    subjectLabel: "Идентификатор участника (subject_id)",
    subjectPlaceholder: "Например, subj-dev25-member",
    reasonLabel: "Причина выдачи",
    reasonPlaceholder: "Укажите основание для выдачи доступа…",
    grantSubmitBtn: "Выдать грант",
    submittingBtn: "Выполняется…",
    navOnlySuffix: "(только навигация — выдача запрещена)",
    readOnlyNotice:
      "Режим просмотра: выдача, отзыв и истечение грантов требуют прав управления доступом.",
    emptyGrants: "Гранты доступа пока не выдавались.",
    stateGranted: "Выдан (GRANTED)",
    stateRevoked: "Отозван (REVOKED)",
    stateExpired: "Истёк (EXPIRED)",
    obsLabel: "Наблюдение Telegram",
    obsPresent: "Подтверждено в чате (PRESENT)",
    obsAbsent: "Нет в чате (ABSENT)",
    obsUnknown: "Не подтверждено (UNKNOWN)",
    obsHonestHint:
      "Локальный статус GRANTED не равен подтверждённой доставке или вступлению в Telegram.",
    operationLabel: "Операция",
    policyPinLabel: "Стартовая политика",
    subjectFieldLabel: "Участник",
    reasonFieldLabel: "Причина",
    observedAtLabel: "Наблюдение (UTC)",
    revokeBtn: "Отозвать грант",
    expireBtn: "Завершить срок",
    defaultRevokeReason: "Отозвано оператором через панель управления грантами",
    defaultExpireReason: "Срок действия гранта завершён оператором",
  },
  en: {
    heading: "Access Grants Lifecycle",
    subtitle:
      "Issue, revoke, and expire server-side space grants. Local grant state and Telegram membership observation remain strictly separate.",
    issueFormHeading: "Issue Access Grant",
    resourceLabel: "Space (private chat, channel, or app)",
    subjectLabel: "Target subject (subject_id)",
    subjectPlaceholder: "e.g. subj-dev25-member",
    reasonLabel: "Reason",
    reasonPlaceholder: "Enter reason for issuing this grant…",
    grantSubmitBtn: "Issue Grant",
    submittingBtn: "Working…",
    navOnlySuffix: "(navigation only — not grantable)",
    readOnlyNotice:
      "Read-only view: issuing, revoking, or expiring grants requires access management capability.",
    emptyGrants: "No access grants recorded yet.",
    stateGranted: "Granted (GRANTED)",
    stateRevoked: "Revoked (REVOKED)",
    stateExpired: "Expired (EXPIRED)",
    obsLabel: "Telegram Observation",
    obsPresent: "Confirmed present (PRESENT)",
    obsAbsent: "Absent (ABSENT)",
    obsUnknown: "Unconfirmed (UNKNOWN)",
    obsHonestHint:
      "A local GRANTED state does not confirm Telegram delivery or actual chat membership.",
    operationLabel: "Operation",
    policyPinLabel: "Starter policy",
    subjectFieldLabel: "Subject",
    reasonFieldLabel: "Reason",
    observedAtLabel: "Observed at (UTC)",
    revokeBtn: "Revoke Grant",
    expireBtn: "Expire Grant",
    defaultRevokeReason: "Revoked by operator via grants lifecycle panel",
    defaultExpireReason: "Expired by operator via grants lifecycle panel",
  },
};

function grantStateMeta(
  state: string,
  copy: GrantsPanelCopy,
): { tone: StatusTone; icon: string; label: string } {
  switch (state.toUpperCase()) {
    case "GRANTED":
      return { tone: "ok", icon: "✓", label: copy.stateGranted };
    case "REVOKED":
      return { tone: "danger", icon: "×", label: copy.stateRevoked };
    case "EXPIRED":
      return { tone: "warn", icon: "!", label: copy.stateExpired };
    default:
      return { tone: "neutral", icon: "•", label: state };
  }
}

function observationStateMeta(
  state: string,
  copy: GrantsPanelCopy,
): { tone: StatusTone; icon: string; label: string } {
  switch (state.toUpperCase()) {
    case "PRESENT":
      return { tone: "ok", icon: "✓", label: copy.obsPresent };
    case "ABSENT":
      return { tone: "warn", icon: "!", label: copy.obsAbsent };
    case "UNKNOWN":
    default:
      return { tone: "warn", icon: "?", label: copy.obsUnknown };
  }
}

export function GrantsLifecyclePanel({
  locale,
  spaces,
  grants,
  canManage,
  busy,
  feedback,
  error,
  onGrant,
  onRevoke,
  onExpire,
}: GrantsLifecyclePanelProps) {
  const copy = COPY[locale];

  const grantableSpaces = useMemo(
    () => spaces.filter((s) => !s.navigation_only && s.kind.toUpperCase() !== "FORUM_TOPIC"),
    [spaces],
  );

  const defaultResourceId = grantableSpaces[0]?.resource_id ?? spaces[0]?.resource_id ?? "";
  const [resourceId, setResourceId] = useState<string>(defaultResourceId);
  const [subjectId, setSubjectId] = useState<string>("");
  const [reason, setReason] = useState<string>("");

  useEffect(() => {
    if (!resourceId && defaultResourceId) {
      setResourceId(defaultResourceId);
    } else if (
      resourceId &&
      spaces.length > 0 &&
      !spaces.some((s) => s.resource_id === resourceId)
    ) {
      setResourceId(defaultResourceId);
    }
  }, [defaultResourceId, resourceId, spaces]);

  const spaceNameMap = useMemo(() => {
    const map = new Map<string, string>();
    for (const s of spaces) {
      map.set(s.resource_id, s.name);
    }
    return map;
  }, [spaces]);

  const handleIssueSubmit = async (ev: FormEvent<HTMLFormElement>) => {
    ev.preventDefault();
    if (!canManage || busy) {
      return;
    }
    const cleanSubject = subjectId.trim();
    const cleanReason = reason.trim();
    if (!resourceId || !cleanSubject || !cleanReason) {
      return;
    }
    await onGrant(resourceId, cleanSubject, cleanReason);
    setReason("");
  };

  return (
    <section
      className="card stack-sm grants-panel"
      data-testid="spaces-grants-panel"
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

      {canManage ? (
        <form
          className="card-subtle stack-sm"
          onSubmit={(ev) => void handleIssueSubmit(ev)}
          noValidate
          style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
        >
          <strong className="text-sm">{copy.issueFormHeading}</strong>

          <label className="field-group stack-xs" htmlFor="grant-resource-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.resourceLabel}
            </span>
            <select
              id="grant-resource-field"
              className="select"
              data-testid="grant-resource-select"
              value={resourceId}
              onChange={(ev) => setResourceId(ev.target.value)}
              disabled={busy || spaces.length === 0}
              style={{
                width: "100%",
                maxWidth: "100%",
                minWidth: 0,
                minHeight: "44px",
                boxSizing: "border-box",
              }}
            >
              {spaces.map((s) => {
                const isNavOnly =
                  s.navigation_only || s.kind.toUpperCase() === "FORUM_TOPIC";
                return (
                  <option
                    key={s.resource_id}
                    value={s.resource_id}
                    disabled={isNavOnly}
                  >
                    {isNavOnly
                      ? `${s.name} [${s.kind}] ${copy.navOnlySuffix}`
                      : `${s.name} [${s.kind}]`}
                  </option>
                );
              })}
            </select>
          </label>

          <label className="field-group stack-xs" htmlFor="grant-subject-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.subjectLabel}
            </span>
            <input
              id="grant-subject-field"
              type="text"
              className="input"
              data-testid="grant-subject-input"
              value={subjectId}
              onChange={(ev) => setSubjectId(ev.target.value)}
              placeholder={copy.subjectPlaceholder}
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

          <label className="field-group stack-xs" htmlFor="grant-reason-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.reasonLabel}
            </span>
            <input
              id="grant-reason-field"
              type="text"
              className="input"
              data-testid="grant-reason-input"
              value={reason}
              onChange={(ev) => setReason(ev.target.value)}
              placeholder={copy.reasonPlaceholder}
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
            data-testid="grant-submit-btn"
            disabled={busy || !resourceId || !subjectId.trim() || !reason.trim()}
            style={{ minHeight: "44px", width: "100%", maxWidth: "100%", boxSizing: "border-box" }}
          >
            {busy ? copy.submittingBtn : copy.grantSubmitBtn}
          </button>
        </form>
      ) : (
        <p className="text-xs text-muted" style={{ margin: 0 }}>
          {copy.readOnlyNotice}
        </p>
      )}

      {/* Grants List */}
      {grants.length === 0 ? (
        <p className="text-sm text-muted" style={{ margin: 0 }}>
          {copy.emptyGrants}
        </p>
      ) : (
        <div className="stack-sm" style={{ minWidth: 0 }}>
          {grants.map((g) => {
            const stateMeta = grantStateMeta(g.state, copy);
            const obsMeta = observationStateMeta(g.observation_state, copy);
            const displayName =
              g.resource_name ?? spaceNameMap.get(g.resource_id) ?? g.resource_id;
            const isGranted = g.state.toUpperCase() === "GRANTED";

            return (
              <article
                key={g.grant_id}
                className="card-subtle stack-xs grant-card"
                data-testid={`grant-card-${g.grant_id}`}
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
                  <strong className="text-sm" style={{ overflowWrap: "anywhere" }}>
                    {displayName} (v{g.version})
                  </strong>
                  <StatusBadge
                    tone={stateMeta.tone}
                    icon={stateMeta.icon}
                    label={stateMeta.label}
                    role="status"
                  />
                </div>

                <div
                  style={{
                    display: "flex",
                    flexWrap: "wrap",
                    alignItems: "center",
                    gap: "8px",
                    minWidth: 0,
                  }}
                >
                  <StatusBadge
                    tone={obsMeta.tone}
                    icon={obsMeta.icon}
                    label={`${copy.obsLabel}: ${obsMeta.label}`}
                  />
                  {(g.operation_state || g.operation_id) && (
                    <StatusBadge
                      tone="info"
                      icon="i"
                      label={`${copy.operationLabel}: ${g.operation_state ?? g.operation_id}`}
                    />
                  )}
                  {g.source_policy_revision !== null &&
                    g.source_policy_revision !== undefined && (
                      <StatusBadge
                        tone="neutral"
                        icon="•"
                        label={`${copy.policyPinLabel}: rev ${g.source_policy_revision}`}
                      />
                    )}
                </div>

                <p className="text-xs text-muted" style={{ margin: 0 }}>
                  {copy.obsHonestHint}
                </p>

                <dl
                  style={{
                    margin: 0,
                    display: "grid",
                    gridTemplateColumns: "repeat(auto-fit, minmax(140px, 1fr))",
                    gap: "6px",
                    fontSize: "0.8125rem",
                  }}
                >
                  <div>
                    <dt className="text-muted">{copy.subjectFieldLabel}</dt>
                    <dd style={{ margin: 0, overflowWrap: "anywhere" }}>{g.subject_id}</dd>
                  </div>
                  {g.reason && (
                    <div>
                      <dt className="text-muted">{copy.reasonFieldLabel}</dt>
                      <dd style={{ margin: 0, overflowWrap: "anywhere" }}>{g.reason}</dd>
                    </div>
                  )}
                  {g.operation_id && (
                    <div>
                      <dt className="text-muted">{copy.operationLabel}</dt>
                      <dd style={{ margin: 0, overflowWrap: "anywhere" }}>{g.operation_id}</dd>
                    </div>
                  )}
                  {g.observed_at && (
                    <div>
                      <dt className="text-muted">{copy.observedAtLabel}</dt>
                      <dd style={{ margin: 0, overflowWrap: "anywhere" }}>{g.observed_at}</dd>
                    </div>
                  )}
                </dl>

                {isGranted && canManage && (
                  <div
                    className="row-wrap"
                    style={{ display: "flex", flexWrap: "wrap", gap: "8px", minWidth: 0 }}
                  >
                    <button
                      type="button"
                      className="btn btn-danger touch-target"
                      data-testid={`grant-revoke-${g.grant_id}`}
                      disabled={busy}
                      onClick={() =>
                        void onRevoke(
                          g.grant_id,
                          g.version,
                          reason.trim() || copy.defaultRevokeReason,
                        )
                      }
                      style={{ minHeight: "44px", flex: "1 1 130px" }}
                    >
                      {copy.revokeBtn}
                    </button>
                    <button
                      type="button"
                      className="btn btn-secondary touch-target"
                      data-testid={`grant-expire-${g.grant_id}`}
                      disabled={busy}
                      onClick={() =>
                        void onExpire(
                          g.grant_id,
                          g.version,
                          reason.trim() || copy.defaultExpireReason,
                        )
                      }
                      style={{ minHeight: "44px", flex: "1 1 130px" }}
                    >
                      {copy.expireBtn}
                    </button>
                  </div>
                )}
              </article>
            );
          })}
        </div>
      )}
    </section>
  );
}

export default GrantsLifecyclePanel;
