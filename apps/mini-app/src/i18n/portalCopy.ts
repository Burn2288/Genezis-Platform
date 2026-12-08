/**
 * DEV-36 S3 Bilingual (RU / EN) Portal Copy for Support, Appeals, OP Handoff,
 * Voluntary Profile, Global Handle Registry, and Freemium Plans.
 *
 * Strictly zero Cyrillic characters in `PORTAL_COPY.en` and zero missing keys.
 */
import type { Locale } from "./index";

export interface PortalCopy {
  readonly common: {
    readonly refreshBtn: string;
    readonly loadingMessage: string;
    readonly forbiddenTitle: string;
    readonly forbiddenBody: string;
    readonly nonClaimHeading: string;
    readonly nonClaimNotice: string;
  };
  readonly support: {
    readonly title: string;
    readonly subtitle: string;
    readonly hoursHeading: string;
    readonly availableNow: string;
    readonly offlineHours: string;
    readonly slaPrefix: string;
    readonly slaMinutesSuffix: string;
    readonly ticketCreated: string;
    readonly ticketAssigned: string;
    readonly ticketReplied: string;
    readonly ticketEscalated: string;
    readonly ticketClosed: string;
    readonly ticketReopened: string;
    readonly appealReviewed: string;
    readonly diagnosticLinked: string;
    readonly opCaseOpened: string;
    readonly opJitRequested: string;
    readonly opJitDecided: string;
    readonly opJitRevoked: string;
    readonly opDiagnosticsRead: string;
  };
  readonly profile: {
    readonly title: string;
    readonly subtitle: string;
    readonly uidBadgeActive: string;
    readonly uidBadgeInactive: string;
    readonly uidIndependenceNote: string;
    readonly profileCreated: string;
    readonly profileUpdated: string;
    readonly profilePublished: string;
    readonly profileLookupOk: string;
    readonly profileWithdrawn: string;
    readonly profileDeleted: string;
    readonly handleChecked: string;
    readonly handleClaimed: string;
    readonly handleReleased: string;
    readonly handleStepUpMinted: string;
    readonly handleReissueReviewed: string;
  };
  readonly plans: {
    readonly title: string;
    readonly subtitle: string;
    readonly nonAdminNotice: string;
    readonly noBillingNotice: string;
    readonly quotaCheckedAllowed: string;
    readonly quotaConsumed: string;
    readonly planStepUpMinted: string;
    readonly planChangedPrefix: string;
  };
  readonly errors: {
    readonly offlineReadOnly: string;
    readonly opLaneRequired: string;
    readonly selfApprovalForbidden: string;
    readonly jitExpired: string;
    readonly jitNotActive: string;
    readonly profileNotVisible: string;
    readonly audienceForbidden: string;
    readonly staleProfileGeneration: string;
    readonly handleAlreadyClaimed: string;
    readonly handleQuarantined: string;
    readonly handleInvalid: string;
    readonly staleHandleGeneration: string;
    readonly rateLimited: string;
    readonly quotaExceeded: string;
    readonly stepUpRequired: string;
    readonly stepUpExpired: string;
    readonly stepUpConsumed: string;
    readonly versionConflict: string;
    readonly invalidState: string;
    readonly forbiddenAction: string;
    readonly genericActionError: string;
  };
  readonly announcements: {
    readonly supportLoaded: string;
    readonly profileLoaded: string;
    readonly plansLoaded: string;
  };
}

export const PORTAL_COPY: Record<Locale, PortalCopy> = {
  ru: {
    common: {
      refreshBtn: "Обновить",
      loadingMessage: "Загружаем данные портала…",
      forbiddenTitle: "Доступ к разделу портала запрещён",
      forbiddenBody:
        "У текущей роли нет права просмотра этого раздела портала в выбранном проекте.",
      nonClaimHeading: "Границы наблюдаемости (OBSERVED_ONLY)",
      nonClaimNotice:
        "Поддержка, диагностика OP и портал работают строго по наблюдаемым фактам (OBSERVED_ONLY): без скрытого расширения видимости данных, без подмены ролей и без платёжных провайдеров.",
    },
    support: {
      title: "Поддержка, апелляции и эскалация OP",
      subtitle:
        "Обращения участников, очередь команды, апелляции по отдельным ограничениям и строго изолированная OP-диагностика с двухсторонним JIT.",
      hoursHeading: "Часы работы поддержки",
      availableNow: "Доступна сейчас",
      offlineHours: "Вне часов работы",
      slaPrefix: "Ориентир ответа:",
      slaMinutesSuffix: "мин",
      ticketCreated: "Обращение создано.",
      ticketAssigned: "Обращение назначено ответственному.",
      ticketReplied: "Ответ добавлен в обращение.",
      ticketEscalated: "Обращение эскалировано в целевую очередь.",
      ticketClosed: "Обращение закрыто с заметкой о решении.",
      ticketReopened: "Обращение открыто повторно.",
      appealReviewed:
        "Апелляция рассмотрена. Изменено только целевое ограничение без затрагивания других санкций.",
      diagnosticLinked: "Обезличенная ссылка диагностики привязана к обращению.",
      opCaseOpened: "OP-кейс открыт.",
      opJitRequested: "Запрос на временный JIT-доступ создан (требует независимого подтверждения).",
      opJitDecided: "Решение по JIT-запросу зафиксировано.",
      opJitRevoked: "JIT-доступ отозван.",
      opDiagnosticsRead: "Обезличенная OP-диагностика получена.",
    },
    profile: {
      title: "Добровольный профиль и реестр хендлов",
      subtitle:
        "Операционный UID работает независимо от профиля. Вы сами управляете публикацией, отзывом, удалением профиля и жизненным циклом хендла.",
      uidBadgeActive: "Операционный UID активен",
      uidBadgeInactive: "Операционный UID неактивен",
      uidIndependenceNote:
        "Отзыв или удаление добровольного профиля никогда не отключает операционный UID и не нарушает полномочия в проектах.",
      profileCreated: "Добровольный профиль создан в приватном режиме по умолчанию.",
      profileUpdated: "Черновик профиля обновлён.",
      profilePublished: "Выбранные поля профиля опубликованы для выбранной аудитории.",
      profileLookupOk: "Проверка видимости профиля выполнена.",
      profileWithdrawn:
        "Публичная проекция профиля отозвана; приватный черновик и UID сохранены.",
      profileDeleted:
        "Добровольный профиль удалён; операционный UID продолжает работать.",
      handleChecked: "Доступность хендла проверена (без раскрытия владельца).",
      handleClaimed: "Хендл успешно закреплён.",
      handleReleased: "Хендл освобождён и переведён в карантин до проверки перевыпуска.",
      handleStepUpMinted: "Одноразовый Step-Up proof получен для проверки перевыпуска хендла.",
      handleReissueReviewed: "Решение по перевыпуску хендла применено.",
    },
    plans: {
      title: "Тарифы, лимиты и квоты",
      subtitle:
        "Просмотр текущего уровня FREE / PRO / ENTERPRISE, проверка и расходование квот, а также смена тарифа с Step-Up подтверждением.",
      nonAdminNotice:
        "Тарифные права никогда не выдают и не изменяют права администратора, модератора или OP.",
      noBillingNotice:
        "Биллинг и платёжные провайдеры не подключены (FC-PLAN-PAYMENTS остаётся PROPOSED). При понижении тарифа данные и базовые операции сохраняются.",
      quotaCheckedAllowed: "Проверка квоты пройдена в пределах лимита.",
      quotaConsumed: "Квота проверена и учтена.",
      planStepUpMinted: "Одноразовый Step-Up proof получен для смены тарифа.",
      planChangedPrefix: "Тарифный план обновлён:",
    },
    errors: {
      offlineReadOnly:
        "Автономный режим: изменения обращений, OP-кейсов, профиля, хендлов и тарифов отключены.",
      opLaneRequired:
        "Отклонено сервером (403 OP_LANE_REQUIRED): действие доступно только выделенным OP-акторам.",
      selfApprovalForbidden:
        "Отклонено сервером (403 SELF_APPROVAL_FORBIDDEN): инициатор JIT не может сам одобрить свой запрос.",
      jitExpired: "Срок действия JIT-доступа истёк (403 JIT_EXPIRED).",
      jitNotActive: "JIT-доступ не активен или отозван (403 JIT_NOT_ACTIVE).",
      profileNotVisible: "Профиль скрыт, отозван или удалён (404 PROFILE_NOT_VISIBLE).",
      audienceForbidden:
        "Доступ к профилю ограничен выбранной аудиторией (403 AUDIENCE_FORBIDDEN).",
      staleProfileGeneration:
        "Устаревшее поколение профиля (409 STALE_PROFILE_GENERATION).",
      handleAlreadyClaimed: "Этот хендл уже занят (409 HANDLE_ALREADY_CLAIMED).",
      handleQuarantined:
        "Хендл находится в карантине и требует проверки перевыпуска (409 HANDLE_QUARANTINED).",
      handleInvalid:
        "Некорректный формат хендла (3–24 латинских символа, цифры или _).",
      staleHandleGeneration:
        "Устаревшее поколение хендла (409 STALE_HANDLE_GENERATION).",
      rateLimited: "Превышен лимит проверок доступности хендла (429 RATE_LIMITED).",
      quotaExceeded: "Лимит квоты текущего тарифа исчерпан (403 QUOTA_EXCEEDED).",
      stepUpRequired:
        "Для этого действия требуется свежий одноразовый Step-Up proof.",
      stepUpExpired:
        "Срок действия Step-Up proof истёк. Получите новый proof и повторите.",
      stepUpConsumed:
        "Этот Step-Up proof уже использован. Получите новый одноразовый proof.",
      versionConflict:
        "Конфликт версий (VERSION_CONFLICT). Загружены актуальные данные с сервера.",
      invalidState: "Действие недопустимо в текущем состоянии записи (409 INVALID_STATE).",
      forbiddenAction: "У текущей роли нет права выполнять это действие (403 FORBIDDEN).",
      genericActionError: "Не удалось выполнить операцию портала. Проверьте данные и права.",
    },
    announcements: {
      supportLoaded: "Раздел поддержки обновлён.",
      profileLoaded: "Раздел профиля и хендлов обновлён.",
      plansLoaded: "Раздел тарифов и квот обновлён.",
    },
  },
  en: {
    common: {
      refreshBtn: "Refresh",
      loadingMessage: "Loading portal data…",
      forbiddenTitle: "Access to portal workspace denied",
      forbiddenBody:
        "Your current role does not hold permission to view this portal section in the active project.",
      nonClaimHeading: "Observability Boundaries (OBSERVED_ONLY)",
      nonClaimNotice:
        "Support, OP diagnostics, and portal views operate strictly on observed facts (OBSERVED_ONLY): no hidden visibility expansion, no role elevation, and no billing provider.",
    },
    support: {
      title: "Support, Appeals & OP Escalation",
      subtitle:
        "Member tickets, team queue, single-restriction appeals, and strictly isolated OP diagnostics with independent two-person JIT.",
      hoursHeading: "Support availability hours",
      availableNow: "Available now",
      offlineHours: "Outside hours",
      slaPrefix: "Target response:",
      slaMinutesSuffix: "min",
      ticketCreated: "Support ticket created.",
      ticketAssigned: "Ticket assigned.",
      ticketReplied: "Reply posted to ticket.",
      ticketEscalated: "Ticket escalated to target queue.",
      ticketClosed: "Ticket closed with resolution note.",
      ticketReopened: "Ticket reopened.",
      appealReviewed:
        "Appeal reviewed. Only the targeted restriction was updated; sibling sanctions remain untouched.",
      diagnosticLinked: "Redacted diagnostic reference linked to ticket.",
      opCaseOpened: "OP case opened.",
      opJitRequested: "Time-bounded JIT access requested (requires independent approval).",
      opJitDecided: "JIT authorization decision recorded.",
      opJitRevoked: "JIT grant revoked.",
      opDiagnosticsRead: "Redacted OP diagnostics retrieved.",
    },
    profile: {
      title: "Voluntary Profile & Handle Registry",
      subtitle:
        "Your operational UID works independently of your profile. Control publication, withdrawal, deletion, and handle lifecycle explicitly.",
      uidBadgeActive: "Operational UID active",
      uidBadgeInactive: "Operational UID inactive",
      uidIndependenceNote:
        "Withdrawing or deleting a voluntary profile never disables your operational UID or project authority.",
      profileCreated: "Voluntary profile created in private-by-default mode.",
      profileUpdated: "Profile draft updated.",
      profilePublished: "Selected profile fields published for the chosen audience.",
      profileLookupOk: "Profile visibility lookup succeeded.",
      profileWithdrawn:
        "Public profile projection withdrawn; private draft and UID remain intact.",
      profileDeleted:
        "Voluntary profile deleted; operational UID remains active.",
      handleChecked: "Handle availability checked (owner privacy preserved).",
      handleClaimed: "Handle claimed successfully.",
      handleReleased: "Handle released into quarantine pending reissue review.",
      handleStepUpMinted: "Single-use Step-Up proof minted for handle reissue review.",
      handleReissueReviewed: "Handle reissue decision applied.",
    },
    plans: {
      title: "Plans, Entitlements & Quotas",
      subtitle:
        "Inspect current FREE / PRO / ENTERPRISE tier limits, check or consume quotas, and change tiers with Step-Up confirmation.",
      nonAdminNotice:
        "Plan entitlements never grant or modify admin, moderator, or OP capabilities.",
      noBillingNotice:
        "No billing or payment provider is wired (FC-PLAN-PAYMENTS remains PROPOSED). Downgrades preserve stored data and core read/support/export/correction actions.",
      quotaCheckedAllowed: "Quota check passed within tier limits.",
      quotaConsumed: "Quota checked and consumed.",
      planStepUpMinted: "Single-use Step-Up proof minted for plan change.",
      planChangedPrefix: "Plan tier updated:",
    },
    errors: {
      offlineReadOnly:
        "Offline mode: modifying tickets, OP cases, profiles, handles, and plans is disabled.",
      opLaneRequired:
        "Rejected by server (403 OP_LANE_REQUIRED): action requires a dedicated OP-eligible actor.",
      selfApprovalForbidden:
        "Rejected by server (403 SELF_APPROVAL_FORBIDDEN): JIT requester cannot approve their own request.",
      jitExpired: "JIT grant has expired (403 JIT_EXPIRED).",
      jitNotActive: "JIT grant is not active or was revoked (403 JIT_NOT_ACTIVE).",
      profileNotVisible: "Profile is private, withdrawn, or deleted (404 PROFILE_NOT_VISIBLE).",
      audienceForbidden:
        "Profile visibility is restricted for this audience (403 AUDIENCE_FORBIDDEN).",
      staleProfileGeneration:
        "Stale profile generation reference (409 STALE_PROFILE_GENERATION).",
      handleAlreadyClaimed: "This handle is already claimed (409 HANDLE_ALREADY_CLAIMED).",
      handleQuarantined:
        "Handle is quarantined pending reissue review (409 HANDLE_QUARANTINED).",
      handleInvalid:
        "Invalid handle format (use 3-24 ASCII letters, digits, or underscores).",
      staleHandleGeneration:
        "Stale handle generation reference (409 STALE_HANDLE_GENERATION).",
      rateLimited: "Handle availability lookup rate limit exceeded (429 RATE_LIMITED).",
      quotaExceeded: "Current plan tier quota exceeded (403 QUOTA_EXCEEDED).",
      stepUpRequired:
        "A fresh single-use Step-Up proof is required for this action.",
      stepUpExpired:
        "The Step-Up proof has expired. Mint a fresh proof and retry.",
      stepUpConsumed:
        "This Step-Up proof has already been consumed. Mint a new single-use proof.",
      versionConflict:
        "Version conflict (VERSION_CONFLICT). Reloaded the latest server state.",
      invalidState: "Action is not allowed in the current state (409 INVALID_STATE).",
      forbiddenAction: "Your current role is not permitted to run this action (403 FORBIDDEN).",
      genericActionError: "Portal action failed. Check inputs and permissions, then retry.",
    },
    announcements: {
      supportLoaded: "Support workspace refreshed.",
      profileLoaded: "Profile and handle workspace refreshed.",
      plansLoaded: "Plans and entitlements workspace refreshed.",
    },
  },
};

export function mapPortalErrorCode(
  code: string,
  copy: PortalCopy,
  fallbackTranslate: (code: string) => string,
): string {
  switch (code) {
    case "NETWORK_OFFLINE":
      return copy.errors.offlineReadOnly;
    case "OP_LANE_REQUIRED":
      return copy.errors.opLaneRequired;
    case "SELF_APPROVAL_FORBIDDEN":
      return copy.errors.selfApprovalForbidden;
    case "JIT_EXPIRED":
      return copy.errors.jitExpired;
    case "JIT_NOT_ACTIVE":
      return copy.errors.jitNotActive;
    case "PROFILE_NOT_VISIBLE":
      return copy.errors.profileNotVisible;
    case "AUDIENCE_FORBIDDEN":
      return copy.errors.audienceForbidden;
    case "STALE_PROFILE_GENERATION":
      return copy.errors.staleProfileGeneration;
    case "HANDLE_ALREADY_CLAIMED":
      return copy.errors.handleAlreadyClaimed;
    case "HANDLE_QUARANTINED":
      return copy.errors.handleQuarantined;
    case "HANDLE_INVALID":
      return copy.errors.handleInvalid;
    case "STALE_HANDLE_GENERATION":
      return copy.errors.staleHandleGeneration;
    case "RATE_LIMITED":
    case "HANDLE_LOOKUP_RATE_LIMITED":
      return copy.errors.rateLimited;
    case "QUOTA_EXCEEDED":
      return copy.errors.quotaExceeded;
    case "STEP_UP_REQUIRED":
      return copy.errors.stepUpRequired;
    case "STEP_UP_EXPIRED":
    case "CHALLENGE_EXPIRED":
      return copy.errors.stepUpExpired;
    case "STEP_UP_PROOF_ALREADY_CONSUMED":
      return copy.errors.stepUpConsumed;
    case "VERSION_CONFLICT":
    case "PLAN_VERSION_CONFLICT":
    case "EXPECTED_VERSION_MISMATCH":
      return copy.errors.versionConflict;
    case "INVALID_STATE":
      return copy.errors.invalidState;
    case "FORBIDDEN":
      return copy.errors.forbiddenAction;
    default:
      return fallbackTranslate(code);
  }
}
