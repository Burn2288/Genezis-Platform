import { createContext, createElement, useContext, type ReactNode } from "react";
import { en } from "./en";
import { ru } from "./ru";

export type Locale = "ru" | "en";

export const SUPPORTED_LOCALES: readonly Locale[] = ["ru", "en"];

export interface RoleCopy {
  title: string;
  description: string;
}

export interface CommandLabelCopy {
  title: string;
  description: string;
}

export interface FeatureCopy {
  title: string;
  milestone: string;
}

export interface Translations {
  locale: Locale;
  localeCodeLabel: "RU" | "EN";
  app: {
    brand: string;
    tagline: string;
    skipToContent: string;
    nav: {
      home: string;
      settings: string;
      back: string;
      reentry: string;
      logout: string;
    };
    syntheticBadge: string;
    telegramNativeBadge: string;
    browserPreviewBadge: string;
    contextLabel: string;
    noProjectSelected: string;
    unknownRouteTitle: string;
    unknownRouteBody: string;
    goHome: string;
  };
  roles: {
    OWNER: RoleCopy;
    ADMIN: RoleCopy;
    MODERATOR: RoleCopy;
    MEMBER: RoleCopy;
    APPLICANT: RoleCopy;
    VISITOR: RoleCopy;
  };
  states: {
    onboarding: Record<
      | "NOT_STARTED"
      | "IN_PROGRESS"
      | "DRAFT"
      | "SUBMITTED"
      | "UNDER_REVIEW"
      | "APPROVED"
      | "REJECTED"
      | "WITHDRAWN"
      | "EXPIRED",
      string
    >;
    grant: Record<
      "NONE" | "PENDING" | "GRANTED" | "ACTIVE" | "REVOKED" | "EXPIRED" | "RESTRICTED",
      string
    >;
    observation: Record<"PRESENT" | "ABSENT" | "UNKNOWN", string>;
    publication: Record<"PUBLISHED" | "UNCONFIGURED" | "DRAFT", string>;
    project: Record<"STAGED" | "ACTIVE" | "SUSPENDED" | "DISABLED" | "ARCHIVED", string>;
    ui: {
      loading: string;
      empty: string;
      ready: string;
      error: string;
      offlineLimited: string;
      unknown: string;
      retry: string;
      correlationId: string;
      noRetryOnUnknown: string;
    };
  };
  entry: {
    title: string;
    subtitle: string;
    telegramLaunchHint: string;
    personaLabel: string;
    submitBtn: string;
    continueVisitorBtn: string;
    syntheticNotice: string;
    sessionActiveTitle: string;
    sessionExpiredNotice: string;
  };
  reentry: {
    title: string;
    subtitle: string;
    startBtn: string;
    completeBtn: string;
    pendingNotice: string;
    completedNotice: string;
    idleNotice: string;
    verifySessionBtn: string;
    backToHome: string;
  };
  home: {
    permittedActionsTitle: string;
    noPermittedActions: string;
    roleLabelOnlyNotice: string;
    communityStatusTitle: string;
    onboardingLabel: string;
    grantLabel: string;
    observationLabel: string;
    observedAtLabel: string;
    neverObserved: string;
    publicationLabel: string;
    rulesVersionLabel: string;
    unconfiguredRulesNotice: string;
    diagnosticsTitle: string;
    diagnosticsDeniedNotice: string;
    diagnosticsGrantedNotice: string;
    draftVsPublishedNotice: string;
    openActionBtn: string;
    runPreflightBtn: string;
    commandLabels: Record<string, CommandLabelCopy>;
  };
  unavailable: {
    title: string;
    subtitle: string;
    scheduledPrefix: string;
    backBtn: string;
    features: {
      project_setup: FeatureCopy;
      team_management: FeatureCopy;
      onboarding_forms: FeatureCopy;
      moderation_console: FeatureCopy;
      default: FeatureCopy;
    };
  };
  settings: {
    title: string;
    subtitle: string;
    languageSectionTitle: string;
    languageHint: string;
    localeRuLabel: string;
    localeEnLabel: string;
    motionSectionTitle: string;
    reducedMotionLabel: string;
    reducedMotionDescription: string;
    osReducedMotionActive: string;
    osReducedMotionInactive: string;
    effectiveMotionReduced: string;
    effectiveMotionStandard: string;
    noAuthorityChangeNotice: string;
    saveBtn: string;
    savingBtn: string;
    refreshBtn: string;
    versionLabel: string;
    statusIdle: string;
    statusLoading: string;
    statusSaving: string;
    statusSaved: string;
    statusLocalOnly: string;
    statusConflict: string;
    statusError: string;
    statusOffline: string;
    statusUnknown: string;
    conflictHint: string;
    unsavedHint: string;
  };
  dialog: {
    closeLabel: string;
    confirmLabel: string;
    cancelLabel: string;
    detailsTitle: string;
  };
  a11y: {
    mainNavigation: string;
    breadcrumb: string;
    statusAnnouncementPrefix: string;
    languageSwitchedRu: string;
    languageSwitchedEn: string;
    reducedMotionOn: string;
    reducedMotionOff: string;
    loadingData: string;
  };
  errors: Record<string, string>;
}

const DICTIONARIES: Record<Locale, Translations> = { ru, en };

export function normalizeLocale(
  raw: string | null | undefined,
  fallback: Locale = "ru",
): Locale {
  if (!raw) {
    return fallback;
  }
  const lowered = raw.trim().toLowerCase();
  if (lowered === "en" || lowered.startsWith("en-")) {
    return "en";
  }
  if (lowered === "ru" || lowered.startsWith("ru-")) {
    return "ru";
  }
  return fallback;
}

export function getTranslations(locale: Locale): Translations {
  return DICTIONARIES[locale] ?? ru;
}

export function formatUtcDateTime(
  isoUtc: string | null | undefined,
  locale: Locale,
): string {
  const dict = getTranslations(locale);
  if (!isoUtc || !isoUtc.trim()) {
    return dict.home.neverObserved;
  }
  const date = new Date(isoUtc);
  if (Number.isNaN(date.getTime())) {
    return dict.home.neverObserved;
  }
  try {
    const intlLocale = locale === "ru" ? "ru-RU" : "en-US";
    const formatted = new Intl.DateTimeFormat(intlLocale, {
      dateStyle: "medium",
      timeStyle: "short",
      timeZone: "UTC",
    }).format(date);
    return `${formatted} UTC`;
  } catch {
    return `${date.toISOString().slice(0, 16).replace("T", " ")} UTC`;
  }
}

export function translateErrorCode(
  code: string | null | undefined,
  locale: Locale,
): string {
  const dict = getTranslations(locale);
  if (!code) {
    return dict.errors.DEFAULT;
  }
  const normalized = code.trim().toUpperCase();
  return dict.errors[normalized] ?? dict.errors.DEFAULT;
}

export interface I18nContextValue {
  locale: Locale;
  t: Translations;
  formatUtcDateTime: (isoUtc: string | null | undefined) => string;
  translateErrorCode: (code: string | null | undefined) => string;
}

export function createI18nValue(locale: Locale): I18nContextValue {
  return {
    locale,
    t: getTranslations(locale),
    formatUtcDateTime: (isoUtc) => formatUtcDateTime(isoUtc, locale),
    translateErrorCode: (code) => translateErrorCode(code, locale),
  };
}

export const I18nContext = createContext<I18nContextValue>(createI18nValue("ru"));

export function I18nProvider({
  locale,
  children,
}: {
  locale: Locale;
  children: ReactNode;
}) {
  return createElement(I18nContext.Provider, { value: createI18nValue(locale) }, children);
}

export function useI18n(): I18nContextValue {
  return useContext(I18nContext);
}

export { en, ru };
