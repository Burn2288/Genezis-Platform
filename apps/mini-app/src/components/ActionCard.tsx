import { useI18n } from "../i18n";
import { StatusBadge, type StatusTone } from "./StatusBadge";

export interface ActionCardProps {
  commandId: string;
  resourceId?: string | null;
  disabled?: boolean;
  disabledReason?: string | null;
  badgeLabel?: string;
  badgeTone?: StatusTone;
  buttonLabel?: string;
  onAction?: () => void;
}

/**
 * Reusable action card driven strictly by server-returned `permitted_actions`.
 * Uses localized command titles/descriptions and deterministic `action-card-<command_id>` test hooks.
 */
export function ActionCard({
  commandId,
  resourceId,
  disabled = false,
  disabledReason,
  badgeLabel,
  badgeTone = "info",
  buttonLabel,
  onAction,
}: ActionCardProps) {
  const { t } = useI18n();
  const copy = t.home.commandLabels[commandId];
  const title = copy?.title ?? commandId;
  const description = copy?.description ?? "";
  const isDisabled = disabled || !onAction;

  return (
    <article
      className="action-card"
      data-testid={`action-card-${commandId}`}
    >
      <div className="stack-xs">
        <div className="row-between">
          <h3 className="action-card__title">{title}</h3>
          {badgeLabel && <StatusBadge tone={badgeTone} label={badgeLabel} />}
        </div>
        {description && <p className="action-card__desc">{description}</p>}
        <details className="r6-meta">
          <summary>{t.dialog.detailsTitle}</summary>
          <div className="action-card__meta">
          <code className="mono-id">{commandId}</code>
          {resourceId && <code className="mono-id">{resourceId}</code>}
          </div>
        </details>
        {disabledReason && (
          <p className="text-muted text-xs" style={{ margin: "4px 0 0" }}>
            {disabledReason}
          </p>
        )}
      </div>

      <div>
        <button
          type="button"
          className="btn btn-primary touch-target"
          data-testid={`action-trigger-${commandId}`}
          disabled={isDisabled}
          onClick={() => onAction?.()}
        >
          {buttonLabel ?? t.home.openActionBtn}
        </button>
      </div>
    </article>
  );
}

export default ActionCard;
