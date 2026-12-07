import { useMemo } from "react";
import type {
  AttributionSummary,
  ChoiceKind,
  FormChoiceView,
  SourceAnswer,
} from "../api/types";
import { formatUtcDateTime, useI18n, type Locale } from "../i18n";
import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface TouchHistoryItem {
  readonly evidence_id: string;
  readonly entry_generation: number;
  readonly submission_id: string | null;
  readonly observed_invite: string | null;
  readonly campaign_id: string | null;
  readonly campaign_revision: number | null;
  readonly observed_category_tag: string | null;
  readonly observed_synthetic: boolean;
  readonly provenance: string;
  readonly observed_at: string | null;
  readonly accepted_at: string;
  readonly self_report: SourceAnswer | null;
  readonly is_reused_form: boolean;
}

export interface AttributionCaptureSummaryProps {
  readonly attribution: AttributionSummary | null;
  readonly choices?: readonly FormChoiceView[];
  readonly state?: string;
  readonly locale?: Locale;
  readonly touchHistory?: readonly TouchHistoryItem[] | null;
  readonly firstTouch?: TouchHistoryItem | null;
  readonly lastTouch?: TouchHistoryItem | null;
  readonly confirmedEntryGeneration?: number | null;
  readonly reusedFromSubmissionId?: string | null;
  readonly deletionState?: string | null;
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
  readonly deletedSelfReportBadgeLabel: string;
  readonly deletedSelfReportBody: string;
  readonly notYetSubmittedBody: string;
  readonly selectedChoiceLabel: string;
  readonly choiceKindLabel: string;
  readonly otherTextLabel: string;
  readonly separationNote: string;
  readonly evidenceLabels: Record<string, string>;
  readonly choiceKindLabels: Record<ChoiceKind, string>;
  readonly submissionStatePrefix: string;
  readonly entryGenerationPrefix: string;
  readonly reentrySuffix: string;
  readonly reusedFormPrefix: string;
  readonly firstTouchTitle: string;
  readonly lastTouchTitle: string;
  readonly touchHistoryTitle: string;
  readonly evidenceIdLabel: string;
  readonly provenanceLabel: string;
  readonly acceptedAtLabel: string;
  readonly generationLabel: string;
  readonly reusedTagLabel: string;
}

const COPY: Record<Locale, AttributionCopy> = {
  ru: {
    title: "Фиксация источника входа и история касаний",
    subtitle:
      "Раздельная сводка наблюдаемого маршрута входа, истории касаний (first/last touch) и ответа участника.",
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
    deletedSelfReportBadgeLabel: "Удалено по запросу приватности",
    deletedSelfReportBody:
      "Ответ участника скрыт и удалён из активных представлений. Наблюдаемая история маршрутов и права доступа не затронуты.",
    notYetSubmittedBody: "Ответ участника ещё не отправлен.",
    selectedChoiceLabel: "Выбранный вариант",
    choiceKindLabel: "Тип варианта",
    otherTextLabel: "Уточнение (Другое)",
    separationNote:
      "Наблюдаемый маршрут (first/last touch) и самостоятельный ответ участника хранятся раздельно: ответ участника никогда не заполняет и не перезаписывает наблюдаемые поля.",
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
    entryGenerationPrefix: "Поколение входа",
    reentrySuffix: "подтверждённый повторный вход",
    reusedFormPrefix: "Повторное использование формы (REUSED_FORM)",
    firstTouchTitle: "Первое касание (First Touch)",
    lastTouchTitle: "Последнее касание (Last Touch)",
    touchHistoryTitle: "Хронология касаний",
    evidenceIdLabel: "ID записи",
    provenanceLabel: "Происхождение",
    acceptedAtLabel: "Принято (UTC)",
    generationLabel: "Поколение",
    reusedTagLabel: "REUSED_FORM",
  },
  en: {
    title: "Attribution Capture & Touch History",
    subtitle:
      "Separated summary of observed entry routes, first/last touch history, and the applicant's self-reported source.",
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
    deletedSelfReportBadgeLabel: "Removed for privacy",
    deletedSelfReportBody:
      "The self-reported answer has been removed from active read views. Observed route history and operational access remain separate.",
    notYetSubmittedBody: "Not yet submitted.",
    selectedChoiceLabel: "Selected choice",
    choiceKindLabel: "Choice kind",
    otherTextLabel: "Other details",
    separationNote:
      "Observed route evidence (first/last touch) and user self-reports stay strictly separate: self-reported answers never fill or overwrite observed fields.",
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
    entryGenerationPrefix: "Entry generation",
    reentrySuffix: "confirmed reentry",
    reusedFormPrefix: "Reused form (REUSED_FORM)",
    firstTouchTitle: "First Touch",
    lastTouchTitle: "Last Touch",
    touchHistoryTitle: "Touch History",
    evidenceIdLabel: "Evidence ID",
    provenanceLabel: "Provenance",
    acceptedAtLabel: "Accepted (UTC)",
    generationLabel: "Generation",
    reusedTagLabel: "REUSED_FORM",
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
 * DEV-27/DEV-28 Attribution Capture & Touch History Summary (`FC-ATTR-CAPTURE`, `FC-ATTR-REENTRY`).
 *
 * Strictly separates server-observed entry route / campaign context and deterministic
 * first/last touch history from user self-reported source answers. Never auto-fills
 * observed fields from self-report and NEVER displays deleted self-report answers.
 */
export function AttributionCaptureSummary({
  attribution,
  choices,
  state,
  locale: localeProp,
  touchHistory,
  firstTouch,
  lastTouch,
  confirmedEntryGeneration,
  reusedFromSubmissionId,
  deletionState,
}: AttributionCaptureSummaryProps) {
  const i18n = useI18n();
  const activeLocale: Locale = localeProp ?? i18n.locale;
  const copy = useMemo(() => COPY[activeLocale], [activeLocale]);

  const isDeleted =
    deletionState === "DELETION_PENDING" ||
    deletionState === "DELETED" ||
    state === "DELETION_PENDING" ||
    state === "DELETED";

  const observedInvite =
    attribution?.observed_invite ?? lastTouch?.observed_invite ?? firstTouch?.observed_invite ?? null;
  const campaignId =
    attribution?.campaign_id ?? lastTouch?.campaign_id ?? firstTouch?.campaign_id ?? null;
  const campaignRevision =
    attribution?.campaign_revision ??
    lastTouch?.campaign_revision ??
    firstTouch?.campaign_revision ??
    null;
  const observedAt =
    attribution?.observed_at ?? lastTouch?.observed_at ?? firstTouch?.observed_at ?? null;
  const observedSynthetic =
    attribution?.observed_synthetic === true ||
    lastTouch?.observed_synthetic === true ||
    firstTouch?.observed_synthetic === true;

  const hasObservedContext =
    (attribution?.observed_kind === "OBSERVED_CONTEXT" ||
      Boolean(observedInvite) ||
      Boolean(campaignId)) &&
    (Boolean(observedInvite) || Boolean(campaignId));

  // Privacy invariant: NEVER display self_report when submission is deleted/deletion-pending.
  const selfReport = isDeleted ? null : (attribution?.self_report ?? null);
  const matchedChoice = useMemo(() => {
    if (!selfReport || !choices || choices.length === 0) {
      return null;
    }
    return choices.find((c) => c.choice_id === selfReport.choice_id) ?? null;
  }, [choices, selfReport]);

  const evidenceQuality = attribution?.evidence_quality ?? (hasObservedContext ? "OBSERVED_ONLY" : "UNKNOWN");
  const evidenceLabel = copy.evidenceLabels[evidenceQuality] ?? `${evidenceQuality}`;

  const resolvedChoiceDisplay = selfReport
    ? matchedChoice
      ? resolveChoiceLabel(matchedChoice, activeLocale)
      : selfReport.choice_id
    : null;
  const resolvedOtherText =
    selfReport?.other_text && selfReport.other_text.trim()
      ? selfReport.other_text.trim()
      : null;

  const renderTouchCard = (
    touch: TouchHistoryItem,
    title: string,
    testId: string,
  ) => {
    const safeSelfReport = isDeleted ? null : touch.self_report;
    return (
      <div
        className="card-subtle stack-xs"
        data-testid={testId}
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <div className="row-between">
          <strong className="text-sm">{title}</strong>
          <div className="row-wrap">
            <StatusBadge
              tone={touch.observed_invite || touch.campaign_id ? "info" : "neutral"}
              label={touch.provenance}
            />
            {touch.is_reused_form && (
              <StatusBadge tone="info" label={copy.reusedTagLabel} />
            )}
          </div>
        </div>
        <dl className="status-dl">
          <div className="status-dl-row">
            <dt>{copy.evidenceIdLabel}</dt>
            <dd>
              <code className="mono-id">{touch.evidence_id}</code>
            </dd>
          </div>
          <div className="status-dl-row">
            <dt>{copy.generationLabel}</dt>
            <dd>#{touch.entry_generation}</dd>
          </div>
          {touch.observed_invite && (
            <div className="status-dl-row">
              <dt>{copy.observedInviteLabel}</dt>
              <dd>
                <code className="mono-id">{touch.observed_invite}</code>
              </dd>
            </div>
          )}
          {touch.campaign_id && (
            <div className="status-dl-row">
              <dt>{copy.campaignIdLabel}</dt>
              <dd>
                <code className="mono-id">
                  {touch.campaign_revision !== null
                    ? `${touch.campaign_id} (${copy.campaignRevisionPrefix} ${touch.campaign_revision})`
                    : touch.campaign_id}
                </code>
              </dd>
            </div>
          )}
          {safeSelfReport && (
            <div className="status-dl-row">
              <dt>{copy.selectedChoiceLabel}</dt>
              <dd>
                <code className="mono-id">{safeSelfReport.choice_id}</code>
              </dd>
            </div>
          )}
          <div className="status-dl-row">
            <dt>{copy.acceptedAtLabel}</dt>
            <dd>{formatUtcDateTime(touch.accepted_at, activeLocale)}</dd>
          </div>
        </dl>
      </div>
    );
  };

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

      <div className="row-wrap">
        {state && (
          <span className="text-xs text-muted">
            {copy.submissionStatePrefix}: <code className="mono-id">{state}</code>
          </span>
        )}
        {typeof confirmedEntryGeneration === "number" && confirmedEntryGeneration >= 1 && (
          <StatusBadge
            tone={confirmedEntryGeneration > 1 ? "ok" : "info"}
            label={
              confirmedEntryGeneration > 1
                ? `${copy.entryGenerationPrefix}: #${confirmedEntryGeneration} (${copy.reentrySuffix})`
                : `${copy.entryGenerationPrefix}: #${confirmedEntryGeneration}`
            }
            testId="reentry-generation-badge"
          />
        )}
        {reusedFromSubmissionId && (
          <StatusBadge
            tone="info"
            label={`${copy.reusedFormPrefix}: ${reusedFromSubmissionId}`}
            testId="reused-form-badge"
          />
        )}
      </div>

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

      {/* Block 2: User Self-Report (scrubbed when deleted) */}
      <div
        className="card-subtle stack-xs"
        data-testid="attr-self-report-block"
        style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
      >
        <div className="row-between">
          <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.selfReportBlockTitle}</h3>
          <StatusBadge
            tone={isDeleted ? "warn" : selfReport ? "ok" : "neutral"}
            label={
              isDeleted
                ? copy.deletedSelfReportBadgeLabel
                : selfReport
                  ? copy.selfReportedBadgeLabel
                  : copy.notYetSubmittedBadgeLabel
            }
            testId="attr-self-report-badge"
          />
        </div>

        {isDeleted ? (
          <p className="text-muted text-sm" style={{ margin: 0 }}>
            {copy.deletedSelfReportBody}
          </p>
        ) : selfReport ? (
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

      {/* Block 3: Deterministic First / Last Touch cards */}
      {(firstTouch || lastTouch) && (
        <div className="stack-xs" style={{ minWidth: 0 }}>
          {firstTouch &&
            renderTouchCard(firstTouch, copy.firstTouchTitle, "touch-first-card")}
          {lastTouch &&
            renderTouchCard(lastTouch, copy.lastTouchTitle, "touch-last-card")}
        </div>
      )}

      {/* Block 4: Ordered Touch History timeline */}
      {touchHistory && touchHistory.length > 0 && (
        <div
          className="card-subtle stack-xs"
          data-testid="touch-history-list"
          style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
        >
          <div className="row-between">
            <h3 style={{ margin: 0, fontSize: "0.95rem" }}>{copy.touchHistoryTitle}</h3>
            <StatusBadge tone="neutral" label={String(touchHistory.length)} />
          </div>
          <ul
            className="stack-xs"
            style={{ listStyle: "none", margin: 0, padding: 0, minWidth: 0 }}
          >
            {touchHistory.map((item) => {
              const safeSelf = isDeleted ? null : item.self_report;
              return (
                <li
                  key={item.evidence_id}
                  className="card stack-xs"
                  data-testid={`touch-history-item-${item.evidence_id}`}
                  style={{ padding: "10px", minWidth: 0 }}
                >
                  <div className="row-between">
                    <span className="text-xs">
                      <strong>#{item.entry_generation}</strong> ·{" "}
                      <code className="mono-id">{item.evidence_id}</code>
                    </span>
                    <StatusBadge
                      tone={item.observed_invite || item.campaign_id ? "info" : "neutral"}
                      label={item.provenance}
                    />
                  </div>
                  <div className="row-wrap text-xs text-muted">
                    <span>
                      {copy.provenanceLabel}: {item.provenance}
                    </span>
                    {item.observed_invite && (
                      <span>
                        {copy.observedInviteLabel}:{" "}
                        <code className="mono-id">{item.observed_invite}</code>
                      </span>
                    )}
                    {item.campaign_id && (
                      <span>
                        {copy.campaignIdLabel}:{" "}
                        <code className="mono-id">
                          {item.campaign_revision !== null
                            ? `${item.campaign_id} (${copy.campaignRevisionPrefix} ${item.campaign_revision})`
                            : item.campaign_id}
                        </code>
                      </span>
                    )}
                    {safeSelf && (
                      <span>
                        {copy.selectedChoiceLabel}:{" "}
                        <code className="mono-id">{safeSelf.choice_id}</code>
                      </span>
                    )}
                    <span>
                      {copy.acceptedAtLabel}:{" "}
                      {formatUtcDateTime(item.accepted_at, activeLocale)}
                    </span>
                  </div>
                </li>
              );
            })}
          </ul>
        </div>
      )}

      <p className="text-xs text-muted" style={{ margin: 0 }}>
        {copy.separationNote}
      </p>
    </section>
  );
}

export default AttributionCaptureSummary;
