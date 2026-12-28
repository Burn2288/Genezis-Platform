import type { ReactNode } from "react";
import { useI18n } from "../i18n";
import { DEV26_SHELL_COPY_EN } from "../i18n/en";
import { DEV26_SHELL_COPY_RU } from "../i18n/ru";
import { usePreferences } from "../state/preferencesContext";
import { useHome } from "../state/homeContext";
import { useLiveAnnouncer } from "./LiveAnnouncer";
import { ContextSelector } from "./ContextSelector";
import { R3Icon } from "./R3";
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
  onGoSetup?: () => void;
  onGoTeam?: () => void;
  onGoDiagnostics?: () => void;
  onGoCommunity?: () => void;
  onGoForms?: () => void;
  onGoOnboarding?: () => void;
  onGoAnalytics?: () => void;
  canViewAnalytics?: boolean;
  onGoEntryControl?: () => void;
  canViewEntryControl?: boolean;
  onGoQueue?: () => void;
  canViewQueue?: boolean;
  onGoSpaces?: () => void;
  spacesPermitted?: boolean;
  onGoMigration?: () => void;
  migrationPermitted?: boolean;
  onGoModeration?: () => void;
  moderationPermitted?: boolean;
  onGoRules?: () => void;
  rulesPermitted?: boolean;
  onGoProtection?: () => void;
  protectionPermitted?: boolean;
  onGoSupport?: () => void;
  supportPermitted?: boolean;
  onGoProfile?: () => void;
  profilePermitted?: boolean;
  onGoPlans?: () => void;
  plansPermitted?: boolean;
  onBack: () => void;
  onLogout?: () => void;
  onProjectSelected?: (project: HomeProjectSummary) => void;
  children: ReactNode;
}

const DEV27_NAV_COPY = {
  ru: {
    community: "Сообщество",
    forms: "Формы",
    onboarding: "Анкета",
    analytics: "Источники трафика",
    entryControl: "Вход",
    queue: "Очередь",
    spaces: "Пространства",
    migration: "Миграция",
    moderation: "Модерация",
    rules: "Правила",
    protection: "Защита",
    support: "Поддержка",
    profile: "Профиль",
    plans: "Тарифы",
  },
  en: {
    community: "Community",
    forms: "Forms",
    onboarding: "Onboarding",
    analytics: "Traffic Sources",
    entryControl: "Entry",
    queue: "Queue",
    spaces: "Spaces",
    migration: "Migration",
    moderation: "Moderation",
    rules: "Rules",
    protection: "Protection",
    support: "Support",
    profile: "Profile",
    plans: "Plans",
  },
} as const;

/**
 * Unified mobile-first Mini App shell (320px .. 720px desktop container).
 * Semantic landmarks (`<header>`, `<nav>`, `<main id="main-content">`),
 * skip-to-content link, `>= 44px` touch targets, RU/EN quick toggle,
 * Telegram/Synthetic/Browser adapter indicator, management navigation
 * (`nav-setup`, `nav-team`, `nav-diagnostics`), and server-only ContextSelector.
 */
export function AppShell({
  currentRoute,
  bridgeSource,
  authenticated,
  canGoBack,
  onGoHome,
  onGoSettings,
  onGoSetup,
  onGoTeam,
  onGoDiagnostics,
  onGoCommunity,
  onGoForms,
  onGoOnboarding,
  onGoAnalytics,
  canViewAnalytics,
  onGoEntryControl,
  canViewEntryControl,
  onGoQueue,
  canViewQueue,
  onGoSpaces,
  spacesPermitted,
  onGoMigration,
  migrationPermitted,
  onGoModeration,
  moderationPermitted,
  onGoRules,
  rulesPermitted,
  onGoProtection,
  protectionPermitted,
  onGoSupport,
  supportPermitted,
  onGoProfile,
  profilePermitted,
  onGoPlans,
  plansPermitted,
  onBack,
  onLogout,
  onProjectSelected,
  children,
}: AppShellProps) {
  const { locale, t } = useI18n();
  const shellCopy = locale === "ru" ? DEV26_SHELL_COPY_RU : DEV26_SHELL_COPY_EN;
  const dev27Nav = DEV27_NAV_COPY[locale];
  const { status: prefStatus, setLocaleQuick } = usePreferences();
  const home = useHome();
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
  const setupActive = currentRoute.kind === "setup";
  const teamActive = currentRoute.kind === "team";
  const diagnosticsActive = currentRoute.kind === "diagnostics";
  const communityActive = currentRoute.kind === "community";
  const formsActive = currentRoute.kind === "forms";
  const onboardingActive = currentRoute.kind === "onboarding";
  const analyticsActive = currentRoute.kind === "analytics";
  const entryControlActive = currentRoute.kind === "entryControl";
  const queueActive = currentRoute.kind === "queue";
  const spacesActive = currentRoute.kind === "spaces";
  const migrationActive = currentRoute.kind === "migration";
  const moderationActive = currentRoute.kind === "moderation";
  const rulesActive = currentRoute.kind === "rules";
  const protectionActive = currentRoute.kind === "protection";
  const supportActive = currentRoute.kind === "support";
  const profileActive = currentRoute.kind === "profile";
  const plansActive = currentRoute.kind === "plans";
  const settingsActive = currentRoute.kind === "settings";
  const analyticsPermitted =
    canViewAnalytics ??
    (home.hasPermittedAction("source.aggregate.read") ||
      home.hasPermittedAction("CR-05.analytics.read.v1"));
  const entryControlPermitted =
    canViewEntryControl ??
    (home.hasPermittedAction("entry.manage") ||
      home.hasPermittedAction("moderation.restrict") ||
      home.hasPermittedAction("operation.read"));
  const queuePermitted =
    canViewQueue ??
    (home.hasPermittedAction("access.read") ||
      home.hasPermittedAction("request.decide") ||
      home.hasPermittedAction("request.override") ||
      home.hasPermittedAction("CR-06.access.list.v1") ||
      home.hasPermittedAction("CR-07.request.decide.v1"));
  const canShowMigration =
    migrationPermitted ??
    (home.hasPermittedAction("migration.read") ||
      home.hasPermittedAction("migration.manage"));
  const canShowModeration =
    moderationPermitted ??
    (home.hasPermittedAction("moderation.read") ||
      home.hasPermittedAction("moderation.signals.read") ||
      home.hasPermittedAction("moderation.restrict"));
  const canShowRules =
    rulesPermitted ??
    (home.hasPermittedAction("rule.read") ||
      home.hasPermittedAction("rule.preview") ||
      home.hasPermittedAction("rule.draft") ||
      home.hasPermittedAction("rule.publish"));
  const canShowProtection =
    protectionPermitted ??
    (home.hasPermittedAction("detectors.read") ||
      home.hasPermittedAction("detectors.evaluate") ||
      home.hasPermittedAction("detectors.review") ||
      home.hasPermittedAction("detectors.policy.manage") ||
      home.hasPermittedAction("detectors.protection.manage") ||
      home.hasPermittedAction("CR-18.detectors.projection.v1"));
  const canShowSupport =
    supportPermitted ??
    (home.hasPermittedAction("portal.read") ||
      home.hasPermittedAction("portal.support.read") ||
      home.hasPermittedAction("portal.support.self") ||
      home.hasPermittedAction("portal.support.team") ||
      home.hasPermittedAction("portal.support.appeal") ||
      home.hasPermittedAction("portal.op.read") ||
      home.hasPermittedAction("CR-19.portal.projection.v1") ||
      home.hasPermittedAction("CR-11.ticket.list.v1") ||
      home.hasPermittedAction("CR-11.ticket.create.v1") ||
      home.hasPermittedAction("CR-11.appeal.review.v1"));
  const canShowProfile =
    profilePermitted ??
    (home.hasPermittedAction("portal.read") ||
      home.hasPermittedAction("portal.profile.self") ||
      home.hasPermittedAction("portal.profile.visible") ||
      home.hasPermittedAction("portal.handle.self") ||
      home.hasPermittedAction("portal.handle.reissue") ||
      home.hasPermittedAction("CR-19.portal.projection.v1") ||
      home.hasPermittedAction("CR-15.profile.read.v1") ||
      home.hasPermittedAction("CR-15.profile.create.v1") ||
      home.hasPermittedAction("CR-16.handle.availability.v1"));
  const canShowPlans =
    plansPermitted ??
    (home.hasPermittedAction("portal.read") ||
      home.hasPermittedAction("portal.plan.read") ||
      home.hasPermittedAction("portal.plan.manage") ||
      home.hasPermittedAction("CR-19.portal.projection.v1") ||
      home.hasPermittedAction("CR-03.entitlements.read.v1"));
  const showMgmtNav =
    authenticated && currentRoute.kind !== "entry" && currentRoute.kind !== "bootstrap";
  const showPublicCommunityNav =
    currentRoute.kind !== "entry" && currentRoute.kind !== "bootstrap";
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
                  className="btn btn-secondary btn-back touch-target"
                  data-testid="nav-back"
                  aria-label={t.app.nav.back}
                  onClick={onBack}
                >
                  <span aria-hidden="true">←</span>
                  <span>{t.app.nav.back}</span>
                </button>
              )}
              <span className="app-brand-mark" aria-hidden="true">
              {bridgeSource === "BROWSER_FALLBACK" && ["entry", "workspace", "platform", "projects", "create"].includes(currentRoute.kind)
                ? <R3Icon name="logo" size={26} /> : "G"}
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
            {showPublicCommunityNav && onGoCommunity && (
              <button
                type="button"
                className="btn btn-nav touch-target"
                data-testid="nav-community"
                aria-current={communityActive ? "page" : undefined}
                onClick={onGoCommunity}
              >
                {dev27Nav.community}
              </button>
            )}
            {showPublicCommunityNav && onGoOnboarding && (
              <button
                type="button"
                className="btn btn-nav touch-target"
                data-testid="nav-onboarding"
                aria-current={onboardingActive ? "page" : undefined}
                onClick={onGoOnboarding}
              >
                {dev27Nav.onboarding}
              </button>
            )}
            {showMgmtNav && onGoForms && (
              <button
                type="button"
                className="btn btn-nav touch-target"
                data-testid="nav-forms"
                aria-current={formsActive ? "page" : undefined}
                onClick={onGoForms}
              >
                {dev27Nav.forms}
              </button>
            )}
            {showMgmtNav && onGoSetup && (
              <button
                type="button"
                className="btn btn-nav touch-target"
                data-testid="nav-setup"
                aria-current={setupActive ? "page" : undefined}
                onClick={onGoSetup}
              >
                {shellCopy.navSetup}
              </button>
            )}
            {showMgmtNav && onGoTeam && (
              <button
                type="button"
                className="btn btn-nav touch-target"
                data-testid="nav-team"
                aria-current={teamActive ? "page" : undefined}
                onClick={onGoTeam}
              >
                {shellCopy.navTeam}
              </button>
            )}
            {showMgmtNav && onGoDiagnostics && (
              <button
                type="button"
                className="btn btn-nav touch-target"
                data-testid="nav-diagnostics"
                aria-current={diagnosticsActive ? "page" : undefined}
                onClick={onGoDiagnostics}
              >
                {shellCopy.navDiagnostics}
              </button>
            )}
            {showMgmtNav && onGoAnalytics && analyticsPermitted && (
              <button
                type="button"
                className="btn btn-nav touch-target"
                data-testid="nav-analytics"
                aria-current={analyticsActive ? "page" : undefined}
                onClick={onGoAnalytics}
              >
                {dev27Nav.analytics}
              </button>
            )}
            {showMgmtNav && onGoEntryControl && entryControlPermitted && (
              <button
                type="button"
                className="btn btn-nav touch-target"
                data-testid="nav-entry-control"
                aria-current={entryControlActive ? "page" : undefined}
                onClick={onGoEntryControl}
              >
                {dev27Nav.entryControl}
              </button>
            )}
            {showMgmtNav && onGoQueue && queuePermitted && (
              <button
                type="button"
                className="btn btn-nav touch-target"
                data-testid="nav-queue"
                aria-current={queueActive ? "page" : undefined}
                onClick={onGoQueue}
              >
                {dev27Nav.queue}
              </button>
            )}
            {showMgmtNav && onGoSpaces && spacesPermitted !== false && (
              <button
                type="button"
                className="btn btn-nav touch-target"
                data-testid="nav-spaces"
                aria-current={spacesActive ? "page" : undefined}
                onClick={onGoSpaces}
              >
                {dev27Nav.spaces}
              </button>
            )}
            {showMgmtNav && onGoMigration && canShowMigration && (
              <button
                type="button"
                className="btn btn-nav touch-target"
                data-testid="nav-migration"
                aria-current={migrationActive ? "page" : undefined}
                onClick={onGoMigration}
              >
                {dev27Nav.migration}
              </button>
            )}
            {showMgmtNav && onGoModeration && canShowModeration && (
              <button
                type="button"
                className="btn btn-nav touch-target"
                data-testid="nav-moderation"
                aria-current={moderationActive ? "page" : undefined}
                onClick={onGoModeration}
              >
                {dev27Nav.moderation}
              </button>
            )}
            {showMgmtNav && onGoRules && canShowRules && (
              <button
                type="button"
                className="btn btn-nav touch-target"
                data-testid="nav-rules"
                aria-current={rulesActive ? "page" : undefined}
                onClick={onGoRules}
              >
                {dev27Nav.rules}
              </button>
            )}
            {showMgmtNav && onGoProtection && canShowProtection && (
              <button
                type="button"
                className="btn btn-nav touch-target"
                data-testid="nav-protection"
                aria-current={protectionActive ? "page" : undefined}
                onClick={onGoProtection}
              >
                {dev27Nav.protection}
              </button>
            )}
            {showMgmtNav && onGoSupport && canShowSupport && (
              <button
                type="button"
                className="btn btn-nav touch-target"
                data-testid="nav-support"
                aria-current={supportActive ? "page" : undefined}
                onClick={onGoSupport}
              >
                {dev27Nav.support}
              </button>
            )}
            {showMgmtNav && onGoProfile && canShowProfile && (
              <button
                type="button"
                className="btn btn-nav touch-target"
                data-testid="nav-profile"
                aria-current={profileActive ? "page" : undefined}
                onClick={onGoProfile}
              >
                {dev27Nav.profile}
              </button>
            )}
            {showMgmtNav && onGoPlans && canShowPlans && (
              <button
                type="button"
                className="btn btn-nav touch-target"
                data-testid="nav-plans"
                aria-current={plansActive ? "page" : undefined}
                onClick={onGoPlans}
              >
                {dev27Nav.plans}
              </button>
            )}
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

          {showMgmtNav && (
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
