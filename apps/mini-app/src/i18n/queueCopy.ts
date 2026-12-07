/**
 * DEV-30 S3 Bilingual (RU / EN) Decision Queue & Access Request Copy (`queueCopy.ts`).
 *
 * Strictly zero raw i18n keys, zero mixed-language leakage, and human-readable labels.
 */
import type { Locale } from "./index";

export interface QueueCopy {
  readonly title: string;
  readonly subtitle: string;
  readonly backBtn: string;
  readonly refreshBtn: string;
  readonly openEntryControlBtn: string;
  readonly resourceLabel: string;
  readonly resources: {
    readonly allSpaces: string;
    readonly primarySupergroup: string;
    readonly basicGroup: string;
    readonly broadcastChannel: string;
    readonly discussionGroup: string;
    readonly betaPrimaryGroup: string;
    readonly customSpacePrefix: string;
  };
  readonly filters: {
    readonly groupLabel: string;
    readonly ALL: string;
    readonly PENDING: string;
    readonly PROCESSED: string;
    readonly APPROVED: string;
    readonly DECLINED: string;
  };
  readonly counts: {
    readonly total: string;
    readonly pending: string;
    readonly approved: string;
    readonly declined: string;
  };
  readonly states: {
    readonly PENDING: string;
    readonly APPROVED: string;
    readonly DECLINED: string;
    readonly CANCELLED: string;
    readonly EXPIRED: string;
    readonly overriddenBadge: string;
  };
  readonly kinds: {
    readonly JOIN: string;
    readonly ADDITIONAL: string;
  };
  readonly onboardingStates: {
    readonly NOT_STARTED: string;
    readonly IN_PROGRESS: string;
    readonly DRAFT: string;
    readonly SUBMITTED: string;
    readonly PENDING_REVIEW: string;
    readonly APPROVED: string;
    readonly DECLINED: string;
    readonly EXPIRED: string;
    readonly COMPLETED: string;
    readonly UNKNOWN: string;
  };
  readonly entryModes: {
    readonly STRICT: string;
    readonly FLEXIBLE: string;
    readonly UNKNOWN: string;
  };
  readonly operationStates: {
    readonly QUEUED: string;
    readonly RUNNING: string;
    readonly CONFIRMED: string;
    readonly FAILED: string;
    readonly UNKNOWN: string;
    readonly EXPIRED: string;
    readonly CANCELLED: string;
    readonly SUPERSEDED: string;
    readonly NONE: string;
  };
  readonly telegramObservations: {
    readonly PRESENT: string;
    readonly ABSENT: string;
    readonly UNKNOWN: string;
  };
  readonly nextSteps: {
    readonly AWAITING_REVIEWER_DECISION: string;
    readonly TELEGRAM_MEMBERSHIP_OBSERVED: string;
    readonly APPROVED_AWAITING_STRICT_GUARD_JOIN_SYNC: string;
    readonly APPROVED_AWAITING_FLEXIBLE_ENTRY_SYNC: string;
    readonly APPROVED_AWAITING_TELEGRAM_ENTRY_SYNC: string;
    readonly DECLINED_REVIEW_REASON_OR_REAPPLY: string;
    readonly CANCELLED_BY_APPLICANT_SUBMIT_NEW_REQUEST: string;
    readonly EXPIRED_SUBMIT_NEW_ONBOARDING_REQUEST: string;
    readonly FALLBACK: string;
  };
  readonly historyActions: {
    readonly AUTO_ENQUEUE: string;
    readonly MANUAL_REQUEST: string;
    readonly INITIAL_DECIDE: string;
    readonly OWNER_OVERRIDE: string;
    readonly CANCEL: string;
  };
  readonly roles: {
    readonly OWNER: string;
    readonly ADMIN: string;
    readonly MODERATOR: string;
    readonly MEMBER: string;
    readonly APPLICANT: string;
    readonly SYSTEM: string;
  };
  readonly list: {
    readonly sectionTitle: string;
    readonly openDetailBtn: string;
    readonly selectedBadge: string;
    readonly updatedLabel: string;
    readonly loadingTitle: string;
    readonly emptyTitle: string;
    readonly emptyFilteredBody: string;
    readonly emptyAllBody: string;
    readonly resetFiltersBtn: string;
    readonly forbiddenTitle: string;
    readonly forbiddenBody: string;
    readonly morePagesHint: string;
  };
  readonly detail: {
    readonly selectPromptTitle: string;
    readonly selectPromptBody: string;
    readonly loadingDetail: string;
    readonly sectionTitle: string;
    readonly applicantLabel: string;
    readonly spaceLabel: string;
    readonly kindLabel: string;
    readonly onboardingLabel: string;
    readonly entryModeLabel: string;
    readonly sourceLabel: string;
    readonly decisionReasonLabel: string;
    readonly versionLabel: string;
    readonly createdAtLabel: string;
    readonly updatedAtLabel: string;
    readonly decidedAtLabel: string;
    readonly axesHeading: string;
    readonly axisSystemDecision: string;
    readonly axisLinkedOperation: string;
    readonly axisTelegramObservation: string;
    readonly operationIdLabel: string;
    readonly operationReasonLabel: string;
    readonly operationObservedLabel: string;
    readonly refreshOperationBtn: string;
    readonly refreshingOperationBtn: string;
    readonly operationRefreshError: string;
    readonly approvedNotPresentNote: string;
    readonly nextStepHeading: string;
    readonly allowedActionsLabel: string;
    readonly readOnlyHint: string;
  };
  readonly decide: {
    readonly actionsHeading: string;
    readonly approveOpenBtn: string;
    readonly declineOpenBtn: string;
    readonly approveConfirmTitle: string;
    readonly approveConfirmBody: string;
    readonly approveReasonLabel: string;
    readonly approveReasonPlaceholder: string;
    readonly approveConfirmBtn: string;
    readonly declineConfirmTitle: string;
    readonly declineConfirmBody: string;
    readonly declineReasonLabel: string;
    readonly declineReasonPlaceholder: string;
    readonly declineConfirmBtn: string;
    readonly cancelBtn: string;
    readonly submittingBtn: string;
    readonly reasonRequiredError: string;
    readonly reasonInvalidCharsError: string;
    readonly approvedSuccessBanner: string;
    readonly declinedSuccessBanner: string;
    readonly versionConflictTitle: string;
    readonly versionConflictBody: string;
    readonly reloadLatestBtn: string;
    readonly offlineDisabledNote: string;
  };
  readonly override: {
    readonly heading: string;
    readonly subtitle: string;
    readonly targetDecisionLabel: string;
    readonly optionApprove: string;
    readonly optionDecline: string;
    readonly reasonLabel: string;
    readonly reasonPlaceholder: string;
    readonly confirmBtn: string;
    readonly submittingBtn: string;
    readonly sameStateError: string;
    readonly reasonRequiredError: string;
    readonly reasonInvalidCharsError: string;
    readonly successBanner: string;
  };
  readonly history: {
    readonly heading: string;
    readonly emptyBody: string;
    readonly actorLabel: string;
    readonly versionPrefix: string;
    readonly reasonLabel: string;
    readonly operationLabel: string;
  };
  readonly announcements: {
    readonly loadedPrefix: string;
    readonly approved: string;
    readonly declined: string;
    readonly overridden: string;
    readonly conflictReloaded: string;
  };
}

export const QUEUE_COPY: Record<Locale, QueueCopy> = {
  ru: {
    title: "Очередь решений по доступу",
    subtitle:
      "Проверка заявок на вступление, утверждение и отклонение с разделением решения системы, операции и наблюдения Telegram.",
    backBtn: "Назад",
    refreshBtn: "Обновить",
    openEntryControlBtn: "Контроль входа",
    resourceLabel: "Пространство сообщества",
    resources: {
      allSpaces: "Все пространства проекта",
      primarySupergroup: "Основная супергруппа Alpha",
      basicGroup: "Базовая группа Alpha",
      broadcastChannel: "Канал объявлений Alpha",
      discussionGroup: "Чат обсуждений Alpha",
      betaPrimaryGroup: "Основная группа Beta",
      customSpacePrefix: "Пространство",
    },
    filters: {
      groupLabel: "Фильтр статуса заявок",
      ALL: "Все",
      PENDING: "Ожидают",
      PROCESSED: "Обработанные",
      APPROVED: "Одобренные",
      DECLINED: "Отклонённые",
    },
    counts: {
      total: "Всего",
      pending: "Ожидают",
      approved: "Одобрено",
      declined: "Отклонено",
    },
    states: {
      PENDING: "Ожидает решения",
      APPROVED: "Одобрена",
      DECLINED: "Отклонена",
      CANCELLED: "Отменена",
      EXPIRED: "Истекла",
      overriddenBadge: "Пересмотрена владельцем",
    },
    kinds: {
      JOIN: "Первичное вступление",
      ADDITIONAL: "Дополнительное пространство",
    },
    onboardingStates: {
      NOT_STARTED: "Не начат",
      IN_PROGRESS: "Заполняется",
      DRAFT: "Черновик",
      SUBMITTED: "Анкета отправлена",
      PENDING_REVIEW: "На проверке",
      APPROVED: "Одобрен",
      DECLINED: "Отклонён",
      EXPIRED: "Срок истёк",
      COMPLETED: "Завершён",
      UNKNOWN: "Нет данных",
    },
    entryModes: {
      STRICT: "Строгий вход (Strict)",
      FLEXIBLE: "Гибкий вход (Flexible)",
      UNKNOWN: "Не задан",
    },
    operationStates: {
      QUEUED: "В очереди",
      RUNNING: "Выполняется",
      CONFIRMED: "Подтверждена",
      FAILED: "Ошибка",
      UNKNOWN: "Неизвестно",
      EXPIRED: "Истекла",
      CANCELLED: "Отменена",
      SUPERSEDED: "Заменена",
      NONE: "Операция не создана",
    },
    telegramObservations: {
      PRESENT: "Присутствует в Telegram",
      ABSENT: "Отсутствует в Telegram",
      UNKNOWN: "Наблюдение неизвестно",
    },
    nextSteps: {
      AWAITING_REVIEWER_DECISION:
        "Заявка ожидает решения проверяющего. Вы можете одобрить или отклонить её с указанием причины.",
      TELEGRAM_MEMBERSHIP_OBSERVED:
        "Участие в Telegram уже подтверждено наблюдением. Дополнительные действия не требуются.",
      APPROVED_AWAITING_STRICT_GUARD_JOIN_SYNC:
        "Локально одобрено; ожидается синхронизация заявки на вступление через строгий режим (Strict Guard).",
      APPROVED_AWAITING_FLEXIBLE_ENTRY_SYNC:
        "Локально одобрено; ожидается синхронизация снятия ограничений в гибком режиме (Flexible).",
      APPROVED_AWAITING_TELEGRAM_ENTRY_SYNC:
        "Локально одобрено; ожидается фактическая синхронизация участия в Telegram.",
      DECLINED_REVIEW_REASON_OR_REAPPLY:
        "Заявка отклонена. Кандидат видит причину и может подать новую заявку или обратиться за пересмотром.",
      CANCELLED_BY_APPLICANT_SUBMIT_NEW_REQUEST:
        "Заявка отменена самим кандидатом. Для вступления потребуется новая заявка.",
      EXPIRED_SUBMIT_NEW_ONBOARDING_REQUEST:
        "Срок действия заявки истёк. Кандидату нужно повторно пройти анкету.",
      FALLBACK: "Проверьте статус операции и наблюдение Telegram в карточке заявки.",
    },
    historyActions: {
      AUTO_ENQUEUE: "Автоматическая постановка в очередь",
      MANUAL_REQUEST: "Заявка кандидата",
      INITIAL_DECIDE: "Решение проверяющего",
      OWNER_OVERRIDE: "Пересмотр владельцем",
      CANCEL: "Отмена кандидатом",
    },
    roles: {
      OWNER: "Владелец",
      ADMIN: "Администратор",
      MODERATOR: "Модератор",
      MEMBER: "Участник",
      APPLICANT: "Кандидат",
      SYSTEM: "Система",
    },
    list: {
      sectionTitle: "Заявки в очереди",
      openDetailBtn: "Открыть карточку",
      selectedBadge: "Выбрана",
      updatedLabel: "Обновлено",
      loadingTitle: "Загружаем очередь решений…",
      emptyTitle: "Заявок по выбранному фильтру нет",
      emptyFilteredBody:
        "В выбранном пространстве или статусе сейчас нет заявок. Попробуйте сменить фильтр или пространство.",
      emptyAllBody:
        "Для этого проекта пока нет заявок на доступ.",
      resetFiltersBtn: "Показать все заявки",
      forbiddenTitle: "Доступ к очереди решений запрещён",
      forbiddenBody:
        "У текущей роли нет права просмотра очереди решений по доступу в этом проекте.",
      morePagesHint: "Показана текущая страница списка заявок.",
    },
    detail: {
      selectPromptTitle: "Выберите заявку из списка",
      selectPromptBody:
        "Нажмите на карточку заявки слева, чтобы увидеть детали кандидата, 3 оси статуса, доступные действия и полную историю решений.",
      loadingDetail: "Загружаем детали заявки…",
      sectionTitle: "Карточка заявки",
      applicantLabel: "Кандидат",
      spaceLabel: "Пространство",
      kindLabel: "Тип заявки",
      onboardingLabel: "Статус анкеты",
      entryModeLabel: "Режим входа",
      sourceLabel: "Источник",
      decisionReasonLabel: "Причина решения",
      versionLabel: "Версия записи",
      createdAtLabel: "Создана",
      updatedAtLabel: "Обновлена",
      decidedAtLabel: "Решение принято",
      axesHeading: "Три независимые оси статуса",
      axisSystemDecision: "Решение системы",
      axisLinkedOperation: "Связанная операция",
      axisTelegramObservation: "Наблюдение Telegram",
      operationIdLabel: "Операция",
      operationReasonLabel: "Код результата",
      operationObservedLabel: "Зафиксировано",
      refreshOperationBtn: "Проверить операцию",
      refreshingOperationBtn: "Проверяем…",
      operationRefreshError: "Не удалось обновить статус связанной операции.",
      approvedNotPresentNote:
        "Локальное одобрение не равно подтверждённому присутствию в Telegram — фактическое участие отображается отдельно.",
      nextStepHeading: "Следующий шаг",
      allowedActionsLabel: "Разрешённые действия",
      readOnlyHint: "Текущая роль может просматривать заявку, но не может принимать по ней решения.",
    },
    decide: {
      actionsHeading: "Решение по заявке",
      approveOpenBtn: "Одобрить",
      declineOpenBtn: "Отклонить",
      approveConfirmTitle: "Подтвердите одобрение",
      approveConfirmBody:
        "Заявка перейдёт в статус «Одобрена», а связанная операция синхронизации входа будет поставлена в очередь.",
      approveReasonLabel: "Комментарий к одобрению (необязательно)",
      approveReasonPlaceholder: "Например: анкета проверена, требования выполнены",
      approveConfirmBtn: "Подтвердить одобрение",
      declineConfirmTitle: "Подтвердите отклонение",
      declineConfirmBody:
        "Укажите понятную причину отклонения — она сохранится в неизменяемой истории и будет показана кандидату.",
      declineReasonLabel: "Причина отклонения (обязательно)",
      declineReasonPlaceholder: "Укажите причину отклонения заявки",
      declineConfirmBtn: "Подтвердить отклонение",
      cancelBtn: "Отмена",
      submittingBtn: "Сохраняем…",
      reasonRequiredError: "Укажите причину отклонения перед подтверждением.",
      reasonInvalidCharsError: "Причина не должна содержать угловые скобки (< >) или управляющие символы.",
      approvedSuccessBanner: "Заявка одобрена. Связанная операция синхронизации создана.",
      declinedSuccessBanner: "Заявка отклонена. Причина записана в историю решений.",
      versionConflictTitle: "Заявка была изменена другим проверяющим",
      versionConflictBody:
        "Обнаружен конфликт версий (VERSION_CONFLICT). Загружены актуальные данные с сервера — проверьте текущее состояние перед повторным действием.",
      reloadLatestBtn: "Обновить актуальные данные",
      offlineDisabledNote:
        "В автономном режиме принятие решений и пересмотр отключены до восстановления соединения.",
    },
    override: {
      heading: "Пересмотр решения владельцем",
      subtitle:
        "Только владелец может изменить уже принятое решение. Предыдущие записи истории остаются неизменными.",
      targetDecisionLabel: "Новое решение",
      optionApprove: "Изменить на «Одобрена»",
      optionDecline: "Изменить на «Отклонена»",
      reasonLabel: "Причина пересмотра (обязательно)",
      reasonPlaceholder: "Опишите основание для пересмотра решения",
      confirmBtn: "Применить пересмотр",
      submittingBtn: "Применяем…",
      sameStateError: "Выберите противоположное решение относительно текущего статуса заявки.",
      reasonRequiredError: "Для пересмотра владельцем обязательна непустая причина.",
      reasonInvalidCharsError: "Причина не должна содержать угловые скобки (< >) или управляющие символы.",
      successBanner: "Пересмотр владельцем применён и добавлен в неизменяемую историю.",
    },
    history: {
      heading: "Неизменяемая история решений",
      emptyBody: "Записей истории пока нет.",
      actorLabel: "Роль",
      versionPrefix: "версия",
      reasonLabel: "Причина",
      operationLabel: "Операция",
    },
    announcements: {
      loadedPrefix: "Очередь решений обновлена. Показано заявок:",
      approved: "Заявка одобрена.",
      declined: "Заявка отклонена.",
      overridden: "Пересмотр решения владельцем выполнен.",
      conflictReloaded: "Обнаружен конфликт версий; карточка обновлена актуальным состоянием с сервера.",
    },
  },
  en: {
    title: "Access Decision Queue",
    subtitle:
      "Review join requests, approve or decline with clear separation of system decision, operation state, and Telegram observation.",
    backBtn: "Back",
    refreshBtn: "Refresh",
    openEntryControlBtn: "Entry Control",
    resourceLabel: "Community space",
    resources: {
      allSpaces: "All project spaces",
      primarySupergroup: "Alpha Primary Supergroup",
      basicGroup: "Alpha Basic Group",
      broadcastChannel: "Alpha Broadcast Channel",
      discussionGroup: "Alpha Discussion Group",
      betaPrimaryGroup: "Beta Primary Group",
      customSpacePrefix: "Space",
    },
    filters: {
      groupLabel: "Request state filter",
      ALL: "All",
      PENDING: "Pending",
      PROCESSED: "Processed",
      APPROVED: "Approved",
      DECLINED: "Declined",
    },
    counts: {
      total: "Total",
      pending: "Pending",
      approved: "Approved",
      declined: "Declined",
    },
    states: {
      PENDING: "Pending review",
      APPROVED: "Approved",
      DECLINED: "Declined",
      CANCELLED: "Cancelled",
      EXPIRED: "Expired",
      overriddenBadge: "Owner overridden",
    },
    kinds: {
      JOIN: "Initial join",
      ADDITIONAL: "Additional space",
    },
    onboardingStates: {
      NOT_STARTED: "Not started",
      IN_PROGRESS: "In progress",
      DRAFT: "Draft",
      SUBMITTED: "Submitted",
      PENDING_REVIEW: "Pending review",
      APPROVED: "Approved",
      DECLINED: "Declined",
      EXPIRED: "Expired",
      COMPLETED: "Completed",
      UNKNOWN: "Unavailable",
    },
    entryModes: {
      STRICT: "Strict entry",
      FLEXIBLE: "Flexible entry",
      UNKNOWN: "Unspecified",
    },
    operationStates: {
      QUEUED: "Queued",
      RUNNING: "Running",
      CONFIRMED: "Confirmed",
      FAILED: "Failed",
      UNKNOWN: "Unknown",
      EXPIRED: "Expired",
      CANCELLED: "Cancelled",
      SUPERSEDED: "Superseded",
      NONE: "No linked operation",
    },
    telegramObservations: {
      PRESENT: "Present in Telegram",
      ABSENT: "Absent in Telegram",
      UNKNOWN: "Observation unknown",
    },
    nextSteps: {
      AWAITING_REVIEWER_DECISION:
        "Awaiting reviewer decision. You can approve or decline this request with a recorded reason.",
      TELEGRAM_MEMBERSHIP_OBSERVED:
        "Telegram membership is already observed as present. No further action is required.",
      APPROVED_AWAITING_STRICT_GUARD_JOIN_SYNC:
        "Locally approved; awaiting Strict Guard join-request synchronization.",
      APPROVED_AWAITING_FLEXIBLE_ENTRY_SYNC:
        "Locally approved; awaiting Flexible entry restriction lift synchronization.",
      APPROVED_AWAITING_TELEGRAM_ENTRY_SYNC:
        "Locally approved; awaiting actual Telegram entry synchronization.",
      DECLINED_REVIEW_REASON_OR_REAPPLY:
        "Request declined. The applicant can review the reason, submit a new request, or seek review.",
      CANCELLED_BY_APPLICANT_SUBMIT_NEW_REQUEST:
        "Cancelled by the applicant. A new request is required to join.",
      EXPIRED_SUBMIT_NEW_ONBOARDING_REQUEST:
        "Request expired. The applicant needs to submit a fresh onboarding request.",
      FALLBACK: "Check the linked operation state and Telegram observation in the request detail card.",
    },
    historyActions: {
      AUTO_ENQUEUE: "Auto-enqueued",
      MANUAL_REQUEST: "Applicant request",
      INITIAL_DECIDE: "Reviewer decision",
      OWNER_OVERRIDE: "Owner override",
      CANCEL: "Applicant cancel",
    },
    roles: {
      OWNER: "Owner",
      ADMIN: "Admin",
      MODERATOR: "Moderator",
      MEMBER: "Member",
      APPLICANT: "Applicant",
      SYSTEM: "System",
    },
    list: {
      sectionTitle: "Queued requests",
      openDetailBtn: "Open detail",
      selectedBadge: "Selected",
      updatedLabel: "Updated",
      loadingTitle: "Loading decision queue…",
      emptyTitle: "No requests match the current filter",
      emptyFilteredBody:
        "There are no requests in the selected space or state. Try switching the filter or space.",
      emptyAllBody:
        "There are no access requests in this project yet.",
      resetFiltersBtn: "Show all requests",
      forbiddenTitle: "Access to decision queue denied",
      forbiddenBody:
        "Your current role does not hold permission to view the access decision queue for this project.",
      morePagesHint: "Showing the current page of access requests.",
    },
    detail: {
      selectPromptTitle: "Select a request from the queue",
      selectPromptBody:
        "Choose a request card to inspect applicant context, the 3 independent status axes, available actions, and the immutable decision history.",
      loadingDetail: "Loading request details…",
      sectionTitle: "Request detail",
      applicantLabel: "Applicant",
      spaceLabel: "Space",
      kindLabel: "Request kind",
      onboardingLabel: "Onboarding status",
      entryModeLabel: "Entry mode",
      sourceLabel: "Source",
      decisionReasonLabel: "Decision reason",
      versionLabel: "Record version",
      createdAtLabel: "Created",
      updatedAtLabel: "Updated",
      decidedAtLabel: "Decided",
      axesHeading: "Three independent status axes",
      axisSystemDecision: "System decision",
      axisLinkedOperation: "Linked operation",
      axisTelegramObservation: "Telegram observation",
      operationIdLabel: "Operation",
      operationReasonLabel: "Reason code",
      operationObservedLabel: "Observed",
      refreshOperationBtn: "Refresh operation",
      refreshingOperationBtn: "Refreshing…",
      operationRefreshError: "Could not refresh the linked operation status.",
      approvedNotPresentNote:
        "Local approval does not imply confirmed Telegram membership — actual presence is tracked separately.",
      nextStepHeading: "Next step",
      allowedActionsLabel: "Permitted actions",
      readOnlyHint: "Your current role can inspect this request but cannot record decisions.",
    },
    decide: {
      actionsHeading: "Record decision",
      approveOpenBtn: "Approve",
      declineOpenBtn: "Decline",
      approveConfirmTitle: "Confirm approval",
      approveConfirmBody:
        "This request will transition to Approved and queue a linked entry synchronization operation.",
      approveReasonLabel: "Approval note (optional)",
      approveReasonPlaceholder: "For example: onboarding answers verified",
      approveConfirmBtn: "Confirm approval",
      declineConfirmTitle: "Confirm decline",
      declineConfirmBody:
        "Provide a clear decline reason — it is preserved in the immutable history and shown to the applicant.",
      declineReasonLabel: "Decline reason (required)",
      declineReasonPlaceholder: "Explain why this request is declined",
      declineConfirmBtn: "Confirm decline",
      cancelBtn: "Cancel",
      submittingBtn: "Saving…",
      reasonRequiredError: "Please enter a decline reason before confirming.",
      reasonInvalidCharsError: "Reason must not contain angle brackets (< >) or control characters.",
      approvedSuccessBanner: "Request approved. Linked synchronization operation queued.",
      declinedSuccessBanner: "Request declined and recorded in the decision history.",
      versionConflictTitle: "Request updated by another reviewer",
      versionConflictBody:
        "A version conflict (VERSION_CONFLICT) occurred. The latest server state has been reloaded — review it before taking another action.",
      reloadLatestBtn: "Reload latest state",
      offlineDisabledNote:
        "Decisions and overrides are disabled while offline until live server authority is restored.",
    },
    override: {
      heading: "Owner decision override",
      subtitle:
        "Only the Owner can change an already-decided request. Prior history entries remain immutable.",
      targetDecisionLabel: "New decision",
      optionApprove: "Override to Approved",
      optionDecline: "Override to Declined",
      reasonLabel: "Override reason (required)",
      reasonPlaceholder: "Describe the reason for overriding the previous decision",
      confirmBtn: "Apply override",
      submittingBtn: "Applying…",
      sameStateError: "Select the opposite decision from the request's current state.",
      reasonRequiredError: "A non-empty reason is required for an Owner override.",
      reasonInvalidCharsError: "Reason must not contain angle brackets (< >) or control characters.",
      successBanner: "Owner override committed and appended to immutable history.",
    },
    history: {
      heading: "Immutable decision history",
      emptyBody: "No history entries recorded yet.",
      actorLabel: "Role",
      versionPrefix: "version",
      reasonLabel: "Reason",
      operationLabel: "Operation",
    },
    announcements: {
      loadedPrefix: "Decision queue updated. Requests shown:",
      approved: "Access request approved.",
      declined: "Access request declined.",
      overridden: "Owner override applied.",
      conflictReloaded: "Version conflict detected; reloaded latest server state.",
    },
  },
};

export function formatResourceLabel(resourceId: string, copy: QueueCopy): string {
  switch (resourceId) {
    case "res-alpha-1":
      return copy.resources.primarySupergroup;
    case "res-alpha-basic":
      return copy.resources.basicGroup;
    case "res-alpha-channel":
      return copy.resources.broadcastChannel;
    case "res-alpha-discussion":
      return copy.resources.discussionGroup;
    case "res-beta-1":
      return copy.resources.betaPrimaryGroup;
    default:
      return `${copy.resources.customSpacePrefix} (${resourceId})`;
  }
}

export function formatRoleLabel(roleLabel: string, copy: QueueCopy): string {
  switch (roleLabel.toUpperCase()) {
    case "OWNER":
      return copy.roles.OWNER;
    case "ADMIN":
      return copy.roles.ADMIN;
    case "MODERATOR":
      return copy.roles.MODERATOR;
    case "MEMBER":
      return copy.roles.MEMBER;
    case "APPLICANT":
      return copy.roles.APPLICANT;
    default:
      return copy.roles.SYSTEM;
  }
}

export function formatOnboardingStateLabel(
  state: string | null | undefined,
  copy: QueueCopy,
): string {
  if (!state) {
    return copy.onboardingStates.UNKNOWN;
  }
  switch (state.toUpperCase()) {
    case "NOT_STARTED":
      return copy.onboardingStates.NOT_STARTED;
    case "IN_PROGRESS":
      return copy.onboardingStates.IN_PROGRESS;
    case "DRAFT":
      return copy.onboardingStates.DRAFT;
    case "SUBMITTED":
      return copy.onboardingStates.SUBMITTED;
    case "PENDING_REVIEW":
      return copy.onboardingStates.PENDING_REVIEW;
    case "APPROVED":
      return copy.onboardingStates.APPROVED;
    case "DECLINED":
      return copy.onboardingStates.DECLINED;
    case "EXPIRED":
      return copy.onboardingStates.EXPIRED;
    case "COMPLETED":
      return copy.onboardingStates.COMPLETED;
    default:
      return copy.onboardingStates.UNKNOWN;
  }
}

export function formatEntryModeLabel(
  mode: string | null | undefined,
  copy: QueueCopy,
): string {
  if (!mode) {
    return copy.entryModes.UNKNOWN;
  }
  switch (mode.toUpperCase()) {
    case "STRICT":
      return copy.entryModes.STRICT;
    case "FLEXIBLE":
      return copy.entryModes.FLEXIBLE;
    default:
      return copy.entryModes.UNKNOWN;
  }
}

export function formatNextStepLabel(
  nextStep: string | null | undefined,
  copy: QueueCopy,
): string {
  if (!nextStep) {
    return copy.nextSteps.FALLBACK;
  }
  switch (nextStep) {
    case "AWAITING_REVIEWER_DECISION":
      return copy.nextSteps.AWAITING_REVIEWER_DECISION;
    case "TELEGRAM_MEMBERSHIP_OBSERVED":
      return copy.nextSteps.TELEGRAM_MEMBERSHIP_OBSERVED;
    case "APPROVED_AWAITING_STRICT_GUARD_JOIN_SYNC":
      return copy.nextSteps.APPROVED_AWAITING_STRICT_GUARD_JOIN_SYNC;
    case "APPROVED_AWAITING_FLEXIBLE_ENTRY_SYNC":
      return copy.nextSteps.APPROVED_AWAITING_FLEXIBLE_ENTRY_SYNC;
    case "APPROVED_AWAITING_TELEGRAM_ENTRY_SYNC":
      return copy.nextSteps.APPROVED_AWAITING_TELEGRAM_ENTRY_SYNC;
    case "DECLINED_REVIEW_REASON_OR_REAPPLY":
      return copy.nextSteps.DECLINED_REVIEW_REASON_OR_REAPPLY;
    case "CANCELLED_BY_APPLICANT_SUBMIT_NEW_REQUEST":
      return copy.nextSteps.CANCELLED_BY_APPLICANT_SUBMIT_NEW_REQUEST;
    case "EXPIRED_SUBMIT_NEW_ONBOARDING_REQUEST":
      return copy.nextSteps.EXPIRED_SUBMIT_NEW_ONBOARDING_REQUEST;
    default:
      return copy.nextSteps.FALLBACK;
  }
}
