/**
 * DEV-29 S9 EntryFallbackBanner (`EntryFallbackBanner.tsx`).
 *
 * Displays the single authoritative server recovery action
 * (`COMPLETE` | `REENTER` | `SUPPORT` | `UNAVAILABLE`), explicit degraded/unavailable
 * warnings without silent access, `REQUEST_FALLBACK_RECOVERY` trigger, and strictly
 * separated Broadcast Channel Read vs Linked Discussion Group Membership cards.
 */
import { useI18n } from "../i18n";
import { ENTRY_COPY } from "../i18n/entryCopy";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import type {
  EntryEpisodeProjection,
  EntryResourceMetaProjection,
  EntryTelegramObservation,
  RecoveryAction,
} from "../api/entry";

export interface EntryFallbackBannerProps {
  readonly resource: EntryResourceMetaProjection;
  readonly episode: EntryEpisodeProjection | null;
  readonly observation: EntryTelegramObservation;
  readonly requesting: boolean;
  readonly lastNotice: string | null;
  readonly onRequestRecovery: () => void;
}

function recoveryTone(action: RecoveryAction | null): StatusTone {
  switch (action) {
    case "COMPLETE":
      return "info";
    case "REENTER":
      return "warn";
    case "SUPPORT":
    case "UNAVAILABLE":
      return "danger";
    default:
      return "ok";
  }
}

function presenceTone(val: "PRESENT" | "ABSENT" | "UNKNOWN"): StatusTone {
  if (val === "PRESENT") return "ok";
  if (val === "ABSENT") return "warn";
  return "neutral";
}

export function EntryFallbackBanner({
  resource,
  episode,
  observation,
  requesting,
  lastNotice,
  onRequestRecovery,
}: EntryFallbackBannerProps) {
  const { locale, formatUtcDateTime } = useI18n();
  const copy = ENTRY_COPY[locale];

  const action: RecoveryAction | null = episode?.recovery_action ?? null;
  const actionLabel = action ? copy.fallback.actions[action] : copy.fallback.actions.NONE;
  const isUnavailable =
    action === "UNAVAILABLE" ||
    action === "SUPPORT" ||
    episode?.local_decision === "ENTRY_UNAVAILABLE" ||
    resource.degraded;

  return (
    <section
      className="card stack-md"
      data-testid="entry-fallback-banner"
      aria-labelledby="entry-fallback-heading"
    >
      <div className="row-between">
        <div className="stack-xs">
          <h2 id="entry-fallback-heading" style={{ margin: 0, fontSize: "1.1rem" }}>
            {copy.fallback.heading}
          </h2>
          {episode && (
            <div className="row-wrap">
              <StatusBadge
                tone="info"
                label={`${copy.fallback.routeLabel}: ${episode.route_classification}`}
                testId="entry-route-classification-badge"
              />
              <StatusBadge
                tone={recoveryTone(action)}
                label={actionLabel}
                testId="entry-recovery-action-badge"
              />
            </div>
          )}
          {!episode && (
            <StatusBadge
              tone={recoveryTone(action)}
              label={actionLabel}
              testId="entry-recovery-action-badge"
            />
          )}
        </div>

        <button
          type="button"
          className="btn btn-primary touch-target"
          data-testid="entry-request-recovery-btn"
          disabled={requesting}
          onClick={onRequestRecovery}
        >
          {copy.fallback.requestBtn}
        </button>
      </div>

      {isUnavailable && (
        <div
          className="card-subtle state-panel--danger stack-xs"
          role="alert"
          data-testid="entry-unavailable-warning"
        >
          <strong className="text-sm">{copy.fallback.unavailableWarningTitle}</strong>
          <p className="text-xs" style={{ margin: 0 }}>
            {copy.fallback.unavailableWarningBody}
          </p>
          {resource.degraded_reason && (
            <p className="text-xs text-muted" style={{ margin: 0 }}>
              {copy.errorDetails[resource.degraded_reason] ?? resource.degraded_reason}
            </p>
          )}
        </div>
      )}

      {lastNotice && (
        <div
          className="card-subtle state-panel--ok text-xs"
          role="status"
          aria-live="polite"
          data-testid="entry-fallback-notice"
        >
          {lastNotice}
        </div>
      )}

      <div className="entry-split-grid">
        <article
          className="card-subtle stack-xs"
          data-testid="entry-channel-read-card"
        >
          <strong className="text-sm">{copy.fallback.channelCardTitle}</strong>
          <StatusBadge
            tone={observation.channel_read_observed ? "info" : "neutral"}
            label={
              observation.channel_read_observed
                ? copy.fallback.channelReadYes
                : copy.fallback.channelReadNo
            }
            testId="entry-channel-read-badge"
          />
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.fallback.channelNote}
          </p>
        </article>

        <article
          className="card-subtle stack-xs"
          data-testid="entry-discussion-member-card"
        >
          <strong className="text-sm">{copy.fallback.discussionCardTitle}</strong>
          <StatusBadge
            tone={presenceTone(observation.discussion_member_observed)}
            label={copy.presence[observation.discussion_member_observed]}
            testId="entry-discussion-member-badge"
          />
          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.fallback.discussionNote}
          </p>
          {observation.observed_at && (
            <p className="text-xs text-muted" style={{ margin: 0 }}>
              {formatUtcDateTime(observation.observed_at)}
            </p>
          )}
        </article>
      </div>
    </section>
  );
}

export default EntryFallbackBanner;
