/**
 * DEV-27 Wave 2 (S2 ownership): Community Home, Published Rules & Description Settings
 * (`FC-ENTRY-HOME`).
 *
 * Security & UX invariants:
 * - Reads authoritative server state via `CR-03.home.read.v1`, `CR-01.settings.read.v1`,
 *   and `CR-04.onboarding.projection.v1` (`SELF` & `EDITOR` views).
 * - Strictly separates the Public Community Projection from the Personal Onboarding
 *   Status Projection (shown ONLY when `session.authenticated`, caller-only data,
 *   zero other users' data).
 * - Renders actual published `rules.rules_text` cleanly into structured sections with
 *   explicit language label (`RU`/`EN`) and `rules_version` — never hardcoded rules
 *   and never auto-checked rules consent.
 * - Inline Description Editor is rendered ONLY when server capability
 *   `can_configure_settings` (role-free `settings.configure`) is true, guarded by
 *   `StepUpPanel` (`CR-01.settings.update.v1` intent bound to `community_id`), and
 *   explicitly clarifies that description updates never modify permissions.
 * - Zero browser Web Storage or URL secret persistence; compact mobile-first
 *   layout (`320px`-safe, `>= 44px` touch targets, zero raw ID clutter).
 */
import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent } from "react";
import { isApiError } from "../api/client";
import {
  containsHtmlOrForbiddenControl,
  normalizeNfcTrim,
  parseFormText,
  readCommunityHome,
  readOnboardingProjection,
  readSettings,
  scalarLength,
  updateCommunityDescription,
} from "../api/onboarding";
import type {
  ApiError,
  HomeReadResult,
  OnboardingEditorProjection,
  OnboardingSelfProjection,
  OnboardingStateValue,
  ScopeSelector,
  SettingsReadResult,
} from "../api/types";
import { useLiveAnnouncer } from "../components/LiveAnnouncer";
import {
  EmptyState,
  ErrorState,
  LoadingState,
  OfflineLimitedBanner,
  UnknownOutcomeBanner,
} from "../components/StateViews";
import { StatusBadge, type StatusTone } from "../components/StatusBadge";
import { StepUpPanel, type StepUpReadyPayload } from "../components/StepUpPanel";
import { useI18n, type Locale } from "../i18n";
import { useHome } from "../state/homeContext";
import { useSession } from "../state/sessionContext";

const MAX_DESCRIPTION_SCALARS = 1024;

export interface CommunityHomeViewProps {
  readonly onNavigateForms?: () => void;
  readonly onNavigateOnboarding?: (communityId: string) => void;
  readonly onNavigateSettings?: () => void;
  readonly initialCommunityId?: string;
}

interface CommunityOption {
  readonly id: string;
  readonly labelRu: string;
  readonly labelEn: string;
}

interface CommunityHomeCopy {
  readonly screenTitle: string;
  readonly screenSubtitle: string;
  readonly refreshBtn: string;
  readonly settingsBtn: string;
  readonly selectorLabel: string;
  readonly publicSectionBadge: string;
  readonly descriptionLabel: string;
  readonly editDescriptionBtn: string;
  readonly closeEditorBtn: string;
  readonly editorTitle: string;
  readonly editorPermissionNotice: string;
  readonly editorInputLabel: string;
  readonly editorPlaceholder: string;
  readonly editorCharsRemaining: string;
  readonly editorSaveBtn: string;
  readonly editorSavingBtn: string;
  readonly editorCancelBtn: string;
  readonly editorStepUpHint: string;
  readonly editorSavedNotice: string;
  readonly editorVersionConflictHint: string;
  readonly editorEmptyError: string;
  readonly editorTooLongError: string;
  readonly editorForbiddenCharsError: string;
  readonly rulesSectionTitle: string;
  readonly rulesVersionPrefix: string;
  readonly rulesLangRu: string;
  readonly rulesLangEn: string;
  readonly rulesFallbackNotice: string;
  readonly rulesHeadingLabel: string;
  readonly rulesIntroLabel: string;
  readonly rulesQuestionLabel: string;
  readonly rulesBodyLabel: string;
  readonly unconfiguredTitle: string;
  readonly unconfiguredBody: string;
  readonly openFormsBtn: string;
  readonly manageFormsBtn: string;
  readonly personalSectionBadge: string;
  readonly personalSectionTitle: string;
  readonly personalScopeNote: string;
  readonly onboardingStatusLabel: string;
  readonly onboardingHonestNote: string;
  readonly decisionStatusLabel: string;
  readonly decisionHonestNote: string;
  readonly decisionReasonPrefix: string;
  readonly decisionPending: string;
  readonly decisionApproved: string;
  readonly decisionApprovedOverridden: string;
  readonly decisionDeclined: string;
  readonly decisionDeclinedOverridden: string;
  readonly decisionCancelled: string;
  readonly decisionExpired: string;
  readonly decisionNextAwaiting: string;
  readonly decisionNextApprovedStrict: string;
  readonly decisionNextApprovedFlexible: string;
  readonly decisionNextApprovedGeneric: string;
  readonly decisionNextObserved: string;
  readonly decisionNextDeclined: string;
  readonly decisionNextCancelled: string;
  readonly decisionNextExpired: string;
  readonly viewDecisionStatusBtn: string;
  readonly grantStatusLabel: string;
  readonly grantHonestNote: string;
  readonly observationStatusLabel: string;
  readonly observationHonestNote: string;
  readonly observedAtLabel: string;
  readonly expiresAtLabel: string;
  readonly submittedAtLabel: string;
  readonly publicVisitorCardTitle: string;
  readonly publicVisitorCardBody: string;
  readonly startOnboardingBtn: string;
  readonly resumeOnboardingBtn: string;
  readonly restartOnboardingBtn: string;
  readonly viewOnboardingBtn: string;
  readonly unavailableOnboardingHint: string;
  readonly pubPublished: string;
  readonly pubUnconfigured: string;
  readonly stateNotStarted: string;
  readonly stateInProgress: string;
  readonly stateSubmitted: string;
  readonly stateExpired: string;
  readonly grantNone: string;
  readonly grantPending: string;
  readonly grantGranted: string;
  readonly grantExpired: string;
  readonly grantRevoked: string;
  readonly obsPresent: string;
  readonly obsAbsent: string;
  readonly obsUnknown: string;
  readonly loadingLabel: string;
  readonly unknownUpdateTitle: string;
}

const COPY: Record<Locale, CommunityHomeCopy> = {
  ru: {
    screenTitle: "Главная сообщества",
    screenSubtitle: "Публичное описание, опубликованные правила и ваш личный статус вступления.",
    refreshBtn: "Обновить",
    settingsBtn: "Настройки",
    selectorLabel: "Сообщество",
    publicSectionBadge: "Публичная информация",
    descriptionLabel: "Описание",
    editDescriptionBtn: "Редактировать описание",
    closeEditorBtn: "Скрыть редактор",
    editorTitle: "Редактирование описания сообщества",
    editorPermissionNotice:
      "Изменение описания обновляет только публичный текст сообщества и не изменяет роли, права или доступы.",
    editorInputLabel: "Публичное описание (простой текст, без HTML)",
    editorPlaceholder: "Кратко опишите назначение сообщества и правила общения…",
    editorCharsRemaining: "Символов",
    editorSaveBtn: "Сохранить описание",
    editorSavingBtn: "Сохраняем…",
    editorCancelBtn: "Отмена",
    editorStepUpHint:
      "Для сохранения требуется свежее одноразовое подтверждение Step-Up для этого сообщества.",
    editorSavedNotice: "Описание сообщества сохранено на сервере.",
    editorVersionConflictHint:
      "Описание было обновлено в другом сеансе. Обновите страницу перед повторным сохранением.",
    editorEmptyError: "Описание не может быть пустым.",
    editorTooLongError: "Описание превышает предел в 1024 символа.",
    editorForbiddenCharsError: "Уберите угловые скобки (<, >) и недопустимые управляющие символы.",
    rulesSectionTitle: "Опубликованные правила сообщества",
    rulesVersionPrefix: "Версия правил",
    rulesLangRu: "Язык: Русский (RU)",
    rulesLangEn: "Язык: English (EN)",
    rulesFallbackNotice:
      "Отображается базовая языковая версия правил, опубликованная владельцем.",
    rulesHeadingLabel: "Заголовок",
    rulesIntroLabel: "Вступление",
    rulesQuestionLabel: "Вопрос анкеты",
    rulesBodyLabel: "Правила участия",
    unconfiguredTitle: "Вступление временно недоступно",
    unconfiguredBody:
      "Для этого сообщества ещё не опубликована анкета и правила вступления. После публикации здесь появятся актуальные правила и кнопка старта.",
    openFormsBtn: "Настроить анкету",
    manageFormsBtn: "Анкета и правила",
    personalSectionBadge: "Только вы",
    personalSectionTitle: "Ваш статус вступления",
    personalScopeNote:
      "Показаны только ваши собственные статусы. Данные других участников скрыты.",
    onboardingStatusLabel: "Анкета вступления",
    onboardingHonestNote:
      "Отправка анкеты не означает одобрение заявки или фактическое членство в чате.",
    decisionStatusLabel: "Решение о допуске",
    decisionHonestNote:
      "Актуальный статус из очереди рассмотрения; членство в Telegram отслеживается отдельно.",
    decisionReasonPrefix: "Причина",
    decisionPending: "Ожидает рассмотрения",
    decisionApproved: "Заявка одобрена",
    decisionApprovedOverridden: "Одобрена (пересмотрено владельцем)",
    decisionDeclined: "Заявка отклонена",
    decisionDeclinedOverridden: "Отклонена (пересмотрено владельцем)",
    decisionCancelled: "Заявка отменена",
    decisionExpired: "Срок заявки истёк",
    decisionNextAwaiting: "Заявка находится в очереди рассмотрения.",
    decisionNextApprovedStrict: "Ожидается синхронизация защищённого входа в Telegram.",
    decisionNextApprovedFlexible: "Ожидается завершение гибкой синхронизации входа.",
    decisionNextApprovedGeneric: "Фактическое членство в Telegram подтверждается отдельно.",
    decisionNextObserved: "Членство в чате подтверждено наблюдением Telegram.",
    decisionNextDeclined: "Ознакомьтесь с причиной решения или подайте новую заявку.",
    decisionNextCancelled: "Заявка отменена заявителем.",
    decisionNextExpired: "Начните новую попытку по актуальным правилам.",
    viewDecisionStatusBtn: "Статус решения",
    grantStatusLabel: "Доступ (грант)",
    grantHonestNote:
      "Отдельный серверный статус допуска; не выдаётся автоматически при отправке анкеты.",
    observationStatusLabel: "Наблюдение в Telegram",
    observationHonestNote:
      "Статус UNKNOWN означает отсутствие подтверждённого внешнего наблюдения в чате.",
    observedAtLabel: "Последнее наблюдение",
    expiresAtLabel: "Черновик действует до",
    submittedAtLabel: "Анкета отправлена",
    publicVisitorCardTitle: "Личный статус скрыт",
    publicVisitorCardBody:
      "Вы просматриваете открытую карточку сообщества. Войдите в сессию, чтобы увидеть свой статус вступления и пройти анкету.",
    startOnboardingBtn: "Начать вступление",
    resumeOnboardingBtn: "Продолжить анкету",
    restartOnboardingBtn: "Начать анкету заново",
    viewOnboardingBtn: "Статус анкеты",
    unavailableOnboardingHint:
      "Кнопка вступления станет активна после публикации правил сообщества.",
    pubPublished: "Опубликовано",
    pubUnconfigured: "Не настроено",
    stateNotStarted: "Не начато",
    stateInProgress: "В процессе",
    stateSubmitted: "Отправлено",
    stateExpired: "Срок истёк",
    grantNone: "Нет доступа",
    grantPending: "Ожидает решения",
    grantGranted: "Доступ выдан",
    grantExpired: "Срок истёк",
    grantRevoked: "Отозван",
    obsPresent: "Подтверждено в чате",
    obsAbsent: "Нет в чате",
    obsUnknown: "Не подтверждено (UNKNOWN)",
    loadingLabel: "Загружаем данные сообщества…",
    unknownUpdateTitle: "Сохранение описания сообщества",
  },
  en: {
    screenTitle: "Community Home",
    screenSubtitle: "Public description, published rules, and your personal onboarding status.",
    refreshBtn: "Refresh",
    settingsBtn: "Settings",
    selectorLabel: "Community",
    publicSectionBadge: "Public Info",
    descriptionLabel: "Description",
    editDescriptionBtn: "Edit Description",
    closeEditorBtn: "Close Editor",
    editorTitle: "Edit Community Description",
    editorPermissionNotice:
      "Updating the description changes public presentation text only and never modifies roles, capabilities, or access grants.",
    editorInputLabel: "Public description (plain text, no HTML)",
    editorPlaceholder: "Briefly describe the community purpose and expectations…",
    editorCharsRemaining: "Characters",
    editorSaveBtn: "Save Description",
    editorSavingBtn: "Saving…",
    editorCancelBtn: "Cancel",
    editorStepUpHint:
      "A fresh single-use Step-Up proof bound to this community is required before saving.",
    editorSavedNotice: "Community description saved on server.",
    editorVersionConflictHint:
      "The description was updated elsewhere. Refresh to load the latest version before saving again.",
    editorEmptyError: "Description cannot be empty.",
    editorTooLongError: "Description exceeds the 1024-character limit.",
    editorForbiddenCharsError: "Remove angle brackets (<, >) and unsupported control characters.",
    rulesSectionTitle: "Published Community Rules",
    rulesVersionPrefix: "Rules version",
    rulesLangRu: "Language: Russian (RU)",
    rulesLangEn: "Language: English (EN)",
    rulesFallbackNotice:
      "Showing the fallback rules language published by the community owner.",
    rulesHeadingLabel: "Heading",
    rulesIntroLabel: "Introduction",
    rulesQuestionLabel: "Onboarding Question",
    rulesBodyLabel: "Community Rules",
    unconfiguredTitle: "Onboarding Currently Unavailable",
    unconfiguredBody:
      "This community does not have a published onboarding form and rules yet. Once published, the rules and entry button will appear here.",
    openFormsBtn: "Configure Form",
    manageFormsBtn: "Form & Rules",
    personalSectionBadge: "Only You",
    personalSectionTitle: "Your Onboarding Status",
    personalScopeNote:
      "Shows your own status only. No other member records are exposed here.",
    onboardingStatusLabel: "Onboarding Form",
    onboardingHonestNote:
      "Submitting the form does not grant access or confirm Telegram chat membership.",
    decisionStatusLabel: "Admission Decision",
    decisionHonestNote:
      "Live status from the decision queue; Telegram chat membership is tracked separately.",
    decisionReasonPrefix: "Reason",
    decisionPending: "Pending review",
    decisionApproved: "Approved",
    decisionApprovedOverridden: "Approved (Owner override)",
    decisionDeclined: "Declined",
    decisionDeclinedOverridden: "Declined (Owner override)",
    decisionCancelled: "Cancelled",
    decisionExpired: "Expired",
    decisionNextAwaiting: "Your request is awaiting reviewer decision.",
    decisionNextApprovedStrict: "Awaiting protected Telegram join synchronization.",
    decisionNextApprovedFlexible: "Awaiting flexible entry synchronization.",
    decisionNextApprovedGeneric: "Telegram chat membership is confirmed independently.",
    decisionNextObserved: "Telegram chat membership confirmed by observation.",
    decisionNextDeclined: "Review the decline reason or submit a new application.",
    decisionNextCancelled: "Request was cancelled by the applicant.",
    decisionNextExpired: "Start a fresh attempt under current rules.",
    viewDecisionStatusBtn: "Decision Status",
    grantStatusLabel: "Access Grant",
    grantHonestNote:
      "Separate server authorization state; never granted automatically upon form submission.",
    observationStatusLabel: "Telegram Observation",
    observationHonestNote:
      "UNKNOWN means external chat presence has not been confirmed by the server.",
    observedAtLabel: "Last Observed",
    expiresAtLabel: "Draft expires at",
    submittedAtLabel: "Submitted at",
    publicVisitorCardTitle: "Personal Status Hidden",
    publicVisitorCardBody:
      "You are viewing the public community card. Sign in to check your personal onboarding status and submit the form.",
    startOnboardingBtn: "Start Onboarding",
    resumeOnboardingBtn: "Resume Onboarding",
    restartOnboardingBtn: "Restart Onboarding",
    viewOnboardingBtn: "View Submission Status",
    unavailableOnboardingHint:
      "Onboarding starts once community rules and form are published.",
    pubPublished: "Published",
    pubUnconfigured: "Unconfigured",
    stateNotStarted: "Not started",
    stateInProgress: "In progress",
    stateSubmitted: "Submitted",
    stateExpired: "Expired",
    grantNone: "No grant",
    grantPending: "Pending",
    grantGranted: "Granted",
    grantExpired: "Expired",
    grantRevoked: "Revoked",
    obsPresent: "Confirmed present",
    obsAbsent: "Absent",
    obsUnknown: "Unconfirmed (UNKNOWN)",
    loadingLabel: "Loading community home…",
    unknownUpdateTitle: "Save community description",
  },
};

interface CommunityDecisionSummary {
  readonly decisionState: string | null;
  readonly decisionReason: string | null;
  readonly decisionOverridden: boolean;
  readonly decisionNextStep: string | null;
}

const COMMUNITY_DECISION_STATES = new Set([
  "PENDING",
  "APPROVED",
  "DECLINED",
  "CANCELLED",
  "EXPIRED",
]);

function extractCommunityDecision(
  projection: OnboardingSelfProjection | null,
  rawResult: Record<string, unknown> | null,
): CommunityDecisionSummary {
  const selfRaw = projection ? (projection as unknown as Record<string, unknown>) : null;
  const readStr = (key: string): string | null => {
    const fromSelf = selfRaw?.[key];
    if (typeof fromSelf === "string" && fromSelf.trim().length > 0) {
      return fromSelf;
    }
    const fromTop = rawResult?.[key];
    if (typeof fromTop === "string" && fromTop.trim().length > 0) {
      return fromTop;
    }
    return null;
  };
  const rawState = readStr("decision_state");
  const normalized = rawState ? rawState.toUpperCase() : null;
  const decisionState =
    normalized && COMMUNITY_DECISION_STATES.has(normalized) ? normalized : null;

  return {
    decisionState,
    decisionReason: readStr("decision_reason"),
    decisionOverridden:
      selfRaw?.decision_overridden === true || rawResult?.decision_overridden === true,
    decisionNextStep: readStr("decision_next_step"),
  };
}

function decisionBadgeMeta(
  state: string,
  overridden: boolean,
  copy: CommunityHomeCopy,
): { tone: StatusTone; icon: string; label: string } {
  switch (state) {
    case "PENDING":
      return { tone: "warn", icon: "…", label: copy.decisionPending };
    case "APPROVED":
      return {
        tone: "ok",
        icon: "✓",
        label: overridden ? copy.decisionApprovedOverridden : copy.decisionApproved,
      };
    case "DECLINED":
      return {
        tone: "danger",
        icon: "×",
        label: overridden ? copy.decisionDeclinedOverridden : copy.decisionDeclined,
      };
    case "CANCELLED":
      return { tone: "neutral", icon: "•", label: copy.decisionCancelled };
    case "EXPIRED":
      return { tone: "warn", icon: "!", label: copy.decisionExpired };
    default:
      return { tone: "neutral", icon: "•", label: state };
  }
}

function formatCommunityDecisionNextStep(
  code: string | null,
  copy: CommunityHomeCopy,
): string | null {
  if (!code) {
    return null;
  }
  switch (code.toUpperCase()) {
    case "AWAITING_REVIEWER_DECISION":
      return copy.decisionNextAwaiting;
    case "APPROVED_AWAITING_STRICT_GUARD_JOIN_SYNC":
      return copy.decisionNextApprovedStrict;
    case "APPROVED_AWAITING_FLEXIBLE_ENTRY_SYNC":
      return copy.decisionNextApprovedFlexible;
    case "APPROVED_AWAITING_TELEGRAM_ENTRY_SYNC":
      return copy.decisionNextApprovedGeneric;
    case "TELEGRAM_MEMBERSHIP_OBSERVED":
      return copy.decisionNextObserved;
    case "DECLINED_REVIEW_REASON_OR_REAPPLY":
      return copy.decisionNextDeclined;
    case "CANCELLED_BY_APPLICANT_SUBMIT_NEW_REQUEST":
      return copy.decisionNextCancelled;
    case "EXPIRED_SUBMIT_NEW_ONBOARDING_REQUEST":
      return copy.decisionNextExpired;
    default:
      return code;
  }
}

function normalizeError(err: unknown): ApiError {
  if (isApiError(err)) {
    return err;
  }
  return {
    code: "TEMPORARILY_UNAVAILABLE",
    retryable: true,
  };
}

function onboardingBadgeMeta(
  state: OnboardingStateValue,
  copy: CommunityHomeCopy,
): { tone: StatusTone; icon: string; label: string } {
  switch (state) {
    case "NOT_STARTED":
      return { tone: "neutral", icon: "○", label: copy.stateNotStarted };
    case "IN_PROGRESS":
      return { tone: "info", icon: "…", label: copy.stateInProgress };
    case "SUBMITTED":
      return { tone: "info", icon: "i", label: copy.stateSubmitted };
    case "EXPIRED":
      return { tone: "danger", icon: "×", label: copy.stateExpired };
    default:
      return { tone: "neutral", icon: "○", label: copy.stateNotStarted };
  }
}

function grantBadgeMeta(
  state: string,
  copy: CommunityHomeCopy,
): { tone: StatusTone; icon: string; label: string } {
  switch (state) {
    case "GRANTED":
    case "ACTIVE":
      return { tone: "ok", icon: "✓", label: copy.grantGranted };
    case "PENDING":
      return { tone: "warn", icon: "!", label: copy.grantPending };
    case "EXPIRED":
      return { tone: "danger", icon: "×", label: copy.grantExpired };
    case "REVOKED":
      return { tone: "danger", icon: "×", label: copy.grantRevoked };
    case "NONE":
    default:
      return { tone: "neutral", icon: "•", label: copy.grantNone };
  }
}

function observationBadgeMeta(
  state: string,
  copy: CommunityHomeCopy,
): { tone: StatusTone; icon: string; label: string } {
  switch (state) {
    case "PRESENT":
      return { tone: "ok", icon: "✓", label: copy.obsPresent };
    case "ABSENT":
      return { tone: "warn", icon: "!", label: copy.obsAbsent };
    case "UNKNOWN":
    default:
      return { tone: "warn", icon: "?", label: copy.obsUnknown };
  }
}

function buildCommunityOptions(
  tenantId: string,
  activeCommunityId: string | null,
  initialCommunityId: string | undefined,
): readonly CommunityOption[] {
  const options: CommunityOption[] = [];
  const pushUnique = (id: string, labelRu: string, labelEn: string) => {
    if (!id.trim() || options.some((opt) => opt.id === id)) {
      return;
    }
    options.push({ id, labelRu, labelEn });
  };

  if (tenantId === "proj-alpha") {
    pushUnique("comm-alpha", "GENEZIS Alpha", "GENEZIS Alpha");
    pushUnique("comm-gamma", "GENEZIS Staging Hub", "GENEZIS Staging Hub");
  } else if (tenantId === "proj-beta") {
    pushUnique("comm-beta", "Foreign Tenant Beta", "Foreign Tenant Beta");
  }

  if (initialCommunityId) {
    pushUnique(initialCommunityId, initialCommunityId, initialCommunityId);
  }
  if (activeCommunityId) {
    pushUnique(activeCommunityId, activeCommunityId, activeCommunityId);
  }

  if (options.length === 0) {
    pushUnique("comm-alpha", "GENEZIS Alpha", "GENEZIS Alpha");
  }

  return options;
}

export function CommunityHomeView({
  onNavigateForms,
  onNavigateOnboarding,
  onNavigateSettings,
  initialCommunityId,
}: CommunityHomeViewProps) {
  const { locale, formatUtcDateTime, translateErrorCode } = useI18n();
  const { announce } = useLiveAnnouncer();
  const session = useSession();
  const home = useHome();
  const copy = COPY[locale];

  const tenantId =
    home.activeProjectId ??
    home.homeContext?.active_project_id ??
    session.defaultTenantId ??
    "proj-alpha";

  const communityOptions = useMemo(
    () =>
      buildCommunityOptions(
        tenantId,
        home.activeCommunityId ?? session.defaultCommunityId,
        initialCommunityId,
      ),
    [tenantId, home.activeCommunityId, session.defaultCommunityId, initialCommunityId],
  );

  const defaultSelectedCommunity = useMemo(() => {
    if (initialCommunityId && communityOptions.some((o) => o.id === initialCommunityId)) {
      return initialCommunityId;
    }
    const active = home.activeCommunityId ?? session.defaultCommunityId;
    if (active && communityOptions.some((o) => o.id === active)) {
      return active;
    }
    return communityOptions[0]?.id ?? "comm-alpha";
  }, [communityOptions, home.activeCommunityId, initialCommunityId, session.defaultCommunityId]);

  const [selectedCommunityId, setSelectedCommunityId] = useState<string>(defaultSelectedCommunity);
  const [loading, setLoading] = useState<boolean>(true);
  const [loadError, setLoadError] = useState<ApiError | null>(null);
  const [homeData, setHomeData] = useState<HomeReadResult | null>(null);
  const [settingsData, setSettingsData] = useState<SettingsReadResult | null>(null);
  const [selfProjection, setSelfProjection] = useState<OnboardingSelfProjection | null>(null);
  const [rawSelfProjectionResult, setRawSelfProjectionResult] = useState<Record<
    string,
    unknown
  > | null>(null);
  const [editorProjection, setEditorProjection] = useState<OnboardingEditorProjection | null>(null);

  // Authorized inline description editor state (Step-Up proof strictly in memory)
  const [editingDescription, setEditingDescription] = useState<boolean>(false);
  const [draftDescription, setDraftDescription] = useState<string>("");
  const [stepUpProof, setStepUpProof] = useState<StepUpReadyPayload | null>(null);
  const [savingDescription, setSavingDescription] = useState<boolean>(false);
  const [saveError, setSaveError] = useState<ApiError | null>(null);
  const [saveUnknownCorrelationId, setSaveUnknownCorrelationId] = useState<string | null>(null);
  const [saveNotice, setSaveNotice] = useState<string | null>(null);

  const loadGenerationRef = useRef<number>(0);
  const prevInitialCommunityRef = useRef<string | undefined>(initialCommunityId);

  const scope = useMemo<ScopeSelector>(
    () => ({ kind: "TENANT", tenant_id: tenantId }),
    [tenantId],
  );

  const isReadOnlyOffline = home.isOffline || home.viewState === "OFFLINE_LIMITED";

  useEffect(() => {
    if (initialCommunityId && initialCommunityId !== prevInitialCommunityRef.current) {
      prevInitialCommunityRef.current = initialCommunityId;
      setSelectedCommunityId(initialCommunityId);
    }
  }, [initialCommunityId]);

  useEffect(() => {
    if (!communityOptions.some((o) => o.id === selectedCommunityId)) {
      setSelectedCommunityId(defaultSelectedCommunity);
    }
  }, [communityOptions, defaultSelectedCommunity, selectedCommunityId]);

  // Reset inline editor and clear any in-memory Step-Up proof on community/session switch.
  useEffect(() => {
    setEditingDescription(false);
    setStepUpProof(null);
    setSaveError(null);
    setSaveUnknownCorrelationId(null);
    setSaveNotice(null);
  }, [selectedCommunityId, tenantId, session.authenticated, session.subjectId]);

  const loadCommunityData = useCallback(async () => {
    const gen = loadGenerationRef.current + 1;
    loadGenerationRef.current = gen;

    if (typeof navigator !== "undefined" && !navigator.onLine) {
      setLoading(false);
      return;
    }

    setLoading(true);
    setLoadError(null);

    try {
      const homeEnv = await readCommunityHome(scope, selectedCommunityId);
      if (loadGenerationRef.current !== gen) {
        return;
      }
      setHomeData(homeEnv.result);

      if (session.authenticated) {
        const [editorRes, selfRes, settingsRes] = await Promise.allSettled([
          readOnboardingProjection({
            scope,
            community_id: selectedCommunityId,
            view: "EDITOR",
          }),
          readOnboardingProjection({
            scope,
            community_id: selectedCommunityId,
            view: "SELF",
          }),
          readSettings(scope, selectedCommunityId),
        ]);

        if (loadGenerationRef.current !== gen) {
          return;
        }

        if (editorRes.status === "fulfilled") {
          setEditorProjection(editorRes.value.result.editor ?? null);
        } else {
          setEditorProjection(null);
        }

        if (selfRes.status === "fulfilled") {
          setSelfProjection(selfRes.value.result.self ?? null);
          setRawSelfProjectionResult(
            selfRes.value.result as unknown as Record<string, unknown>,
          );
        } else {
          setSelfProjection(null);
          setRawSelfProjectionResult(null);
        }

        if (settingsRes.status === "fulfilled") {
          setSettingsData(settingsRes.value.result);
        } else {
          setSettingsData(null);
        }
      } else {
        setEditorProjection(null);
        setSelfProjection(null);
        setRawSelfProjectionResult(null);
        setSettingsData(null);
      }
    } catch (rawErr) {
      if (loadGenerationRef.current !== gen) {
        return;
      }
      const err = normalizeError(rawErr);
      setLoadError(err);
      setHomeData(null);
      setEditorProjection(null);
      setSelfProjection(null);
      setRawSelfProjectionResult(null);
      setSettingsData(null);
    } finally {
      if (loadGenerationRef.current === gen) {
        setLoading(false);
      }
    }
  }, [scope, selectedCommunityId, session.authenticated]);

  useEffect(() => {
    void loadCommunityData();
  }, [loadCommunityData, locale]);

  // Role-free server-evaluated capability check for description editing.
  const canConfigureSettings = useMemo(() => {
    if (!session.authenticated || isReadOnlyOffline) {
      return false;
    }
    if (editorProjection) {
      return editorProjection.capabilities.can_configure_settings;
    }
    return Boolean(
      homeData?.permitted_actions.some((a) => a.command_id === "CR-01.settings.update.v1"),
    );
  }, [editorProjection, homeData, isReadOnlyOffline, session.authenticated]);

  const canManageForms = useMemo(() => {
    if (!session.authenticated || isReadOnlyOffline) {
      return false;
    }
    if (editorProjection) {
      const c = editorProjection.capabilities;
      return c.can_draft || c.can_preview || c.can_publish || c.can_list_versions;
    }
    return Boolean(
      homeData?.permitted_actions.some(
        (a) =>
          a.command_id === "CR-04.form.draft.save.v1" ||
          a.command_id === "CR-04.form.publish.v1" ||
          a.command_id === "CR-04.form.versions.list.v1",
      ),
    );
  }, [editorProjection, homeData, isReadOnlyOffline, session.authenticated]);

  const currentCommunityVersion =
    settingsData?.community?.version ?? editorProjection?.community_version ?? 1;

  const currentDescription =
    settingsData?.community?.description ?? homeData?.description ?? "";

  const normalizedDraft = useMemo(
    () => normalizeNfcTrim(draftDescription),
    [draftDescription],
  );
  const draftScalarCount = useMemo(() => scalarLength(normalizedDraft), [normalizedDraft]);

  const draftValidationError = useMemo(() => {
    if (containsHtmlOrForbiddenControl(draftDescription)) {
      return copy.editorForbiddenCharsError;
    }
    if (draftScalarCount === 0) {
      return copy.editorEmptyError;
    }
    if (draftScalarCount > MAX_DESCRIPTION_SCALARS) {
      return copy.editorTooLongError;
    }
    return null;
  }, [
    copy.editorEmptyError,
    copy.editorForbiddenCharsError,
    copy.editorTooLongError,
    draftDescription,
    draftScalarCount,
  ]);

  const handleToggleEditor = () => {
    if (!canConfigureSettings) {
      return;
    }
    if (!editingDescription) {
      setDraftDescription(currentDescription);
      setStepUpProof(null);
      setSaveError(null);
      setSaveUnknownCorrelationId(null);
      setSaveNotice(null);
      setEditingDescription(true);
    } else {
      setEditingDescription(false);
      setStepUpProof(null);
      setSaveError(null);
      setSaveUnknownCorrelationId(null);
    }
  };

  const handleSaveDescription = async (ev: FormEvent) => {
    ev.preventDefault();
    if (
      savingDescription ||
      isReadOnlyOffline ||
      !canConfigureSettings ||
      draftValidationError !== null ||
      !stepUpProof
    ) {
      return;
    }

    setSavingDescription(true);
    setSaveError(null);
    setSaveUnknownCorrelationId(null);
    setSaveNotice(null);

    try {
      await updateCommunityDescription({
        scope,
        community_id: selectedCommunityId,
        description: normalizedDraft,
        expected_version: currentCommunityVersion,
        proof_id: stepUpProof.proofId,
      });

      // Immediately clear single-use Step-Up proof from memory after consumption.
      setStepUpProof(null);
      setEditingDescription(false);
      setSaveNotice(copy.editorSavedNotice);
      announce(copy.editorSavedNotice, "polite");

      await loadCommunityData();
      void home.refreshHome();
    } catch (rawErr) {
      const err = normalizeError(rawErr);
      if (err.unknown) {
        setSaveUnknownCorrelationId(err.correlation_id ?? null);
      } else {
        setSaveError(err);
      }
      // Clear consumed, expired, or mismatched single-use proof so user mints a fresh one.
      if (
        err.code === "INVALID_STATE" ||
        err.code === "CHALLENGE_EXPIRED" ||
        err.code === "FORBIDDEN"
      ) {
        setStepUpProof(null);
      }
      announce(translateErrorCode(err.code), "assertive");
    } finally {
      setSavingDescription(false);
    }
  };

  const parsedRules = useMemo(() => {
    if (!homeData || homeData.publication_state !== "PUBLISHED" || !homeData.rules) {
      return null;
    }
    return parseFormText(homeData.rules.rules_text);
  }, [homeData]);

  const personalOnboardingState: OnboardingStateValue =
    selfProjection?.state ?? homeData?.onboarding.state ?? "NOT_STARTED";
  const personalDecision = useMemo(
    () => extractCommunityDecision(selfProjection, rawSelfProjectionResult),
    [selfProjection, rawSelfProjectionResult],
  );
  const personalDecisionBadge = personalDecision.decisionState
    ? decisionBadgeMeta(personalDecision.decisionState, personalDecision.decisionOverridden, copy)
    : null;
  const personalDecisionNextStep = formatCommunityDecisionNextStep(
    personalDecision.decisionNextStep,
    copy,
  );
  const personalGrantState = selfProjection?.grant_state ?? homeData?.grant.state ?? "NONE";
  const personalObservationState =
    selfProjection?.membership_observation ?? homeData?.observation ?? "UNKNOWN";
  const personalObservedAt = homeData?.observed_at ?? null;

  const onboardingBadge = onboardingBadgeMeta(personalOnboardingState, copy);
  const grantBadge = grantBadgeMeta(personalGrantState, copy);
  const observationBadge = observationBadgeMeta(personalObservationState, copy);

  const onboardingCtaLabel = useMemo(() => {
    switch (personalOnboardingState) {
      case "IN_PROGRESS":
        return copy.resumeOnboardingBtn;
      case "EXPIRED":
        return copy.restartOnboardingBtn;
      case "SUBMITTED":
        return copy.viewOnboardingBtn;
      case "NOT_STARTED":
      default:
        return copy.startOnboardingBtn;
    }
  }, [
    copy.restartOnboardingBtn,
    copy.resumeOnboardingBtn,
    copy.startOnboardingBtn,
    copy.viewOnboardingBtn,
    personalOnboardingState,
  ]);

  const isPublished = homeData?.publication_state === "PUBLISHED" && homeData.rules !== null;
  const canStartOnboarding =
    isPublished &&
    !isReadOnlyOffline &&
    Boolean(onNavigateOnboarding) &&
    (!session.authenticated ||
      (editorProjection ? editorProjection.capabilities.can_start_onboarding : true));

  const rulesLanguageLabel =
    homeData?.rules?.locale === "en" ? copy.rulesLangEn : copy.rulesLangRu;

  return (
    <section
      className="stack-md"
      data-testid="community-home-view"
      aria-labelledby="community-home-heading"
    >
      {/* Header & Community Selector Card */}
      <div className="card stack-sm">
        <div className="row-between">
          <div style={{ minWidth: 0 }}>
            <h1
              id="community-home-heading"
              data-route-heading="true"
              style={{ margin: 0, fontSize: "1.25rem" }}
            >
              {copy.screenTitle}
            </h1>
            <p className="text-muted text-sm" style={{ margin: "4px 0 0" }}>
              {copy.screenSubtitle}
            </p>
          </div>
          <div className="row-wrap">
            <button
              type="button"
              className="btn btn-secondary touch-target"
              style={{ minHeight: "44px", minWidth: "44px" }}
              disabled={loading || isReadOnlyOffline}
              onClick={() => void loadCommunityData()}
              data-testid="community-home-refresh-btn"
            >
              {copy.refreshBtn}
            </button>
            {onNavigateSettings && (
              <button
                type="button"
                className="btn btn-secondary touch-target"
                style={{ minHeight: "44px", minWidth: "44px" }}
                onClick={onNavigateSettings}
                data-testid="community-home-settings-btn"
              >
                {copy.settingsBtn}
              </button>
            )}
          </div>
        </div>

        {/* Community Switcher */}
        {communityOptions.length > 1 && (
          <div className="stack-xs">
            <span className="text-xs text-muted">{copy.selectorLabel}</span>
            <div
              role="group"
              aria-label={copy.selectorLabel}
              className="row-wrap"
              data-testid="community-selector"
            >
              {communityOptions.map((option) => {
                const selected = option.id === selectedCommunityId;
                return (
                  <button
                    key={option.id}
                    type="button"
                    aria-pressed={selected}
                    className={`btn touch-target ${selected ? "btn-primary" : "btn-secondary"}`}
                    style={{ minHeight: "44px", flex: "1 1 132px" }}
                    disabled={loading}
                    onClick={() => setSelectedCommunityId(option.id)}
                    data-testid={`community-option-${option.id}`}
                  >
                    {locale === "ru" ? option.labelRu : option.labelEn}
                  </button>
                );
              })}
            </div>
          </div>
        )}
      </div>

      {/* Transport / Offline / Loading States */}
      {isReadOnlyOffline && (
        <OfflineLimitedBanner
          cachedAt={home.offlineSnapshot?.cachedAt}
          scopeLabel={home.offlineSnapshot?.name ?? selectedCommunityId}
          onRetry={() => void loadCommunityData()}
        />
      )}

      {loading && <LoadingState message={copy.loadingLabel} testId="community-home-loading" />}

      {!loading && loadError && loadError.unknown && (
        <UnknownOutcomeBanner
          operationLabel={copy.screenTitle}
          correlationId={loadError.correlation_id}
          onCheckState={() => void loadCommunityData()}
          testId="community-home-unknown"
        />
      )}

      {!loading && loadError && !loadError.unknown && (
        <ErrorState
          code={loadError.code}
          correlationId={loadError.correlation_id}
          retryable={loadError.retryable}
          onRetry={() => void loadCommunityData()}
          testId="community-home-error"
        />
      )}

      {/* =====================================================================
          SECTION 1: PUBLIC COMMUNITY PROJECTION (Strictly Separate From Self)
         ===================================================================== */}
      {!loading && homeData && (
        <section
          className="card stack-sm"
          data-testid="community-public-card"
          aria-labelledby="community-public-heading"
        >
          <div className="row-between">
            <StatusBadge
              tone="info"
              icon="i"
              label={copy.publicSectionBadge}
              testId="community-public-scope-badge"
            />
            {isPublished ? (
              <StatusBadge
                tone="ok"
                icon="✓"
                label={copy.pubPublished}
                testId="community-publication-badge"
              />
            ) : (
              <StatusBadge
                tone="warn"
                icon="!"
                label={copy.pubUnconfigured}
                testId="community-publication-badge"
              />
            )}
          </div>

          <div className="stack-xs">
            <h2
              id="community-public-heading"
              data-testid="community-home-name"
              style={{ margin: 0, fontSize: "1.125rem", overflowWrap: "anywhere" }}
            >
              {homeData.name}
            </h2>
            <span className="text-xs text-muted">{copy.descriptionLabel}</span>
            <p
              data-testid="community-description-text"
              className="text-sm"
              style={{ margin: 0, whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}
            >
              {currentDescription}
            </p>
          </div>

          {saveNotice && (
            <div
              className="card-subtle state-panel--ok text-xs"
              role="status"
              aria-live="polite"
              data-testid="community-description-saved-notice"
            >
              {saveNotice}
            </div>
          )}

          {/* Authorized Inline Description Editor Toggle (Role-Free Server Capability) */}
          {canConfigureSettings && (
            <div className="stack-sm">
              <div className="row-wrap">
                <button
                  type="button"
                  className="btn btn-secondary touch-target"
                  style={{ minHeight: "44px" }}
                  aria-expanded={editingDescription}
                  onClick={handleToggleEditor}
                  data-testid="community-edit-description-toggle"
                >
                  {editingDescription ? copy.closeEditorBtn : copy.editDescriptionBtn}
                </button>
              </div>

              {editingDescription && (
                <form
                  className="card-subtle stack-sm"
                  onSubmit={(ev) => void handleSaveDescription(ev)}
                  noValidate
                  data-testid="community-description-editor-form"
                >
                  <div className="stack-xs">
                    <strong className="text-sm">{copy.editorTitle}</strong>
                    <p
                      className="text-xs text-muted"
                      style={{ margin: 0 }}
                      data-testid="community-description-permission-notice"
                    >
                      {copy.editorPermissionNotice}
                    </p>
                  </div>

                  <label className="stack-xs" htmlFor="community-description-textarea">
                    <span className="text-xs" style={{ fontWeight: 600 }}>
                      {copy.editorInputLabel}
                    </span>
                    <textarea
                      id="community-description-textarea"
                      rows={4}
                      value={draftDescription}
                      onChange={(ev) => setDraftDescription(ev.target.value)}
                      placeholder={copy.editorPlaceholder}
                      disabled={savingDescription || isReadOnlyOffline}
                      data-testid="community-description-input"
                      style={{
                        width: "100%",
                        boxSizing: "border-box",
                        padding: "10px",
                        borderRadius: "8px",
                        border: "1px solid var(--border-subtle, #CBD5E1)",
                        fontFamily: "inherit",
                        fontSize: "0.9375rem",
                        resize: "vertical",
                      }}
                    />
                    <span className="text-xs text-muted">
                      {copy.editorCharsRemaining}: {draftScalarCount} / {MAX_DESCRIPTION_SCALARS}
                    </span>
                  </label>

                  {draftValidationError && (
                    <div
                      className="card-subtle state-panel--danger text-xs"
                      role="alert"
                      data-testid="community-description-validation-error"
                    >
                      {draftValidationError}
                    </div>
                  )}

                  {saveUnknownCorrelationId !== null && (
                    <UnknownOutcomeBanner
                      operationLabel={copy.unknownUpdateTitle}
                      correlationId={saveUnknownCorrelationId}
                      onCheckState={() => void loadCommunityData()}
                      testId="community-description-unknown"
                    />
                  )}

                  {saveError && (
                    <ErrorState
                      code={saveError.code}
                      detail={
                        saveError.code === "VERSION_CONFLICT"
                          ? copy.editorVersionConflictHint
                          : undefined
                      }
                      correlationId={saveError.correlation_id}
                      retryable={saveError.code === "VERSION_CONFLICT" || saveError.retryable}
                      onRetry={
                        saveError.code === "VERSION_CONFLICT"
                          ? () => void loadCommunityData()
                          : undefined
                      }
                      testId="community-description-save-error"
                    />
                  )}

                  {/* Intent-Bound Single-Use Step-Up Proof Panel */}
                  <StepUpPanel
                    scope={scope}
                    intentCommandId="CR-01.settings.update.v1"
                    intentTargetId={selectedCommunityId}
                    testIdPrefix="community-desc-stepup"
                    disabled={savingDescription || isReadOnlyOffline}
                    onReady={(payload) => {
                      setStepUpProof(payload);
                      setSaveError(null);
                    }}
                  />

                  {!stepUpProof && (
                    <p className="text-xs text-muted" style={{ margin: 0 }}>
                      {copy.editorStepUpHint}
                    </p>
                  )}

                  <div className="row-wrap">
                    <button
                      type="submit"
                      className="btn btn-primary touch-target"
                      style={{ minHeight: "44px", flex: "1 1 160px" }}
                      disabled={
                        savingDescription ||
                        isReadOnlyOffline ||
                        draftValidationError !== null ||
                        !stepUpProof
                      }
                      data-testid="community-description-save-btn"
                    >
                      {savingDescription ? copy.editorSavingBtn : copy.editorSaveBtn}
                    </button>
                    <button
                      type="button"
                      className="btn btn-secondary touch-target"
                      style={{ minHeight: "44px" }}
                      disabled={savingDescription}
                      onClick={() => {
                        setEditingDescription(false);
                        setStepUpProof(null);
                        setSaveError(null);
                      }}
                      data-testid="community-description-cancel-btn"
                    >
                      {copy.editorCancelBtn}
                    </button>
                  </div>
                </form>
              )}
            </div>
          )}

          {/* Published Rules Block (Verbatim Server Text, Structured Rendering, Zero Auto-Consent) */}
          {isPublished && homeData.rules ? (
            <div className="card-subtle stack-sm" data-testid="community-rules-card">
              <div className="row-between">
                <strong className="text-sm">{copy.rulesSectionTitle}</strong>
                <div className="row-wrap">
                  <StatusBadge
                    tone="neutral"
                    icon="i"
                    label={rulesLanguageLabel}
                    testId="community-rules-locale-badge"
                  />
                  <StatusBadge
                    tone="ok"
                    icon="✓"
                    label={`${copy.rulesVersionPrefix} v${homeData.rules.rules_version}`}
                    testId="community-rules-version-badge"
                  />
                </div>
              </div>

              {homeData.rules.locale_fallback && (
                <p
                  className="text-xs text-muted"
                  style={{ margin: 0 }}
                  data-testid="community-rules-fallback-notice"
                >
                  {copy.rulesFallbackNotice}
                </p>
              )}

              <div
                className="stack-xs"
                data-testid="community-rules-text"
                style={{ overflowWrap: "anywhere" }}
              >
                {parsedRules ? (
                  <>
                    <div>
                      <div className="text-xs text-muted">{copy.rulesHeadingLabel}</div>
                      <h3 style={{ margin: "2px 0 0", fontSize: "1rem" }}>
                        {parsedRules.heading}
                      </h3>
                    </div>
                    <div>
                      <div className="text-xs text-muted">{copy.rulesIntroLabel}</div>
                      <p className="text-sm" style={{ margin: "2px 0 0", whiteSpace: "pre-wrap" }}>
                        {parsedRules.intro}
                      </p>
                    </div>
                    <div>
                      <div className="text-xs text-muted">{copy.rulesQuestionLabel}</div>
                      <p
                        className="text-sm"
                        style={{ margin: "2px 0 0", fontWeight: 600, whiteSpace: "pre-wrap" }}
                      >
                        {parsedRules.question}
                      </p>
                    </div>
                    <div>
                      <div className="text-xs text-muted">{copy.rulesBodyLabel}</div>
                      <p className="text-sm" style={{ margin: "2px 0 0", whiteSpace: "pre-wrap" }}>
                        {parsedRules.rules_body}
                      </p>
                    </div>
                  </>
                ) : (
                  <p className="text-sm" style={{ margin: 0, whiteSpace: "pre-wrap" }}>
                    {homeData.rules.rules_text}
                  </p>
                )}
              </div>
            </div>
          ) : (
            <EmptyState
              title={copy.unconfiguredTitle}
              message={copy.unconfiguredBody}
              actionLabel={canManageForms && onNavigateForms ? copy.openFormsBtn : undefined}
              onAction={canManageForms && onNavigateForms ? onNavigateForms : undefined}
              actionTestId="community-open-forms-btn"
              testId="community-unconfigured-empty"
            />
          )}
        </section>
      )}

      {/* =====================================================================
          SECTION 2: PERSONAL ONBOARDING STATUS PROJECTION (Authenticated Only)
         ===================================================================== */}
      {!loading && homeData && session.authenticated && (
        <section
          className="card stack-sm"
          data-testid="community-personal-card"
          aria-labelledby="community-personal-heading"
        >
          <div className="row-between">
            <h2
              id="community-personal-heading"
              style={{ margin: 0, fontSize: "1.0625rem" }}
            >
              {copy.personalSectionTitle}
            </h2>
            <StatusBadge
              tone="neutral"
              icon="•"
              label={copy.personalSectionBadge}
              testId="community-personal-scope-badge"
            />
          </div>

          <p className="text-xs text-muted" style={{ margin: 0 }}>
            {copy.personalScopeNote}
          </p>

          <dl className="status-dl">
            <div className="status-dl-row">
              <dt>
                <div>{copy.onboardingStatusLabel}</div>
                <div className="text-xs text-muted">{copy.onboardingHonestNote}</div>
              </dt>
              <dd>
                <StatusBadge
                  tone={onboardingBadge.tone}
                  icon={onboardingBadge.icon}
                  label={onboardingBadge.label}
                  testId="community-personal-onboarding-badge"
                />
              </dd>
            </div>

            {personalDecisionBadge && (
              <div className="status-dl-row">
                <dt>
                  <div>{copy.decisionStatusLabel}</div>
                  <div className="text-xs text-muted">{copy.decisionHonestNote}</div>
                  {personalDecision.decisionReason && (
                    <div
                      className="text-xs"
                      style={{ marginTop: "4px", overflowWrap: "anywhere" }}
                      data-testid="community-personal-decision-reason"
                    >
                      <strong>{copy.decisionReasonPrefix}:</strong> {personalDecision.decisionReason}
                    </div>
                  )}
                  {personalDecisionNextStep && (
                    <div
                      className="text-xs text-muted"
                      style={{ marginTop: "2px", overflowWrap: "anywhere" }}
                      data-testid="community-personal-decision-next-step"
                    >
                      {personalDecisionNextStep}
                    </div>
                  )}
                </dt>
                <dd>
                  <StatusBadge
                    tone={personalDecisionBadge.tone}
                    icon={personalDecisionBadge.icon}
                    label={personalDecisionBadge.label}
                    testId="community-personal-decision-badge"
                  />
                </dd>
              </div>
            )}

            <div className="status-dl-row">
              <dt>
                <div>{copy.grantStatusLabel}</div>
                <div className="text-xs text-muted">{copy.grantHonestNote}</div>
              </dt>
              <dd>
                <StatusBadge
                  tone={grantBadge.tone}
                  icon={grantBadge.icon}
                  label={grantBadge.label}
                  testId="community-personal-grant-badge"
                />
              </dd>
            </div>

            <div className="status-dl-row">
              <dt>
                <div>{copy.observationStatusLabel}</div>
                <div className="text-xs text-muted">{copy.observationHonestNote}</div>
              </dt>
              <dd>
                <StatusBadge
                  tone={observationBadge.tone}
                  icon={observationBadge.icon}
                  label={observationBadge.label}
                  testId="community-personal-observation-badge"
                />
              </dd>
            </div>

            <div className="status-dl-row">
              <dt>{copy.observedAtLabel}</dt>
              <dd>{formatUtcDateTime(personalObservedAt)}</dd>
            </div>

            {selfProjection?.expires_at && personalOnboardingState === "IN_PROGRESS" && (
              <div className="status-dl-row">
                <dt>{copy.expiresAtLabel}</dt>
                <dd>{formatUtcDateTime(selfProjection.expires_at)}</dd>
              </div>
            )}

            {selfProjection?.submitted_at && personalOnboardingState === "SUBMITTED" && (
              <div className="status-dl-row">
                <dt>{copy.submittedAtLabel}</dt>
                <dd>{formatUtcDateTime(selfProjection.submitted_at)}</dd>
              </div>
            )}
          </dl>
        </section>
      )}

      {/* Public Visitor Notice (Zero Personal Projection Exposed) */}
      {!loading && homeData && !session.authenticated && (
        <section
          className="card stack-xs"
          data-testid="community-public-visitor-notice"
          role="status"
          aria-live="polite"
        >
          <strong className="text-sm">{copy.publicVisitorCardTitle}</strong>
          <p className="text-sm text-muted" style={{ margin: 0 }}>
            {copy.publicVisitorCardBody}
          </p>
        </section>
      )}

      {/* =====================================================================
          SECTION 3: ACTION BAR (Onboarding Entry & Form Configuration CTAs)
         ===================================================================== */}
      {!loading && homeData && (
        <div className="card stack-xs" data-testid="community-home-actions-card">
          <div className="row-wrap">
            <button
              type="button"
              className="btn btn-primary touch-target"
              style={{ minHeight: "44px", flex: "1 1 180px" }}
              disabled={!canStartOnboarding}
              onClick={() => onNavigateOnboarding?.(selectedCommunityId)}
              data-testid="community-start-onboarding-btn"
            >
              {onboardingCtaLabel}
            </button>

            {personalDecisionBadge &&
              personalOnboardingState !== "SUBMITTED" &&
              onNavigateOnboarding && (
                <button
                  type="button"
                  className="btn btn-secondary touch-target"
                  style={{ minHeight: "44px", flex: "1 1 160px" }}
                  disabled={isReadOnlyOffline}
                  onClick={() => onNavigateOnboarding(selectedCommunityId)}
                  data-testid="community-view-decision-status-btn"
                >
                  {copy.viewDecisionStatusBtn}
                </button>
              )}

            {canManageForms && onNavigateForms && (
              <button
                type="button"
                className="btn btn-secondary touch-target"
                style={{ minHeight: "44px", flex: "1 1 160px" }}
                disabled={isReadOnlyOffline}
                onClick={onNavigateForms}
                data-testid="community-manage-forms-btn"
              >
                {copy.manageFormsBtn}
              </button>
            )}
          </div>

          {!isPublished && (
            <p className="text-xs text-muted" style={{ margin: 0 }}>
              {copy.unavailableOnboardingHint}
            </p>
          )}
        </div>
      )}
    </section>
  );
}

export default CommunityHomeView;
