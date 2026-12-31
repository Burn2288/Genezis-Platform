import { Appearance, AppearanceContext } from "../components/R85Appearance";
import { useContext, useEffect, useState, type FormEvent } from "react";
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

function AtlasTheme({ ru }: { ru: boolean }) {
  return <div className="r4-card" data-testid="settings-theme">
    <strong>{ru ? "Оформление GENEZIS · Тёмное" : "GENEZIS appearance · Dark"}</strong>
  </div>;
}

import { PersonalFactors } from "../components/PersonalFactors";

export interface SettingsViewProps {
  onBack?: () => void;
  embedded?: boolean;
}

export function SettingsView({ onBack, embedded = false }: SettingsViewProps) {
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

  const [panel, choose] = useState<"appearance" | "language" | "security">("appearance");
  const security = operatorUI && panel === "security";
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

  const [receipt, setReceipt] = useState(0);
  useEffect(() => {
    if (!receipt) return;
    const timer = window.setTimeout(() => setReceipt(0), 2400);
    return () => window.clearTimeout(timer);
  }, [receipt]);
  const ru = locale === "ru";
  const message = status === "saving" ? (ru ? "Сохраняем…" : "Saving…")
    : status === "conflict" ? (ru ? "Конфликт версий" : "Version conflict")
    : status === "error" ? (ru ? "Ошибка" : "Error")
    : status === "offline" ? (ru ? "Нет сети" : "Offline")
    : status === "unknown" ? (ru ? "Результат неизвестен" : "Outcome unknown")
    : hasChanges ? (ru ? "Изменено" : "Changed")
    : receipt && status === "saved" ? (ru ? "Сохранено" : "Saved")
    : receipt && status === "local_only" ? (ru ? "На устройстве" : "On device")
    : "";
  const feedback = <small className={"r7-status " + badge.toneClass}
    data-testid="preferences-status" role="status" aria-live="polite"
    title={message ? badge.label : undefined}>{message}</small>;

  const handleSubmit = async (ev: FormEvent) => {
    ev.preventDefault();
    if (isBusy || !hasChanges || status === "unknown") {
      return;
    }
    setReceipt(0);
    const accepted = await savePreferences({
      locale: draftLocale,
      reduced_motion: draftReducedMotion,
    });
    if (accepted) setReceipt(Date.now());
  };

  const appearance = useContext(AppearanceContext);
  const motion = embedded ? "personal-motion" : "reduced-motion";
  const preferences = <>
      <div className="stack-sm">
        {!embedded && <>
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
        </>}
        {!embedded && message && <div className="r7-caption">{feedback}</div>}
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

      {operatorUI && !embedded && <div className="r4-tabs" role="group" aria-label={t.settings.title}>
        {(["appearance","language","security"] as const).map((id,i) =>
          <button type="button" key={id} aria-pressed={panel === id} onClick={() => choose(id)}>
            {(locale === "ru" ? ["Оформление","Язык","Безопасность и сеансы"] :
              ["Appearance","Language","Security and sessions"])[i]}
          </button>)}
      </div>}
      {operatorUI && !embedded && panel === "appearance" && <>
        <AtlasTheme ru={ru} />
        {appearance && <div className="r85-appearance">
          <Appearance ru={ru} prefs={appearance} />
          {appearance.temporary && <p role="status">{ru ? "Настройки действуют до закрытия приложения." : "Changes last until you close the app."}</p>}
        </div>}
      </>}
      <form className="stack-md" hidden={security} onSubmit={(ev) => void handleSubmit(ev)} noValidate>
        <fieldset hidden={!embedded && operatorUI && panel !== "language"}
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

        <fieldset hidden={!embedded && operatorUI && panel !== "appearance"}
          className="card stack-sm"
          style={{ border: "1px solid var(--border-subtle, #E2E8F0)", margin: 0 }}
        >
          <legend style={{ fontWeight: 700, padding: "0 4px" }}>
            {t.settings.motionSectionTitle}
          </legend>

          <label
            htmlFor={motion + "-input"}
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
                id={motion + "-desc"}
                className="text-muted"
                style={{ display: "block", fontSize: "0.875rem" }}
              >
                {t.settings.reducedMotionDescription}
              </span>
            </span>
            <input
              id={motion + "-input"}
              type="checkbox"
              role="switch"
              data-testid="reduced-motion-toggle"
              aria-checked={draftReducedMotion}
              aria-describedby={motion + "-desc"}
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
              className="btn btn-primary touch-target r6-primary"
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
    </>;
  const account = operatorUI && authenticated && <section className="r4-section" hidden={!embedded && !security}>
        <CurrentSessionSettings key={sessionKey} ru={locale === "ru"} saving={status === "saving"} />
        <details>
          <summary>{ru ? "Способы подтверждения действий" : "Action verification methods"}</summary>
          <PersonalFactors ru={ru} />
        </details>
        <ProfilePrivacySettings locale={locale} />
      </section>;
  if (embedded) return <div className="r5-options">
    <details><summary>
      <span className="r7-caption">{ru ? "Язык и анимация" : "Language and motion"}{feedback}</span>
      <span className="r6-meta">{locale.toUpperCase()} · {reducedMotion || osReducedMotion
        ? (locale === "ru" ? "Меньше движения" : "Reduced motion")
        : (locale === "ru" ? "Обычная анимация" : "Standard motion")}</span>
    </summary>
      <div className="stack-sm">{preferences}</div>
    </details>
    {account && <details><summary>{locale === "ru" ? "Безопасность и сеансы" : "Security and sessions"}</summary>
      {account}
    </details>}
  </div>;
  return (
    <section className="settings-view stack-md" data-testid="settings-view" aria-labelledby="settings-heading">
      {preferences}
      {account}
    </section>
  );
}

export default SettingsView;
