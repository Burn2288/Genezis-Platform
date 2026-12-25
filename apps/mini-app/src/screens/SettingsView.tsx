import { RecoveryPanel } from "../components/RecoveryPanel";
import { useEffect, useState, type FormEvent } from "react";
import { useI18n, type Locale } from "../i18n";
import { useSession } from "../state/sessionContext";
import { CurrentSessionSettings } from "../components/CurrentSessionSettings";
import { ProfilePrivacySettings } from "./ProfileView";
import { usePreferences, type PreferencesSyncStatus } from "../state/preferencesContext";

function statusMeta(
  status: PreferencesSyncStatus,
  settingsCopy: ReturnType<typeof useI18n>["t"]["settings"],
): { toneClass: string; icon: string; label: string } {
  switch (status) {
    case "saved":
      return { toneClass: "status-badge--ok", icon: "✓", label: settingsCopy.statusSaved };
    case "loading":
      return { toneClass: "status-badge--info", icon: "…", label: settingsCopy.statusLoading };
    case "saving":
      return { toneClass: "status-badge--info", icon: "…", label: settingsCopy.statusSaving };
    case "local_only":
      return { toneClass: "status-badge--info", icon: "i", label: settingsCopy.statusLocalOnly };
    case "conflict":
      return { toneClass: "status-badge--warn", icon: "!", label: settingsCopy.statusConflict };
    case "offline":
      return { toneClass: "status-badge--warn", icon: "!", label: settingsCopy.statusOffline };
    case "unknown":
      return { toneClass: "status-badge--warn", icon: "?", label: settingsCopy.statusUnknown };
    case "error":
      return { toneClass: "status-badge--danger", icon: "×", label: settingsCopy.statusError };
    case "idle":
    default:
      return { toneClass: "status-badge--ok", icon: "✓", label: settingsCopy.statusIdle };
  }
}

// Match Atlas: the host scheme takes precedence over the device preference.
// CR-02 has no writable theme field.
function AutomaticTheme({ ru }: { ru: boolean }) {
  const [scheme, setScheme] = useState(() => document.documentElement.dataset.telegramScheme);
  const [dark, setDark] = useState(() => window.matchMedia("(prefers-color-scheme: dark)").matches);
  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const sync = () => {
      setScheme(document.documentElement.dataset.telegramScheme);
      setDark(media.matches);
    };
    const observer = new MutationObserver(sync);
    observer.observe(document.documentElement, { attributeFilter: ["data-telegram-scheme"] });
    media.addEventListener("change", sync);
    sync();
    return () => {
      observer.disconnect();
      media.removeEventListener("change", sync);
    };
  }, []);
  const isDark = scheme === undefined ? dark : scheme === "dark";
  return (
    <div className="card stack-sm" data-testid="settings-theme">
      <strong role="status">
        {ru ? "Тема" : "Theme"} · {isDark ? (ru ? "Тёмная" : "Dark") : (ru ? "Светлая" : "Light")}
      </strong>
      <p className="text-sm">
        {scheme === undefined
          ? (ru ? "Тема меняется автоматически вместе с темой устройства." : "Follows your device appearance automatically.")
          : (ru ? "Тема меняется автоматически вместе с темой Telegram." : "Follows your Telegram appearance automatically.")}
      </p>
    </div>
  );
}

export interface SettingsViewProps {
  onBack?: () => void;
}

export function SettingsView({ onBack }: SettingsViewProps) {
  const { operatorUI, sessionKey } = useSession();
  const { t, translateErrorCode } = useI18n();
  const {
    locale,
    reducedMotion,
    osReducedMotion,
    version,
    authenticated,
    status,
    errorCode,
    errorCorrelationId,
    refreshPreferences,
    savePreferences,
  } = usePreferences();

  const [draftLocale, setDraftLocale] = useState<Locale>(locale);
  const [draftReducedMotion, setDraftReducedMotion] = useState<boolean>(reducedMotion);

  useEffect(() => {
    setDraftLocale(locale);
    setDraftReducedMotion(reducedMotion);
  }, [locale, reducedMotion, version]);

  const isBusy = status === "loading" || status === "saving";
  const hasChanges = draftLocale !== locale || draftReducedMotion !== reducedMotion;
  const badge = hasChanges && ["idle", "saved", "local_only"].includes(status)
    ? { toneClass: "status-badge--warn", icon: "!", label: t.settings.unsavedHint }
    : statusMeta(status, t.settings);

  const handleSubmit = async (ev: FormEvent) => {
    ev.preventDefault();
    if (isBusy || !hasChanges || status === "unknown") {
      return;
    }
    await savePreferences({
      locale: draftLocale,
      reduced_motion: draftReducedMotion,
    });
  };

  return (
    <section
      className="settings-view stack-md"
      data-testid="settings-view"
      aria-labelledby="settings-heading"
    >
      <div className="stack-sm">
        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: "8px",
          }}
        >
          <div>
            <h1 id="settings-heading" style={{ margin: 0, fontSize: "1.25rem" }}>
              {t.settings.title}
            </h1>
          </div>
          {onBack && (
            <button
              type="button"
              className="btn btn-secondary touch-target"
              style={{ minHeight: "44px", minWidth: "44px" }}
              onClick={onBack}
            >
              {t.app.nav.back}
            </button>
          )}
        </div>

        <div
          style={{
            display: "flex",
            flexWrap: "wrap",
            alignItems: "center",
            justifyContent: "space-between",
            gap: "8px",
          }}
        >
          <span
            className={`status-badge ${badge.toneClass}`}
            data-testid="preferences-status"
            role="status"
            aria-live="polite"
          >
            <span aria-hidden="true" style={{ marginRight: "6px", fontWeight: 700 }}>
              {badge.icon}
            </span>
            {badge.label}
          </span>

        </div>
      </div>

      {status === "loading" && (
        <div className="card state-panel" data-testid="state-loading" role="status" aria-live="polite">
          <p style={{ margin: 0 }}>{t.states.ui.loading}</p>
        </div>
      )}

      {status === "offline" && (
        <div className="card state-panel state-panel--warn" data-testid="state-offline" role="alert">
          <p style={{ margin: 0 }}>{t.states.ui.offlineLimited}</p>
        </div>
      )}

      {status === "unknown" && (
        <div className="card state-panel state-panel--warn" data-testid="state-unknown" role="alert">
          <p style={{ margin: "0 0 8px" }}>{t.states.ui.unknown}</p>
          <p className="text-muted" style={{ margin: "0 0 12px" }}>
            {t.states.ui.noRetryOnUnknown}
          </p>
          <button
            type="button"
            className="btn btn-secondary touch-target"
            style={{ minHeight: "44px", minWidth: "44px" }}
            onClick={() => void refreshPreferences()}
          >
            {t.settings.refreshBtn}
          </button>
        </div>
      )}

      {(status === "conflict" || status === "error") && errorCode && (
        <div className="card state-panel state-panel--danger" data-testid="state-error" role="alert">
          <p style={{ margin: "0 0 6px", fontWeight: 600 }}>
            {translateErrorCode(errorCode)}
          </p>
          {status === "conflict" && (
            <p className="text-muted" style={{ margin: "0 0 6px" }}>
              {t.settings.conflictHint}
            </p>
          )}
          {errorCorrelationId && (
            <p
              className="text-muted"
              style={{ margin: "0 0 8px", overflowWrap: "anywhere" }}
              data-testid="error-correlation-id"
            >
              {t.states.ui.correlationId}: {errorCorrelationId}
            </p>
          )}
          {authenticated && (
            <button
              type="button"
              className="btn btn-secondary touch-target"
              data-testid="state-retry-btn"
              style={{ minHeight: "44px", minWidth: "44px" }}
              onClick={() => void refreshPreferences()}
            >
              {t.settings.refreshBtn}
            </button>
          )}
        </div>
      )}

      {operatorUI && <AutomaticTheme ru={locale === "ru"} />}
      <form className="stack-md" onSubmit={(ev) => void handleSubmit(ev)} noValidate>
        <fieldset
          className="card stack-sm"
          style={{ border: "1px solid var(--border-subtle, #E2E8F0)", margin: 0 }}
        >
          <legend style={{ fontWeight: 700, padding: "0 4px" }}>
            {t.settings.languageSectionTitle}
          </legend>
          <div
            role="group"
            aria-label={t.settings.languageSectionTitle}
            style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}
          >
            <button
              type="button"
              data-testid="locale-ru-btn"
              aria-pressed={draftLocale === "ru"}
              className={`btn touch-target ${
                draftLocale === "ru" ? "btn-primary" : "btn-secondary"
              }`}
              style={{ minHeight: "44px", minWidth: "120px", flex: "1 1 120px" }}
              disabled={isBusy}
              onClick={() => setDraftLocale("ru")}
            >
              {draftLocale === "ru" ? "✓ " : ""}
              {t.settings.localeRuLabel}
            </button>
            <button
              type="button"
              data-testid="locale-en-btn"
              aria-pressed={draftLocale === "en"}
              className={`btn touch-target ${
                draftLocale === "en" ? "btn-primary" : "btn-secondary"
              }`}
              style={{ minHeight: "44px", minWidth: "120px", flex: "1 1 120px" }}
              disabled={isBusy}
              onClick={() => setDraftLocale("en")}
            >
              {draftLocale === "en" ? "✓ " : ""}
              {t.settings.localeEnLabel}
            </button>
          </div>
        </fieldset>

        <fieldset
          className="card stack-sm"
          style={{ border: "1px solid var(--border-subtle, #E2E8F0)", margin: 0 }}
        >
          <legend style={{ fontWeight: 700, padding: "0 4px" }}>
            {t.settings.motionSectionTitle}
          </legend>

          <label
            htmlFor="reduced-motion-input"
            style={{
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: "12px",
              minHeight: "44px",
              cursor: isBusy ? "not-allowed" : "pointer",
            }}
          >
            <span style={{ minWidth: 0 }}>
              <span style={{ display: "block", fontWeight: 600 }}>
                {t.settings.reducedMotionLabel}
              </span>
              <span
                id="reduced-motion-desc"
                className="text-muted"
                style={{ display: "block", fontSize: "0.875rem" }}
              >
                {t.settings.reducedMotionDescription}
              </span>
            </span>
            <input
              id="reduced-motion-input"
              type="checkbox"
              role="switch"
              data-testid="reduced-motion-toggle"
              aria-checked={draftReducedMotion}
              aria-describedby="reduced-motion-desc"
              checked={draftReducedMotion}
              disabled={isBusy}
              style={{
                width: "24px",
                height: "24px",
                minWidth: "24px",
                flexShrink: 0,
                cursor: isBusy ? "not-allowed" : "pointer",
              }}
              onChange={(ev) => setDraftReducedMotion(ev.target.checked)}
            />
          </label>

          <div className="stack-xs" style={{ fontSize: "0.875rem" }}>
            {osReducedMotion && <p className="text-muted" style={{ margin: 0 }}>
              {t.settings.osReducedMotionActive}
            </p>}
          </div>
        </fieldset>

        <div className="stack-sm">
          <div style={{ display: "flex", flexWrap: "wrap", gap: "8px" }}>
            <button
              type="submit"
              data-testid="preferences-save-btn"
              className="btn btn-primary touch-target"
              style={{ minHeight: "44px", minWidth: "160px", flex: "1 1 160px" }}
              disabled={isBusy || !hasChanges || status === "unknown"}
            >
              {status === "saving" ? t.settings.savingBtn : t.settings.saveBtn}
            </button>
            {hasChanges && status !== "unknown" ? (
              <button type="button" className="btn btn-secondary touch-target" disabled={isBusy}
                onClick={() => { setDraftLocale(locale); setDraftReducedMotion(reducedMotion); }}>
                {t.dialog.cancelLabel}
              </button>
            ) : authenticated && !["unknown", "conflict", "error"].includes(status) && (
              <button
                type="button"
                className="btn btn-secondary touch-target"
                style={{ minHeight: "44px", minWidth: "140px" }}
                disabled={isBusy || hasChanges}
                onClick={() => void refreshPreferences()}
              >
                {t.settings.refreshBtn}
              </button>
            )}
          </div>
          <details className="text-sm text-muted">
            <summary style={{ cursor: "pointer", paddingBlock: "12px" }}>{t.dialog.detailsTitle}</summary>
            <p>{t.settings.noAuthorityChangeNotice}</p>
            <p data-testid="preferences-version">{t.settings.versionLabel}: {version}</p>
          </details>
        </div>
      </form>
      {operatorUI && authenticated && <RecoveryPanel key={sessionKey} ru={locale === "ru"} />}
      {operatorUI && authenticated && <ProfilePrivacySettings locale={locale} />}
      {operatorUI && authenticated && (
        <CurrentSessionSettings key={sessionKey} ru={locale === "ru"} saving={status === "saving"} />
      )}
    </section>
  );
}

export default SettingsView;
