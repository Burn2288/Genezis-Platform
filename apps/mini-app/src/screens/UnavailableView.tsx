import { useI18n } from "../i18n";
import { StatusBadge } from "../components/StatusBadge";

export interface UnavailableViewProps {
  feature: string;
  onBack: () => void;
  onGoHome: () => void;
}

type KnownFeatureKey =
  | "project_setup"
  | "team_management"
  | "onboarding_forms"
  | "moderation_console"
  | "default";

function resolveFeatureKey(feature: string): KnownFeatureKey {
  switch (feature) {
    case "project_setup":
    case "team_management":
    case "onboarding_forms":
    case "moderation_console":
      return feature;
    default:
      return "default";
  }
}

/**
 * Honest target screen for modules scheduled in DEV-26/27/28.
 * Never fakes mutation success or creates placeholder local state.
 */
export function UnavailableView({ feature, onBack, onGoHome }: UnavailableViewProps) {
  const { t } = useI18n();
  const key = resolveFeatureKey(feature);
  const copy = t.unavailable.features[key];

  return (
    <section
      className="stack-md r6-entry"
      data-testid="unavailable-view"
      aria-labelledby="unavailable-heading"
    >
      <div className="card stack-sm">
        <div className="row-between">
          <StatusBadge
            tone="info"
            icon="⏳"
            label={`${t.unavailable.scheduledPrefix}: ${copy.milestone}`}
            testId="unavailable-milestone-badge"
          />
        </div>

        <h1 id="unavailable-heading" style={{ margin: 0, fontSize: "1.25rem" }}>
          {copy.title}
        </h1>
        <p style={{ margin: 0, fontWeight: 600 }}>{t.unavailable.title}</p>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {t.unavailable.subtitle}
        </p>

        <div className="row-wrap" style={{ marginTop: "8px" }}>
          <button
            type="button"
            className="btn btn-primary touch-target"
            data-testid="unavailable-back-btn"
            onClick={onBack}
          >
            {t.unavailable.backBtn}
          </button>
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="unavailable-home-btn"
            onClick={onGoHome}
          >
            {t.app.goHome}
          </button>
        </div>
      </div>
    </section>
  );
}

export interface UnknownRouteViewProps {
  rawPath: string;
  onBack: () => void;
  onGoHome: () => void;
}

/**
 * Localized fallback for unknown `/app/*` routes without redirect loops.
 */
export function UnknownRouteView({ rawPath, onBack, onGoHome }: UnknownRouteViewProps) {
  const { t } = useI18n();

  return (
    <section
      className="stack-md r6-entry"
      data-testid="unknown-route-view"
      aria-labelledby="unknown-route-heading"
    >
      <div className="card stack-sm">
        <StatusBadge
          tone="warn"
          icon="!"
          label="404"
          testId="unknown-route-badge"
        />
        <h1 id="unknown-route-heading" style={{ margin: 0, fontSize: "1.25rem" }}>
          {t.app.unknownRouteTitle}
        </h1>
        <p className="text-muted text-sm" style={{ margin: 0 }}>
          {t.app.unknownRouteBody}
        </p>
        <details><summary>{t.dialog.detailsTitle}</summary><bdi className="mono-id">{rawPath}</bdi></details>
        <div className="row-wrap" style={{ marginTop: "8px" }}>
          <button
            type="button"
            className="btn btn-primary touch-target"
            data-testid="unknown-route-home-btn"
            onClick={onGoHome}
          >
            {t.app.goHome}
          </button>
          <button
            type="button"
            className="btn btn-secondary touch-target"
            data-testid="unknown-route-back-btn"
            onClick={onBack}
          >
            {t.app.nav.back}
          </button>
        </div>
      </div>
    </section>
  );
}

export default UnavailableView;
