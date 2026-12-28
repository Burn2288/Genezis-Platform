import "./S4R6.css";
import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface MigrationCohortRowView {
  cohort_id: string;
  snapshot_ordinal: number;
  subject_id: string;
  state: string;
  operation_id: string | null;
  external_observation: string;
  last_error?: string | null;
}

export interface MigrationCohortListProps {
  locale: "ru" | "en";
  planState: string | null;
  items: readonly MigrationCohortRowView[];
}

interface CohortListCopy {
  readonly heading: string;
  readonly subtitle: string;
  readonly emptyList: string;
  readonly unknownPreservedNotice: string;
  readonly ordinalPrefix: string;
  readonly operationLabel: string;
  readonly operationNone: string;
  readonly observationLabel: string;
  readonly errorLabel: string;
  readonly statePending: string;
  readonly stateQueued: string;
  readonly stateConfirmed: string;
  readonly stateFailed: string;
  readonly stateUnknown: string;
  readonly stateSkipped: string;
  readonly stateCancelled: string;
  readonly obsPresent: string;
  readonly obsAbsent: string;
  readonly obsUnknown: string;
}

const COPY: Record<"ru" | "en", CohortListCopy> = {
  ru: {
    heading: "Снимок когорты миграции",
    subtitle:
      "Каждая строка отражает зафиксированный порядок исполнения, связанную операцию и независимое внешнее наблюдение.",
    emptyList: "В выбранном плане пока нет строк когорты.",
    unknownPreservedNotice:
      "План завершён, но отдельные операции со статусом UNKNOWN сохранены без подмены на CONFIRMED.",
    ordinalPrefix: "#",
    operationLabel: "Операция",
    operationNone: "Не создана",
    observationLabel: "Наблюдение",
    errorLabel: "Ошибка",
    statePending: "Ожидает (PENDING)",
    stateQueued: "В очереди (QUEUED)",
    stateConfirmed: "Подтверждено (CONFIRMED)",
    stateFailed: "Ошибка (FAILED)",
    stateUnknown: "Неизвестно (UNKNOWN)",
    stateSkipped: "Пропущено (SKIPPED)",
    stateCancelled: "Отменено (CANCELLED)",
    obsPresent: "Подтверждено (PRESENT)",
    obsAbsent: "Отсутствует (ABSENT)",
    obsUnknown: "Неизвестно (UNKNOWN)",
  },
  en: {
    heading: "Migration Cohort Snapshot",
    subtitle:
      "Each row shows its committed execution ordinal, linked operation, and independent external observation.",
    emptyList: "No cohort rows in the selected plan yet.",
    unknownPreservedNotice:
      "Plan completed, while individual operations with UNKNOWN status remain preserved without being rewritten to CONFIRMED.",
    ordinalPrefix: "#",
    operationLabel: "Operation",
    operationNone: "Not created",
    observationLabel: "Observation",
    errorLabel: "Error",
    statePending: "Pending (PENDING)",
    stateQueued: "Queued (QUEUED)",
    stateConfirmed: "Confirmed (CONFIRMED)",
    stateFailed: "Failed (FAILED)",
    stateUnknown: "Unknown (UNKNOWN)",
    stateSkipped: "Skipped (SKIPPED)",
    stateCancelled: "Cancelled (CANCELLED)",
    obsPresent: "Present (PRESENT)",
    obsAbsent: "Absent (ABSENT)",
    obsUnknown: "Unknown (UNKNOWN)",
  },
};

function cohortStateMeta(
  state: string,
  copy: CohortListCopy,
): { tone: StatusTone; icon: string; label: string } {
  switch (state.toUpperCase()) {
    case "PENDING":
      return { tone: "neutral", icon: "○", label: copy.statePending };
    case "QUEUED":
      return { tone: "info", icon: "…", label: copy.stateQueued };
    case "CONFIRMED":
      return { tone: "ok", icon: "✓", label: copy.stateConfirmed };
    case "FAILED":
      return { tone: "danger", icon: "×", label: copy.stateFailed };
    case "UNKNOWN":
      return { tone: "warn", icon: "?", label: copy.stateUnknown };
    case "SKIPPED":
      return { tone: "neutral", icon: "•", label: copy.stateSkipped };
    case "CANCELLED":
      return { tone: "danger", icon: "×", label: copy.stateCancelled };
    default:
      return { tone: "neutral", icon: "•", label: state };
  }
}

function externalObsMeta(
  obs: string,
  copy: CohortListCopy,
): { tone: StatusTone; icon: string; label: string } {
  switch (obs.toUpperCase()) {
    case "PRESENT":
      return { tone: "ok", icon: "✓", label: copy.obsPresent };
    case "ABSENT":
      return { tone: "warn", icon: "!", label: copy.obsAbsent };
    case "UNKNOWN":
    default:
      return { tone: "warn", icon: "?", label: copy.obsUnknown };
  }
}

export function MigrationCohortList({ locale, planState, items }: MigrationCohortListProps) {
  const copy = COPY[locale];

  const hasUnknownRows = items.some(
    (item) =>
      item.state.toUpperCase() === "UNKNOWN" ||
      item.external_observation.toUpperCase() === "UNKNOWN",
  );
  const showUnknownPreservedNotice =
    planState?.toUpperCase() === "COMPLETED" && hasUnknownRows;

  return (
    <section data-s4r6=""
      className="card stack-sm migration-cohort-list"
      data-testid="migration-cohort-list"
      aria-label={copy.heading}
      style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box" }}
    >
      <div className="stack-xs" style={{ minWidth: 0 }}>
        <h2 style={{ margin: 0, fontSize: "1.0625rem" }}>{copy.heading}</h2>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {copy.subtitle}
        </p>
      </div>

      {showUnknownPreservedNotice && (
        <div
          className="card-subtle state-panel--warn text-xs"
          role="status"
          aria-live="polite"
          data-testid="migration-unknown-preserved-notice"
          style={{ minWidth: 0, maxWidth: "100%", boxSizing: "border-box", overflowWrap: "anywhere" }}
        >
          {copy.unknownPreservedNotice}
        </div>
      )}

      {items.length === 0 ? (
        <p className="text-sm text-muted" style={{ margin: 0 }}>
          {copy.emptyList}
        </p>
      ) : (
        <ul
          className="s4r6-list"
          style={{ listStyle: "none", margin: 0, padding: 0, minWidth: 0 }}
        >
          {items.map((item) => {
            const stateMeta = cohortStateMeta(item.state, copy);
            const obsMeta = externalObsMeta(item.external_observation, copy);
            return (
              <li
                key={item.cohort_id}
                className="card-subtle stack-xs migration-cohort-row"
                data-testid={`migration-cohort-row-${item.cohort_id}`}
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
                    {copy.ordinalPrefix}
                    {item.snapshot_ordinal} <small>· {item.subject_id}</small>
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
                    label={`${copy.observationLabel}: ${obsMeta.label}`}
                  />
                  <span className="text-xs text-muted" style={{ overflowWrap: "anywhere" }}>
                    {copy.operationLabel}: {item.operation_id ?? copy.operationNone}
                  </span>
                </div>

                {item.last_error && (
                  <p
                    className="text-xs"
                    style={{
                      margin: 0,
                      color: "var(--tone-danger-ink, #B91C1C)",
                      overflowWrap: "anywhere",
                    }}
                  >
                    {copy.errorLabel}: {item.last_error}
                  </p>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}

export default MigrationCohortList;
