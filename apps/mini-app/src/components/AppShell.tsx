import type { ReactNode } from "react";
import { useI18n } from "../i18n";
import { usePreferences } from "../state/preferencesContext";
import { useLiveAnnouncer } from "./LiveAnnouncer";
import { ContextSelector } from "./ContextSelector";
import { StatusBadge } from "./StatusBadge";
import { isHomeRoute, type AppRoute } from "../router";
import type { HomeProjectSummary } from "../api/types";

export type BridgeSourceMode =
  | "TELEGRAM_WEBAPP"
  | "SYNTHETIC_ADAPTER"
  | "BROWSER_FALLBACK";

export interface AppShellProps {
  currentRoute: AppRoute;
  bridgeSource: BridgeSourceMode;
  authenticated: boolean;
  canGoBack: boolean;
  onGoHome: () => void;
  onGoSettings: () => void;
  onBack: () => void;
  onLogout?: () => void;
  onProjectSelected?: (project: HomeProjectSummary) => void;
  children: ReactNode;
}

/**
 * Unified mobile-first Mini App shell (320px .. 720px desktop container).
 * Semantic landmarks (`<header>`, `<nav>`, `<main id="main-content">`),
 * skip-to-content link, `>= 44px` touch targets, RU/EN quick toggle,
 * Telegram/Synthetic/Browser adapter indicator, and server-only ContextSelector.
 */
export function AppShell({
  currentRoute,
  bridgeSource,
  authenticated,
  canGoBack,
  onGoHome,
  onGoSettings,
  onBack,
  onLogout,
  onProjectSelected,
  children,
}: AppShellProps) {
  const { locale, t } = useI18n();
  const { status: prefStatus, setLocaleQuick } = usePreferences();
  const { announce } = useLiveAnnouncer();

  const handleToggleLocale = async () => {
    const nextLocale = locale === "ru" ? "en" : "ru";
    const ok = await setLocaleQuick(nextLocale);
    if (ok) {
      announce(
        nextLocale === "ru" ? t.a11y.languageSwitchedRu : t.a11y.languageSwitchedEn,
        "polite",
      );
    }
  };

  const bridgeBadge =
    bridgeSource === "TELEGRAM_WEBAPP"
      ? { tone: "ok" as const, icon: "✓", label: t.app.telegramNativeBadge }
      : bridgeSource === "SYNTHETIC_ADAPTER"
        ? { tone: "warn" as const, icon: "!", label: t.app.syntheticBadge }
        : { tone: "info" as const, icon: "i", label: t.app.browserPreviewBadge };

  const homeActive = isHomeRoute(currentRoute);
  const settingsActive = currentRoute.kind === "settings";
  const prefBusy = prefStatus === "loading" || prefStatus === "saving";

  return (
    <div className="app-shell">
      <a href="#main-content" className="skip-link">
        {t.app.skipToContent}
      </a>

      <header className="app-header" data-testid="app-header">
        <div className="app-header-inner">
          <div className="app-header-top">
            <div className="app-brand-group">
              {canGoBack && (
                <button
                  type="button"
                  className="btn btn-secondary touch-target"
                  data-testid="nav-back"
                  aria-label={t.app.nav.back}
                  onClick={onBack}
                >
                  <span aria-hidden="true">←</span>
                  <span>{t.app.nav.back}</span>
                </button>
              )}
              <span className="app-brand-mark" aria-hidden="true">
                G
              </span>
              <div className="app-brand-text">
                <span className="app-brand-title">{t.app.brand}</span>
                <span className="app-brand-tagline">{t.app.tagline}</span>
              </div>
            </div>

            <div className="app-header-controls">
              <StatusBadge
                tone={bridgeBadge.tone}
                icon={bridgeBadge.icon}
                label={bridgeBadge.label}
                testId="tg-adapter-badge"
              />
              <button
                type="button"
                className="btn btn-secondary touch-target"
                data-testid="lang-quick-toggle"
                aria-label={
                  locale === "ru" ? t.settings.localeEnLabel : t.settings.localeRuLabel
                }
                disabled={prefBusy}
                onClick={() => void handleToggleLocale()}
              >
                {t.localeCodeLabel}
              </button>
            </div>
          </div>

          <nav className="app-nav" aria-label={t.a11y.mainNavigation}>
            <button
              type="button"
              className="btn btn-nav touch-target"
              data-testid="nav-home"
              aria-current={homeActive ? "page" : undefined}
              onClick={onGoHome}
            >
              {t.app.nav.home}
            </button>
            <button
              type="button"
              className="btn btn-nav touch-target"
              data-testid="nav-settings"
              aria-current={settingsActive ? "page" : undefined}
              onClick={onGoSettings}
            >
              {t.app.nav.settings}
            </button>
            {authenticated && onLogout && (
              <button
                type="button"
                className="btn btn-ghost touch-target"
                data-testid="logout-btn"
                onClick={onLogout}
              >
                {t.app.nav.logout}
              </button>
            )}
          </nav>

          {authenticated && currentRoute.kind !== "entry" && (
            <ContextSelector onProjectSelected={onProjectSelected} />
          )}
        </div>
      </header>

      <main id="main-content" className="app-main" tabIndex={-1}>
        {children}
      </main>
    </div>
  );
}

export default AppShell;
