import { useMemo } from "react";
import type { AttributionSummary, ChoiceKind, FormChoiceView } from "../api/types";
import { formatUtcDateTime, useI18n, type Locale } from "../i18n";
import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface AttributionCaptureSummaryProps {
  readonly attribution: AttributionSummary | null;
  readonly choices?: readonly FormChoiceView[];
  readonly state?: string;
  readonly locale?: Locale;
}

interface AttributionCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly observedBlockTitle: string;
  readonly observedBadgeLabel: string;
  readonly observedUnknownBadgeLabel: string;
  readonly syntheticTestRouteBadge: string;
  readonly noObservedRoute: string;
  readonly observedInviteLabel: string;
  readonly campaignIdLabel: string;
  readonly campaignRevisionPrefix: string;
  readonly observedAtLabel: string;
  readonly selfReportBlockTitle: string;
  readonly selfReportedBadgeLabel: string;
  readonly notYetSubmittedBadgeLabel: string;
  readonly notYetSubmittedBody: string;
  readonly selectedChoiceLabel: string;
  readonly choiceKindLabel: string;
  readonly otherTextLabel: string;
  readonly separationNote: string;
  readonly evidenceLabels: Record<string, string>;
  readonly choiceKindLabels: Record<ChoiceKind, string>;
  readonly submissionStatePrefix: string;
}

const COPY: Record<Locale, AttributionCopy> = {
  ru: {
    title: "Фиксация источника входа",
    subtitle:
      "Раздельная сводка наблюдаемого маршрута входа и самостоятельного ответа участника.",
    observedBlockTitle: "Наблюдаемый маршрут / кампания",
    observedBadgeLabel: "Наблюдаемый контекст (OBSERVED_CONTEXT)",
    observedUnknownBadgeLabel: "Не определено (UNKNOWN)",
    syntheticTestRouteBadge: "(Синтетический тестовый маршрут)",
    noObservedRoute: "Наблюдаемое приглашение или маршрут не зафиксированы.",
    observedInviteLabel: "Приглашение",
    campaignIdLabel: "Кампания",
    campaignRevisionPrefix: "рев.",
    observedAtLabel: "Зафиксировано",
    selfReportBlockTitle: "Ответ участника (Self-Report)",
    selfReportedBadgeLabel: "Ответ участника (SELF_REPORTED)",
    notYetSubmittedBadgeLabel: "Не отправлено",
    notYetSubmittedBody: "Ответ участника ещё не отправлен.",
    selectedChoiceLabel: "Выбранный вариант",
    choiceKindLabel: "Тип варианта",
    otherTextLabel: "Уточнение (Другое)",
    separationNote:
      "Наблюдаемый маршрут и ответ участника хранятся раздельно: ответ участника никогда не заполняет наблюдаемые поля. Сводная аналитика и коррекция атрибуции не входят в DEV-27.",
    evidenceLabels: {
      OBSERVED_AND_SELF_REPORTED: "Наблюдение и ответ (OBSERVED_AND_SELF_REPORTED)",
      OBSERVED_ONLY: "Только наблюдение (OBSERVED_ONLY)",
      SELF_REPORTED_ONLY: "Только ответ (SELF_REPORTED_ONLY)",
      UNKNOWN: "Нет подтверждённых данных (UNKNOWN)",
    },
    choiceKindLabels: {
      KNOWN: "Известный источник (KNOWN)",
      OTHER: "Другой источник (OTHER)",
      UNKNOWN: "Не указано (UNKNOWN)",
    },
    submissionStatePrefix: "Статус анкеты",
  },
  en: {
    title: "Initial Attribution Capture",
    subtitle:
      "Separated summary of observed entry route context and the applicant's self-reported source.",
    observedBlockTitle: "Observed Route / Campaign",
    observedBadgeLabel: "Observed context (OBSERVED_CONTEXT)",
    observedUnknownBadgeLabel: "Unknown (UNKNOWN)",
    syntheticTestRouteBadge: "(Synthetic test route)",
    noObservedRoute: "No observed invite recorded.",
    observedInviteLabel: "Observed invite",
    campaignIdLabel: "Campaign",
    campaignRevisionPrefix: "rev",
    observedAtLabel: "Observed at",
    selfReportBlockTitle: "User Self-Report",
    selfReportedBadgeLabel: "Self-reported (SELF_REPORTED)",
    notYetSubmittedBadgeLabel: "Not yet submitted",
    notYetSubmittedBody: "Not yet submitted.",
    selectedChoiceLabel: "Selected choice",
    choiceKindLabel: "Choice kind",
    otherTextLabel: "Other details",
    separationNote:
      "Observed route context and user self-report stay strictly separate: self-reported answers never fill observed fields. Aggregate analytics and re-attribution are outside DEV-27 scope.",
    evidenceLabels: {
      OBSERVED_AND_SELF_REPORTED: "Observed + Self-reported (OBSERVED_AND_SELF_REPORTED)",
      OBSERVED_ONLY: "Observed only (OBSERVED_ONLY)",
      SELF_REPORTED_ONLY: "Self-reported only (SELF_REPORTED_ONLY)",
      UNKNOWN: "Unknown (UNKNOWN)",
    },
    choiceKindLabels: {
      KNOWN: "Known source (KNOWN)",
      OTHER: "Other source (OTHER)",
      UNKNOWN: "Unknown (UNKNOWN)",
    },
    submissionStatePrefix: "Submission state",
  },
};

function evidenceTone(quality: string): StatusTone {
  switch (quality) {
    case "OBSERVED_AND_SELF_REPORTED":
      return "ok";
    case "OBSERVED_ONLY":
    case "SELF_REPORTED_ONLY":
      return "info";
    default:
      return "warn";
  }
}

function choiceKindTone(kind: ChoiceKind): StatusTone {
  switch (kind) {
    case "KNOWN":
      return "ok";
    case "OTHER":
      return "info";
    case "UNKNOWN":
      return "neutral";
  }
}

function resolveChoiceLabel(choice: FormChoiceView, locale: Locale): string {
  if (choice.label_i18n) {
    if (locale === "en" && choice.label_i18n.en && choice.label_i18n.en.trim()) {
      return choice.label_i18n.en.trim();
    }
    if (locale === "ru" && choice.label_i18n.ru && choice.label_i18n.ru.trim()) {
      return choice.label_i18n.ru.trim();
    }
  }
  return choice.label;
}

/**
 * DEV-27 S8: Read-only initial attribution capture summary (`FC-ATTR-CAPTURE`).
 *
 * Strictly separates server-observed entry route / campaign context from user
 * self-reported source answers. Never auto-fills observed fields from self-report
 * and never exposes aggregate analytics or correction workflows.
 */
export function AttributionCaptureSummary({
  attribution,
  choices,
  state,
  locale: localeProp,
}: AttributionCaptureSummaryProps) {
  const i18n = useI18n();
  const activeLocale: Locale = localeProp ?? i18n.locale;
  const copy = useMemo(() => COPY[activeLocale], [activeLocale]);

  const observedInvite = attribution?.observed_invite ?? null;
  const campaignId = attribution?.campaign_id ?? null;
  const campaignRevision = attribution?.campaign_revision ?? null;
  const observedAt = attribution?.observed_at ?? null;
  const observedSynthetic = attribution?.observed_synthetic === true;

  const hasObservedContext =
    attribution?.observed_kind === "OBSERVED_CONTEXT" &&
    (Boolean(observedInvite) || Boolean(campaignId));

  const selfReport = attribution?.self_report ?? null;
  const matchedChoice = useMemo(() => {
    if (!selfReport || !choices || choices.length === 0) {
      return null;
    }
    return choices.find((c) => c.choice_id === selfReport.choice_id) ?? null;
  }, [choices, selfReport]);

  const evidenceQuality = attribution?.evidence_quality ?? "UNKNOWN";
  const evidenceLabel =
    copy.evidenceLabels[evidenceQuality] ?? `${evidenceQuality}`;

  const resolvedChoiceDisplay = selfReport
    ? matchedChoice
      ? resolveChoiceLabel(matchedChoice, activeLocale)
      : selfReport.choice_id
    : null;
  const resolvedOtherText =
    selfReport?.other_text && selfReport.other_text.trim()
      ? selfReport.other_text.trim()
      : null;

  return (
    <section
      className="card stack-sm"
      data-testid="attr-capture-summary"
      aria-labelledby="attr-capture-heading"
      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
    >
      <div className="row-between">
        <div className="stack-xs" style={{ minWidth: 0 }}>
          <h2 id="attr-capture-heading" style={{ margin: 0, fontSize: "1.05rem" }}>
            {copy.title}
          </h2>
          <p className="text-muted text-sm" style={{ margin: 0 }}>
            {copy.subtitle}
          </p>
        </div>
        <StatusBadge
          tone={evidenceTone(evidenceQuality)}
          icon={evidenceQuality === "UNKNOWN" ? "?" : undefined}
          label={evidenceLabel}
          testId="attr-evidence-quality"
        />
      </div>

      {state && (
        <p className="text-xs text-muted" style={{ margin: 0 }}>
          {copy.submissionStatePrefix}: <code className="mono-id">{state}</code>
        </p>
      )}

      {/* Block 1: Observed Route / Campaign (NEVER populated from self-report) */}
      <div
        className="card-subtle stack-xs"
        data-testid="attr-observed-block"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <div className="row-between">
          <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.observedBlockTitle}</h3>
          <div className="row-wrap">
            <StatusBadge
              tone={hasObservedContext ? "info" : "warn"}
              icon={hasObservedContext ? "i" : "?"}
              label={
                hasObservedContext
                  ? copy.observedBadgeLabel
                  : copy.observedUnknownBadgeLabel
              }
              testId="attr-observed-badge"
            />
            {hasObservedContext && observedSynthetic && (
              <StatusBadge
                tone="neutral"
                label={copy.syntheticTestRouteBadge}
                testId="attr-observed-synthetic-badge"
              />
            )}
          </div>
        </div>

        <div data-testid="attr-observed-route" style={{ minWidth: 0 }}>
          {hasObservedContext ? (
            <dl className="status-dl">
              {observedInvite && (
                <div className="status-dl-row">
                  <dt>{copy.observedInviteLabel}</dt>
                  <dd>
                    <code className="mono-id">{observedInvite}</code>
                  </dd>
                </div>
              )}
              {campaignId && (
                <div className="status-dl-row">
                  <dt>{copy.campaignIdLabel}</dt>
                  <dd>
                    <code className="mono-id">
                      {campaignRevision !== null && campaignRevision !== undefined
                        ? `${campaignId} (${copy.campaignRevisionPrefix} ${campaignRevision})`
                        : campaignId}
                    </code>
                  </dd>
                </div>
              )}
              {observedAt && (
                <div className="status-dl-row">
                  <dt>{copy.observedAtLabel}</dt>
                  <dd>{formatUtcDateTime(observedAt, activeLocale)}</dd>
                </div>
              )}
            </dl>
          ) : (
            <p className="text-muted text-sm" style={{ margin: 0 }}>
              {copy.noObservedRoute}
            </p>
          )}
        </div>
      </div>

      {/* Block 2: User Self-Report */}
      <div
        className="card-subtle stack-xs"
        data-testid="attr-self-report-block"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <div className="row-between">
          <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.selfReportBlockTitle}</h3>
          <StatusBadge
            tone={selfReport ? "ok" : "neutral"}
            label={
              selfReport
                ? copy.selfReportedBadgeLabel
                : copy.notYetSubmittedBadgeLabel
            }
            testId="attr-self-report-badge"
          />
        </div>

        {selfReport ? (
          <dl className="status-dl" data-testid="attr-self-report-details">
            <div className="status-dl-row">
              <dt>{copy.selectedChoiceLabel}</dt>
              <dd>{resolvedChoiceDisplay}</dd>
            </div>
            {matchedChoice && (
              <div className="status-dl-row">
                <dt>{copy.choiceKindLabel}</dt>
                <dd>
                  <StatusBadge
                    tone={choiceKindTone(matchedChoice.kind)}
                    label={copy.choiceKindLabels[matchedChoice.kind]}
                    testId="attr-self-report-kind"
                  />
                </dd>
              </div>
            )}
            {resolvedOtherText && (
              <div className="status-dl-row">
                <dt>{copy.otherTextLabel}</dt>
                <dd data-testid="attr-self-report-other-text">{resolvedOtherText}</dd>
              </div>
            )}
          </dl>
        ) : (
          <p className="text-muted text-sm" style={{ margin: 0 }}>
            {copy.notYetSubmittedBody}
          </p>
        )}
      </div>

      <p className="text-xs text-muted" style={{ margin: 0 }}>
        {copy.separationNote}
      </p>
    </section>
  );
}

export default AttributionCaptureSummary;
