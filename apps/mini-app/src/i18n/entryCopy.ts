/**
 * DEV-29 S9 Bilingual (RU / EN) Entry Control Copy (`entryCopy.ts`).
 *
 * Strictly zero mixed-language leakage and zero raw internal IDs in primary headlines.
 */
import type { Locale } from "./index";

export interface EntryCopy {
  readonly navLabel: string;
  readonly title: string;
  readonly subtitle: string;
  readonly refreshBtn: string;
  readonly backBtn: string;
  readonly resourceLabel: string;
  readonly subjectFilterLabel: string;
  readonly subjectAll: string;
  readonly subjectApplicant1: string;
  readonly subjectApplicant2: string;
  readonly forbiddenTitle: string;
  readonly forbiddenBody: string;
  readonly resources: {
    readonly primarySupergroup: string;
    readonly basicGroup: string;
    readonly broadcastChannel: string;
    readonly discussionGroup: string;
  };
  readonly tabs: {
    readonly policy: string;
    readonly guard: string;
    readonly flexible: string;
    readonly fallback: string;
    readonly reminders: string;
    readonly operations: string;
  };
  readonly policy: {
    readonly heading: string;
    readonly currentModeLabel: string;
    readonly revisionLabel: string;
    readonly resourceKindLabel: string;
    readonly targetModeLabel: string;
    readonly modeStrict: string;
    readonly modeFlexible: string;
    readonly saveBtn: string;
    readonly savingBtn: string;
    readonly savedBanner: string;
    readonly frozenHeading: string;
    readonly frozenEmpty: string;
    readonly frozenModeLabel: string;
    readonly frozenRevLabel: string;
    readonly generationLabel: string;
    readonly stepUpHint: string;
    readonly basicGroupStrictHint: string;
  };
  readonly guard: {
    readonly heading: string;
    readonly capableLabel: string;
    readonly assignedLabel: string;
    readonly botIdLabel: string;
    readonly notAssigned: string;
    readonly verifyBtn: string;
    readonly verifyingBtn: string;
    readonly verifiedBanner: string;
    readonly degradedTitle: string;
    readonly queryHeading: string;
    readonly queryEmpty: string;
    readonly queryStateLabel: string;
    readonly queryDeadlineLabel: string;
    readonly queryExpiresLabel: string;
    readonly approveBtn: string;
    readonly declineBtn: string;
    readonly queueBtn: string;
    readonly answeredBanner: string;
    readonly expiredBannerTitle: string;
    readonly expiredBannerBody: string;
    readonly submissionPreservedLabel: string;
  };
  readonly flexible: {
    readonly heading: string;
    readonly applyHeading: string;
    readonly causeLabel: string;
    readonly reasonLabel: string;
    readonly reasonPlaceholder: string;
    readonly applyBtn: string;
    readonly completeBtn: string;
    readonly completeBanner: string;
    readonly listHeading: string;
    readonly emptyList: string;
    readonly liftBtn: string;
    readonly independentSanctionNote: string;
    readonly onboardingCauseBadge: string;
    readonly manualCauseBadge: string;
    readonly spamCauseBadge: string;
    readonly abuseCauseBadge: string;
  };
  readonly fallback: {
    readonly heading: string;
    readonly recoveryActionLabel: string;
    readonly routeLabel: string;
    readonly requestBtn: string;
    readonly requestedBanner: string;
    readonly unavailableWarningTitle: string;
    readonly unavailableWarningBody: string;
    readonly channelCardTitle: string;
    readonly channelReadYes: string;
    readonly channelReadNo: string;
    readonly channelNote: string;
    readonly discussionCardTitle: string;
    readonly discussionNote: string;
    readonly actions: {
      readonly COMPLETE: string;
      readonly REENTER: string;
      readonly SUPPORT: string;
      readonly UNAVAILABLE: string;
      readonly NONE: string;
    };
  };
  readonly reminders: {
    readonly heading: string;
    readonly gateHeading: string;
    readonly gateSuppressed: string;
    readonly gateOpen: string;
    readonly nextEligibleLabel: string;
    readonly unknownGatePreserved: string;
    readonly unknownGateNormal: string;
    readonly rolling24hNote: string;
    readonly scheduleBtn: string;
    readonly evaluateBtn: string;
    readonly cancelBtn: string;
    readonly listHeading: string;
    readonly emptyList: string;
    readonly dueAtLabel: string;
    readonly deadlineLabel: string;
    readonly channelDm: string;
    readonly channelFallback: string;
    readonly actionDoneBanner: string;
  };
  readonly operations: {
    readonly heading: string;
    readonly axisDecisionTitle: string;
    readonly axisOperationTitle: string;
    readonly axisObservationTitle: string;
    readonly localDecisionLabel: string;
    readonly routeClassLabel: string;
    readonly recoveryLabel: string;
    readonly opStateLabel: string;
    readonly opCommandLabel: string;
    readonly opReasonLabel: string;
    readonly opDispatchedYes: string;
    readonly opDispatchedNo: string;
    readonly obsPresenceLabel: string;
    readonly obsChannelLabel: string;
    readonly obsDiscussionLabel: string;
    readonly listHeading: string;
    readonly emptyList: string;
    readonly reconcileBtn: string;
    readonly cancelBtn: string;
    readonly actionResultPrefix: string;
  };
  readonly triState: Record<"TRUE" | "FALSE" | "UNKNOWN", string>;
  readonly presence: Record<"PRESENT" | "ABSENT" | "UNKNOWN", string>;
  readonly resourceKinds: Record<"SUPERGROUP" | "BASIC_GROUP" | "CHANNEL" | "DISCUSSION_GROUP", string>;
  readonly opStates: Record<
    "QUEUED" | "RUNNING" | "CONFIRMED" | "FAILED" | "UNKNOWN" | "EXPIRED" | "CANCELLED" | "SUPERSEDED",
    string
  >;
  readonly restrictionStates: Record<"IN_FORCE" | "LIFTED" | "EXPIRED", string>;
  readonly reminderStates: Record<"SCHEDULED" | "ADMITTED" | "CANCELLED" | "EXPIRED", string>;
  readonly errorDetails: Record<string, string>;
}

export const ENTRY_COPY: Record<Locale, EntryCopy> = {
  ru: {
    navLabel: "Вход",
    title: "Управление входом и защитой",
    subtitle: "Режимы входа, проверка защитного бота, ограничения, восстановление, напоминания и сверка операций.",
    refreshBtn: "Обновить",
    backBtn: "Назад",
    resourceLabel: "Ресурс сообщества",
    subjectFilterLabel: "Участник",
    subjectAll: "Все участники",
    subjectApplicant1: "Заявитель (основной)",
    subjectApplicant2: "Заявитель (второй)",
    forbiddenTitle: "Нет прав на управление входом",
    forbiddenBody: "Текущая учётная запись не имеет серверного разрешения на просмотр или настройку входа.",
    resources: {
      primarySupergroup: "Основная супергруппа Alpha",
      basicGroup: "Обычная группа Alpha (без ограничений)",
      broadcastChannel: "Канал объявлений Alpha",
      discussionGroup: "Чат обсуждений Alpha",
    },
    tabs: {
      policy: "Политика",
      guard: "Защита",
      flexible: "Гибкий вход",
      fallback: "Восстановление",
      reminders: "Напоминания",
      operations: "Операции",
    },
    policy: {
      heading: "Режим входа и политика ресурса",
      currentModeLabel: "Текущий режим",
      revisionLabel: "Ревизия политики",
      resourceKindLabel: "Тип ресурса",
      targetModeLabel: "Новый режим входа",
      modeStrict: "Строгий вход (через заявку и защитного бота)",
      modeFlexible: "Гибкий вход (вступление с временным ограничением)",
      saveBtn: "Сохранить политику входа",
      savingBtn: "Сохранение…",
      savedBanner: "Политика входа обновлена и зафиксирована на сервере.",
      frozenHeading: "Зафиксированный снимок политики для активного эпизода",
      frozenEmpty: "Активный эпизод входа для выбранного ресурса ещё не создан.",
      frozenModeLabel: "Зафиксированный режим",
      frozenRevLabel: "Зафиксированная ревизия",
      generationLabel: "Поколение входа",
      stepUpHint: "Для смены режима входа пройдите серверную проверку Step-Up выше.",
      basicGroupStrictHint: "Обычная группа не поддерживает строгий вход — сервер отклонит переключение без частичных изменений.",
    },
    guard: {
      heading: "Защитный бот и запросы на вступление",
      capableLabel: "Способность бота (getMe)",
      assignedLabel: "Назначение в чате (getChat)",
      botIdLabel: "Назначенный бот",
      notAssigned: "Не назначен",
      verifyBtn: "Проверить конфигурацию защиты",
      verifyingBtn: "Проверка…",
      verifiedBanner: "Конфигурация защитного бота проверена на сервере.",
      degradedTitle: "Ресурс в деградированном состоянии",
      queryHeading: "Запрос защитного бота",
      queryEmpty: "Активных запросов на вступление для выбранного фильтра нет.",
      queryStateLabel: "Состояние запроса",
      queryDeadlineLabel: "Срок мини-приложения",
      queryExpiresLabel: "Истечение запроса",
      approveBtn: "Одобрить вход",
      declineBtn: "Отклонить вход",
      queueBtn: "Поставить в очередь",
      answeredBanner: "Решение по запросу зафиксировано в журнале операций.",
      expiredBannerTitle: "Запрос защитного бота истёк",
      expiredBannerBody: "Повторно использовать истёкший запрос нельзя, но заполненная анкета участника сохранена без сброса.",
      submissionPreservedLabel: "Сохранённая анкета",
    },
    flexible: {
      heading: "Гибкий вход и ограничения участников",
      applyHeading: "Назначить ограничение",
      causeLabel: "Причина ограничения",
      reasonLabel: "Основание",
      reasonPlaceholder: "Например: временное ограничение до прохождения анкеты",
      applyBtn: "Применить ограничение",
      completeBtn: "Завершить гибкий онбординг",
      completeBanner: "Гибкий онбординг завершён: сняты только ограничения онбординга, независимые санкции сохранены.",
      listHeading: "Журнал ограничений",
      emptyList: "Ограничений для выбранного ресурса нет.",
      liftBtn: "Снять ограничение",
      independentSanctionNote: "Независимые санкции модерации (MANUAL / SPAM / ABUSE) не снимаются при завершении онбординга.",
      onboardingCauseBadge: "Онбординг",
      manualCauseBadge: "Ручная санкция",
      spamCauseBadge: "Антиспам",
      abuseCauseBadge: "Злоупотребление",
    },
    fallback: {
      heading: "Единое действие восстановления и разделение канала",
      recoveryActionLabel: "Рекомендованное действие сервера",
      routeLabel: "Классификация маршрута",
      requestBtn: "Запросить шаг восстановления",
      requestedBanner: "Сервер зафиксировал шаг восстановления без скрытого предоставления доступа.",
      unavailableWarningTitle: "Автоматический вход недоступен",
      unavailableWarningBody: "Доступ не выдаётся автоматически. Обратитесь в поддержку или дождитесь восстановления прав бота.",
      channelCardTitle: "Чтение канала объявлений",
      channelReadYes: "Просмотр канала зафиксирован",
      channelReadNo: "Просмотр канала не зафиксирован",
      channelNote: "Чтение канала никогда не означает автоматический допуск в связанный чат обсуждений.",
      discussionCardTitle: "Участие в связанном чате обсуждений",
      discussionNote: "Членство и ограничения в чате обсуждений оцениваются отдельно от чтения канала.",
      actions: {
        COMPLETE: "Завершить анкету (COMPLETE)",
        REENTER: "Повторно войти по актуальной ссылке (REENTER)",
        SUPPORT: "Обратиться в поддержку (SUPPORT)",
        UNAVAILABLE: "Вход временно недоступен (UNAVAILABLE)",
        NONE: "Дополнительное восстановление не требуется",
      },
    },
    reminders: {
      heading: "Напоминания онбординга и 24-часовой лимит UTC",
      gateHeading: "Состояние скользящего 24-часового окна",
      gateSuppressed: "Подавлено (окно 24ч активно)",
      gateOpen: "Окно открыто",
      nextEligibleLabel: "Следующее допустимое время (UTC)",
      unknownGatePreserved: "Лимит сохранён при неизвестном исходе доставки (без автоповтора)",
      unknownGateNormal: "Обычное состояние лимита",
      rolling24hNote: "Скользящее окно 24 часа UTC не сбрасывается в полночь (23:59 -> 00:01 UTC остаётся подавленным).",
      scheduleBtn: "Запланировать напоминание",
      evaluateBtn: "Оценить готовые напоминания",
      cancelBtn: "Отменить напоминание",
      listHeading: "Список напоминаний",
      emptyList: "Запланированных или отправленных напоминаний нет.",
      dueAtLabel: "Время отправки (UTC)",
      deadlineLabel: "Крайний срок (UTC)",
      channelDm: "Личные сообщения (DM)",
      channelFallback: "Инструкция восстановления (DM недоступен)",
      actionDoneBanner: "Операция с напоминаниями выполнена.",
    },
    operations: {
      heading: "Разделение решения, операции и наблюдения Telegram",
      axisDecisionTitle: "Решение системы",
      axisOperationTitle: "Состояние операции",
      axisObservationTitle: "Наблюдение Telegram",
      localDecisionLabel: "Локальное решение",
      routeClassLabel: "Маршрут",
      recoveryLabel: "Восстановление",
      opStateLabel: "Статус операции",
      opCommandLabel: "Команда",
      opReasonLabel: "Код причины",
      opDispatchedYes: "Отправлена в транспорт",
      opDispatchedNo: "Не отправлена (в очереди)",
      obsPresenceLabel: "Присутствие в группе",
      obsChannelLabel: "Чтение канала",
      obsDiscussionLabel: "Чат обсуждений",
      listHeading: "Журнал операций",
      emptyList: "Операций для выбранного ресурса нет.",
      reconcileBtn: "Сверить",
      cancelBtn: "Отменить",
      actionResultPrefix: "Результат операции",
    },
    triState: {
      TRUE: "Подтверждено (TRUE)",
      FALSE: "Отсутствует (FALSE)",
      UNKNOWN: "Неизвестно (UNKNOWN)",
    },
    presence: {
      PRESENT: "В группе (PRESENT)",
      ABSENT: "Отсутствует (ABSENT)",
      UNKNOWN: "Неизвестно (UNKNOWN)",
    },
    resourceKinds: {
      SUPERGROUP: "Супергруппа",
      BASIC_GROUP: "Обычная группа",
      CHANNEL: "Канал",
      DISCUSSION_GROUP: "Чат обсуждений",
    },
    opStates: {
      QUEUED: "В очереди",
      RUNNING: "Выполняется",
      CONFIRMED: "Подтверждена",
      FAILED: "Ошибка",
      UNKNOWN: "Неизвестно",
      EXPIRED: "Истекла",
      CANCELLED: "Отменена",
      SUPERSEDED: "Заменена",
    },
    restrictionStates: {
      IN_FORCE: "Действует",
      LIFTED: "Снято",
      EXPIRED: "Истекло",
    },
    reminderStates: {
      SCHEDULED: "Запланировано",
      ADMITTED: "Допущено",
      CANCELLED: "Отменено",
      EXPIRED: "Истекло",
    },
    errorDetails: {
      STRICT_ENTRY_UNSUPPORTED: "Строгий режим входа не поддерживается этим ресурсом (требуется супергруппа, права администратора и подтверждённый защитный бот).",
      BASIC_GROUP_RESTRICTION_UNSUPPORTED: "Обычная группа не поддерживает индивидуальные ограничения участников.",
      CANNOT_RESTRICT_MEMBERS: "У бота нет права ограничивать участников в этом ресурсе.",
      GUARD_QUERY_EXPIRED: "Срок действия запроса защитного бота истёк; заполненная анкета сохранена.",
      GUARD_QUERY_NOT_ACTIVE_NO_REPURPOSE: "Запрос уже завершён или относится к другому эпизоду и не может использоваться повторно.",
      BOT_RIGHTS_LOST: "Права бота в ресурсе утрачены; операции входа приостановлены.",
      DISPATCHED_CANNOT_PROVE_UNSENT: "Операция уже отправлена — сервер не может подтвердить отмену и честно сохраняет состояние UNKNOWN.",
    },
  },
  en: {
    navLabel: "Entry",
    title: "Entry Control & Protection",
    subtitle: "Entry modes, guard verification, restrictions, fallback recovery, reminders, and operation reconciliation.",
    refreshBtn: "Refresh",
    backBtn: "Back",
    resourceLabel: "Community resource",
    subjectFilterLabel: "Member filter",
    subjectAll: "All members",
    subjectApplicant1: "Primary applicant",
    subjectApplicant2: "Secondary applicant",
    forbiddenTitle: "Entry control access denied",
    forbiddenBody: "This account does not hold server-side permission to inspect or manage entry control.",
    resources: {
      primarySupergroup: "Alpha Primary Supergroup",
      basicGroup: "Alpha Basic Group (no restrictions)",
      broadcastChannel: "Alpha Broadcast Channel",
      discussionGroup: "Alpha Discussion Group",
    },
    tabs: {
      policy: "Policy",
      guard: "Guard",
      flexible: "Flexible",
      fallback: "Fallback",
      reminders: "Reminders",
      operations: "Operations",
    },
    policy: {
      heading: "Entry Mode & Resource Policy",
      currentModeLabel: "Current mode",
      revisionLabel: "Policy revision",
      resourceKindLabel: "Resource kind",
      targetModeLabel: "Target entry mode",
      modeStrict: "Strict entry (join request + guard bot)",
      modeFlexible: "Flexible entry (join with temporary restriction)",
      saveBtn: "Save entry policy",
      savingBtn: "Saving…",
      savedBanner: "Entry policy updated and committed on the server.",
      frozenHeading: "Frozen policy snapshot for active episode",
      frozenEmpty: "No active entry episode exists for the selected resource yet.",
      frozenModeLabel: "Frozen mode",
      frozenRevLabel: "Frozen revision",
      generationLabel: "Entry generation",
      stepUpHint: "Complete server-side Step-Up verification above to switch entry mode.",
      basicGroupStrictHint: "Basic groups do not support Strict mode; the server rejects switching without partial writes.",
    },
    guard: {
      heading: "Guard Bot & Join Request Queries",
      capableLabel: "Bot capability (getMe)",
      assignedLabel: "Chat assignment (getChat)",
      botIdLabel: "Assigned bot",
      notAssigned: "Not assigned",
      verifyBtn: "Verify guard configuration",
      verifyingBtn: "Verifying…",
      verifiedBanner: "Guard bot configuration verified by the server.",
      degradedTitle: "Resource is in degraded state",
      queryHeading: "Guard Join Query",
      queryEmpty: "No active join request queries for the selected filter.",
      queryStateLabel: "Query state",
      queryDeadlineLabel: "WebApp deadline",
      queryExpiresLabel: "Query expiry",
      approveBtn: "Approve join",
      declineBtn: "Decline join",
      queueBtn: "Queue join",
      answeredBanner: "Guard query decision recorded in the operation log.",
      expiredBannerTitle: "Guard query has expired",
      expiredBannerBody: "Expired queries cannot be repurposed, while the member's submitted onboarding form remains preserved.",
      submissionPreservedLabel: "Preserved submission",
    },
    flexible: {
      heading: "Flexible Entry & Member Restrictions",
      applyHeading: "Apply restriction",
      causeLabel: "Restriction cause",
      reasonLabel: "Reason",
      reasonPlaceholder: "Example: temporary restriction until onboarding completion",
      applyBtn: "Apply restriction",
      completeBtn: "Complete flexible onboarding",
      completeBanner: "Flexible onboarding completed: only onboarding restrictions were lifted; independent sanctions remain in force.",
      listHeading: "Restriction log",
      emptyList: "No restrictions recorded for the selected resource.",
      liftBtn: "Lift restriction",
      independentSanctionNote: "Independent moderation sanctions (MANUAL / SPAM / ABUSE) are never lifted by onboarding completion.",
      onboardingCauseBadge: "Onboarding",
      manualCauseBadge: "Manual sanction",
      spamCauseBadge: "Anti-spam",
      abuseCauseBadge: "Abuse",
    },
    fallback: {
      heading: "Single Recovery Action & Channel Separation",
      recoveryActionLabel: "Server recovery action",
      routeLabel: "Route classification",
      requestBtn: "Request recovery step",
      requestedBanner: "Recovery step recorded on the server without granting silent access.",
      unavailableWarningTitle: "Automated entry is unavailable",
      unavailableWarningBody: "Access is never granted silently. Contact support or wait until bot permissions are restored.",
      channelCardTitle: "Broadcast channel reading",
      channelReadYes: "Channel read observed",
      channelReadNo: "Channel read not observed",
      channelNote: "Reading a broadcast channel never implies admission to the linked discussion group.",
      discussionCardTitle: "Linked discussion group membership",
      discussionNote: "Discussion membership and restrictions are tracked independently from channel reading.",
      actions: {
        COMPLETE: "Complete onboarding form (COMPLETE)",
        REENTER: "Re-enter via valid link (REENTER)",
        SUPPORT: "Contact support (SUPPORT)",
        UNAVAILABLE: "Entry temporarily unavailable (UNAVAILABLE)",
        NONE: "No additional recovery required",
      },
    },
    reminders: {
      heading: "Onboarding Reminders & Rolling 24h UTC Gate",
      gateHeading: "Rolling 24h suppression gate",
      gateSuppressed: "Suppressed (24h gate active)",
      gateOpen: "Gate open",
      nextEligibleLabel: "Next eligible time (UTC)",
      unknownGatePreserved: "Gate preserved on unknown delivery outcome (no auto-retry)",
      unknownGateNormal: "Standard gate state",
      rolling24hNote: "The rolling 24h UTC gate does not reset at midnight (23:59 -> 00:01 UTC stays suppressed).",
      scheduleBtn: "Schedule reminder",
      evaluateBtn: "Evaluate due reminders",
      cancelBtn: "Cancel reminder",
      listHeading: "Reminder queue",
      emptyList: "No scheduled or admitted reminders for this resource.",
      dueAtLabel: "Next due (UTC)",
      deadlineLabel: "Deadline (UTC)",
      channelDm: "Direct Message (DM)",
      channelFallback: "Fallback Instruction (DM unavailable)",
      actionDoneBanner: "Reminder operation completed.",
    },
    operations: {
      heading: "System Decision, Operation State & Telegram Observation",
      axisDecisionTitle: "System Decision",
      axisOperationTitle: "Operation State",
      axisObservationTitle: "Telegram Observation",
      localDecisionLabel: "Local decision",
      routeClassLabel: "Route",
      recoveryLabel: "Recovery action",
      opStateLabel: "Operation state",
      opCommandLabel: "Command",
      opReasonLabel: "Reason code",
      opDispatchedYes: "Dispatched to transport",
      opDispatchedNo: "Unsent (queued)",
      obsPresenceLabel: "Group presence",
      obsChannelLabel: "Channel read",
      obsDiscussionLabel: "Discussion group",
      listHeading: "Operation log",
      emptyList: "No operations recorded for this resource.",
      reconcileBtn: "Reconcile",
      cancelBtn: "Cancel",
      actionResultPrefix: "Operation result",
    },
    triState: {
      TRUE: "Confirmed (TRUE)",
      FALSE: "Not enabled (FALSE)",
      UNKNOWN: "Unknown (UNKNOWN)",
    },
    presence: {
      PRESENT: "Present (PRESENT)",
      ABSENT: "Absent (ABSENT)",
      UNKNOWN: "Unknown (UNKNOWN)",
    },
    resourceKinds: {
      SUPERGROUP: "Supergroup",
      BASIC_GROUP: "Basic group",
      CHANNEL: "Channel",
      DISCUSSION_GROUP: "Discussion group",
    },
    opStates: {
      QUEUED: "Queued",
      RUNNING: "Running",
      CONFIRMED: "Confirmed",
      FAILED: "Failed",
      UNKNOWN: "Unknown",
      EXPIRED: "Expired",
      CANCELLED: "Cancelled",
      SUPERSEDED: "Superseded",
    },
    restrictionStates: {
      IN_FORCE: "In force",
      LIFTED: "Lifted",
      EXPIRED: "Expired",
    },
    reminderStates: {
      SCHEDULED: "Scheduled",
      ADMITTED: "Admitted",
      CANCELLED: "Cancelled",
      EXPIRED: "Expired",
    },
    errorDetails: {
      STRICT_ENTRY_UNSUPPORTED: "Strict entry mode is unsupported for this resource (requires supergroup, admin rights, and verified guard bot).",
      BASIC_GROUP_RESTRICTION_UNSUPPORTED: "Basic groups do not support per-member restrictions.",
      CANNOT_RESTRICT_MEMBERS: "The bot lacks permission to restrict members in this resource.",
      GUARD_QUERY_EXPIRED: "The guard query has expired; the submitted onboarding form remains preserved.",
      GUARD_QUERY_NOT_ACTIVE_NO_REPURPOSE: "The query is no longer active or belongs to another episode and cannot be repurposed.",
      BOT_RIGHTS_LOST: "Bot permissions were lost on this resource; entry operations are paused.",
      DISPATCHED_CANNOT_PROVE_UNSENT: "Operation was already dispatched; the server cannot prove unsent and honestly preserves UNKNOWN.",
    },
  },
};
