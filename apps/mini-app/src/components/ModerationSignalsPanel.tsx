import { useMemo, useState, type FormEvent } from "react";
import type {
  ModerationSignalKind,
  ModerationSignalWire,
  SignalEvidenceBasis,
} from "../api/moderation";
import { MODERATION_COPY, formatSignalKindLabel } from "../i18n/moderationCopy";
import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface ModerationSignalsPanelProps {
  locale: "ru" | "en";
  resourceId: string;
  signals: readonly ModerationSignalWire[];
  canRestrict: boolean;
  busy: boolean;
  onRecordSignal: (input: {
    subjectId: string;
    kind: ModerationSignalKind;
    evidenceBasis: SignalEvidenceBasis;
    provenance: string;
    sourceEventId: string;
    telegramIsBot: boolean;
    summary: string;
  }) => Promise<void> | void;
}

type SignalFilterValue = "ALL" | ModerationSignalKind;

const SIGNAL_KINDS: readonly ModerationSignalKind[] = [
  "TELEGRAM_BOT_FLAG",
  "CONFIRMED_VIOLATION",
  "SUSPICION",
  "UNKNOWN_OBSERVATION",
];

const EVIDENCE_BASES: readonly SignalEvidenceBasis[] = [
  "TELEGRAM_IS_BOT_TRUE",
  "CONFIRMED_SPAM_EVENT",
  "CONFIRMED_ABUSE_EVENT",
  "HEURISTIC_PATTERN",
  "INCOMPLETE_EVENT_LOG",
  "NAME_SCRIPT_ONLY",
  "LANGUAGE_ONLY",
  "SILENCE_ONLY",
  "MISSING_MEMBERSHIP_ROW",
];

interface SignalsPanelCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly filterLabel: string;
  readonly filterAll: string;
  readonly emptySignals: string;
  readonly botProvedLabel: string;
  readonly violationProvedLabel: string;
  readonly yesValue: string;
  readonly noValue: string;
  readonly provenanceLabel: string;
  readonly basisLabel: string;
  readonly observedAtLabel: string;
  readonly watermarkAtLabel: string;
  readonly summaryLabel: string;
  readonly recordFormHeading: string;
  readonly subjectLabel: string;
  readonly kindLabel: string;
  readonly basisFieldLabel: string;
  readonly summaryFieldLabel: string;
  readonly submitBtn: string;
  readonly submittingBtn: string;
  readonly readOnlyNotice: string;
  readonly basisRuleHint: string;
}

const COPY: Record<"ru" | "en", SignalsPanelCopy> = {
  ru: {
    heading: "Наблюдаемые сигналы модерации",
    subtitle:
      "Разделяет подтверждённый флаг бота Telegram, доказанные нарушения, подозрения и пробелы наблюдения.",
    filterLabel: "Фильтр по типу сигнала",
    filterAll: "Все сигналы (ALL)",
    emptySignals: "По выбранному фильтру сигналов не найдено.",
    botProvedLabel: "Бот доказан",
    violationProvedLabel: "Нарушение доказано",
    yesValue: "Да",
    noValue: "Нет",
    provenanceLabel: "Источник",
    basisLabel: "Основание",
    observedAtLabel: "Наблюдение (UTC)",
    watermarkAtLabel: "Отметка журнала (UTC)",
    summaryLabel: "Описание",
    recordFormHeading: "Зафиксировать новый сигнал",
    subjectLabel: "Идентификатор участника (subject_id)",
    kindLabel: "Тип сигнала",
    basisFieldLabel: "Основание доказательства",
    summaryFieldLabel: "Краткое описание сигнала",
    submitBtn: "Зафиксировать сигнал",
    submittingBtn: "Сохранение…",
    readOnlyNotice:
      "Режим просмотра: запись новых сигналов требует право moderation.restrict.",
    basisRuleHint:
      "Имя/скрипт, язык, молчание или отсутствие строки членства никогда не доказывают бота или нарушение.",
  },
  en: {
    heading: "Observable Moderation Signals",
    subtitle:
      "Strictly separates verified Telegram bot flags, confirmed violations, unconfirmed suspicions, and observation gaps.",
    filterLabel: "Filter by signal kind",
    filterAll: "All signals (ALL)",
    emptySignals: "No moderation signals match the selected filter.",
    botProvedLabel: "Bot proved",
    violationProvedLabel: "Violation proved",
    yesValue: "Yes",
    noValue: "No",
    provenanceLabel: "Provenance",
    basisLabel: "Evidence basis",
    observedAtLabel: "Observed at (UTC)",
    watermarkAtLabel: "Watermark at (UTC)",
    summaryLabel: "Summary",
    recordFormHeading: "Record New Signal",
    subjectLabel: "Subject ID (subject_id)",
    kindLabel: "Signal kind",
    basisFieldLabel: "Evidence basis",
    summaryFieldLabel: "Signal summary",
    submitBtn: "Record Signal",
    submittingBtn: "Recording…",
    readOnlyNotice:
      "Read-only view: recording moderation signals requires the moderation.restrict capability.",
    basisRuleHint:
      "Name script, language, silence, or a missing membership row never prove a bot or violation.",
  },
};

function signalKindTone(kind: ModerationSignalKind): { tone: StatusTone; icon: string } {
  switch (kind) {
    case "TELEGRAM_BOT_FLAG":
      return { tone: "info", icon: "i" };
    case "CONFIRMED_VIOLATION":
      return { tone: "danger", icon: "×" };
    case "SUSPICION":
      return { tone: "warn", icon: "!" };
    case "UNKNOWN_OBSERVATION":
    default:
      return { tone: "neutral", icon: "?" };
  }
}

export function ModerationSignalsPanel({
  locale,
  resourceId,
  signals,
  canRestrict,
  busy,
  onRecordSignal,
}: ModerationSignalsPanelProps) {
  const copy = COPY[locale];
  const sharedCopy = MODERATION_COPY[locale];

  const [filterKind, setFilterKind] = useState<SignalFilterValue>("ALL");
  const [subjectId, setSubjectId] = useState<string>("");
  const [kind, setKind] = useState<ModerationSignalKind>("SUSPICION");
  const [evidenceBasis, setEvidenceBasis] =
    useState<SignalEvidenceBasis>("HEURISTIC_PATTERN");
  const [summary, setSummary] = useState<string>(
    "",
  );

  const scoped = useMemo(() => signals.filter(s => s.resource_id === resourceId), [signals, resourceId]);
  const filteredSignals = useMemo(
    () =>
      filterKind === "ALL"
        ? scoped
        : scoped.filter((s) => s.kind === filterKind),
    [filterKind, scoped],
  );

  const handleSubmit = async (ev: FormEvent<HTMLFormElement>) => {
    ev.preventDefault();
    if (!canRestrict || busy) {
      return;
    }
    const cleanSubject = subjectId.trim();
    const cleanSummary = summary.trim();
    if (!cleanSubject || !cleanSummary) {
      return;
    }
    const isBotFlag = kind === "TELEGRAM_BOT_FLAG";
    const provenance = isBotFlag
      ? "telegram.getChatMember.user.is_bot"
      : "moderator.manual.ui";
    const sourceEventId = `evt-ui-${resourceId}-${Date.now()}`;
    await onRecordSignal({
      subjectId: cleanSubject,
      kind,
      evidenceBasis,
      provenance,
      sourceEventId,
      telegramIsBot: isBotFlag,
      summary: cleanSummary,
    });
  };

  return (
    <section
      className="card moderation-card stack-sm"
      data-testid="moderation-signals-panel"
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
      </div>

      <details>
        <summary>{locale === "ru" ? "Противодействие ботам" : "Bot protection"} · {scoped.length}</summary>
        <p>{locale === "ru" ? "Сигналы группы. Отсутствие фото или сообщений не доказывает нарушение." : "Group signals. Missing photos or messages do not prove a violation."}</p>
        <p>{locale === "ru" ? "Подозрения" : "Suspicions"} · {new Set(scoped.filter(s => s.kind === "SUSPICION").map(s => s.subject_id)).size}</p>
        <p>{locale === "ru" ? "Подтверждённые нарушения" : "Confirmed violations"} · {scoped.filter(s => s.violation_proved).length}</p>
        <p>{locale === "ru" ? "Недостаточно данных" : "Insufficient data"} · {scoped.filter(s => s.kind === "UNKNOWN_OBSERVATION").length}</p>
      </details>
      <details>
        <summary>{copy.filterLabel} · {filterKind === "ALL" ? 0 : 1}</summary>
      <label className="field-group stack-xs" htmlFor="signals-filter-field">
        <span className="text-xs" style={{ fontWeight: 600 }}>
          {copy.filterLabel}
        </span>
        <select
          id="signals-filter-field"
          className="select"
          data-testid="signals-filter-select"
          value={filterKind}
          onChange={(ev) => setFilterKind(ev.target.value as SignalFilterValue)}
          style={{
            width: "100%",
            maxWidth: "100%",
            minWidth: 0,
            minHeight: "44px",
            boxSizing: "border-box",
          }}
        >
          <option value="ALL">{copy.filterAll}</option>
          {SIGNAL_KINDS.map((k) => (
            <option key={k} value={k}>
              {formatSignalKindLabel(k, sharedCopy)}
            </option>
          ))}
        </select>
      </label>

      {filterKind !== "ALL" && <button className="btn" type="button" onClick={() => setFilterKind("ALL")}>
        {locale === "ru" ? "Сбросить" : "Clear"}</button>}
      </details>
      {filteredSignals.length === 0 ? (
        <p className="text-sm text-muted" style={{ margin: 0 }}>
          {copy.emptySignals}
        </p>
      ) : (
        <div className="stack-sm" style={{ minWidth: 0 }}>
          {filteredSignals.map((s) => {
            const badgeStyle = signalKindTone(s.kind);
            return (
              <article
                key={s.signal_id}
                className="card-subtle moderation-card stack-xs"
                data-testid={`signal-card-${s.signal_id}`}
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
                    {s.subject_id}
                  </strong>
                  <StatusBadge
                    tone={badgeStyle.tone}
                    icon={badgeStyle.icon}
                    label={formatSignalKindLabel(s.kind, sharedCopy)}
                    role="status"
                  />
                </div>

                <div
                  style={{
                    display: "flex",
                    flexWrap: "wrap",
                    gap: "8px",
                    minWidth: 0,
                  }}
                >
                  <StatusBadge
                    tone={s.bot_proved ? "info" : "neutral"}
                    icon={s.bot_proved ? "✓" : "•"}
                    label={`${copy.botProvedLabel}: ${s.bot_proved ? copy.yesValue : copy.noValue}`}
                  />
                  <StatusBadge
                    tone={s.violation_proved ? "danger" : "neutral"}
                    icon={s.violation_proved ? "!" : "•"}
                    label={`${copy.violationProvedLabel}: ${s.violation_proved ? copy.yesValue : copy.noValue}`}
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
                    <dt className="text-muted">{copy.provenanceLabel}</dt>
                    <dd style={{ margin: 0, overflowWrap: "anywhere" }}>{s.provenance}</dd>
                  </div>
                  <div>
                    <dt className="text-muted">{copy.basisLabel}</dt>
                    <dd style={{ margin: 0, overflowWrap: "anywhere" }}>{s.evidence_basis}</dd>
                  </div>
                  <div>
                    <dt className="text-muted">{copy.observedAtLabel}</dt>
                    <dd style={{ margin: 0, overflowWrap: "anywhere" }}>{s.observed_at}</dd>
                  </div>
                  <div>
                    <dt className="text-muted">{copy.watermarkAtLabel}</dt>
                    <dd style={{ margin: 0, overflowWrap: "anywhere" }}>{s.watermark_at}</dd>
                  </div>
                </dl>

                <div className="text-xs" style={{ overflowWrap: "anywhere" }}>
                  <span className="text-muted">{copy.summaryLabel}: </span>
                  {s.summary}
                </div>
              </article>
            );
          })}
        </div>
      )}

      {/* Record Signal Form */}
      {canRestrict ? (
        <form
          className="card-subtle moderation-card stack-sm"
          data-testid="signal-record-form"
          onSubmit={(ev) => void handleSubmit(ev)}
          noValidate
          style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
        >
          <strong className="text-sm">{copy.recordFormHeading}</strong>

          <label className="field-group stack-xs" htmlFor="signal-subject-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.subjectLabel}
            </span>
            <input
              id="signal-subject-field"
              type="text"
              className="input"
              data-testid="signal-subject-input"
              value={subjectId}
              onChange={(ev) => setSubjectId(ev.target.value)}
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

          <label className="field-group stack-xs" htmlFor="signal-kind-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.kindLabel}
            </span>
            <select
              id="signal-kind-field"
              className="select"
              data-testid="signal-kind-select"
              value={kind}
              onChange={(ev) => setKind(ev.target.value as ModerationSignalKind)}
              disabled={busy}
              style={{
                width: "100%",
                maxWidth: "100%",
                minWidth: 0,
                minHeight: "44px",
                boxSizing: "border-box",
              }}
            >
              {SIGNAL_KINDS.map((k) => (
                <option key={k} value={k}>
                  {formatSignalKindLabel(k, sharedCopy)}
                </option>
              ))}
            </select>
          </label>

          <label className="field-group stack-xs" htmlFor="signal-basis-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.basisFieldLabel}
            </span>
            <select
              id="signal-basis-field"
              className="select"
              data-testid="signal-basis-select"
              value={evidenceBasis}
              onChange={(ev) => setEvidenceBasis(ev.target.value as SignalEvidenceBasis)}
              disabled={busy}
              style={{
                width: "100%",
                maxWidth: "100%",
                minWidth: 0,
                minHeight: "44px",
                boxSizing: "border-box",
              }}
            >
              {EVIDENCE_BASES.map((b) => (
                <option key={b} value={b}>
                  {b}
                </option>
              ))}
            </select>
          </label>

          <label className="field-group stack-xs" htmlFor="signal-summary-field">
            <span className="text-xs" style={{ fontWeight: 600 }}>
              {copy.summaryFieldLabel}
            </span>
            <input
              id="signal-summary-field"
              type="text"
              className="input"
              data-testid="signal-summary-input"
              value={summary}
              onChange={(ev) => setSummary(ev.target.value)}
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

          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.basisRuleHint}
          </p>

          <button
            type="submit"
            className="btn btn-primary touch-target"
            data-testid="signal-record-submit"
            disabled={busy || !subjectId.trim() || !summary.trim()}
            style={{
              minHeight: "44px",
              width: "100%",
              maxWidth: "100%",
              boxSizing: "border-box",
            }}
          >
            {busy ? copy.submittingBtn : copy.submitBtn}
          </button>
        </form>
      ) : (
        <p className="text-xs text-muted" style={{ margin: 0 }}>
          {copy.readOnlyNotice}
        </p>
      )}
    </section>
  );
}

export default ModerationSignalsPanel;
